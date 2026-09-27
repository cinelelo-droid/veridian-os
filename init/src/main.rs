// FORCE REBUILD LINKER SCRIPT
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, Ordering};

// -- Syscall ABI (from shared crate) --
#[allow(dead_code)]
mod runtime;

use libveridian::ipc::ServiceName;
use libveridian::types::*;
use runtime::*;
use bootcheck::payload_echo::*;
use veridian_shared::slot_layout::{
    BOOTCHECK_FRAME_UNTYPED_SLOT, BOOTCHECK_INTERRUPT_SLOT, BOOTCHECK_IOPORT_SLOT,
    BOOTCHECK_MMIO_RESERVED_SLOT, BOOTCHECK_POLICY_SLOT, BOOTCHECK_R01B3_MODE_SLOT,
    BOOTCHECK_READY_SLOT,
};
use veridian_shared::syscall_abi::*;

mod loader;
#[allow(dead_code)]
mod proc_table;
mod registry_srv;
mod spawn_door;
mod tar;

unsafe extern "C" {
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __init_image_end: u8;
}

// wave-a-c3: this block (helpers + parked multi-process leg) stays fused to
// the `registry_srv` in-image twin until the twin moves (map §7); it is
// unreachable from `_start` this step, hence the scoped dead-code allows.
#[allow(dead_code)]
const INIT_IMAGE_BASE: u64 = 0x400000;
// Scratch vaddr for the parked multi-process leg's page copies (moved with
// the gauntlet's other vaddr consts; kept here for `copy_page`).
#[allow(dead_code)]
const PAGER_TEMP_VADDR: u64 = 0x0000_6000_1000_0000;

#[allow(dead_code)]
#[inline(always)]
unsafe fn copy_page(dst: *mut u8, src: *const u8) {
    let mut idx = 0usize;
    while idx < 0x1000 {
        let byte = unsafe { core::ptr::read_volatile(src.add(idx)) };
        unsafe { core::ptr::write_volatile(dst.add(idx), byte) };
        idx += 1;
    }
}

#[allow(dead_code)]
fn init_image_page_count() -> u64 {
    let image_end = core::ptr::addr_of!(__init_image_end) as u64;
    let image_end_page = (image_end + 0xfff) & !0xfff;
    (image_end_page - INIT_IMAGE_BASE) / 0x1000
}

#[allow(dead_code)]
fn map_init_image_into_vspace(
    test_vspace: u64,
    error_prefix: &'static str,
    base_slot: u64,
) -> Option<u64> {
    let page_count = init_image_page_count();
    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;

    for page_idx in 0..page_count {
        let vaddr = INIT_IMAGE_BASE + (page_idx * 0x1000);
        let frame_slot = base_slot + page_idx;
        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX {
            print(error_prefix);
            print("failed to retype init image frame\n");
            return None;
        }
        if frame_map(frame_slot, PAGER_TEMP_VADDR, FRAME_MAP_WRITE) == u64::MAX {
            print(error_prefix);
            print("failed to map init image frame locally\n");
            return None;
        }
        unsafe {
            let src = vaddr as *const u8;
            let dst = PAGER_TEMP_VADDR as *mut u8;
            copy_page(dst, src);
        }
        if frame_unmap(frame_slot) == u64::MAX {
            print(error_prefix);
            print("failed to unmap init image frame locally\n");
            return None;
        }

        let map_flags = if vaddr < rodata_start {
            FRAME_MAP_EXEC
        } else if vaddr < rodata_end {
            0
        } else {
            FRAME_MAP_WRITE
        };
        if vspace_map_frame(frame_slot, test_vspace, vaddr, map_flags) == u64::MAX {
            print(error_prefix);
            print("failed to map init image frame into test VSpace\n");
            return None;
        }
    }

    Some(page_count)
}

#[allow(dead_code)]
fn revoke_init_image_frames(page_count: u64, base_slot: u64) {
    for page_idx in 0..page_count {
        cnode_revoke(base_slot + page_idx);
    }
}

#[allow(dead_code)]
fn cleanup_multi_process_resources(
    has_tcb_thread: bool,
    has_endpoint: bool,
    has_cspace_root: bool,
    code_pages: usize,
) {
    if has_tcb_thread {
        let _ = tcb_suspend(CPTR_ECHO_TCB);
        let _ = tcb_delete(CPTR_ECHO_TCB);
    }

    if has_endpoint {
        let _ = cnode_revoke(CPTR_ECHO_ENDPOINT);
    }

    for page_idx in 0..code_pages {
        let _ = cnode_revoke(CPTR_ECHO_CODE_FRAME_BASE + page_idx as u64);
    }

    if has_cspace_root {
        let _ = cnode_revoke(CPTR_ECHO_CSPACE_ROOT);
    }
}

#[allow(dead_code)]
fn validate_multi_process() -> bool {
    macro_rules! fail {
        ($msg:expr) => {{
            print($msg);
            return false;
        }};
    }

    print("[init-tx] --- Spawning Registry Service ---\n");
    let reg_vspace = vspace_create();
    if reg_vspace == u64::MAX {
        fail!("[init-tx] reg vspace create failed\n");
    }

    let reg_start = registry_srv::registry_payload_start_addr();
    let reg_end = registry_srv::registry_payload_end_inclusive_addr();
    let reg_start_page = reg_start & !0xFFF;
    let reg_end_page = ((reg_end + 1) + 0xFFF) & !0xFFF;
    let reg_pages = ((reg_end_page - reg_start_page) / 0x1000) as usize;
    if reg_pages > REGISTRY_CODE_MAX_PAGES {
        fail!("[init-tx] reg code payload exceeds reserved slots\n");
    }

    if retype_endpoint(CPTR_TEST_REGISTRY_ENDPOINT) == u64::MAX {
        fail!("[init-tx] reg ep retype failed\n");
    }
    if retype_endpoint(CPTR_TEST_REGISTRY_FAULT_ENDPOINT) == u64::MAX {
        fail!("[init-tx] reg fault ep retype failed\n");
    }
    if retype_cnode_into(CPTR_TEST_REGISTRY_CSPACE_ROOT, 6) == u64::MAX {
        fail!("[init-tx] reg cspace retype failed\n");
    }
    if cnode_copy(0, CPTR_TEST_REGISTRY_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX {
        fail!("[init-tx] reg cspace self copy failed\n");
    }

    // Copy full endpoint to Slot 1 so Registry can receive
    if cnode_copy(
        CPTR_TEST_REGISTRY_ENDPOINT,
        CPTR_TEST_REGISTRY_CSPACE_ROOT,
        CHILD_CSPACE_REGISTRY_SLOT,
    ) == u64::MAX
    {
        fail!("[init-tx] reg ep copy failed\n");
    }
    if cnode_copy(
        CPTR_TEST_REGISTRY_FAULT_ENDPOINT,
        CPTR_TEST_REGISTRY_CSPACE_ROOT,
        TEST_REGISTRY_PAGER_SLOT,
    ) == u64::MAX
    {
        fail!("[init-tx] reg pager ep copy failed\n");
    }

    for page_idx in 0..reg_pages {
        let frame_slot = CPTR_TEST_REGISTRY_CODE_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] reg code frame retype failed\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] reg frame map failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (reg_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] reg frame unmap failed\n");
        }
        let target_vaddr = reg_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] reg vspace map failed\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_TEST_REGISTRY_RODATA_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame retype failed\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] reg rodata frame map failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame unmap failed\n");
        }
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, 0) == u64::MAX {
            fail!("[init-tx] reg rodata vspace map failed\n");
        }
    }

    if retype_tcb(CPTR_TEST_REGISTRY_TCB) == u64::MAX {
        fail!("[init-tx] reg tcb retype failed\n");
    }
    if tcb_create(CPTR_TEST_REGISTRY_TCB, 0) == u64::MAX {
        fail!("[init-tx] reg tcb create failed\n");
    }
    if tcb_configure(
        CPTR_TEST_REGISTRY_TCB,
        registry_srv::registry_server_entry_addr(),
        0,
        reg_vspace,
        CPTR_TEST_REGISTRY_CSPACE_ROOT,
    ) == u64::MAX
    {
        fail!("[init-tx] reg tcb config failed\n");
    }
    if tcb_set_fault_handler(CPTR_TEST_REGISTRY_TCB, CPTR_TEST_REGISTRY_FAULT_ENDPOINT) == u64::MAX
    {
        fail!("[init-tx] reg fault handler config failed\n");
    }
    if tcb_start(CPTR_TEST_REGISTRY_TCB) == u64::MAX {
        fail!("[init-tx] reg tcb start failed\n");
    }

    // Mint Send-Only Registry Cap to CPTR_MINT_ENDPOINT
    // Registry Endpoint minted directly into child CSpaces later

    print("[init-tx] --- Spawning Echo Service ---\n");
    let echo_vspace = vspace_create();
    if echo_vspace == u64::MAX {
        fail!("[init-tx] echo vspace create failed\n");
    }

    let echo_start = echo_payload_start_addr();
    let echo_end = echo_payload_end_inclusive_addr();
    let echo_start_page = echo_start & !0xFFF;
    let echo_end_page = ((echo_end + 1) + 0xFFF) & !0xFFF;
    let echo_pages = ((echo_end_page - echo_start_page) / 0x1000) as usize;
    if echo_pages > ECHO_CODE_MAX_PAGES {
        fail!("[init-tx] echo code payload exceeds reserved slots\n");
    }

    if retype_endpoint(CPTR_ECHO_ENDPOINT) == u64::MAX {
        fail!("[init-tx] echo ep retype failed\n");
    }
    if retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6) == u64::MAX {
        fail!("[init-tx] echo cspace retype failed\n");
    }
    if cnode_copy(0, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX {
        fail!("[init-tx] echo cspace self copy failed\n");
    }

    // Slot 1: Registry Send-Only
    if cnode_mint(
        CPTR_TEST_REGISTRY_ENDPOINT,
        CPTR_ECHO_CSPACE_ROOT,
        CHILD_CSPACE_REGISTRY_SLOT,
        CAP_RIGHT_WRITE | CAP_RIGHT_GRANT,
        0,
    ) == u64::MAX
    {
        fail!("[init-tx] echo reg ep mint failed\n");
    }
    // Slot 2: Echo Full Endpoint
    if cnode_copy(
        CPTR_ECHO_ENDPOINT,
        CPTR_ECHO_CSPACE_ROOT,
        ECHO_SERVICE_ENDPOINT_SLOT,
    ) == u64::MAX
    {
        fail!("[init-tx] echo full ep copy failed\n");
    }

    // Slot 3: Echo endpoint transferable to the Registry for lookup replies.
    if cnode_mint(
        CPTR_ECHO_ENDPOINT,
        CPTR_ECHO_CSPACE_ROOT,
        ECHO_SENDONLY_ENDPOINT_SLOT,
        CAP_RIGHT_WRITE | CAP_RIGHT_GRANT,
        0,
    ) == u64::MAX
    {
        fail!("[init-tx] echo mint send-only ep failed\n");
    }

    for page_idx in 0..echo_pages {
        let frame_slot = CPTR_ECHO_CODE_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] echo code frame retype failed\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] echo frame map failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (echo_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] echo frame unmap failed\n");
        }
        let target_vaddr = echo_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] echo vspace map failed\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_TEST_ECHO_RODATA_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame retype failed\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] echo rodata frame map failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame unmap failed\n");
        }
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, 0) == u64::MAX {
            fail!("[init-tx] echo rodata vspace map failed\n");
        }
    }

    if retype_tcb(CPTR_ECHO_TCB) == u64::MAX {
        fail!("[init-tx] echo tcb retype failed\n");
    }
    if tcb_create(CPTR_ECHO_TCB, 0) == u64::MAX {
        fail!("[init-tx] echo tcb create failed\n");
    }
    if tcb_configure(
        CPTR_ECHO_TCB,
        echo_server_entry_addr(),
        0,
        echo_vspace,
        CPTR_ECHO_CSPACE_ROOT,
    ) == u64::MAX
    {
        fail!("[init-tx] echo tcb config failed\n");
    }
    if tcb_start(CPTR_ECHO_TCB) == u64::MAX {
        fail!("[init-tx] echo tcb start failed\n");
    }

    for _ in 0..10 {
        yield_now();
    }

    print("[init-tx] --- Testing Registry Lookup ---\n");
    let name_w0 = u64::from_le_bytes([b'e', b'c', b'h', b'o', 0, 0, 0, 0]);
    let lookup_payload = [REGISTRY_CMD_LOOKUP, name_w0, 0, 0, 0];

    // Send to Registry to create a pending reply channel (since we use Call? No, we use Send and provide a reply endpoint).
    // Let's pass our dedicated reply endpoint.
    if retype_endpoint(CPTR_TEST_REGISTRY_REPLY_ENDPOINT) == u64::MAX {
        fail!("[init-tx] registry reply ep retype failed\n");
    }
    let caps = [CPTR_TEST_REGISTRY_REPLY_ENDPOINT];
    if send_words_with_caps(CPTR_TEST_REGISTRY_ENDPOINT, 0, &lookup_payload, &caps) == u64::MAX {
        fail!("[init-tx] registry lookup send failed\n");
    }

    // Wait for reply from registry on CPTR_TEST_REGISTRY_REPLY_ENDPOINT
    let mut out = RecvOutput::new();
    if recv_word(CPTR_TEST_REGISTRY_REPLY_ENDPOINT, &mut out) == u64::MAX {
        fail!("[init-tx] registry lookup recv failed\n");
    }

    if out.words[0] != 0 {
        fail!("[init-tx] registry lookup returned failure\n");
    }

    if out.extra_caps_count == 0 {
        fail!("[init-tx] registry did not return cap\n");
    }

    let echo_resolved_cptr = out.cap_slots[0];
    print("[init-tx] Registry lookup OK, got endpoint cap\n");

    // Security test: try to receive on the obtained capability
    let mut dummy_out = RecvOutput::new();
    if recv_word(echo_resolved_cptr, &mut dummy_out) != u64::MAX {
        fail!("[init-tx] SECURITY FAULT: Received message on send-only capability!\n");
    }
    print("[init-tx] Security negative test (Send-Only cap recv) OK\n");

    print("[init-tx] --- Testing IPC and Shared Memory with Echo ---\n");
    let test_word = ECHO_MAGIC;
    let echo_payload = [test_word];
    if send_words(echo_resolved_cptr, ECHO_LABEL, &echo_payload) == u64::MAX {
        fail!("[init-tx] echo send to resolved endpoint failed\n");
    }

    let mut out_echo = RecvOutput::new();
    if recv_word(CPTR_ECHO_ENDPOINT, &mut out_echo) == u64::MAX {
        fail!("[init-tx] echo direct recv failed (wait, echo replies to its own endpoint?)\n");
    }

    let expected = test_word ^ 0xFFFF_FFFF_FFFF_FFFF;
    if out_echo.label != ECHO_LABEL + 1 || out_echo.length < 1 || out_echo.words[0] != expected {
        fail!("[init-tx] echo response mismatch\n");
    }

    print("[init-tx] multi-process echo test OK\n");
    true
}

/// F-22-11 mutation fixture (Phase 22.4a): set DF in user space, then
/// issue SYS_PRINT — a `copy_from_user` path implemented with
/// `rep movsb`. With IA32_FMASK masking DF (plus `cld` at syscall
/// entry) the kernel copy runs forward and the token prints intact;
/// pre-fix the copy reads *backwards* below `ptr` and the token
/// garbles — and kernel-stack memory below the destination buffer is
/// corrupted. `cld` restores DF for the rest of init.
#[cfg(feature = "r22-df-gate")]
fn df_gate_probe() {
    // Direct flag readback: std; pushfq shows whether DF actually set.
    let flags_after_std: u64;
    unsafe {
        core::arch::asm!(
            "std",
            "pushfq",
            "pop rax",
            "cld",
            out("rax") flags_after_std,
        );
    }
    if flags_after_std & 0x400 != 0 {
        print("[init] R22-DF-USER-DF1\n");
    } else {
        print("[init] R22-DF-USER-DF0\n");
    }
    unsafe { core::arch::asm!("std", options(nomem, nostack)) };
    print("[init] R22-DF-GATE-F22-OK\n");
    unsafe { core::arch::asm!("cld", options(nomem, nostack)) };
}

/// Track U wave-a-c3 (map §6): the evidence gauntlet now lives in the
/// `bootcheck` domain — init delegates the bootstrap authority the moved
/// legs consume by minting its own masters into the child's root CNode at
/// the same slot numbers (`slot_layout::BOOTCHECK_*`). The mints ride the
/// child-root cap `spawn_driver_domain` left in init's root; with no
/// `bootcheck.elf` staged in this initramfs every mint is a silent no-op.
/// `r01b3` carries the R01B3 route marker the gauntlet's mode arm reads.
fn provision_bootcheck_authority(r01b3: bool) {
    let Some(spec) = crate::loader::DRIVER_DOMAINS
        .iter()
        .find(|spec| spec.elf_name == "bootcheck.elf")
    else {
        return;
    };
    for (src, dst) in [
        (CSPACE_IOPORT_SLOT, BOOTCHECK_IOPORT_SLOT),
        (CSPACE_INTERRUPT_SLOT, BOOTCHECK_INTERRUPT_SLOT),
        (
            veridian_shared::slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT,
            BOOTCHECK_MMIO_RESERVED_SLOT,
        ),
        (CPTR_FRAME_UNTYPED, BOOTCHECK_FRAME_UNTYPED_SLOT),
        (CPTR_POLICY_CAP, BOOTCHECK_POLICY_SLOT),
    ] {
        // Silent: with no `bootcheck.elf` staged the child-root slot is
        // empty and every mint fails — no marker, no evidence lane sees
        // a stray line (WAVE-A-C3.md documents the skip).
        let _ = cnode_mint(src, spec.cnode_slot, dst, CapRights::ALL.0, 0);
    }
    if r01b3 {
        let _ = cnode_mint(
            spec.cnode_slot,
            spec.cnode_slot,
            BOOTCHECK_R01B3_MODE_SLOT,
            CapRights::ALL.0,
            0,
        );
    }
    // A-c4: the pending choreo program — per-arm cap bundles land as
    // copies/moves at the same slot numbers, then the doorbell fires
    // the arm/variant mask. Still pre-READY; a bare mask reads as a
    // silent no-op when no hook recorded a bit.
    crate::loader::deliver_bootcheck_choreo(spec.cnode_slot);
}

/// Track U wave-a-c3: the provisioning-complete sentinel — minted only
/// after `arm_spawn_door` so bootcheck's gauntlet never outruns the boot
/// it is meant to check (spawn -> provision -> arm -> gauntlet).
fn signal_bootcheck_ready() {
    if let Some(spec) = crate::loader::DRIVER_DOMAINS
        .iter()
        .find(|spec| spec.elf_name == "bootcheck.elf")
    {
        let _ = cnode_mint(
            spec.cnode_slot,
            spec.cnode_slot,
            BOOTCHECK_READY_SLOT,
            CapRights::ALL.0,
            0,
        );
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(initramfs_ptr: *const u8, initramfs_size: usize) -> ! {
    #[cfg(feature = "r22-df-gate")]
    df_gate_probe();
    let tid = thread_id();
    if tid == u64::MAX {
        print("[init] failed to query thread id\n");
        loop {
            yield_now();
        }
    }

    let arg0 = thread_arg0();
    if arg0 == u64::MAX {
        print("[init] failed to query thread arg0\n");
        loop {
            yield_now();
        }
    }

    // Kernel bootstrap role: 0 = rx, 1 = tx — the kernel still spawns the
    // arg0 == 0/2 threads, but the evidence roles (receiver / r01c2
    // worker / sender gauntlet) live in the bootcheck domain since
    // wave-a-c3; init's extra threads idle.
    if arg0 == 0 || arg0 == 2 {
        loop {
            yield_now();
        }
    } else if arg0 == 1 || arg0 == 3 {
        if initramfs_size > 0 {
            print("[init] Initramfs loaded successfully at ring 3!\n");

            // Create the Registry Endpoint
            if crate::runtime::retype_endpoint(crate::runtime::CPTR_REGISTRY_ENDPOINT) == u64::MAX {
                print("[init] Failed to allocate Registry Endpoint\n");
                loop {
                    yield_now();
                }
            }

            let archive = tar::TarArchive::new(initramfs_ptr, initramfs_size);

            // 1. Spawn Registry Server (agent_idx = 0, kind = Registry)
            if let Some(registry_data) = archive.find_file("registry.elf") {
                if registry_data.len() >= 4
                    && registry_data[0] == 0x7F
                    && registry_data[1] == b'E'
                    && registry_data[2] == b'L'
                    && registry_data[3] == b'F'
                {
                    print("[init] Found and spawning 'registry.elf' (Naming Server)...\n");
                    crate::loader::spawn_agent(
                        registry_data,
                        crate::loader::AgentKind::Registry,
                        None,
                        0,
                    );

                    // ── Phase 11.4 (C1): registry reply-failure hardening ──
                    // A doomed client — a managed thread inside init's own
                    // VSpace/CSpace — CALLs the naming server carrying extra
                    // words, which keeps the CALL off the arch fastpath:
                    // after delivery the thread sits in reply-wait with an
                    // armed IPC deadline while init, outranking the
                    // temporarily-starved server, keeps it from replying
                    // until the deadline fires mid-call. The server's
                    // REPLY_RECV then gets u64::MAX; the C1 hardening logs
                    // the failure and re-arms its receive, and the
                    // post-death lookup below must still be served.
                    {
                        // loader: tcb_slot = 201 + agent_idx*10; the
                        // registry agent is idx 0.
                        const REG_AGENT_TCB_SLOT: u64 = 201;
                        let mut probe_out = RecvOutput::new();
                        // Probe: a benign lookup returns only if the server
                        // completed a full REPLY_RECV cycle — i.e. it is
                        // parked waiting for the next message now. The
                        // bounded deadline keeps a missing server from
                        // hanging the boot.
                        let probe = reg_lookup_call(&mut probe_out, 1_000_000);
                        if probe == u64::MAX || probe == SYS_ERR_IPC_TIMEOUT {
                            print("[REG] reply-failure tolerated: SKIP (registry unreachable)\n");
                        } else if retype_tcb(REG_DOOMED_TCB_SLOT) == u64::MAX
                            || tcb_create(REG_DOOMED_TCB_SLOT, 0) == u64::MAX
                            || tcb_set_priority(REG_DOOMED_TCB_SLOT, 200) == u64::MAX
                            || tcb_configure(
                                REG_DOOMED_TCB_SLOT,
                                reg_doomed_client_entry as *const () as u64,
                                0,
                                0,
                                0,
                            ) == u64::MAX
                        {
                            print("[REG] reply-failure tolerated: SKIP (doomed spawn failed)\n");
                        } else if tcb_set_priority(REG_AGENT_TCB_SLOT, 60) == u64::MAX {
                            print("[REG] reply-failure tolerated: SKIP (priority control failed)\n");
                            let _ = tcb_delete(REG_DOOMED_TCB_SLOT);
                        } else {
                            let _ = tcb_start(REG_DOOMED_TCB_SLOT);
                            // init (128) outranks the starved server (60):
                            // these yields run init or the doomed thread,
                            // never the server, until the armed deadline has
                            // fired in reply-wait and the doomed thread has
                            // observed the typed timeout.
                            let mut spins = 0u64;
                            while !REG_DOOMED_TIMED_OUT.load(Ordering::Relaxed) {
                                yield_now();
                                spins += 1;
                                if spins > 2_000_000 {
                                    break;
                                }
                            }
                            let doomed_timed_out = REG_DOOMED_TIMED_OUT.load(Ordering::Relaxed);
                            let _ = tcb_delete(REG_DOOMED_TCB_SLOT);
                            let _ = tcb_set_priority(REG_AGENT_TCB_SLOT, 128);
                            // The server now processes the dead client's
                            // message: the reply fails (u64::MAX), the
                            // hardened loop tolerates it and re-arms, and
                            // this normal lookup must still be served.
                            let mut post_out = RecvOutput::new();
                            let word0 = reg_lookup_call(&mut post_out, 2_000_000);
                            if doomed_timed_out && (word0 == 0 || word0 == 1) {
                                print("[REG] reply-failure tolerated: PASS\n");
                            } else {
                                print("[REG] reply-failure tolerated: FAIL\n");
                            }
                        }
                    }
                } else {
                    print("[init] Validation FAIL: Invalid 'registry.elf'.\n");
                }
            } else {
                print("[init] File 'registry.elf' not found in initramfs.\n");
            }

            // 2. Spawn LLM Agent (agent_idx = 1, kind = Llm)
            let safetensors_data = archive.find_file("dummy.safetensors");

            if let Some(agent_data) = archive.find_file("llm_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'llm_agent.elf'...\n");
                    crate::loader::spawn_agent(
                        agent_data,
                        crate::loader::AgentKind::Llm,
                        safetensors_data,
                        1,
                    );
                } else {
                    print("[init] Validation FAIL: Invalid 'llm_agent.elf'.\n");
                }
            } else {
                print("[init] File 'llm_agent.elf' not found in initramfs.\n");
            }

            // 3. Spawn Vision Agent (agent_idx = 2, kind = Vision)
            if let Some(agent_data) = archive.find_file("vision_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'vision_agent.elf'...\n");
                    crate::loader::spawn_agent(
                        agent_data,
                        crate::loader::AgentKind::Vision,
                        None,
                        2,
                    );
                } else {
                    print("[init] Validation FAIL: Invalid 'vision_agent.elf'.\n");
                }
            } else {
                print("[init] File 'vision_agent.elf' not found in initramfs.\n");
            }

            // 4. Spawn the ring-3 virtio-blk driver ONLY when its ELF was
            //    staged into this profile's initramfs (G3 runs). Absent file
            //    keeps every other boot marker-free.
            //
            //    P26-R8: when a DRIVER_DOMAINS spec claims this ELF the
            //    domain spec wins — the claim path delivers the device,
            //    so the legacy SYS_VIRTIO_BIND spawn is suppressed for
            //    it. Conditional on spec-collision only: profiles that
            //    stage the ELF without a spec keep this legacy spawn.
            if let Some(driver_data) = archive.find_file("virtio_blk_driver.elf") {
                let magic_ok = driver_data.len() >= 4
                    && driver_data[0] == 0x7F
                    && driver_data[1] == b'E'
                    && driver_data[2] == b'L'
                    && driver_data[3] == b'F';
                if magic_ok {
                    if crate::loader::spec_claims_elf("virtio_blk_driver.elf") {
                        print(
                            "[init] 'virtio_blk_driver.elf' claimed by a DRIVER_DOMAINS spec — legacy spawn suppressed (P26-R8)\n",
                        );
                    } else {
                        print(
                            "[init] Found and spawning 'virtio_blk_driver.elf' (ring-3 virtio-blk)...\n",
                        );
                        crate::loader::spawn_virtio_driver(driver_data);
                    }
                } else {
                    print("[init] Validation FAIL: Invalid 'virtio_blk_driver.elf'.\n");
                }
            }

            // ADR-0009 (PLAN-PHASE10 10.6): the separate VFS server agent —
            // present only in storage-profile initramfs images.
            // 28.5: vfs runs as an ordinary DRIVER_DOMAINS entry on the
            // milestone profile; the staged-spawn choreography and the
            // deferred-spawn coupling are retired. The direct spawn
            // below is the agent-profile fallback (mailbox transport
            // retained, DQ-28-3a).
            let vfs_elf: Option<&[u8]> = match archive.find_file("vfs_server.elf") {
                Some(vfs_data) => {
                    let magic_ok = vfs_data.len() >= 4
                        && vfs_data[0] == 0x7F
                        && vfs_data[1] == b'E'
                        && vfs_data[2] == b'L'
                        && vfs_data[3] == b'F';
                    if magic_ok {
                        // 28.1 (P28-R5 / DQ-28-1): a `DRIVER_DOMAINS`
                        // spec claims 'vfs_server.elf' — the domain loop
                        // below spawns it claims-free — so the
                        // spawn_agent door suppresses like the vblk
                        // legacy path (P26-R8).
                        if crate::loader::spec_claims_elf("vfs_server.elf") {
                            print(
                                "[init] 'vfs_server.elf' claimed by a DRIVER_DOMAINS spec — agent spawn suppressed (P26-R8)\n",
                            );
                            None
                        } else {
                            Some(vfs_data)
                        }
                    } else {
                        print("[init] Validation FAIL: Invalid 'vfs_server.elf'.\n");
                        None
                    }
                }
                None => {
                    print("[init] File 'vfs_server.elf' not found in initramfs.\n");
                    None
                }
            };

            // 6. R0.8 Phase 24.5a: declarative driver domains — each
            //    staged ELF spawns with its declared device requests
            //    resolved against the published inventory and claimed
            //    into its root CNode, and a read-only DDENV delivered at
            //    DDENV_MAP_VADDR via the initial arg0. Absent ELF =
            //    domain skipped (per-initramfs profile).
            for spec in crate::loader::DRIVER_DOMAINS {
                if let Some(domain_data) = archive.find_file(spec.elf_name) {
                    let magic_ok = domain_data.len() >= 4
                        && domain_data[0] == 0x7F
                        && domain_data[1] == b'E'
                        && domain_data[2] == b'L'
                        && domain_data[3] == b'F';
                    if magic_ok {
                        // 24.6b: a successful spawn may carry a
                        // choreography (revoke/re-claim evidence) —
                        // `start_domain_choreo` no-ops for specs
                        // without a sync channel.
                        let mut boot_tid = 0u64;
                        if crate::loader::spawn_driver_domain(
                            domain_data,
                            spec,
                            &mut boot_tid,
                            None,
                        ) {
                            crate::loader::start_domain_choreo(spec);
                            // F-INIT-1-4: the domain's entry tid joins
                            // the door's tid→name map under its declared
                            // service name — the RUN/KILL/BUDGET gate
                            // admits only the pm-designated class.
                            crate::spawn_door::record_boot_domain(
                                boot_tid,
                                spec.service
                                    .as_ref()
                                    .map(|s| s.name)
                                    .unwrap_or(spec.elf_name),
                            );
                            // U.5 (R-U-6): init's spawn records become
                            // the process table — boot domains record
                            // the same shape pool programs do.
                            proc_table::record(
                                spec.elf_name,
                                spec.stage_span.base,
                            );
                        }
                    } else {
                        print("[init] Validation FAIL: invalid driver-domain ELF.\n");
                    }
                }
            }

            // vfs_server agent-profile fallback — reached only when no
            // DRIVER_DOMAINS spec claims the ELF (the domain loop above
            // already spawned it claims-free otherwise). Under a broken
            // claim path this still runs and the server's `blk` lookup
            // fails honestly on the serial log.
            if let Some(vfs_data) = vfs_elf {
                print("[init] Found and spawning 'vfs_server.elf' (VFS server)...\n");
                crate::loader::spawn_agent(
                    vfs_data,
                    crate::loader::AgentKind::VfsServer,
                    None,
                    3,
                );
            }
        } else {
            print("[init] WARNING: No initramfs provided to init process.\n");
        }

        // Track U wave-a-c3: delegate the evidence authority to the
        // bootcheck domain — mints land before the door arms; the ready
        // sentinel lands after, so its gauntlet sees spawn -> provision
        // -> arm ordering exactly like the in-init gauntlet did.
        provision_bootcheck_authority(arg0 == 3);

        // U.5 (R-U-3): arm the `pm` spawn door — a dedicated server
        //    thread inside init's own spaces (init's main thread idles
        //    here). Every boot spawn path has settled by here, so the
        //    recorded proc rows happen-before the door's first LIST.
        crate::spawn_door::arm_spawn_door(initramfs_ptr, initramfs_size);

        signal_bootcheck_ready();

        loop {
            yield_now();
        }
    } else {
        print("[init] unknown role\n");
        loop {
            yield_now();
        }
    }
}

fn print_u64(mut val: u64) {
    if val == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut idx = 20;
    while val > 0 {
        idx -= 1;
        buf[idx] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    if let Ok(s) = core::str::from_utf8(&buf[idx..]) {
        print(s);
    }
}

/// 11.4 (C1): the doomed registry client's observation flag — set when
/// its CALL resumes with the typed IPC-timeout error, i.e. it provably
/// left reply-wait before the server answered.
static REG_DOOMED_TIMED_OUT: AtomicBool = AtomicBool::new(false);

/// 11.4 (C1): init-CSpace slot of the doomed client's TCB cap — the
/// thread shares init's CSpace, so it can also steer its own TCB.
const REG_DOOMED_TCB_SLOT: u64 = 141;

/// 11.4 (C1) fixture thread entry — a managed thread inside init's own
/// VSpace/CSpace. The CALL carries extra words (r10 != 0), which keeps
/// it off the arch fastpath: after delivery the thread sits in
/// reply-wait with an armed IPC deadline (r15) while init starves the
/// lowered-priority server — the deadline fires mid-call.
#[inline(never)]
fn reg_doomed_client_entry() -> ! {
    // a-sch-corr: a-v1-corr's wire-name bound (is_wire_formed —
    // nonempty/NUL-padded/UTF-8) makes the old all-zero name decode
    // BAD_REQUEST instead of NOT_FOUND. Use a well-formed unregistered
    // name so the lookup still misses (status 1) and the leg passes.
    let name = ServiceName::from_str("no-such-svc").into_words();
    let mut out = RecvOutput::new();
    let word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            in("rdi") CPTR_REGISTRY_ENDPOINT,
            in("rsi") 2u64, // OP_LOOKUP (libveridian::ipc)
            inout("rdx") 0u64 => _, // label
            inout("r10") 4u64 => _, // extra words — keeps the CALL off the fastpath
            inout("r8") name.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut RecvOutput as u64 => _,
            inout("r15") 50_000u64 => _, // IPC deadline (us) — fires mid reply-wait
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    if word0 == SYS_ERR_IPC_TIMEOUT {
        REG_DOOMED_TIMED_OUT.store(true, Ordering::Relaxed);
        print("[reg-doomed] call timed out in reply-wait\n");
    } else {
        print("[reg-doomed] call returned before the deadline\n");
    }
    // Hand the CPU back: drop below init and suspend — init stays the
    // only high-priority actor until the fixture completes.
    let _ = unsafe { syscall(SYS_TCB_SET_PRIORITY, REG_DOOMED_TCB_SLOT, 60, 0, 0, 0) };
    let _ = unsafe { syscall(SYS_TCB_SUSPEND, REG_DOOMED_TCB_SLOT, 0, 0, 0, 0) };
    loop {
        yield_now();
    }
}

/// 11.4 (C1): a normal OP_LOOKUP over SYS_CALL — returns the registry's
/// reply word0 (its status), SYS_ERR_IPC_TIMEOUT when `timeout_us`
/// elapsed first, or u64::MAX when the call itself failed. The bounded
/// deadline keeps the fixture from hanging the boot if the server is
/// unreachable.
fn reg_lookup_call(out: &mut RecvOutput, timeout_us: u64) -> u64 {
    // a-sch-corr: wire-formed unregistered name — see
    // reg_doomed_client_entry.
    let name = ServiceName::from_str("no-such-svc").into_words();
    let word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            in("rdi") CPTR_REGISTRY_ENDPOINT,
            in("rsi") 2u64, // OP_LOOKUP (libveridian::ipc)
            inout("rdx") 0u64 => _, // label
            inout("r10") 4u64 => _, // extra words: the (empty) service name
            inout("r8") name.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") timeout_us => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // F-INIT-1-6: the silent `loop {}` burned the CPU and carried no
    // marker — emit the panic payload on SYS_PRINT (allocation-free,
    // lock-free) then halt on the yield-spin recovery shape (still a
    // halt: never returns, makes no progress).
    print("[init] PANIC");
    if let Some(loc) = info.location() {
        print(" ");
        print(loc.file());
        print(":");
        print_u64(loc.line() as u64);
        print(":");
        print_u64(loc.column() as u64);
    }
    if let Some(msg) = info.payload().downcast_ref::<&'static str>() {
        print(" ");
        print(msg);
    }
    print("\n");
    recovery_spin()
}
// force rebuild 2
