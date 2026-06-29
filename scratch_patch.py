import sys

content = """fn validate_multi_process() -> bool {
    macro_rules! fail {
        ($msg:expr) => {{
            print($msg);
            return false;
        }};
    }

    print("[init-tx] --- Spawning Registry Service ---\\n");
    let reg_vspace = vspace_create();
    if reg_vspace == u64::MAX { fail!("[init-tx] reg vspace create failed\\n"); }

    let reg_start = registry_srv::registry_payload_start_addr();
    let reg_end = registry_srv::registry_payload_end_inclusive_addr();
    let reg_start_page = reg_start & !0xFFF;
    let reg_end_page = ((reg_end + 1) + 0xFFF) & !0xFFF;
    let reg_pages = ((reg_end_page - reg_start_page) / 0x1000) as usize;

    if retype_endpoint(CPTR_REGISTRY_ENDPOINT) == u64::MAX { fail!("[init-tx] reg ep retype failed\\n"); }
    if retype_cnode_into(CPTR_REGISTRY_CSPACE_ROOT, 6) == u64::MAX { fail!("[init-tx] reg cspace retype failed\\n"); }
    if cnode_copy(0, CPTR_REGISTRY_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX { fail!("[init-tx] reg cspace self copy failed\\n"); }
    
    // Copy full endpoint to Slot 1 so Registry can receive
    if cnode_copy(CPTR_REGISTRY_ENDPOINT, CPTR_REGISTRY_CSPACE_ROOT, CHILD_CSPACE_REGISTRY_SLOT) == u64::MAX { fail!("[init-tx] reg ep copy failed\\n"); }

    for page_idx in 0..reg_pages {
        let frame_slot = CPTR_REGISTRY_CODE_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX { fail!("[init-tx] reg code frame retype failed\\n"); }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX { fail!("[init-tx] reg frame map failed\\n"); }
        unsafe { copy_page(local_map as *mut u8, (reg_start_page + page_idx as u64 * 0x1000) as *const u8); }
        if frame_unmap(frame_slot) == u64::MAX { fail!("[init-tx] reg frame unmap failed\\n"); }
        let target_vaddr = reg_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX { fail!("[init-tx] reg vspace map failed\\n"); }
    }

    if retype_tcb(CPTR_REGISTRY_TCB) == u64::MAX { fail!("[init-tx] reg tcb retype failed\\n"); }
    if tcb_create(CPTR_REGISTRY_TCB, 0) == u64::MAX { fail!("[init-tx] reg tcb create failed\\n"); }
    if tcb_configure(CPTR_REGISTRY_TCB, registry_srv::registry_server_entry_addr(), 0, reg_vspace, CPTR_REGISTRY_CSPACE_ROOT) == u64::MAX { fail!("[init-tx] reg tcb config failed\\n"); }
    if tcb_start(CPTR_REGISTRY_TCB) == u64::MAX { fail!("[init-tx] reg tcb start failed\\n"); }

    // Mint Send-Only Registry Cap to CPTR_MINT_ENDPOINT
    if cnode_mint(CPTR_REGISTRY_ENDPOINT, 0, CPTR_MINT_ENDPOINT, CAP_RIGHT_WRITE, 0) == u64::MAX { fail!("[init-tx] reg mint send-only failed\\n"); }


    print("[init-tx] --- Spawning Echo Service ---\\n");
    let echo_vspace = vspace_create();
    if echo_vspace == u64::MAX { fail!("[init-tx] echo vspace create failed\\n"); }

    let echo_start = echo_payload_start_addr();
    let echo_end = echo_payload_end_inclusive_addr();
    let echo_start_page = echo_start & !0xFFF;
    let echo_end_page = ((echo_end + 1) + 0xFFF) & !0xFFF;
    let echo_pages = ((echo_end_page - echo_start_page) / 0x1000) as usize;

    if retype_endpoint(CPTR_ECHO_ENDPOINT) == u64::MAX { fail!("[init-tx] echo ep retype failed\\n"); }
    if retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6) == u64::MAX { fail!("[init-tx] echo cspace retype failed\\n"); }
    if cnode_copy(0, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX { fail!("[init-tx] echo cspace self copy failed\\n"); }
    
    // Slot 1: Registry Send-Only
    if cnode_copy(CPTR_MINT_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_REGISTRY_SLOT) == u64::MAX { fail!("[init-tx] echo reg ep copy failed\\n"); }
    // Slot 2: Echo Full Endpoint
    if cnode_copy(CPTR_ECHO_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, ECHO_SERVICE_ENDPOINT_SLOT) == u64::MAX { fail!("[init-tx] echo full ep copy failed\\n"); }
    
    // Slot 3: Echo Send-Only Endpoint (minted)
    if cnode_mint(CPTR_ECHO_ENDPOINT, 0, CPTR_MOVED_ENDPOINT, CAP_RIGHT_WRITE, 0) == u64::MAX { fail!("[init-tx] echo mint send-only failed\\n"); }
    if cnode_copy(CPTR_MOVED_ENDPOINT, CPTR_ECHO_CSPACE_ROOT, ECHO_SENDONLY_ENDPOINT_SLOT) == u64::MAX { fail!("[init-tx] echo send-only ep copy failed\\n"); }

    for page_idx in 0..echo_pages {
        let frame_slot = CPTR_ECHO_CODE_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX { fail!("[init-tx] echo code frame retype failed\\n"); }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX { fail!("[init-tx] echo frame map failed\\n"); }
        unsafe { copy_page(local_map as *mut u8, (echo_start_page + page_idx as u64 * 0x1000) as *const u8); }
        if frame_unmap(frame_slot) == u64::MAX { fail!("[init-tx] echo frame unmap failed\\n"); }
        let target_vaddr = echo_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX { fail!("[init-tx] echo vspace map failed\\n"); }
    }

    if retype_tcb(CPTR_ECHO_TCB) == u64::MAX { fail!("[init-tx] echo tcb retype failed\\n"); }
    if tcb_create(CPTR_ECHO_TCB, 0) == u64::MAX { fail!("[init-tx] echo tcb create failed\\n"); }
    if tcb_configure(CPTR_ECHO_TCB, echo_server_entry_addr(), 0, echo_vspace, CPTR_ECHO_CSPACE_ROOT) == u64::MAX { fail!("[init-tx] echo tcb config failed\\n"); }
    if tcb_start(CPTR_ECHO_TCB) == u64::MAX { fail!("[init-tx] echo tcb start failed\\n"); }

    for _ in 0..10 { yield_now(); }

    print("[init-tx] --- Testing Registry Lookup ---\\n");
    let name_w0 = u64::from_le_bytes([b'e', b'c', b'h', b'o', 0, 0, 0, 0]);
    let lookup_payload = [name_w0, 0, 0, 0];
    
    // Send to Registry to create a pending reply channel (since we use Call? No, we use Send and provide a reply endpoint).
    // Let's mint a reply endpoint for init and pass it. We can use CPTR_IPC_ENDPOINT as reply endpoint.
    let caps = [CPTR_IPC_ENDPOINT];
    if send_words_with_caps(CPTR_REGISTRY_ENDPOINT, REGISTRY_CMD_LOOKUP, &lookup_payload, &caps) == u64::MAX {
        fail!("[init-tx] registry lookup send failed\\n");
    }

    // Wait for reply from registry on CPTR_IPC_ENDPOINT
    let mut out = RecvOutput::zero();
    if recv_word(CPTR_IPC_ENDPOINT, &mut out) == u64::MAX {
        fail!("[init-tx] registry lookup recv failed\\n");
    }

    if out.words[0] != 0 {
        fail!("[init-tx] registry lookup returned failure\\n");
    }
    
    if out.extra_caps_count == 0 {
        fail!("[init-tx] registry did not return cap\\n");
    }
    
    let echo_resolved_cptr = out.cap_slots[0];
    print("[init-tx] Registry lookup OK, got endpoint cap\\n");

    // Security test: try to receive on the obtained capability
    let mut dummy_out = RecvOutput::zero();
    if recv_word(echo_resolved_cptr, &mut dummy_out) != u64::MAX {
        fail!("[init-tx] SECURITY FAULT: Received message on send-only capability!\\n");
    }
    print("[init-tx] Security negative test (Send-Only cap recv) OK\\n");

    print("[init-tx] --- Testing IPC and Shared Memory with Echo ---\\n");
    let test_word = ECHO_MAGIC;
    let echo_payload = [test_word];
    if send_words(echo_resolved_cptr, ECHO_LABEL, &echo_payload) == u64::MAX {
        fail!("[init-tx] echo send to resolved endpoint failed\\n");
    }

    let mut out_echo = RecvOutput::zero();
    if recv_word(CPTR_ECHO_ENDPOINT, &mut out_echo) == u64::MAX {
        fail!("[init-tx] echo direct recv failed (wait, echo replies to its own endpoint?)\\n");
    }
    
    let expected = test_word ^ 0xFFFF_FFFF_FFFF_FFFF;
    if out_echo.label != ECHO_LABEL + 1 || out_echo.length < 1 || out_echo.words[0] != expected {
        fail!("[init-tx] echo response mismatch\\n");
    }
    
    print("[init-tx] multi-process echo test OK\\n");
    true
}
"""

with open("init/src/main.rs", "r") as f:
    lines = f.readlines()

start_idx = -1
end_idx = -1
for i, line in enumerate(lines):
    if "fn validate_multi_process() -> bool {" in line:
        start_idx = i
    if "fn receiver_loop(" in line and start_idx != -1:
        end_idx = i - 3  # before comments
        break

if start_idx != -1 and end_idx != -1:
    lines = lines[:start_idx] + [content + "\\n"] + lines[end_idx:]
    with open("init/src/main.rs", "w") as f:
        f.writelines(lines)
    print("Patched successfully.")
else:
    print(f"Failed to find indices: start={start_idx}, end={end_idx}")
