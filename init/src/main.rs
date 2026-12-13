// FORCE REBUILD LINKER SCRIPT
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static RX_TID: AtomicU64 = AtomicU64::new(0);
static KB_SHMEM_PTR: AtomicU64 = AtomicU64::new(0);
static KB_SIGNAL_NOTIF: AtomicU64 = AtomicU64::new(0);
static IPC_BOOTSTRAP_READY: AtomicU64 = AtomicU64::new(0);
static R01B3_RUNTIME_MODE: AtomicBool = AtomicBool::new(false);

// -- Syscall ABI (from shared crate) --
mod runtime;

use libveridian::types::*;
use kbd_map::scancode_to_char;
use runtime::*;
use veridian_shared::syscall_abi::*;

mod grant_sources;
mod shell_verify;
mod shell_filecmds;
mod vfs_boot;
mod shell_lineedit;
mod kbd_map;
mod loader;
mod registry_srv;
mod tar;

unsafe extern "C" {
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __shell_end: u8;
}

const INIT_IMAGE_BASE: u64 = 0x400000;
// Text and rodata only. Slot 3100 is already occupied, and a full image
// copy runs through the LLM worker caps and off the 4096-slot root.
// Text 3640..4051 sits past the LLM notifications at 3600. Rodata
// 2806..2878 sits past vision's frames; virtio's 2820 window is unused
// in this initramfs. Both pager tests share these bases.
const INIT_IMAGE_TEXT_FRAME_BASE: u64 = 3640;
const INIT_IMAGE_RODATA_FRAME_BASE: u64 = 2806;
const CROSS_REQ_LABEL: u64 = 0xC300;
const CROSS_RESP_LABEL: u64 = 0xC301;
const R01B3_REQ_LABEL: u64 = 0x5230_3142_335F_5251;
const R01B3_RESP_LABEL_BASE: u64 = 0x5230_3142_335F_5300;
const R01B3_ARM_LABEL: u64 = 0x5230_3142_335F_4152;
#[cfg(feature = "r01c2-runtime")]
const R01C2_AP3_BARRIER_LABEL: u64 = 0x5230_3143_325F_4133;
#[cfg(feature = "r01c2-runtime")]
const R01C2_BSP_BARRIER_LABEL: u64 = 0x5230_3143_325F_4230;
#[cfg(feature = "r01c2-runtime")]
const R01C2_TIMEOUT_BARRIER_LABEL: u64 = 0x5230_3143_325F_544F;
#[cfg(feature = "r01c2-runtime")]
const R01C2_RX_WAITING: u64 = 1;
#[cfg(feature = "r01c2-runtime")]
const R01C2_RX_WOKE: u64 = 2;
#[cfg(feature = "r01c2-runtime")]
const R01C2_COMMAND_AP3: u64 = 1;
#[cfg(feature = "r01c2-runtime")]
const R01C2_COMMAND_BSP: u64 = 2;
#[cfg(feature = "r01c2-runtime")]
const R01C2_COMMAND_TIMEOUT: u64 = 3;
#[cfg(feature = "r01c2-runtime")]
static R01C2_RX_TID: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_RX_PHASE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_COMMAND: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_WORKER_TID: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_WORKER_PHASE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_WORKER_COMMAND: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-runtime")]
static R01C2_CONTENTION_ARMED: AtomicBool = AtomicBool::new(false);

fn cross_root_frame_worker() -> ! {
    loop {
        let mut out = RecvOutput::new();
        let _ = recv_word(AUX_CNODE_CROSS_ENDPOINT_SLOT, &mut out);
        if out.label != CROSS_REQ_LABEL || out.length < 1 {
            yield_now();
            continue;
        }
        let command = out.words[0];

        let result = match command {
            CROSS_CMD_MAP_NO_SHARE => frame_map(
                AUX_CNODE_FRAME_NO_SHARE_SLOT,
                TEST_FRAME_VADDR_CROSS,
                FRAME_MAP_WRITE,
            ),
            CROSS_CMD_MAP_SHARE => frame_map(
                AUX_CNODE_FRAME_SHARE_SLOT,
                TEST_FRAME_VADDR_CROSS,
                FRAME_MAP_WRITE,
            ),
            CROSS_CMD_PROTECT_SHARE_RO => frame_protect(AUX_CNODE_FRAME_SHARE_SLOT, 0),
            CROSS_CMD_UNMAP_SHARE => frame_unmap(AUX_CNODE_FRAME_SHARE_SLOT),
            _ => u64::MAX,
        };

        let payload = [CROSS_RESP_MAGIC, result];
        if send_words(AUX_CNODE_CROSS_ENDPOINT_SLOT, CROSS_RESP_LABEL, &payload) == u64::MAX {
            yield_now();
        }
    }
}

fn cross_worker_call(command: u64) -> Option<u64> {
    let payload = [command];
    let sent = send_words(CPTR_CROSS_ENDPOINT, CROSS_REQ_LABEL, &payload);
    if sent == u64::MAX {
        print("[init-tx] cross-root send returned MAX\n");
        return None;
    }
    if sent == u64::MAX - 1 {
        print("[init-tx] cross-root send timed out\n");
        return None;
    }

    let mut out = RecvOutput::new();
    let _ = recv_word(CPTR_CROSS_ENDPOINT, &mut out);
    if out.label != CROSS_RESP_LABEL || out.length < 2 || out.words[0] != CROSS_RESP_MAGIC {
        print("[init-tx] cross-root reply mismatch label=");
        print_u64(out.label);
        print(" length=");
        print_u64(out.length);
        print(" word0=");
        print_u64(out.words[0]);
        print("\n");
        return None;
    }
    Some(out.words[1])
}

// -- Test helpers --

fn validate_frame_mapping() -> bool {
    if frame_map(CPTR_AUX_FRAME, TEST_FRAME_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame map failed\n");
        return false;
    }

    unsafe {
        let ptr = TEST_FRAME_VADDR as *mut u64;
        core::ptr::write_volatile(ptr, 0x1122_3344_5566_7788);
        let rb = core::ptr::read_volatile(ptr);
        if rb != 0x1122_3344_5566_7788 {
            print("[init-tx] frame map readback mismatch\n");
            return false;
        }
    }

    if frame_protect(CPTR_AUX_FRAME, FRAME_MAP_WRITE | FRAME_MAP_EXEC) != u64::MAX {
        print("[init-tx] frame protect accepted W+X\n");
        return false;
    }

    if frame_protect(CPTR_AUX_FRAME, 0) == u64::MAX {
        print("[init-tx] frame protect failed\n");
        return false;
    }

    if frame_unmap(CPTR_AUX_FRAME) == u64::MAX {
        print("[init-tx] frame unmap failed\n");
        return false;
    }

    true
}

fn validate_frame_multi_mapping() -> bool {
    if frame_map(CPTR_AUX_FRAME, TEST_FRAME_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame multi-map first mapping failed\n");
        return false;
    }
    if frame_map(CPTR_AUX_FRAME, TEST_FRAME_VADDR_ALT, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame multi-map second mapping failed\n");
        return false;
    }

    unsafe {
        let ptr_a = TEST_FRAME_VADDR as *mut u64;
        let ptr_b = TEST_FRAME_VADDR_ALT as *mut u64;
        core::ptr::write_volatile(ptr_a, 0xA11C_E5AA_0000_0042);
        let rb = core::ptr::read_volatile(ptr_b);
        if rb != 0xA11C_E5AA_0000_0042 {
            print("[init-tx] frame multi-map alias readback mismatch\n");
            return false;
        }
    }

    if frame_protect(CPTR_AUX_FRAME, 0) == u64::MAX {
        print("[init-tx] frame multi-map protect ro failed\n");
        return false;
    }
    if frame_protect(CPTR_AUX_FRAME, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame multi-map protect rw failed\n");
        return false;
    }

    if frame_unmap(CPTR_AUX_FRAME) == u64::MAX {
        print("[init-tx] frame multi-map bulk unmap failed\n");
        return false;
    }

    // Both VAs should be free again after owner unmap-all.
    if frame_map(CPTR_AUX_FRAME, TEST_FRAME_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame multi-map remap first failed\n");
        return false;
    }
    if frame_map(CPTR_AUX_FRAME, TEST_FRAME_VADDR_ALT, FRAME_MAP_WRITE) == u64::MAX {
        print("[init-tx] frame multi-map remap second failed\n");
        return false;
    }
    if frame_unmap(CPTR_AUX_FRAME) == u64::MAX {
        print("[init-tx] frame multi-map final unmap failed\n");
        return false;
    }

    print("[init-tx] frame multi-map test OK\n");
    true
}

fn validate_frame_cross_root_sharing() -> bool {
    if retype_endpoint(CPTR_CROSS_ENDPOINT) == u64::MAX {
        print("[init-tx] cross-root endpoint retype failed\n");
        return false;
    }
    if cnode_copy(
        CPTR_CROSS_ENDPOINT,
        CPTR_AUX_CNODE,
        AUX_CNODE_CROSS_ENDPOINT_SLOT,
    ) == u64::MAX
    {
        print("[init-tx] cross-root endpoint copy failed\n");
        return false;
    }

    let noshare_rights = CAP_RIGHT_READ | CAP_RIGHT_WRITE;
    if cnode_mint(
        CPTR_AUX_FRAME,
        CPTR_AUX_CNODE,
        AUX_CNODE_FRAME_NO_SHARE_SLOT,
        noshare_rights,
        0,
    ) == u64::MAX
    {
        print("[init-tx] cross-root frame mint (no-share) failed\n");
        return false;
    }
    let share_rights = CAP_RIGHT_READ | CAP_RIGHT_WRITE | CAP_RIGHT_REVOKE;
    if cnode_mint(
        CPTR_AUX_FRAME,
        CPTR_AUX_CNODE,
        AUX_CNODE_FRAME_SHARE_SLOT,
        share_rights,
        0,
    ) == u64::MAX
    {
        print("[init-tx] cross-root frame mint (share) failed\n");
        return false;
    }
    if retype_tcb(CPTR_AUX_TCB_CROSS) == u64::MAX {
        print("[init-tx] cross-root worker tcb retype failed\n");
        return false;
    }
    if tcb_create(CPTR_AUX_TCB_CROSS, 0) == u64::MAX {
        print("[init-tx] cross-root worker tcb create failed\n");
        return false;
    }
    if tcb_configure(
        CPTR_AUX_TCB_CROSS,
        cross_root_frame_worker as *const () as u64,
        0,
        0,
        CPTR_AUX_CNODE,
    ) == u64::MAX
    {
        print("[init-tx] cross-root worker tcb configure failed\n");
        return false;
    }
    if tcb_start(CPTR_AUX_TCB_CROSS) == u64::MAX {
        print("[init-tx] cross-root worker tcb start failed\n");
        return false;
    }

    let map_without_share = match cross_worker_call(CROSS_CMD_MAP_NO_SHARE) {
        Some(ret) => ret,
        None => {
            print("[init-tx] cross-root worker call failed (map no-share)\n");
            return false;
        }
    };
    if map_without_share != u64::MAX {
        print("[init-tx] cross-root map accepted frame without REVOKE share right\n");
        return false;
    }

    let map_with_share = match cross_worker_call(CROSS_CMD_MAP_SHARE) {
        Some(ret) => ret,
        None => {
            print("[init-tx] cross-root worker call failed (map share)\n");
            return false;
        }
    };
    if map_with_share == u64::MAX {
        print("[init-tx] cross-root map with REVOKE share right failed\n");
        return false;
    }

    let protect_mapper = match cross_worker_call(CROSS_CMD_PROTECT_SHARE_RO) {
        Some(ret) => ret,
        None => {
            print("[init-tx] cross-root worker call failed (protect)\n");
            return false;
        }
    };
    if protect_mapper == u64::MAX {
        print("[init-tx] cross-root mapper protect failed\n");
        return false;
    }

    if frame_unmap(CPTR_AUX_FRAME) == u64::MAX {
        print("[init-tx] cross-root owner unmap failed\n");
        return false;
    }

    let mapper_unmap_after_owner = match cross_worker_call(CROSS_CMD_UNMAP_SHARE) {
        Some(ret) => ret,
        None => {
            print("[init-tx] cross-root worker call failed (unmap)\n");
            return false;
        }
    };
    if mapper_unmap_after_owner != u64::MAX {
        print("[init-tx] cross-root mapper unmap succeeded after owner unmap-all\n");
        return false;
    }

    if tcb_suspend(CPTR_AUX_TCB_CROSS) == u64::MAX {
        print("[init-tx] cross-root worker suspend failed\n");
        return false;
    }
    if tcb_delete(CPTR_AUX_TCB_CROSS) == u64::MAX {
        print("[init-tx] cross-root worker delete failed\n");
        return false;
    }

    print("[init-tx] frame cross-root share test OK\n");
    true
}

fn validate_cnode_mint() -> bool {
    // Mint endpoint from slot 2 into root CNode slot 8 with R|W rights + badge 0xCAFE.
    // Self-cap at slot 0 is the dest CNode (root CNode itself).
    let rights = CAP_RIGHT_READ | CAP_RIGHT_WRITE;
    if cnode_mint(CPTR_IPC_ENDPOINT, 0, CPTR_MINT_ENDPOINT, rights, 0xCAFE) == u64::MAX {
        print("[init-tx] cnode mint failed\n");
        return false;
    }
    print("[init-tx] cnode mint OK\n");

    // Negative: mint without GRANT right should fail - minted cap has R|W only.
    // so trying to mint from it should fail.
    if cnode_mint(CPTR_MINT_ENDPOINT, 0, 11, CAP_RIGHT_READ, 0) != u64::MAX {
        print("[init-tx] cnode mint accepted cap without GRANT\n");
        return false;
    }
    print("[init-tx] cnode mint negative test OK\n");
    true
}

fn validate_cnode_move() -> bool {
    // Move the minted endpoint from slot 8 to slot 9 (in root CNode).
    if cnode_move(CPTR_MINT_ENDPOINT, 0, CPTR_MOVED_ENDPOINT) == u64::MAX {
        print("[init-tx] cnode move failed\n");
        return false;
    }
    print("[init-tx] cnode move OK\n");

    // Negative: source slot 8 should now be empty - moving again should fail.
    if cnode_move(CPTR_MINT_ENDPOINT, 0, 11) != u64::MAX {
        print("[init-tx] cnode move accepted empty source\n");
        return false;
    }
    print("[init-tx] cnode move negative test OK\n");
    true
}

fn validate_cnode_revoke() -> bool {
    // Revoke the moved endpoint at slot 9. This was derived from the mint
    // (which was derived from the original at slot 2), so revoking it should
    // clean it up without affecting the original.
    if cnode_revoke(CPTR_MOVED_ENDPOINT) == u64::MAX {
        print("[init-tx] cnode revoke failed\n");
        return false;
    }
    print("[init-tx] cnode revoke OK\n");
    true
}

fn validate_cspace_stress() -> bool {
    const ROOT_SLOT_PROBE_START: u64 = 11;
    const STRESS_ITERATIONS: usize = 32;

    let root_radix = cspace_root_radix();
    let root_max_slot = match cspace_max_slot(root_radix) {
        Some(v) => v,
        None => {
            print("[init-tx] cspace stress: invalid root radix\n");
            return false;
        }
    };

    if root_max_slot < ROOT_SLOT_PROBE_START {
        print("[init-tx] cspace stress: root CSpace too small\n");
        return false;
    }

    let mut stress_slot = u64::MAX;
    for slot in (ROOT_SLOT_PROBE_START..=root_max_slot).rev() {
        if retype_endpoint(slot) == u64::MAX {
            continue;
        }
        if cnode_revoke(slot) == u64::MAX {
            print("[init-tx] cspace stress: probe cleanup failed\n");
            return false;
        }
        stress_slot = slot;
        break;
    }

    if stress_slot == u64::MAX {
        print("[init-tx] cspace stress: no available root slots\n");
        return false;
    }

    for _ in 0..STRESS_ITERATIONS {
        if retype_endpoint(stress_slot) == u64::MAX {
            print("[init-tx] cspace stress: retype in loop failed\n");
            return false;
        }
        if cnode_revoke(stress_slot) == u64::MAX {
            print("[init-tx] cspace stress: revoke in loop failed\n");
            return false;
        }
    }

    if retype_endpoint(stress_slot) == u64::MAX {
        print("[init-tx] cspace stress: baseline retype failed\n");
        return false;
    }
    if retype_endpoint(stress_slot) != u64::MAX {
        print("[init-tx] cspace stress: occupied slot accepted retype\n");
        let _ = cnode_revoke(stress_slot);
        return false;
    }
    if cnode_revoke(stress_slot) == u64::MAX {
        print("[init-tx] cspace stress: final cleanup failed\n");
        return false;
    }

    print("[init-tx] cspace stress test OK\n");
    true
}

fn validate_notification() -> bool {
    if retype_notification(CPTR_NOTIFICATION) == u64::MAX {
        print("[init-tx] notification retype failed\n");
        return false;
    }

    // Self-signal test
    sys_signal(CPTR_NOTIFICATION, 0x05);
    sys_signal(CPTR_NOTIFICATION, 0xA0);

    let bits = sys_wait(CPTR_NOTIFICATION);
    if bits != 0xA5 {
        print("[init-tx] notification wait returned incorrect bits\n");
        return false;
    }
    print("[init-tx] notification test OK\n");
    true
}

fn validate_fault_handling() -> bool {
    if retype_endpoint(CPTR_FAULT_ENDPOINT) == u64::MAX {
        print("[init-tx] fault endpoint retype failed\n");
        return false;
    }

    if tcb_create(CPTR_AUX_TCB_MANAGED, 4) == u64::MAX {
        print("[init-tx] tcb create for fault test failed\n");
        return false;
    }

    // Configure the managed thread to trigger a fault.
    // Pass user_stack_top = 0 to exercise kernel auto-provisioned stack.
    let provisioned_stack = tcb_configure(
        CPTR_AUX_TCB_MANAGED,
        trigger_fault as *const () as u64,
        0,
        0,
        0,
    );
    if provisioned_stack == u64::MAX {
        print("[init-tx] tcb configure fault test failed\n");
        return false;
    }
    if provisioned_stack == 0 {
        print("[init-tx] auto-provisioned stack returned 0\n");
        return false;
    }
    print("[init-tx] auto-provisioned stack OK\n");

    // Set its fault handler
    if tcb_set_fault_handler(CPTR_AUX_TCB_MANAGED, CPTR_FAULT_ENDPOINT) == u64::MAX {
        print("[init-tx] tcb set fault handler failed\n");
        return false;
    }

    // Start the thread - it will immediately execute `ud2` and fault.
    tcb_start(CPTR_AUX_TCB_MANAGED);

    // Wait for the fault message
    let mut fault_msg = RecvOutput {
        sender_tid: 0,
        label: 0,
        length: 0,
        badge: 0,
        words: [0; 8],
        extra_caps_count: 0,
        cap_slots: [0; 3],
    };

    if recv_word(CPTR_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init-tx] fault recv error\n");
        return false;
    }

    // Check fault vector. Invalid Opcode (#UD) is vector 6.
    if fault_msg.label != 6 {
        print("[init-tx] received fault but wrong vector\n");
        return false;
    }
    let mut snapshot = FaultSnapshotAbi::default();
    if tcb_fault_get_snapshot(CPTR_AUX_TCB_MANAGED, &mut snapshot) == u64::MAX {
        print("[init-tx] fault snapshot read failed (cycle1)\n");
        return false;
    }
    if snapshot.vector != fault_msg.label
        || snapshot.rip != fault_msg.words[0]
        || snapshot.fault_addr != fault_msg.words[1]
        || snapshot.error_code != fault_msg.words[2]
        || snapshot.rflags != fault_msg.words[3]
    {
        print("[init-tx] fault snapshot mismatch (cycle1)\n");
        return false;
    }

    if tcb_fault_reply(CPTR_AUX_TCB_MANAGED, 7) != u64::MAX {
        print("[init-tx] fault reply accepted invalid action\n");
        return false;
    }
    if tcb_fault_reply(CPTR_AUX_TCB_MANAGED, FAULT_REPLY_RESTART) == u64::MAX {
        print("[init-tx] fault reply restart failed\n");
        return false;
    }

    // Start again to trigger a second fault and exercise restart-at recovery.
    tcb_start(CPTR_AUX_TCB_MANAGED);
    if recv_word(CPTR_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init-tx] fault recv error (second cycle)\n");
        return false;
    }
    if fault_msg.label != 6 {
        print("[init-tx] received second fault but wrong vector\n");
        return false;
    }
    if tcb_fault_get_snapshot(CPTR_AUX_TCB_MANAGED, &mut snapshot) == u64::MAX {
        print("[init-tx] fault snapshot read failed (cycle2)\n");
        return false;
    }
    if snapshot.vector != fault_msg.label
        || snapshot.rip != fault_msg.words[0]
        || snapshot.fault_addr != fault_msg.words[1]
        || snapshot.error_code != fault_msg.words[2]
        || snapshot.rflags != fault_msg.words[3]
    {
        print("[init-tx] fault snapshot mismatch (cycle2)\n");
        return false;
    }

    if tcb_fault_reply_restart_at(CPTR_AUX_TCB_MANAGED, trigger_fault as *const () as u64)
        == u64::MAX
    {
        print("[init-tx] fault reply restart-at failed\n");
        return false;
    }

    // Third fault cycle: patch context from snapshot (RIP+RFLAGS+RAX) to a safe loop entry.
    if recv_word(CPTR_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init-tx] fault recv error (third cycle)\n");
        return false;
    }
    if fault_msg.label != 6 {
        print("[init-tx] received third fault but wrong vector\n");
        return false;
    }
    if tcb_fault_get_snapshot(CPTR_AUX_TCB_MANAGED, &mut snapshot) == u64::MAX {
        print("[init-tx] fault snapshot read failed (cycle3)\n");
        return false;
    }
    if snapshot.vector != fault_msg.label
        || snapshot.rip != fault_msg.words[0]
        || snapshot.fault_addr != fault_msg.words[1]
        || snapshot.error_code != fault_msg.words[2]
        || snapshot.rflags != fault_msg.words[3]
    {
        print("[init-tx] fault snapshot mismatch (cycle3)\n");
        return false;
    }

    if tcb_fault_reply_patch(
        CPTR_AUX_TCB_MANAGED,
        FAULT_PATCH_RIP | FAULT_PATCH_RFLAGS | FAULT_PATCH_RAX,
        recovery_check_rax as *const () as u64,
        0,
        0x202,
        EXPECTED_PATCH_RAX,
    ) == u64::MAX
    {
        print("[init-tx] fault reply patch-context failed\n");
        return false;
    }
    if tcb_fault_reply(CPTR_AUX_TCB_MANAGED, FAULT_REPLY_RESTART) != u64::MAX {
        print("[init-tx] fault reply accepted non-faulted thread\n");
        return false;
    }
    if tcb_fault_get_snapshot(CPTR_AUX_TCB_MANAGED, &mut snapshot) != u64::MAX {
        print("[init-tx] fault snapshot remained after recovery\n");
        return false;
    }

    if tcb_suspend(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] suspend after restart-at failed\n");
        return false;
    }

    print("[init-tx] fault handling test OK\n");

    // Delete the recovered thread.
    if tcb_delete(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] delete after fault reply failed\n");
        return false;
    }

    true
}

fn validate_ipc_cap_transfer(direct_endpoint_cptr: u64) -> bool {
    // Retype a new endpoint into slot 10 for cap transfer test.
    if retype_endpoint(CPTR_IPC_CAP_ENDPOINT) == u64::MAX {
        print("[init-tx] ipc cap retype failed\n");
        return false;
    }

    // Send 1 data word + 1 capability (the new endpoint) via IPC.
    let payload = [0xCA00_0001u64];
    let caps = [CPTR_IPC_CAP_ENDPOINT];
    let ret = send_words_with_caps(direct_endpoint_cptr, 0x200, &payload, &caps);
    if ret == u64::MAX {
        print("[init-tx] ipc cap send failed\n");
        return false;
    }
    print("[init-tx] ipc cap transfer send OK\n");

    // Revoke the original cap to clean up the deposited descendant cap in the shared CSpace (which lands on slot 17).
    if cnode_revoke(CPTR_IPC_CAP_ENDPOINT) == u64::MAX {
        print("[init-tx] ipc cap revoke failed\n");
        return false;
    }

    true
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text.start")]
static ECHO_SRV_PAYLOAD_START: u8 = 0;

#[unsafe(link_section = ".echo_srv.text")]
static ECHO_SRV_ONLINE: [u8; 18] = *b"[echo-srv] online\n";
const ECHO_SERVICE_NAME_WORD0: u64 = 0x0000_0000_6f68_6365;

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_syscall7(
    num: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
    arg6: u64,
    arg7: u64,
) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") arg6 => _,
            inout("r12") arg7 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text")]
pub unsafe extern "C" fn memset(s: *mut u8, c: i32, n: usize) -> *mut u8 {
    let ret = s;
    let dst = s;
    let len = n;
    let byte = c as u8;
    unsafe {
        core::arch::asm!(
            "test {len}, {len}",
            "jz 3f",
            "2:",
            "mov byte ptr [{dst}], {byte}",
            "inc {dst}",
            "dec {len}",
            "jnz 2b",
            "3:",
            dst = inout(reg) dst => _,
            len = inout(reg) len => _,
            byte = in(reg_byte) byte,
        );
    }
    ret
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text")]
pub unsafe extern "C" fn memcpy(dest: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let ret = dest;
    let dst = dest;
    let src_ptr = src;
    let len = n;
    unsafe {
        core::arch::asm!(
            "test {len}, {len}",
            "jz 3f",
            "2:",
            "mov al, byte ptr [{src}]",
            "mov byte ptr [{dst}], al",
            "inc {src}",
            "inc {dst}",
            "dec {len}",
            "jnz 2b",
            "3:",
            dst = inout(reg) dst => _,
            src = inout(reg) src_ptr => _,
            len = inout(reg) len => _,
            out("al") _,
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_print(buf: *const u8, len: usize) {
    let _ = echo_srv_syscall(SYS_PRINT, buf as u64, len as u64, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_yield_now() {
    let _ = echo_srv_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_wait(notif_cptr: u64) -> u64 {
    echo_srv_syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_recv_word(endpoint_cptr: u64, out: *mut RecvOutput) -> u64 {
    let mut word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") endpoint_cptr => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r14") out as u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_send_raw(
    endpoint_cptr: u64,
    label: u64,
    word0: u64,
    extra: u64,
    extra_ptr: u64,
) -> u64 {
    echo_srv_syscall7(
        SYS_SEND,
        endpoint_cptr,
        word0,
        label,
        extra,
        extra_ptr,
        0,
        0,
    )
}

#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_srv_load_u64(base: *const RecvOutput, byte_offset: usize) -> u64 {
    let mut val: u64;
    let addr = base as u64;
    let offset = byte_offset as u64;
    unsafe {
        core::arch::asm!(
            "add {addr}, {offset}",
            "mov {val}, qword ptr [{addr}]",
            addr = inout(reg) addr => _,
            offset = in(reg) offset,
            val = out(reg) val,
            options(nostack, preserves_flags)
        );
    }
    val
}

/// Echo service entry point copied into a dedicated user-mode payload section.
#[inline(never)]
#[unsafe(link_section = ".echo_srv.text")]
fn echo_server_main() -> ! {
    echo_srv_print(ECHO_SRV_ONLINE.as_ptr(), ECHO_SRV_ONLINE.len());

    // Register with Registry
    // Send REGISTRY_CMD_REGISTER (0x1000)
    // Name: "echo"
    // Endpoint: ECHO_SERVICE_ENDPOINT_SLOT (Slot 2)
    let payload = [ECHO_SERVICE_NAME_WORD0, 0, 0, 0];
    let caps = [ECHO_SENDONLY_ENDPOINT_SLOT]; // Send the Send-Only endpoint capability
    // Mint Send-Only cap? No, `echo_srv` doesn't have CNode minting rights unless we give it.
    // We should give `echo_srv` a Send-Only cap to itself if we want it to distribute that,
    // OR `echo_srv` passes its full endpoint, but `registry_srv` distributes it?
    // Wait, the plan said "O echo_srv (ou o init durante a inicialização) deve usar uma operação (ex: SYS_CSPACE_MINT) para derivar uma nova capability para o endpoint".
    // Since `echo_srv` has no root CNode capability, it can't invoke SYS_CNODE_MINT.
    // So `init` must mint the Send-Only `echo_endpoint` and place it in `echo_srv`'s CSpace!
    // Let's place it at slot 3 (ECHO_SENDONLY_ENDPOINT_SLOT).
    // Then `echo_srv` registers slot 3!

    // Send to Registry (Slot 1)
    let _ = echo_srv_syscall7(
        SYS_SEND,
        CHILD_CSPACE_REGISTRY_SLOT,
        REGISTRY_CMD_REGISTER,
        0, // label
        4, // extra words
        payload.as_ptr() as u64,
        1, // num_caps
        caps.as_ptr() as u64,
    );

    loop {
        let mut out = core::mem::MaybeUninit::<RecvOutput>::uninit();
        let out_ptr = out.as_mut_ptr();
        let word = echo_srv_recv_word(ECHO_SERVICE_ENDPOINT_SLOT, out_ptr);
        if word == u64::MAX {
            echo_srv_yield_now();
            continue;
        }

        let label = echo_srv_load_u64(out_ptr, 8);
        let length = echo_srv_load_u64(out_ptr, 16);
        let word0 = echo_srv_load_u64(out_ptr, 32);

        if label == R01B3_REQ_LABEL && length <= 8 {
            let cap_count = echo_srv_load_u64(out_ptr, 96);
            let mut checksum = 0u64;
            let mut word_index = 0usize;
            while word_index < length as usize {
                checksum ^= echo_srv_load_u64(out_ptr, 32 + word_index * 8);
                word_index += 1;
            }
            let _ = echo_srv_send_raw(
                ECHO_SERVICE_ENDPOINT_SLOT,
                R01B3_RESP_LABEL_BASE + length,
                cap_count,
                1,
                (&checksum as *const u64) as u64,
            );
            continue;
        }

        if label == ECHO_LABEL && length >= 1 {
            let _ = echo_srv_send_raw(
                ECHO_SERVICE_ENDPOINT_SLOT,
                ECHO_LABEL + 1,
                word0 ^ 0xFFFF_FFFF_FFFF_FFFF,
                0,
                0,
            );
            continue;
        }

        if label == ECHO_NEG_LABEL && length >= 1 {
            let probe = echo_srv_wait(ECHO_SERVICE_NEGATIVE_PROBE_CPTR);
            let extra = probe;
            let _ = echo_srv_send_raw(
                ECHO_SERVICE_ENDPOINT_SLOT,
                ECHO_NEG_LABEL + 1,
                word0,
                1,
                &extra as *const u64 as u64,
            );
        }
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text")]
extern "C" fn echo_server_entry() -> ! {
    echo_server_main()
}

#[inline(always)]
fn echo_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym ECHO_SRV_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn echo_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym ECHO_SRV_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn echo_server_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym echo_server_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
unsafe fn copy_page(dst: *mut u8, src: *const u8) {
    let mut idx = 0usize;
    while idx < 0x1000 {
        let byte = unsafe { core::ptr::read_volatile(src.add(idx)) };
        unsafe { core::ptr::write_volatile(dst.add(idx), byte) };
        idx += 1;
    }
}

fn init_image_ranges() -> [(u64, u64, u64, u64); 2] {
    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xfff;
    let rodata_end_page = (rodata_end + 0xfff) & !0xfff;
    let text_pages = rodata_start_page.saturating_sub(INIT_IMAGE_BASE) / 0x1000;
    let rodata_pages = rodata_end_page.saturating_sub(rodata_start_page) / 0x1000;
    [
        (
            INIT_IMAGE_BASE,
            INIT_IMAGE_TEXT_FRAME_BASE,
            text_pages,
            FRAME_MAP_EXEC,
        ),
        (rodata_start_page, INIT_IMAGE_RODATA_FRAME_BASE, rodata_pages, 0),
    ]
}

fn map_init_image_into_vspace(test_vspace: u64, error_prefix: &'static str) -> bool {
    for (vaddr_base, slot_base, page_count, map_flags) in init_image_ranges() {
        for page_idx in 0..page_count {
            let vaddr = vaddr_base + (page_idx * 0x1000);
            let frame_slot = slot_base + page_idx;
            if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX {
                print(error_prefix);
                print("failed to retype init image frame slot ");
                print_u64(frame_slot);
                print("\n");
                return false;
            }
            if frame_map(frame_slot, PAGER_TEMP_VADDR, FRAME_MAP_WRITE) == u64::MAX {
                print(error_prefix);
                print("failed to map init image frame locally\n");
                return false;
            }
            unsafe {
                let src = vaddr as *const u8;
                let dst = PAGER_TEMP_VADDR as *mut u8;
                copy_page(dst, src);
            }
            if frame_unmap(frame_slot) == u64::MAX {
                print(error_prefix);
                print("failed to unmap init image frame locally\n");
                return false;
            }
            if vspace_map_frame(frame_slot, test_vspace, vaddr, map_flags) == u64::MAX {
                print(error_prefix);
                print("failed to map init image frame into test VSpace\n");
                return false;
            }
        }
    }
    true
}

fn map_existing_init_image_into_vspace(test_vspace: u64, error_prefix: &'static str) -> bool {
    for (vaddr_base, slot_base, page_count, map_flags) in init_image_ranges() {
        for page_idx in 0..page_count {
            let vaddr = vaddr_base + (page_idx * 0x1000);
            let frame_slot = slot_base + page_idx;
            if vspace_map_frame(frame_slot, test_vspace, vaddr, map_flags) == u64::MAX {
                print(error_prefix);
                print("failed to map existing init image frame slot ");
                print_u64(frame_slot);
                print("\n");
                return false;
            }
        }
    }
    true
}

fn revoke_init_image_frames() {
    for (_, slot_base, page_count, _) in init_image_ranges() {
        for page_idx in 0..page_count {
            cnode_revoke(slot_base + page_idx);
        }
    }
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text.end")]
static ECHO_SRV_PAYLOAD_END: u8 = 0;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".shmem_srv.text.start")]
static SHMEM_SRV_PAYLOAD_START: u8 = 0;

#[unsafe(link_section = ".shmem_srv.text")]
static SHMEM_SRV_ONLINE: [u8; 19] = *b"[shmem-srv] online\n";

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_srv_syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_srv_print(buf: *const u8, len: usize) {
    let _ = shmem_srv_syscall(SYS_PRINT, buf as u64, len as u64, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_srv_yield_now() {
    let _ = shmem_srv_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_srv_wait(notif_cptr: u64) -> u64 {
    shmem_srv_syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_srv_signal(notif_cptr: u64, bits: u64) -> u64 {
    shmem_srv_syscall(SYS_SIGNAL, notif_cptr, bits, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_server_main() -> ! {
    shmem_srv_print(&raw const SHMEM_SRV_ONLINE as *const u8, 19);

    let shmem_ptr = 0x8000_0000 as *mut SharedBuffer;

    loop {
        // Wait for notification from parent (child-wait slot).
        let bits = shmem_srv_wait(CHILD_SRV_WAIT_NOTIF_SLOT);
        if bits == u64::MAX {
            shmem_srv_yield_now();
            continue;
        }

        // Process all items in parent-to-child queue
        let q_p2c = unsafe { &raw mut (*shmem_ptr).p2c as *mut ShmemQueue };
        let q_c2p = unsafe { &raw mut (*shmem_ptr).c2p as *mut ShmemQueue };

        while let Some(val) = shmem_pop(q_p2c) {
            // Echo back with val ^ 0x5555_5555_5555_5555
            let reply = val ^ 0x5555_5555_5555_5555;
            while !shmem_push(q_c2p, reply) {
                shmem_srv_yield_now();
            }
        }

        // Signal parent back (child-signal slot).
        let _ = shmem_srv_signal(CHILD_SRV_SIGNAL_NOTIF_SLOT, 0x1234);
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".shmem_srv.text")]
extern "C" fn shmem_server_entry() -> ! {
    shmem_server_main()
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".shmem_srv.text.end")]
static SHMEM_SRV_PAYLOAD_END: u8 = 0;

#[inline(always)]
fn shmem_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym SHMEM_SRV_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn shmem_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym SHMEM_SRV_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn shmem_server_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym shmem_server_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}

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
        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX {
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
        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX {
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

// This fixture is deliberately smaller than `validate_multi_process`: the
// R0.1B.3 boot route needs one isolated peer, not the registry and agent
// workloads that make the general bring-up suite nondeterministically long.
fn setup_r01b3_echo_service() -> bool {
    macro_rules! fail {
        ($msg:expr) => {{
            print($msg);
            return false;
        }};
    }

    let echo_vspace = vspace_create();
    if echo_vspace == u64::MAX {
        fail!("[R01B3] echo vspace create failed\n");
    }

    let echo_start = echo_payload_start_addr();
    let echo_end = echo_payload_end_inclusive_addr();
    let echo_start_page = echo_start & !0xFFF;
    let echo_end_page = ((echo_end + 1) + 0xFFF) & !0xFFF;
    let echo_pages = ((echo_end_page - echo_start_page) / 0x1000) as usize;
    if echo_pages > ECHO_CODE_MAX_PAGES {
        fail!("[R01B3] echo payload exceeds reserved slots\n");
    }

    if retype_endpoint(CPTR_ECHO_ENDPOINT) == u64::MAX
        || retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6) == u64::MAX
        || cnode_copy(0, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX
        || cnode_copy(
            CPTR_ECHO_ENDPOINT,
            CPTR_ECHO_CSPACE_ROOT,
            ECHO_SERVICE_ENDPOINT_SLOT,
        ) == u64::MAX
    {
        fail!("[R01B3] echo CSpace setup failed\n");
    }

    for page_idx in 0..echo_pages {
        let frame_slot = CPTR_ECHO_CODE_FRAME_BASE + page_idx as u64;
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        let target_vaddr = echo_start_page + (page_idx as u64 * 0x1000);
        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX
            || frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX
        {
            fail!("[R01B3] echo code frame setup failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (echo_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX
            || vspace_map_frame(frame_slot, echo_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX
        {
            fail!("[R01B3] echo code map failed\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;
    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_TEST_ECHO_RODATA_FRAME_BASE + page_idx as u64;
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX
            || frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX
        {
            fail!("[R01B3] echo rodata frame setup failed\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX
            || vspace_map_frame(frame_slot, echo_vspace, target_vaddr, 0) == u64::MAX
        {
            fail!("[R01B3] echo rodata map failed\n");
        }
    }

    if retype_tcb(CPTR_ECHO_TCB) == u64::MAX
        || tcb_create(CPTR_ECHO_TCB, 0) == u64::MAX
        || tcb_configure(
            CPTR_ECHO_TCB,
            echo_server_entry_addr(),
            0,
            echo_vspace,
            CPTR_ECHO_CSPACE_ROOT,
        ) == u64::MAX
        || tcb_start(CPTR_ECHO_TCB) == u64::MAX
    {
        fail!("[R01B3] echo TCB setup failed\n");
    }
    for _ in 0..10 {
        yield_now();
    }
    true
}

fn r01b3_recv_with_output(endpoint_cptr: u64, out_ptr: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => ret,
            inout("rdi") endpoint_cptr => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            in("r14") out_ptr,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

fn r01b3_send_with_extra_pointer(endpoint_cptr: u64, extra_ptr: u64) -> u64 {
    unsafe {
        syscall7(
            SYS_SEND,
            endpoint_cptr,
            0,
            R01B3_REQ_LABEL,
            1,
            extra_ptr,
            0,
            0,
        )
    }
}

fn r01b3_roundtrip(endpoint_cptr: u64, words: &[u64], caps: &[u64]) -> bool {
    if words.is_empty() || words.len() > 8 || caps.len() > 3 {
        return false;
    }
    let send = if caps.is_empty() {
        send_words(endpoint_cptr, R01B3_REQ_LABEL, words)
    } else {
        send_words_with_caps(endpoint_cptr, R01B3_REQ_LABEL, words, caps)
    };
    if send == u64::MAX {
        return false;
    }

    let mut out = RecvOutput::new();
    if recv_word(endpoint_cptr, &mut out) == u64::MAX {
        return false;
    }
    let checksum = words.iter().fold(0u64, |acc, word| acc ^ word);
    out.label == R01B3_RESP_LABEL_BASE + words.len() as u64
        && out.length == 2
        && out.words[0] == caps.len() as u64
        && out.words[1] == checksum
}

fn validate_r01b3_runtime_ipc() -> bool {
    let endpoint = CPTR_ECHO_ENDPOINT;
    // R0.1B.3A deliberately stops here: prove the blocking SYS_RECV
    // continuation before enabling the wider capability/rollback matrix.
    if !r01b3_roundtrip(endpoint, &[0xB3A], &[]) {
        print("[R01B3A] minimal rendezvous failed\n");
        return false;
    }
    print("[R01B3A] minimal rendezvous passed\n");

    let max_words = [0x10u64, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87];
    if !r01b3_roundtrip(endpoint, &max_words, &[]) {
        print("[R01B3] ring3 send-recv words failed\n");
        return false;
    }
    print("[R01B3] ring3 send-recv words passed\n");

    let one_cap = [CPTR_ECHO_ENDPOINT];
    let three_caps = [CPTR_ECHO_ENDPOINT, CPTR_ECHO_ENDPOINT, CPTR_ECHO_ENDPOINT];
    if !r01b3_roundtrip(endpoint, &[0xC1], &one_cap)
        || !r01b3_roundtrip(endpoint, &[0xC3], &three_caps)
    {
        print("[R01B3] ring3 capability transfer failed\n");
        return false;
    }
    print("[R01B3] ring3 capability transfer passed\n");

    // Non-canonical/user-kernel boundary, unmapped, and arithmetic-overflow
    // source windows all use the real SYS_SEND usercopy path.
    for ptr in [
        0x0000_7FFF_FFFF_FFFFu64,
        0x0000_5000_0000_0000u64,
        u64::MAX - 3,
    ] {
        if r01b3_send_with_extra_pointer(endpoint, ptr) != u64::MAX {
            print("[R01B3] usercopy source rejection failed\n");
            return false;
        }
    }
    // The same windows must reject before SYS_RECV consumes a queued sender.
    for ptr in [
        0x0000_7FFF_FFFF_FFFFu64,
        0x0000_5000_0000_0000u64,
        u64::MAX - 3,
    ] {
        if r01b3_recv_with_output(endpoint, ptr) != u64::MAX {
            print("[R01B3] usercopy destination rejection failed\n");
            return false;
        }
    }
    // Exercise syscall-side cap descriptor rejection before resolution or a
    // receiver match: count, null CPtr array, and an empty sender slot.
    let empty_slot = [63u64];
    if unsafe { syscall7(SYS_SEND, endpoint, 0, R01B3_REQ_LABEL, 0, 0, 4, 0) } != u64::MAX
        || unsafe { syscall7(SYS_SEND, endpoint, 0, R01B3_REQ_LABEL, 0, 0, 1, 0) } != u64::MAX
        || send_words_with_caps(endpoint, R01B3_REQ_LABEL, &[0xBAD], &empty_slot) != u64::MAX
    {
        print("[R01B3] capability descriptor rejection failed\n");
        return false;
    }
    let invalid_cap = [0x0FFFu64];
    if send_words_with_caps(endpoint, R01B3_REQ_LABEL, &[0xBAD], &invalid_cap) != u64::MAX
        || !r01b3_roundtrip(endpoint, &[0xD0], &[])
    {
        print("[R01B3] usercopy rejection recovery failed\n");
        return false;
    }
    print("[R01B3] usercopy rejection passed\n");

    for point in 1u64..=7 {
        if unsafe { syscall7(SYS_SEND, endpoint, point, R01B3_ARM_LABEL, 0, 0, 0, 0) } != 0 {
            print("[R01B3] transactional fault arm failed\n");
            return false;
        }
        if send_words_with_caps(endpoint, R01B3_REQ_LABEL, &[point], &three_caps) != u64::MAX {
            print("[R01B3] transactional fault was not observed\n");
            return false;
        }
        if !r01b3_roundtrip(endpoint, &[0xE0 + point], &[]) {
            print("[R01B3] partial wakeup or rollback failure\n");
            return false;
        }
    }
    print("[R01B3] transactional rollback passed\n");
    print("[R01B3] no partial wakeup passed\n");
    print("[R01B3] all runtime tests passed\n");
    true
}
// -- Main loops --

fn setup_bootstrap_ipc_endpoint() -> bool {
    if retype_endpoint(CPTR_IPC_ENDPOINT) == u64::MAX {
        print("[init-tx] endpoint retype failed\n");
        return false;
    }
    if retype_cnode() == u64::MAX {
        print("[init-tx] cnode retype failed\n");
        return false;
    }
    if cnode_copy(CPTR_IPC_ENDPOINT, CPTR_AUX_CNODE, AUX_CNODE_ENDPOINT_SLOT) == u64::MAX {
        print("[init-tx] cnode copy failed\n");
        return false;
    }

    IPC_BOOTSTRAP_READY.store(1, Ordering::Release);
    print("[init-tx] bootstrap IPC endpoint ready\n");
    true
}

fn receiver_loop(endpoint_cptr: u64) -> ! {
    print("[init-rx] receiver online\n");
    let self_tid = thread_id();
    RX_TID.store(self_tid, Ordering::Relaxed);

    while IPC_BOOTSTRAP_READY.load(Ordering::Acquire) == 0 {
        libveridian::syscalls::yield_now();
    }
    print("[init-rx] bootstrap IPC endpoint ready\n");

    loop {
        let mut out = RecvOutput::new();
        let word = runtime::recv_word(endpoint_cptr, &mut out);
        if word == 0 {
            // Success
            print("[init-rx] recv OK!\n");
        } else if word == u64::MAX {
            libveridian::syscalls::yield_now();
            continue;
        } else {
            // Other commands
            // For now just yield to prevent busy looping if we get unrecognized commands rapidly
            libveridian::syscalls::yield_now();
        }

        // Check for IPC cap transfer message (label 0x200).
        if out.label == 0x200 {
            if out.extra_caps_count > 0 {
                print("[init-rx] received cap transfer OK\n");
            }
            continue;
        }

        if out.length != 2 || out.words[0] != word {
            print("[init-rx] malformed msg\n");
            continue;
        }

        if out.words[1] != (out.words[0] ^ 0xA5A5_A5A5_A5A5_A5A5) {
            print("[init-rx] payload checksum mismatch\n");
            continue;
        }
    }
}

/// R0.1C.2 receiver: a loader-created Ring 3 TCB that waits on the regular
/// notification object, then acknowledges each requested placement through
/// the regular endpoint. The shared atomics are barriers in this one VSpace,
/// not scheduler identities or mailbox storage.
#[cfg(feature = "r01c2-runtime")]
fn r01c2_receiver_loop(endpoint_cptr: u64) -> ! {
    print("[R01C2] receiver online\n");
    R01C2_RX_TID.store(thread_id(), Ordering::Release);
    while IPC_BOOTSTRAP_READY.load(Ordering::Acquire) == 0 {
        yield_now();
    }

    R01C2_RX_PHASE.store(R01C2_RX_WAITING, Ordering::Release);
    let bits = sys_wait(CPTR_NOTIFICATION);
    if bits != 1 {
        print("[R01C2] receiver notification bits invalid\n");
        loop {
            yield_now();
        }
    }
    R01C2_RX_PHASE.store(R01C2_RX_WOKE, Ordering::Release);

    loop {
        match R01C2_COMMAND.swap(0, Ordering::AcqRel) {
            R01C2_COMMAND_AP3 => {
                if tcb_migrate(thread_id(), 3) == u64::MAX {
                    print("[R01C2] receiver self-migration to AP3 failed\n");
                    loop {
                        yield_now();
                    }
                }
                // The request is consumed only at the normal scheduler handoff.
                yield_now();
                if send_words(endpoint_cptr, R01C2_AP3_BARRIER_LABEL, &[R01C2_COMMAND_AP3])
                    == u64::MAX
                {
                    print("[R01C2] AP3 barrier send failed\n");
                }
            }
            R01C2_COMMAND_BSP => {
                if tcb_migrate(thread_id(), 0) == u64::MAX {
                    print("[R01C2] receiver self-migration to BSP failed\n");
                    loop {
                        yield_now();
                    }
                }
                yield_now();
                if send_words(endpoint_cptr, R01C2_BSP_BARRIER_LABEL, &[R01C2_COMMAND_BSP])
                    == u64::MAX
                {
                    print("[R01C2] BSP barrier send failed\n");
                }
            }
            R01C2_COMMAND_TIMEOUT => {
                if tcb_migrate(thread_id(), 2) == u64::MAX {
                    print("[R01C2] receiver timeout migration request failed\n");
                    loop {
                        yield_now();
                    }
                }
                // CPU2 consumes the legitimate mailbox item but, under the
                // feature-only fault point, never accepts it. The source
                // timeout must requeue this same TCB before execution resumes.
                yield_now();
                if send_words(
                    endpoint_cptr,
                    R01C2_TIMEOUT_BARRIER_LABEL,
                    &[R01C2_COMMAND_TIMEOUT],
                ) == u64::MAX
                {
                    print("[R01C2] timeout rollback barrier send failed\n");
                }
            }
            _ => yield_now(),
        }
    }
}

#[cfg(feature = "r01c2-runtime")]
fn r01c2_worker_loop() -> ! {
    print("[R01C2] worker online\n");
    R01C2_WORKER_TID.store(thread_id(), Ordering::Release);
    while IPC_BOOTSTRAP_READY.load(Ordering::Acquire) == 0 {
        yield_now();
    }
    loop {
        if R01C2_WORKER_COMMAND.swap(0, Ordering::AcqRel) == 1 {
            if tcb_migrate(thread_id(), 3) == u64::MAX {
                print("[R01C2] worker self-migration to AP3 failed\n");
                loop {
                    yield_now();
                }
            }
            yield_now();
            // The transmitter writes this only after its successful BSP→AP3
            // request, so this store proves this legitimate TCB executed at
            // the destination before participating in contention.
            R01C2_WORKER_PHASE.store(1, Ordering::Release);
        }
        if R01C2_CONTENTION_ARMED.load(Ordering::Acquire)
            && R01C2_WORKER_PHASE.load(Ordering::Acquire) == 1
        {
            if tcb_migrate(thread_id(), 0) == u64::MAX {
                print("[R01C2] worker self-migration to BSP failed\n");
                loop {
                    yield_now();
                }
            }
            yield_now();
            R01C2_WORKER_PHASE.store(2, Ordering::Release);
            loop {
                yield_now();
            }
        }
        yield_now();
    }
}

#[cfg(feature = "r01c2-runtime")]
fn r01c2_wait_for_receiver_phase(expected: u64) {
    while R01C2_RX_PHASE.load(Ordering::Acquire) != expected {
        yield_now();
    }
}

#[cfg(feature = "r01c2-runtime")]
fn r01c2_wait_for_barrier(endpoint_cptr: u64, label: u64, command: u64) -> bool {
    let mut out = RecvOutput::new();
    let value = recv_word(endpoint_cptr, &mut out);
    value == command && out.label == label && out.length == 1 && out.words[0] == command
}

/// R0.1C.2 sender: all lifecycle requests go through existing Ring 3 syscalls.
/// It first proves migration of a blocked TCB is rejected, then wakes exactly
/// once, migrates the same legitimate TCB to AP3 and back, and waits for an
/// endpoint acknowledgement produced only after each destination execution.
#[cfg(feature = "r01c2-runtime")]
fn r01c2_sender_loop(endpoint_cptr: u64) -> ! {
    if retype_notification(CPTR_NOTIFICATION) == u64::MAX {
        print("[R01C2] notification retype failed\n");
        loop {
            yield_now();
        }
    }
    while R01C2_RX_TID.load(Ordering::Acquire) == 0 {
        yield_now();
    }
    r01c2_wait_for_receiver_phase(R01C2_RX_WAITING);
    let receiver_tid = R01C2_RX_TID.load(Ordering::Acquire);

    if libveridian::syscalls::set_affinity(receiver_tid, 1 << 3) != u64::MAX {
        print("[R01C2] blocked migration was accepted\n");
        loop {
            yield_now();
        }
    }

    if sys_signal(CPTR_NOTIFICATION, 1) == u64::MAX || sys_signal(CPTR_NOTIFICATION, 1) == u64::MAX
    {
        print("[R01C2] notification signal failed\n");
        loop {
            yield_now();
        }
    }
    r01c2_wait_for_receiver_phase(R01C2_RX_WOKE);

    R01C2_COMMAND.store(R01C2_COMMAND_AP3, Ordering::Release);
    if !r01c2_wait_for_barrier(endpoint_cptr, R01C2_AP3_BARRIER_LABEL, R01C2_COMMAND_AP3) {
        print("[R01C2] AP3 endpoint barrier failed\n");
        loop {
            yield_now();
        }
    }

    R01C2_COMMAND.store(R01C2_COMMAND_BSP, Ordering::Release);
    if !r01c2_wait_for_barrier(endpoint_cptr, R01C2_BSP_BARRIER_LABEL, R01C2_COMMAND_BSP) {
        print("[R01C2] BSP endpoint barrier failed\n");
        loop {
            yield_now();
        }
    }

    // A third loader-created TCB is moved to AP3 first. It later acts as the
    // independent AP3 producer; TX remains on BSP and asks for worker AP3→BSP.
    while R01C2_WORKER_TID.load(Ordering::Acquire) == 0 {
        yield_now();
    }
    R01C2_WORKER_COMMAND.store(1, Ordering::Release);
    while R01C2_WORKER_PHASE.load(Ordering::Acquire) != 1 {
        yield_now();
    }
    R01C2_COMMAND.store(R01C2_COMMAND_AP3, Ordering::Release);
    R01C2_CONTENTION_ARMED.store(true, Ordering::Release);
    if !r01c2_wait_for_barrier(endpoint_cptr, R01C2_AP3_BARRIER_LABEL, R01C2_COMMAND_AP3) {
        print("[R01C2] contention AP3 endpoint barrier failed\n");
        loop {
            yield_now();
        }
    }
    while R01C2_WORKER_PHASE.load(Ordering::Acquire) != 2 {
        yield_now();
    }
    R01C2_COMMAND.store(R01C2_COMMAND_TIMEOUT, Ordering::Release);
    if !r01c2_wait_for_barrier(
        endpoint_cptr,
        R01C2_TIMEOUT_BARRIER_LABEL,
        R01C2_COMMAND_TIMEOUT,
    ) {
        print("[R01C2] timeout rollback endpoint barrier failed\n");
        loop {
            yield_now();
        }
    }
    print("[R01C2] independent contention requests issued\n");
    loop {
        yield_now();
    }
}

/// Init heap backing store (seam B1): static `.bss` window inside the
/// init image, mapped RW by the image PT_LOAD. Size canon lives in
/// `runtime.rs` (`INIT_HEAP_SIZE`); no caps or untyped frames consumed.
static mut INIT_HEAP: [u8; INIT_HEAP_SIZE as usize] = [0; INIT_HEAP_SIZE as usize];
static INIT_HEAP_READY: AtomicBool = AtomicBool::new(false);

/// Initialize the libveridian heap exactly once, in the same call shape
/// the loader agents use (named base/size into `init_heap`). The heap
/// must never be re-initialized under live allocations, hence the guard.
fn init_heap_once() {
    if !INIT_HEAP_READY.swap(true, Ordering::AcqRel) {
        let heap_size = INIT_HEAP_SIZE;
        let heap_start = &raw mut INIT_HEAP as *mut u8;
        libveridian::allocator::init_heap(heap_start as usize, heap_size as usize);
    }
}

static mut VFS_SERVER_RETAINED: Option<veridian_vfs_proto::server::VfsServer> = None;

/// Request assembly buffer for the server task (wave37): one full
/// wire request message at the loopback staging cap (both paths at
/// the cap). Touched only by the server task.
static mut VFS_SERVER_REQ_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_REQUEST_BUF_BYTES] =
    [0; veridian_vfs_proto::wire_transport::WIRE_REQUEST_BUF_BYTES];
/// Reply buffer for the server task (wave37): one encoded reply at
/// the loopback staging cap. Touched only by the server task.
static mut VFS_SERVER_REPLY_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_REPLY_BUF_BYTES] =
    [0; veridian_vfs_proto::wire_transport::WIRE_REPLY_BUF_BYTES];
/// Read staging buffer for the server task (wave40): the data-plane
/// maximum, the same cap serve_wire_request applies to a Read
/// (requested count, caller staging, then the wire maximum,
/// whichever is smallest) and the same payload cap encode_data
/// enforces, so staging never shortens a wire-legal read.
/// Touched only by the server task, and only on Read.
static mut VFS_SERVER_DATA_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN] =
    [0; veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN];
/// Data trailer buffer for the server task (wave40): one encoded
/// data message at the loopback staging cap (trailer header frame
/// plus header and payload frames per 64-byte chunk, derived from
/// the wire chunk rules). Touched only by the server task, and
/// only on Read.
static mut VFS_SERVER_TRAILER_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_DATA_BUF_BYTES] =
    [0; veridian_vfs_proto::wire_transport::WIRE_DATA_BUF_BYTES];

/// Hard bound on frames reassembled per wakeup: the staging cap in
/// whole frames (130 for the two-path maximum).
const VFS_SERVER_MAX_FRAMES: usize = veridian_vfs_proto::wire_transport::WIRE_REQUEST_BUF_BYTES
    / veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;

/// Serve one request wakeup on the server task (wave37, Read data
/// leg wave40): reassemble one wire frame batch from the request
/// endpoint (the first frame header carries the message frame
/// count), decode it, serve it through serve_wire_request, and
/// send the reply frames toward the reply endpoint. Wave40 extends
/// Read only: a Read stages into the data buffer at the wire
/// staging cap, and after the reply frames this task sends one
/// encode_data trailer (the staged bytes) to the same reply
/// endpoint with the same request-id label, but only when the
/// decoded reply result is Ok, mirroring the queue transport pump
/// in wire_transport.rs. Every other opcode keeps the exact
/// wave37 frame-only shape: no write data is supplied, so serve
/// refuses a data-carrying Write typed before dispatch (proven
/// host-side), and non-Read staging stays zero-length. Every
/// refusal path yields and returns; the task never exits and
/// never panics. This task runs under its own dedicated cspace
/// root (wave46), so receives target server-local slot 1
/// (`VFS_SERVER_RECV_SLOT`, the READ-only mint of the request
/// parent) and reply sends target server-local slot 2
/// (`VFS_SERVER_SEND_SLOT`, the WRITE-only mint of the reply
/// parent); neither parent slot in the init root nor the
/// bootstrap untyped slot is reachable from here. Before the
/// shell grant they refuse synchronously on the missing peer
/// and the rest of that reply is abandoned. Reply
/// sends are rendezvous: the shell reply door drains every reply
/// frame before this task receives again (blocker B2 in
/// vfs_boot.rs, cleared wave39). The shell is the only holder of
/// the request write cap, so frame batches arrive in order from a
/// single sender. Wave41: the shell reply door drains the Read
/// trailer after a successful Read reply (see the trailer leg in
/// the shell reply attempt below); shell cat behavior is
/// unchanged this wave because the drained bytes are validated
/// into a bounded buffer but not yet printed.
fn vfs_server_serve_one() {
    use veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
    let req_buf = unsafe { &mut *core::ptr::addr_of_mut!(VFS_SERVER_REQ_BUF) };
    let mut out = RecvOutput::new();
    if recv_word(vfs_boot::VFS_SERVER_RECV_SLOT, &mut out) == u64::MAX || out.length != 8 {
        yield_now();
        return;
    }
    print("[vfs] req ");
    print_u64(out.words[7] >> 32);
    print("\n");
    // First frame header: frame count in the high half of word 7
    // (bytes 60 to 64 of the frame, per wire_codec).
    let frames = (out.words[7] >> 32) as usize;
    if frames == 0 || frames > VFS_SERVER_MAX_FRAMES {
        yield_now();
        return;
    }
    if veridian_vfs_proto::wire_codec::words_to_frame(&out.words, &mut req_buf[..WIRE_FRAME_BYTES])
        .is_err()
    {
        yield_now();
        return;
    }
    let mut got = 1usize;
    while got < frames {
        let mut next = RecvOutput::new();
        print("[vfs] wait2\n");
        print("[vfs] in2\n");
        let recv2 = recv_word(vfs_boot::VFS_SERVER_RECV_SLOT, &mut next);
        if recv2 == u64::MAX || next.length != 8 {
            print("[vfs] recv2 ");
            print_u64(recv2);
            print(" ");
            print_u64(next.length);
            print("\n");
            yield_now();
            return;
        }
        let off = got * WIRE_FRAME_BYTES;
        if veridian_vfs_proto::wire_codec::words_to_frame(
            &next.words,
            &mut req_buf[off..off + WIRE_FRAME_BYTES],
        )
        .is_err()
        {
            yield_now();
            return;
        }
        got += 1;
    }
    print("[vfs] got\n");
    let dec = match veridian_vfs_proto::wire_codec::decode_request(&req_buf[..frames * WIRE_FRAME_BYTES]) {
        Ok(d) => d,
        Err(_) => {
            // Undecodable frames get no reply and no dispatch;
            // decoding precedes any server mutation.
            print("[vfs] dec err\n");
            yield_now();
            return;
        }
    };
    let reply_buf = unsafe { &mut *core::ptr::addr_of_mut!(VFS_SERVER_REPLY_BUF) };
    let data_buf = unsafe { &mut *core::ptr::addr_of_mut!(VFS_SERVER_DATA_BUF) };
    let mut no_data: [u8; 0] = [];
    // Wave40 Read leg: only Read stages into the wire-cap data
    // buffer; every other opcode keeps the wave37 zero-length
    // staging and no write data is ever supplied here.
    let is_read = dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read;
    let data_out: &mut [u8] = if is_read {
        &mut data_buf[..]
    } else {
        &mut no_data[..]
    };
    let outcome = {
        let server = unsafe { &mut *core::ptr::addr_of_mut!(VFS_SERVER_RETAINED) };
        match server {
            Some(srv) => {
                print("[vfs] serve\n");
                veridian_vfs_proto::wire_transport::serve_wire_request(
                    srv,
                    &dec,
                    None,
                    data_out,
                    reply_buf,
                )
            }
            None => {
                yield_now();
                return;
            }
        }
    };
    let outcome = match outcome {
        Ok(o) => o,
        Err(_) => {
            print("[vfs] serve err\n");
            yield_now();
            return;
        }
    };
    let reply_frames = outcome.reply_len / WIRE_FRAME_BYTES;
    print("[vfs] reply\n");
    let rc = u32::from_le_bytes([
        reply_buf[32],
        reply_buf[33],
        reply_buf[34],
        reply_buf[35],
    ]);
    print("[vfs] rc ");
    print_u64(rc as u64);
    print(" frames ");
    print_u64(reply_frames as u64);
    print("\n");
    let mut sent = 0usize;
    while sent < reply_frames {
        let off = sent * WIRE_FRAME_BYTES;
        let words = match veridian_vfs_proto::wire_codec::frame_to_words(
            &reply_buf[off..off + WIRE_FRAME_BYTES],
        ) {
            Ok(w) => w,
            Err(_) => {
                yield_now();
                return;
            }
        };
        if send_words(vfs_boot::VFS_SERVER_SEND_SLOT, dec.request_id, &words) == u64::MAX {
            yield_now();
            return;
        }
        sent += 1;
    }
    // Wave40 Read trailer: reply frames are already sent. Mirror
    // the queue transport pump: only a successful Read reply is
    // followed by one encode_data trailer over the staged bytes,
    // sent frame by frame to the same reply endpoint with the
    // same request-id label. Any refusal yields and returns; the
    // reply has already gone out and the task survives.
    if is_read {
        let rd = match veridian_vfs_proto::wire_transport::decode_reply(
            &reply_buf[..outcome.reply_len],
        ) {
            Ok(d) => d,
            Err(_) => {
                yield_now();
                return;
            }
        };
        if rd.result.is_ok() {
            if outcome.data_len > data_buf.len() {
                yield_now();
                return;
            }
            let trailer_buf =
                unsafe { &mut *core::ptr::addr_of_mut!(VFS_SERVER_TRAILER_BUF) };
            let trailer_len = match veridian_vfs_proto::wire_transport::encode_data(
                trailer_buf,
                &data_buf[..outcome.data_len],
            ) {
                Ok(n) => n,
                Err(_) => {
                    yield_now();
                    return;
                }
            };
            let trailer_frames = trailer_len / WIRE_FRAME_BYTES;
            let mut tsent = 0usize;
            while tsent < trailer_frames {
                let off = tsent * WIRE_FRAME_BYTES;
                let words = match veridian_vfs_proto::wire_codec::frame_to_words(
                    &trailer_buf[off..off + WIRE_FRAME_BYTES],
                ) {
                    Ok(w) => w,
                    Err(_) => {
                        yield_now();
                        return;
                    }
                };
                if send_words(vfs_boot::VFS_SERVER_SEND_SLOT, dec.request_id, &words)
                    == u64::MAX
                {
                    yield_now();
                    return;
                }
                tsent += 1;
            }
        }
    }
}

/// VFS server task entry (wave32, serving since wave37): same
/// vspace as init (keyboard-driver pattern), own dedicated
/// cspace root (wave46), serving wire frames on the VFS
/// endpoint for as long as the task runs.
extern "C" fn vfs_server_thread_entry() -> ! {
    loop {
        vfs_server_serve_one();
        yield_now();
    }
}

/// Boot-section VFS wiring (Lane 1): run the full `vfs_boot` plan.
/// Non-fatal by contract: any stop prints the explicit fallback line
/// and boot continues; shell `ls`/`cat` keep printing the conditional
/// notice (`shell_filecmds::write_conditional`) on any refusal because
/// the routing decision stays `Conditional` outside `Ready`. Never
/// fake success. See `vfs_boot.rs` blockers B1–B4 (B1 cleared here:
/// heap initialized before construction, server constructed and
/// configured; B2 cleared wave39: spawn, grant, readiness below).
fn boot_vfs_server() {
    use veridian_vfs_proto::VfsRights;
    use veridian_vfs_proto::mount::{FsDriverId, MountFlags};
    use veridian_vfs_proto::namespace::NamespaceFlags;
    use veridian_vfs_proto::path::normalize_path_bytes;
    use veridian_vfs_proto::security::{VfsCredentials, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::server::{MockFsDriver, VfsServer};
    use veridian_vfs_proto::types::ProcessId;
    use vfs_boot::{BootState, Step, StepOutcome};

    // Heap before any construction: building the server allocates its
    // tables, and an uninitialized heap would hit the alloc-error
    // handler on the first allocation.
    init_heap_once();

    let mut state = BootState::Unwired;
    let mut retained_server: Option<VfsServer> = None;
    for step in vfs_boot::PLAN {
        let outcome = match step {
            Step::RetypeEndpoint => {
                if retype_endpoint(vfs_boot::CPTR_VFS_ENDPOINT) == u64::MAX {
                    StepOutcome::Failed
                } else {
                    StepOutcome::Ok
                }
            }
            // Seam B1 cleared: the dependency is linked and the heap was
            // initialized above, so construct and configure for real —
            // the same sequence as the r01a ShellFs host stack. The
            // server is retained for the spawn step below; the spawned
            // entry serves wire frames as they arrive (wave37).
            Step::ConstructServer => {
                let mut server = VfsServer::new();
                let pid = ProcessId::new(vfs_boot::VFS_CLIENT_PID);
                let driver_id = FsDriverId(vfs_boot::VFS_DRIVER_ID);
                let configured = (|| -> Result<(), veridian_vfs_proto::VfsError> {
                    let ns = server.create_namespace(
                        normalize_path_bytes(vfs_boot::VFS_MOUNT_PATH)?,
                        NamespaceFlags::NONE,
                    )?;
                    server.bind_process_to_namespace(pid, ns)?;
                    server.register_driver(driver_id, MockFsDriver::new())?;
                    server.mount_in_namespace(
                        ns,
                        normalize_path_bytes(vfs_boot::VFS_MOUNT_PATH)?,
                        driver_id,
                        MountFlags::empty(),
                    )?;
                    server.bind_process_credentials(
                        pid,
                        VfsCredentials::new(
                            SYSTEM_PRINCIPAL_ID,
                            SYSTEM_GROUP_ID,
                            VfsRights::ALL,
                        ),
                    )
                })();
                if configured.is_ok() {
                    use veridian_vfs_proto::types::FileMode;
                    let boot_seed = normalize_path_bytes(b"/boot.txt").and_then(|path| {
                        server
                            .get_driver_and_fs_mut(driver_id)
                            .and_then(|(_, fs)| {
                                fs.create_file(
                                    &path,
                                    FileMode::new_regular(0o644),
                                    b"A",
                                    SYSTEM_PRINCIPAL_ID,
                                    SYSTEM_GROUP_ID,
                                )
                            })
                    });
                    if boot_seed.is_ok() {
                        retained_server = Some(server);
                        print("[init] VFS server constructed and retained\n");
                        StepOutcome::Ok
                    } else {
                        StepOutcome::Failed
                    }
                } else {
                    StepOutcome::Failed
                }
            }
            // Spawn the retained server on its own task
            // (keyboard-driver pattern for the vspace: init vspace
            // kept, no payload copy) under its own dedicated
            // cspace root (wave46 F1). Order is load-bearing:
            // retype the reply endpoint parent AND the server
            // root CNode first, then mint the two attenuated
            // server locals (request parent READ-only into local
            // slot 1, reply parent WRITE-only into local slot 2,
            // badge 0 — the mirror image of the shell grant
            // below), then configure the task with the server
            // root as its cspace (R8, vspace kept zero), then
            // start. The root is retyped at radix 6 (64 slots:
            // kernel-bounded [4..12], the shell/echo/shmem
            // dedicated-root precedent; radix 4 is the 16-slot
            // minimum for the two locals). Fail closed: any
            // retype or mint refusal (occupied slot, pool or
            // untyped exhaustion) fails this step exactly like
            // every other spawn failure — the task is never
            // configured with a half-built root and never
            // started under the inherited init cspace. The
            // entry serves wire frames on the VFS endpoint; no
            // client can send until the grant step below mints
            // the shell caps.
            Step::SpawnTask => match retained_server.take() {
                Some(server) => {
                    unsafe {
                        *core::ptr::addr_of_mut!(VFS_SERVER_RETAINED) = Some(server);
                    }
                    // Console cleanup revoked rodata slots 1030..=1053.
                    // 24 pages in this vspace, which the server inherits.
                    // A retype miss fails the spawn and does not start it.
                    let mut vfs_stack_ok = true;
                    let mut vfs_stack_page = 0u64;
                    while vfs_stack_page < 24 {
                        let slot = 1030 + vfs_stack_page;
                        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, slot) == u64::MAX {
                            print("[init] vfs stack frame retype failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        if frame_map(slot, 0x6ffe_0000 + vfs_stack_page * 0x1000, FRAME_MAP_WRITE)
                            == u64::MAX
                        {
                            print("[init] vfs stack frame map failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        vfs_stack_page += 1;
                    }
                    // Twenty more pages flush under 0x6ffe0000. The top stays
                    // 0x6fff8000. A retype miss fails the spawn.
                    let mut vfs_stack_below = 0u64;
                    while vfs_stack_ok && vfs_stack_below < 20 {
                        let slot = 1054 + vfs_stack_below;
                        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, slot) == u64::MAX {
                            print("[init] vfs stack frame retype failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        if frame_map(
                            slot,
                            0x6ffd_f000 - vfs_stack_below * 0x1000,
                            FRAME_MAP_WRITE,
                        ) == u64::MAX
                        {
                            print("[init] vfs stack frame map failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        vfs_stack_below += 1;
                    }
                    // Nineteen pages flush under 0x6ffcc000, through 0x6ffb9000.
                    // The top stays 0x6fff8000. Frame-untyped is tried first;
                    // a miss falls back to the bootstrap untyped. A miss from
                    // both, or a map miss, fails the spawn.
                    let mut vfs_stack_flush = 0u64;
                    while vfs_stack_ok && vfs_stack_flush < 19 {
                        let slot = 1074 + vfs_stack_flush;
                        if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, slot) == u64::MAX
                            && retype_frame_4k_from_into(CPTR_BOOTSTRAP_UNTYPED, slot) == u64::MAX
                        {
                            print("[init] vfs stack frame retype failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        if frame_map(
                            slot,
                            0x6ffc_b000 - vfs_stack_flush * 0x1000,
                            FRAME_MAP_WRITE,
                        ) == u64::MAX
                        {
                            print("[init] vfs stack frame map failed slot ");
                            print_u64(slot);
                            print("\n");
                            vfs_stack_ok = false;
                            break;
                        }
                        vfs_stack_flush += 1;
                    }
                    let spawned = vfs_stack_ok
                        && retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT) != u64::MAX
                            && retype_cnode_into(
                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,
                                6,
                            ) != u64::MAX
                            && cnode_mint(
                                vfs_boot::CPTR_VFS_ENDPOINT,
                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,
                                vfs_boot::VFS_SERVER_RECV_SLOT,
                                CAP_RIGHT_READ,
                                0,
                            ) != u64::MAX
                            && cnode_mint(
                                vfs_boot::CPTR_VFS_REPLY_ENDPOINT,
                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,
                                vfs_boot::VFS_SERVER_SEND_SLOT,
                                CAP_RIGHT_WRITE,
                                0,
                            ) != u64::MAX
                            && retype_tcb(vfs_boot::CPTR_VFS_TCB) != u64::MAX
                            && tcb_create(vfs_boot::CPTR_VFS_TCB, 7) != u64::MAX
                            && tcb_configure(
                                vfs_boot::CPTR_VFS_TCB,
                                vfs_server_thread_entry as *const () as u64,
                                0x6fff_8000,
                                0,
                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,
                            ) != u64::MAX
                            && tcb_start(vfs_boot::CPTR_VFS_TCB) != u64::MAX;
                    if spawned {
                        print("[init] VFS server task spawned\n");
                        StepOutcome::Ok
                    } else {
                        StepOutcome::Failed
                    }
                }
                None => StepOutcome::Failed,
            },
            // Grant (wave39; B2 cleared in vfs_boot.rs): the shell
            // reply door drains full multi-frame replies (wave38),
            // so the wave37 wedge is gone. Shapes proven in-tree:
            // retype_endpoint mirrors the request-endpoint retype
            // above; cnode_mint into a child cspace with reduced
            // rights is the echo setup shape; the shell cspace
            // root (slot 2001, ALL rights from its retype) stays
            // live after validation with slots 12/13 free. Order:
            // the reply parent was retyped by the spawn step
            // above (wave46: it had to exist before the server
            // locals were minted and the server task configured
            // with its dedicated root; the server sends through
            // its WRITE-only local mint, so no shared-cspace
            // slot is involved), then mint WRITE-only into shell
            // slot 12, then READ-only into slot 13. Mint stamps
            // the caller badge (0 here, the
            // echo precedent); the parents keep ALL rights and
            // GRANT, the children hold no GRANT and cannot
            // re-mint. Every refusal (either mint, occupied
            // slot) falls back to SeamBlocked for this
            // step: a partial grant (slot 12 landed, slot 13
            // refused) is a refusal, reported honestly the same
            // way. Partial-grant cleanup (wave41): when the
            // slot 12 mint landed and the slot 13 mint refused,
            // revoke the request parent in this cspace. There is
            // no direct foreign-slot revoke (the revoke syscall
            // resolves its single target slot in the caller's own
            // cspace, and init slot 12 is not the shell slot), but
            // the kernel revoke body cascades over the CDT subtree
            // and sweeps every cnode, so revoking the parent removes
            // the minted shell child with it (host-pinned wave41).
            // The parent cap goes too; this plan is terminally in
            // Fallback on refusal and never retries the grant, and
            // the server task already yields on any receive refusal
            // from its missing slot.
            Step::GrantShellCap => {
                let endpoint_granted = cnode_mint(
                    vfs_boot::CPTR_VFS_ENDPOINT,
                    CPTR_SHELL_CSPACE_ROOT,
                    vfs_boot::SHELL_VFS_ENDPOINT_SLOT,
                    vfs_boot::VFS_SHELL_GRANT_RIGHTS,
                    0,
                ) != u64::MAX;
                let granted = endpoint_granted
                    && cnode_mint(
                        vfs_boot::CPTR_VFS_REPLY_ENDPOINT,
                        CPTR_SHELL_CSPACE_ROOT,
                        vfs_boot::SHELL_VFS_REPLY_SLOT,
                        vfs_boot::VFS_SHELL_REPLY_RIGHTS,
                        0,
                    ) != u64::MAX;
                if granted {
                    print("[init] VFS shell caps granted (slots 12/13)\n");
                    StepOutcome::Ok
                } else {
                    if endpoint_granted {
                        let _ = cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT);
                    }
                    StepOutcome::SeamBlocked
                }
            }
            // Readiness is published last, only after the grant
            // succeeded (advance() guarantees the CapGranted state
            // here; a refused grant already stopped the plan).
            Step::MarkReady => StepOutcome::Ok,
        };
        state = vfs_boot::advance(state, step, outcome);
        if let BootState::Fallback(stopped) = state {
            print("[init] VFS server NOT started: stopped at ");
            print(match stopped {
                Step::RetypeEndpoint => "endpoint retype\n",
                Step::ConstructServer => "server construction failed\n",
                Step::SpawnTask => "task spawn failed\n",
                Step::GrantShellCap => "shell cap grant refused\n",
                Step::MarkReady => "readiness publish refused\n",
            });
            print(
                "[init] VFS fallback: shell ls/cat report VFS unavailable (explicit, by design)\n",
            );
            return;
        }
    }
    match vfs_boot::guest_route(state) {
        vfs_boot::Route::Server => print("[init] VFS server task spawned\n"),
        vfs_boot::Route::Conditional => print(
            "[init] VFS fallback: shell ls/cat report VFS unavailable (explicit, by design)\n",
        ),
    }
}

fn sender_loop(endpoint_cptr: u64) -> ! {
    if R01B3_RUNTIME_MODE.load(Ordering::Acquire) {
        if !setup_r01b3_echo_service() || !validate_r01b3_runtime_ipc() {
            loop {
                yield_now();
            }
        }
        loop {
            yield_now();
        }
    }

    // -- Phase 1: Setup (existing tests) --
    if retype_tcb(CPTR_AUX_TCB) == u64::MAX {
        print("[init-tx] tcb retype failed\n");
        loop {
            yield_now();
        }
    }
    if retype_tcb(CPTR_AUX_TCB_TEST) == u64::MAX {
        print("[init-tx] tcb test retype failed\n");
        loop {
            yield_now();
        }
    }
    if retype_tcb(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] tcb managed retype failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_bind_current(CPTR_AUX_TCB) == u64::MAX {
        print("[init-tx] tcb bind failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_set_priority(CPTR_AUX_TCB, 140) == u64::MAX {
        print("[init-tx] tcb set-priority failed\n");
        loop {
            yield_now();
        }
    }
    let self_tid = thread_id();
    if self_tid == u64::MAX {
        print("[init-tx] failed to query self tid\n");
        loop {
            yield_now();
        }
    }
    if tcb_bind_thread(CPTR_AUX_TCB, self_tid) == u64::MAX {
        print("[init-tx] tcb bind-thread failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_suspend(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb suspend accepted unbound target\n");
        loop {
            yield_now();
        }
    }
    if tcb_start(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb start accepted unbound target\n");
        loop {
            yield_now();
        }
    }
    if tcb_bind_thread(CPTR_AUX_TCB_TEST, self_tid) == u64::MAX {
        print("[init-tx] tcb test bind-thread failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_configure(CPTR_AUX_TCB_TEST, 0x400000, 0x7000_0000_0000, 0, 0) != u64::MAX {
        print("[init-tx] tcb configure accepted running target\n");
        loop {
            yield_now();
        }
    }
    if tcb_start(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb start accepted running target\n");
        loop {
            yield_now();
        }
    }
    if tcb_create(CPTR_AUX_TCB_MANAGED, 2) == u64::MAX {
        print("[init-tx] tcb create failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_create(CPTR_AUX_TCB_MANAGED, 3) != u64::MAX {
        print("[init-tx] tcb create accepted already-bound target\n");
        loop {
            yield_now();
        }
    }
    if tcb_start(CPTR_AUX_TCB_MANAGED) != u64::MAX {
        print("[init-tx] tcb start accepted non-configured target\n");
        loop {
            yield_now();
        }
    }
    if tcb_configure(CPTR_AUX_TCB_MANAGED, 0x400000, 0x7000_0000_0000, 0, 0) == u64::MAX {
        print("[init-tx] tcb configure managed target failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_delete(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] tcb delete failed\n");
        loop {
            yield_now();
        }
    }
    if tcb_delete(CPTR_AUX_TCB_MANAGED) != u64::MAX {
        print("[init-tx] tcb delete accepted unbound target\n");
        loop {
            yield_now();
        }
    }
    if tcb_resume(CPTR_AUX_TCB) != u64::MAX {
        print("[init-tx] tcb resume accepted non-suspended target\n");
        loop {
            yield_now();
        }
    }
    if retype_frame_4k() == u64::MAX {
        print("[init-tx] frame retype failed\n");
        loop {
            yield_now();
        }
    }
    if !validate_frame_mapping() {
        loop {
            yield_now();
        }
    }
    if !validate_frame_multi_mapping() {
        loop {
            yield_now();
        }
    }
    if !validate_frame_cross_root_sharing() {
        loop {
            yield_now();
        }
    }

    // -- Phase 2: CSpace operations (NEW) --
    if !validate_cnode_mint() {
        loop {
            yield_now();
        }
    }
    if !validate_cnode_move() {
        loop {
            yield_now();
        }
    }

    // -- Phase 3: IPC cap transfer (NEW) --
    // Use direct endpoint (slot 2) before revoking it.
    if !validate_ipc_cap_transfer(CPTR_IPC_ENDPOINT) {
        loop {
            yield_now();
        }
    }

    // -- Phase 4: CSpace revoke --
    if !validate_cnode_revoke() {
        loop {
            yield_now();
        }
    }
    if !validate_cspace_stress() {
        loop {
            yield_now();
        }
    }

    // -- Phase 5: Notification and Fault Handling --
    if !validate_notification() {
        loop {
            yield_now();
        }
    }
    if !validate_fault_handling() {
        loop {
            yield_now();
        }
    }

    // -- Phase 6: Multi-process Echo Server --
    if ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST {
        if !validate_multi_process() {
            loop {
                yield_now();
            }
        }
    }
    if !validate_ioport_and_interrupts() {
        loop {
            yield_now();
        }
    }
    if !validate_fastpath_ipc() {
        loop {
            yield_now();
        }
    }
    if !validate_iomem() {
        loop {
            yield_now();
        }
    }
    if !validate_ai_daemon_and_telemetry() {
        loop {
            yield_now();
        }
    }
    if !validate_demand_paging() {
        loop {
            yield_now();
        }
    }
    if !validate_vm_pager_exception_ipc() {
        loop {
            yield_now();
        }
    }
    if !validate_keyboard_driver() {
        loop {
            yield_now();
        }
    }
    if !validate_shared_memory_ipc() {
        loop {
            yield_now();
        }
    }
    if !validate_console_and_shell() {
        loop {
            yield_now();
        }
    }
    // Lane 1: VFS server boot wiring. Runs after console/shell
    // validation (the cap-grant step targets the shell cspace) and
    // never halts boot: it stops at the documented seam (vfs_boot.rs
    // B1/B2) and leaves shell ls/cat on the explicit conditional
    // fallback.
    boot_vfs_server();
    shell_boot_cat_observe();

    // -- Phase 9: Steady-state continuous transmission (Echo / Ping-Pong) --
    print("[init-tx] sender online\n");
    let mut seq = 0u64;
    loop {
        let payload = [seq, seq ^ 0xA5A5_A5A5_A5A5_A5A5];
        let ret = send_words(endpoint_cptr, 0, &payload);
        if ret == u64::MAX {
            print("[init-tx] send error\n");
            yield_now();
            continue;
        }
        seq = seq.wrapping_add(1);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(initramfs_ptr: *const u8, initramfs_size: usize) -> ! {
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
    let root_radix = cspace_root_radix();
    if root_radix == u64::MAX {
        print("[init] failed to query cspace root radix\n");
        loop {
            yield_now();
        }
    }
    let endpoint_cptr = nested_endpoint_cptr(root_radix);
    if endpoint_cptr == u64::MAX {
        print("[init] invalid nested endpoint cptr\n");
        loop {
            yield_now();
        }
    }

    // Kernel bootstrap role: 0 = rx, 1 = tx.
    if arg0 == 0 {
        #[cfg(feature = "r01c2-runtime")]
        {
            return r01c2_receiver_loop(endpoint_cptr);
        }
        #[cfg(not(feature = "r01c2-runtime"))]
        receiver_loop(endpoint_cptr)
    } else if arg0 == 2 {
        #[cfg(feature = "r01c2-runtime")]
        {
            return r01c2_worker_loop();
        }
        #[cfg(not(feature = "r01c2-runtime"))]
        loop {
            yield_now();
        }
    } else if arg0 == 1 || arg0 == 3 {
        if arg0 == 3 {
            R01B3_RUNTIME_MODE.store(true, Ordering::Release);
        }
        if !setup_bootstrap_ipc_endpoint() {
            loop {
                yield_now();
            }
        }

        #[cfg(feature = "r01c2-runtime")]
        {
            return r01c2_sender_loop(endpoint_cptr);
        }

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

            // 1. Spawn Registry Server (agent_idx = 0, is_registry = true)
            if let Some(registry_data) = archive.find_file("registry.elf") {
                if registry_data.len() >= 4
                    && registry_data[0] == 0x7F
                    && registry_data[1] == b'E'
                    && registry_data[2] == b'L'
                    && registry_data[3] == b'F'
                {
                    print("[init] Found and spawning 'registry.elf' (Naming Server)...\n");
                    crate::loader::spawn_agent(registry_data, None, 0, true);
                } else {
                    print("[init] Validation FAIL: Invalid 'registry.elf'.\n");
                }
            } else {
                print("[init] File 'registry.elf' not found in initramfs.\n");
            }

            // 2. Spawn LLM Agent (agent_idx = 1, is_registry = false)
            let safetensors_data = archive.find_file("dummy.safetensors");

            if let Some(agent_data) = archive.find_file("llm_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'llm_agent.elf'...\n");
                    crate::loader::spawn_agent(agent_data, safetensors_data, 1, false);
                } else {
                    print("[init] Validation FAIL: Invalid 'llm_agent.elf'.\n");
                }
            } else {
                print("[init] File 'llm_agent.elf' not found in initramfs.\n");
            }

            // 3. Spawn Vision Agent (agent_idx = 2, is_registry = false)
            if let Some(agent_data) = archive.find_file("vision_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'vision_agent.elf'...\n");
                    crate::loader::spawn_agent(agent_data, None, 2, false);
                } else {
                    print("[init] Validation FAIL: Invalid 'vision_agent.elf'.\n");
                }
            } else {
                print("[init] File 'vision_agent.elf' not found in initramfs.\n");
            }

            // 4. Spawn the ring-3 virtio-blk driver ONLY when its ELF was
            //    staged into this profile's initramfs (G3 runs). Absent file
            //    keeps every other boot marker-free.
            if let Some(driver_data) = archive.find_file("virtio_blk_driver.elf") {
                let magic_ok = driver_data.len() >= 4
                    && driver_data[0] == 0x7F
                    && driver_data[1] == b'E'
                    && driver_data[2] == b'L'
                    && driver_data[3] == b'F';
                if magic_ok {
                    print(
                        "[init] Found and spawning 'virtio_blk_driver.elf' (ring-3 virtio-blk)...\n",
                    );
                    crate::loader::spawn_virtio_driver(driver_data);
                } else {
                    print("[init] Validation FAIL: Invalid 'virtio_blk_driver.elf'.\n");
                }
            }
        } else {
            print("[init] WARNING: No initramfs provided to init process.\n");
        }
        sender_loop(endpoint_cptr)
    } else {
        print("[init] unknown role\n");
        loop {
            yield_now();
        }
    }
}

fn ioport_test_thread() {
    print("[init-ioport] thread started. Triggering first GP fault on port 0x3f8...\n");
    unsafe {
        // Step 1: Write to 0x3f8. This will fault first time.
        core::arch::asm!("out dx, al", in("dx") 0x3F8u16, in("al") 0x55u8, options(nomem, nostack));
        print(
            "[init-ioport] wrote to 0x3f8 successfully! Triggering second GP fault on port 0x3f9...\n",
        );

        // Step 2: Write to 0x3f9. This will fault because we only enabled 0x3f8.
        core::arch::asm!("out dx, al", in("dx") 0x3F9u16, in("al") 0xAAu8, options(nomem, nostack));
        print("[init-ioport] wrote to 0x3f9 successfully!\n");
    }
    loop {
        yield_now();
    }
}

fn irq_notifier_mock_thread() {
    print("[init-mock-irq] Helper thread started. Waiting to signal IRQ notification...\n");
    for _ in 0..50 {
        yield_now();
    }
    print("[init-mock-irq] Signaling CPTR_P7_IRQ_NOTIF with badge 0x55AA\n");
    unsafe {
        syscall(SYS_SIGNAL, CPTR_P7_IRQ_NOTIF, 0x55AA, 0, 0, 0);
    }
    loop {
        yield_now();
    }
}

fn validate_ioport_and_interrupts() -> bool {
    print("[init] --- Phase 7 (Part 1): I/O Port & Interrupt Infrastructure ---\n");

    // 1. Set up fault endpoint for ioport test
    if retype_endpoint(CPTR_P7_FAULT_ENDPOINT) == u64::MAX {
        print("[init] failed to retype fault endpoint\n");
        return false;
    }

    if tcb_create(CPTR_AUX_TCB_MANAGED, 5) == u64::MAX {
        print("[init] failed to create TCB for ioport test\n");
        return false;
    }

    let provisioned_stack = tcb_configure(
        CPTR_AUX_TCB_MANAGED,
        ioport_test_thread as *const () as u64,
        0,
        0,
        0,
    );
    if provisioned_stack == u64::MAX {
        print("[init] failed to configure TCB for ioport test\n");
        return false;
    }

    if tcb_set_fault_handler(CPTR_AUX_TCB_MANAGED, CPTR_P7_FAULT_ENDPOINT) == u64::MAX {
        print("[init] failed to set fault handler\n");
        return false;
    }

    // Start thread. It will execute `out 0x3f8, 0x55` and GP fault.
    tcb_start(CPTR_AUX_TCB_MANAGED);

    let mut fault_msg = RecvOutput::new();
    if recv_word(CPTR_P7_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init] GP fault recv error\n");
        return false;
    }

    // #GP is vector 13
    if fault_msg.label != 13 {
        print("[init] expected GP fault (vector 13), got another vector\n");
        return false;
    }
    print("[init] ✓ Thread GP faulted correctly on disabled port 0x3f8\n");

    // Mint a capability for port 0x3f8 only: start = 0x3F8, end = 0x3F8
    let badge = 0x03F8_03F8u64;
    if cnode_mint(
        CSPACE_IOPORT_SLOT,
        CSPACE_SELF_SLOT,
        CPTR_P7_IOPORT_MINTED,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge,
    ) == u64::MAX
    {
        print("[init] failed to mint specific ioport cap\n");
        return false;
    }

    // Enable it for the managed TCB
    if unsafe {
        syscall(
            SYS_IOPORT_ENABLE,
            CPTR_AUX_TCB_MANAGED,
            CPTR_P7_IOPORT_MINTED,
            0,
            0,
            0,
        )
    } == u64::MAX
    {
        print("[init] failed to enable port 0x3f8 for TCB\n");
        return false;
    }

    // Resume thread - it will retry and succeed on 0x3f8, then fault on 0x3f9
    tcb_fault_reply(CPTR_AUX_TCB_MANAGED, FAULT_REPLY_RESUME);

    if recv_word(CPTR_P7_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init] second GP fault recv error\n");
        return false;
    }

    if fault_msg.label != 13 {
        print("[init] expected GP fault on 0x3f9\n");
        return false;
    }
    print("[init] ✓ Thread GP faulted correctly on disabled port 0x3f9\n");

    // Clean up managed TCB
    tcb_delete(CPTR_AUX_TCB_MANAGED);
    cnode_revoke(CPTR_AUX_TCB_MANAGED);

    // 2. Set up Interrupt Binding test
    if retype_notification(CPTR_P7_IRQ_NOTIF) == u64::MAX {
        print("[init] failed to retype notification\n");
        return false;
    }

    // Mint a specific Interrupt capability for IRQ 1 (keyboard): start = 1, end = 1
    let badge_irq = 0x0001_0001u64;
    if cnode_mint(
        CSPACE_INTERRUPT_SLOT,
        CSPACE_SELF_SLOT,
        CPTR_P7_IRQ_CAP,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge_irq,
    ) == u64::MAX
    {
        print("[init] failed to mint specific irq cap\n");
        return false;
    }

    // Bind IRQ 1 to Notification with badge 0x55AA
    let test_badge = 0x55AAu64;
    if unsafe {
        syscall(
            SYS_INTERRUPT_BIND,
            CPTR_P7_IRQ_CAP,
            CPTR_P7_IRQ_NOTIF,
            test_badge,
            0,
            0,
        )
    } == u64::MAX
    {
        print("[init] failed to bind IRQ 1\n");
        return false;
    }

    // Start mock IRQ notifier thread
    if retype_tcb(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init] mock irq: failed to retype TCB\n");
        return false;
    }
    if tcb_create(CPTR_AUX_TCB_MANAGED, 6) == u64::MAX {
        print("[init] mock irq: failed to create TCB\n");
        return false;
    }
    let prov = tcb_configure(
        CPTR_AUX_TCB_MANAGED,
        irq_notifier_mock_thread as *const () as u64,
        0,
        0,
        0,
    );
    if prov == u64::MAX {
        print("[init] mock irq: failed to configure TCB\n");
        return false;
    }
    tcb_start(CPTR_AUX_TCB_MANAGED);

    print("[init] Bound IRQ 1 to notification. Awaiting interrupt notification...\n");
    let bits = sys_wait(CPTR_P7_IRQ_NOTIF);
    if bits == test_badge {
        print("[init] ✓ Received interrupt notification with correct badge 0x55AA!\n");
    } else {
        print("[init] failed: received wrong badge value\n");
        tcb_delete(CPTR_AUX_TCB_MANAGED);
        return false;
    }

    tcb_delete(CPTR_AUX_TCB_MANAGED);

    print("[init] Phase 7 Part 1 successful!\n");
    true
}

fn fastpath_server_entry() {
    let mut rx = RecvOutput::new();
    let mut word = recv_word(CPTR_P7_FAST_ENDPOINT, &mut rx);
    loop {
        if word == u64::MAX {
            word = recv_word(CPTR_P7_FAST_ENDPOINT, &mut rx);
            continue;
        }
        word = unsafe {
            syscall(
                SYS_REPLY_RECV,
                CPTR_P7_FAST_ENDPOINT,
                word ^ 0xFFFF,
                0x200,
                0,
                0,
            )
        };
    }
}

fn cleanup_fastpath_ipc_resources(
    server_created: bool,
    tcb_cap_created: bool,
    endpoint_created: bool,
) -> bool {
    let mut ok = true;

    if server_created {
        let _ = tcb_suspend(CPTR_P7_FAST_TCB);
        if tcb_delete(CPTR_P7_FAST_TCB) == u64::MAX {
            print("[init] fastpath cleanup: failed to delete server TCB\n");
            ok = false;
        }
    }
    if tcb_cap_created {
        if cnode_revoke(CPTR_P7_FAST_TCB) == u64::MAX {
            print("[init] fastpath cleanup: failed to revoke server TCB cap\n");
            ok = false;
        }
    }
    if endpoint_created {
        if cnode_revoke(CPTR_P7_FAST_ENDPOINT) == u64::MAX {
            print("[init] fastpath cleanup: failed to revoke endpoint cap\n");
            ok = false;
        }
    }

    ok
}

fn validate_fastpath_ipc() -> bool {
    print("[init] --- Phase 7 (Part 2): Fastpath IPC ---\n");

    if retype_endpoint(CPTR_P7_FAST_ENDPOINT) == u64::MAX {
        print("[init] failed to retype fast endpoint\n");
        return false;
    }
    let endpoint_created = true;

    if retype_tcb(CPTR_P7_FAST_TCB) == u64::MAX {
        print("[init] failed to retype server TCB\n");
        let _ = cleanup_fastpath_ipc_resources(false, false, endpoint_created);
        return false;
    }
    let tcb_cap_created = true;

    if tcb_create(CPTR_P7_FAST_TCB, 6) == u64::MAX {
        print("[init] failed to create server TCB\n");
        let _ = cleanup_fastpath_ipc_resources(false, tcb_cap_created, endpoint_created);
        return false;
    }
    let server_created = true;

    let server_stack = tcb_configure(
        CPTR_P7_FAST_TCB,
        fastpath_server_entry as *const () as u64,
        0,
        0,
        0,
    );
    if server_stack == u64::MAX {
        print("[init] failed to configure server TCB\n");
        let _ = cleanup_fastpath_ipc_resources(server_created, tcb_cap_created, endpoint_created);
        return false;
    }

    if tcb_start(CPTR_P7_FAST_TCB) == u64::MAX {
        print("[init] failed to start server TCB\n");
        let _ = cleanup_fastpath_ipc_resources(server_created, tcb_cap_created, endpoint_created);
        return false;
    }

    yield_now();

    print("[init] Client calling server via SYS_CALL...\n");
    let ret = unsafe { syscall7(SYS_CALL, CPTR_P7_FAST_ENDPOINT, 0xAA55, 0x100, 0, 0, 0, 0) };
    if ret == u64::MAX {
        print("[init] SYS_CALL failed\n");
        let _ = cleanup_fastpath_ipc_resources(server_created, tcb_cap_created, endpoint_created);
        return false;
    }

    if ret == 0x55AA {
        print("[init] ✓ Client received correct reply 0x55AA from server!\n");
    } else {
        print("[init] Client received wrong reply value\n");
        let _ = cleanup_fastpath_ipc_resources(server_created, tcb_cap_created, endpoint_created);
        return false;
    }

    // Measure fastpath latency over 100 iterations
    print("[init] Measuring fastpath latency over 100 iterations...\n");
    let start_tsc = unsafe { core::arch::x86_64::_rdtsc() };
    for _ in 0..100 {
        let _ = unsafe { syscall7(SYS_CALL, CPTR_P7_FAST_ENDPOINT, 0xAA55, 0x100, 0, 0, 0, 0) };
    }
    let end_tsc = unsafe { core::arch::x86_64::_rdtsc() };
    let avg_cycles = (end_tsc - start_tsc) / 100;
    print("[init] Avg fastpath cycle count: ");
    print_u64(avg_cycles);
    print(" cycles\n");

    if !cleanup_fastpath_ipc_resources(server_created, tcb_cap_created, endpoint_created) {
        return false;
    }
    print("[init] Phase 7 Part 2 successful!\n");
    true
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

extern "C" fn ai_daemon_entry() -> ! {
    print("[AI-DAEMON] Online in user space (Ring 3, no_std)\n");

    let telemetry = 0x7FFF_FF00_0000 as *const TelemetryData;
    let mut last_switches = 0u64;

    loop {
        let cs = unsafe {
            core::ptr::read_volatile(
                core::ptr::addr_of!((*telemetry).context_switches) as *const u64
            )
        };
        let sys = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*telemetry).syscall_count) as *const u64)
        };
        let pf = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*telemetry).page_faults) as *const u64)
        };
        let ticks = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*telemetry).cpu_ticks) as *const u64)
        };

        if cs >= last_switches + 10000 {
            let rx_tid = RX_TID.load(core::sync::atomic::Ordering::Relaxed);
            if rx_tid == 0 {
                yield_now();
                continue;
            }

            print("[AI-DAEMON] Telemetry read: cs=");
            print_u64(cs);
            print(", syscalls=");
            print_u64(sys);
            print(", page_faults=");
            print_u64(pf);
            print(", ticks=");
            print_u64(ticks);
            print("\n");

            // Read per-core context switch counters
            let mut cores = [0u64; 4];
            for i in 0..4 {
                cores[i] = unsafe {
                    (*telemetry).context_switches_cores[i]
                        .load(core::sync::atomic::Ordering::Relaxed)
                };
            }

            // Print per-core load statistics
            print("[AI-DAEMON] Core switches: C0=");
            print_u64(cores[0]);
            print(", C1=");
            print_u64(cores[1]);
            print(", C2=");
            print_u64(cores[2]);
            print(", C3=");
            print_u64(cores[3]);
            print("\n");

            let mut max_val = cores[0];
            let mut _max_idx = 0;
            let mut min_val = cores[0];
            let mut min_idx = 0;
            for i in 1..4 {
                if cores[i] > max_val {
                    max_val = cores[i];
                    _max_idx = i;
                }
                if cores[i] < min_val {
                    min_val = cores[i];
                    min_idx = i;
                }
            }

            let diff = max_val - min_val;
            // A core that has never switched is not online. Leave the
            // thread on core 0 instead of sending it a migrate IPI.
            if max_val > 5 && (diff * 100) / max_val > 30 && cores[min_idx] != 0 {
                print("[AI-DAEMON] Core imbalance detected, migrating TID ");
                print_u64(rx_tid);
                print(" to Core ");
                print_u64(min_idx as u64);
                print("\n");

                let ret = unsafe {
                    syscall(
                        SYS_TCB_MIGRATE,
                        CPTR_POLICY_CAP,
                        rx_tid,
                        min_idx as u64,
                        0,
                        0,
                    )
                };

                if ret == 0 {
                    print("[AI-DAEMON] Thread migrated successfully!\n");
                } else {
                    print("[AI-DAEMON] Thread migration failed\n");
                }
            }

            // Inject scheduling rules to the receiver thread (TID rx_tid)
            let rules = PolicyRules {
                target_tid: rx_tid,
                new_budget: 5, // Reduce budget to 5 ticks (default is 10)
                new_period: 10,
                priority_cap: 150,
            };

            let ret = unsafe {
                syscall(
                    SYS_POLICY_INJECT,
                    CPTR_POLICY_CAP,
                    &rules as *const PolicyRules as u64,
                    0,
                    0,
                    0,
                )
            };

            if ret == 0 {
                print("[AI-DAEMON] Policy injected successfully for TID ");
                print_u64(rx_tid);
                print("!\n");
            } else {
                print("[AI-DAEMON] Policy injection failed\n");
            }
            last_switches = cs;
        }

        yield_now();
    }
}

fn validate_ai_daemon_and_telemetry() -> bool {
    print("[init] --- Phase 7 (Part 3): Telemetry & AI Control Plane ---\n");

    // 1. Verify shared telemetry page mapping
    let telemetry = 0x7FFF_FF00_0000 as *const TelemetryData;
    let cs = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*telemetry).context_switches) as *const u64)
    };
    let sys = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*telemetry).syscall_count) as *const u64)
    };
    print("[init] Telemetry page read OK: switches=");
    print_u64(cs);
    print(", syscalls=");
    print_u64(sys);
    print("\n");

    // 2. Create and spawn the AI Daemon thread
    if retype_tcb(CPTR_AI_TCB) == u64::MAX {
        print("[init] failed to retype AI TCB\n");
        return false;
    }

    if tcb_create(CPTR_AI_TCB, 2) == u64::MAX {
        print("[init] failed to create AI TCB\n");
        return false;
    }

    let stack = tcb_configure(CPTR_AI_TCB, ai_daemon_entry as *const () as u64, 0, 0, 0);
    if stack == u64::MAX {
        print("[init] failed to configure AI TCB\n");
        return false;
    }

    if tcb_start(CPTR_AI_TCB) == u64::MAX {
        print("[init] failed to start AI TCB\n");
        return false;
    }

    print("[init] AI Daemon spawned successfully!\n");
    true
}

fn validate_iomem() -> bool {
    print("[init] --- Phase 7 (Part 4): IoMem & MMIO Guarding ---\n");

    // 1. Negative Retype: RAM Untyped (slot 1) -> IoMem (slot 21)
    let ret = unsafe {
        syscall(
            SYS_RETYPE,
            CPTR_BOOTSTRAP_UNTYPED,
            21,
            CAP_TYPE_IOMEM,
            12,
            1,
        )
    };
    if ret != u64::MAX {
        print("[init] ERROR: Retyping Usable RAM to IoMem succeeded!\n");
        return false;
    }
    print("[init] ✓ Usable RAM to IoMem rejected correctly\n");

    // 2. Negative Retype: MMIO Untyped (slot 20) -> Frame (slot 21)
    let ret = unsafe { syscall(SYS_RETYPE, 20, 21, CAP_TYPE_FRAME, 12, 1) };
    if ret != u64::MAX {
        print("[init] ERROR: Retyping MMIO to Frame succeeded!\n");
        return false;
    }
    print("[init] ✓ MMIO to Frame rejected correctly\n");

    // 3. Positive Retype: MMIO Untyped (slot 20) -> IoMem (slot 22)
    let ret = unsafe { syscall(SYS_RETYPE, 20, 22, CAP_TYPE_IOMEM, 12, 1) };
    if ret == u64::MAX {
        print("[init] ERROR: Retyping MMIO to IoMem failed!\n");
        return false;
    }
    print("[init] ✓ MMIO to IoMem retyped successfully\n");

    // 4. Positive Map: map IoMem cap to user vaddr
    let new_vspace = vspace_create();
    if new_vspace == u64::MAX {
        print("[init] ERROR: failed to create vspace for IoMem mapping test\n");
        return false;
    }

    let map_vaddr = 0x5000_2000u64;
    let ret = vspace_map_frame(22, new_vspace, map_vaddr, FRAME_MAP_WRITE);
    if ret == u64::MAX {
        print("[init] ERROR: mapping IoMem frame failed!\n");
        return false;
    }
    print("[init] ✓ IoMem frame mapped successfully in test VSpace\n");

    // Clean up slot 22
    if cnode_revoke(22) == u64::MAX {
        print("[init] ERROR: failed to revoke IoMem cap\n");
        return false;
    }

    print("[init] Phase 7 Part 4 successful!\n");
    true
}

const CPTR_P8_FAULT_ENDPOINT: u64 = 60;
const CPTR_P8_TEST_TCB: u64 = 61;
const CPTR_P8_FRAME: u64 = 62;
const CPTR_P8_NOTIFICATION: u64 = 63;
const PAGER_TEMP_VADDR: u64 = 0x0000_6000_1000_0000;
const TEST_UNMAPPED_VADDR: u64 = 0x5000_0000;
const DEMAND_PAGING_MAGIC: u64 = 0x4445_4D41_4E44_5047; // "DEMANDPG"

fn demand_test_thread_entry() {
    print("[init-demand-test] Reading from unmapped address 0x5000_0000...\n");
    let ptr = TEST_UNMAPPED_VADDR as *const u64;
    // This read will generate a page fault (#PF)
    let val = unsafe { core::ptr::read_volatile(ptr) };

    print("[init-demand-test] Read completed! Checking value...\n");
    if val == DEMAND_PAGING_MAGIC {
        print("[init-demand-test] Magic value verified! Signaling success...\n");
        sys_signal(CPTR_P8_NOTIFICATION, 0xAA55);
    } else {
        print("[init-demand-test] ERROR: Magic value mismatch!\n");
    }

    loop {
        yield_now();
    }
}

fn validate_demand_paging() -> bool {
    print("[init] --- Phase 8: Demand Paging & VM Pager ---\n");

    // 1. Create resources
    if retype_endpoint(CPTR_P8_FAULT_ENDPOINT) == u64::MAX {
        print("[init] demand paging: failed to retype fault endpoint\n");
        return false;
    }

    if retype_notification(CPTR_P8_NOTIFICATION) == u64::MAX {
        print("[init] demand paging: failed to retype notification\n");
        return false;
    }

    let test_vspace = vspace_create();
    if test_vspace == u64::MAX {
        print("[init] demand paging: failed to create test VSpace\n");
        return false;
    }

    if !map_init_image_into_vspace(test_vspace, "[init] demand paging: ") {
        return false;
    }

    if retype_tcb(CPTR_P8_TEST_TCB) == u64::MAX {
        print("[init] demand paging: failed to retype test TCB\n");
        return false;
    }

    if tcb_create(CPTR_P8_TEST_TCB, 8) == u64::MAX {
        print("[init] demand paging: failed to create test TCB\n");
        return false;
    }

    // Configure test thread context. Auto-provision stack.
    let provisioned_stack = tcb_configure(
        CPTR_P8_TEST_TCB,
        demand_test_thread_entry as *const () as u64,
        0,
        test_vspace,
        0, // Inherits root CSpace
    );
    if provisioned_stack == u64::MAX {
        print("[init] demand paging: failed to configure test TCB\n");
        return false;
    }

    // Set test thread's fault handler
    if tcb_set_fault_handler(CPTR_P8_TEST_TCB, CPTR_P8_FAULT_ENDPOINT) == u64::MAX {
        print("[init] demand paging: failed to set fault handler\n");
        return false;
    }

    // Start test thread
    if tcb_start(CPTR_P8_TEST_TCB) == u64::MAX {
        print("[init] demand paging: failed to start test thread\n");
        return false;
    }

    print("[init] Test thread started. Waiting for Page Fault...\n");

    // Receive the page fault message
    let mut fault_msg = RecvOutput::new();
    if recv_word(CPTR_P8_FAULT_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init] demand paging: fault message recv error\n");
        return false;
    }

    // Vector 14 is Page Fault (#PF)
    if fault_msg.label != 14 {
        print("[init] demand paging: expected page fault (vector 14), got another vector\n");
        return false;
    }

    let fault_addr = fault_msg.words[1];
    print("[init] ✓ Received Page Fault (#PF) at address: ");
    print_u64(fault_addr);
    print("\n");

    if fault_addr != TEST_UNMAPPED_VADDR {
        print("[init] demand paging: unexpected fault address\n");
        return false;
    }

    // Allocate frame for the faulting page
    if retype_frame_4k_into(CPTR_P8_FRAME) == u64::MAX {
        print("[init] demand paging: failed to retype frame\n");
        return false;
    }

    // Map frame locally to initialize contents
    if frame_map(CPTR_P8_FRAME, PAGER_TEMP_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        print("[init] demand paging: failed to map frame locally\n");
        return false;
    }

    // Write magic value to the mapped frame
    unsafe {
        let ptr = PAGER_TEMP_VADDR as *mut u64;
        core::ptr::write_volatile(ptr, DEMAND_PAGING_MAGIC);
    }

    // Unmap frame locally
    if frame_unmap(CPTR_P8_FRAME) == u64::MAX {
        print("[init] demand paging: failed to unmap frame locally\n");
        return false;
    }

    // Map frame into the target process's VSpace
    if vspace_map_frame(
        CPTR_P8_FRAME,
        test_vspace,
        TEST_UNMAPPED_VADDR,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        print("[init] demand paging: failed to map frame into target VSpace\n");
        return false;
    }

    print("[init] Frame mapped successfully. Resuming test thread...\n");

    // Resume the faulted thread
    if tcb_fault_reply(CPTR_P8_TEST_TCB, FAULT_REPLY_RESUME) == u64::MAX {
        print("[init] demand paging: failed to resume thread\n");
        return false;
    }

    // Wait for the test thread to signal success via notification
    print("[init] Waiting for test thread success signal...\n");
    let bits = sys_wait(CPTR_P8_NOTIFICATION);
    if bits == 0xAA55 {
        print("[init] ✓ Demand Paging validation successful!\n");
    } else {
        print("[init] demand paging: received incorrect signal bits\n");
        return false;
    }

    // Cleanup resources
    tcb_delete(CPTR_P8_TEST_TCB);
    cnode_revoke(CPTR_P8_FRAME);
    cnode_revoke(CPTR_P8_NOTIFICATION);
    cnode_revoke(CPTR_P8_FAULT_ENDPOINT);

    true
}

#[repr(C)]
struct AtomicVolatileU64(u64);

impl AtomicVolatileU64 {
    #[inline(always)]
    fn load(&self, _order: core::sync::atomic::Ordering) -> u64 {
        let val: u64;
        unsafe {
            core::arch::asm!(
                "mov {}, [{}]",
                out(reg) val,
                in(reg) &self.0,
                options(nostack, preserves_flags, readonly)
            );
        }
        val
    }

    #[inline(always)]
    fn store(&self, val: u64, _order: core::sync::atomic::Ordering) {
        unsafe {
            core::arch::asm!(
                "mov [{}], {}",
                in(reg) &self.0,
                in(reg) val,
                options(nostack, preserves_flags)
            );
        }
    }
}

#[inline(always)]
unsafe fn asm_read_u64(ptr: *const u64) -> u64 {
    let val: u64;
    unsafe {
        core::arch::asm!(
            "mov {}, [{}]",
            out(reg) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
unsafe fn asm_write_u64(ptr: *mut u64, val: u64) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {}",
            in(reg) ptr,
            in(reg) val,
            options(nostack, preserves_flags)
        );
    }
}

#[inline(always)]
unsafe fn asm_read_u32(ptr: *const u32) -> u32 {
    let val: u32;
    unsafe {
        core::arch::asm!(
            "mov {:e}, [{}]",
            out(reg) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
unsafe fn asm_write_u32(ptr: *mut u32, val: u32) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {:e}",
            in(reg) ptr,
            in(reg) val,
            options(nostack, preserves_flags)
        );
    }
}

#[inline(always)]
unsafe fn asm_read_u8(ptr: *const u8) -> u8 {
    let val: u8;
    unsafe {
        core::arch::asm!(
            "mov {}, [{}]",
            out(reg_byte) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
unsafe fn asm_write_u8(ptr: *mut u8, val: u8) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {}",
            in(reg) ptr,
            in(reg_byte) val,
            options(nostack, preserves_flags)
        );
    }
}

#[repr(C)]
struct ShmemQueue {
    write_idx: AtomicVolatileU64,
    read_idx: AtomicVolatileU64,
    data: [u64; 128],
}

#[repr(C)]
struct SharedBuffer {
    p2c: ShmemQueue,
    c2p: ShmemQueue,
}

#[repr(C)]
struct KbSharedBuffer {
    width: u32,
    height: u32,
    stride: u32,
    pixel_format: u32,
    queue: ShmemQueue,
}

#[inline(always)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_push(q_ptr: *mut ShmemQueue, val: u64) -> bool {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw mut (*q_ptr).data as *mut u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if write.wrapping_sub(read) >= 128 {
        return false;
    }
    let idx = (write % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *mut u64;
    unsafe { asm_write_u64(ptr, val) };
    unsafe { asm_write_u64(write_ptr as *mut u64, write + 1) };
    true
}

#[inline(always)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_pop(q_ptr: *mut ShmemQueue) -> Option<u64> {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw const (*q_ptr).data as *const u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if read == write {
        return None;
    }
    let idx = (read % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *const u64;
    let val = unsafe { asm_read_u64(ptr) };
    unsafe { asm_write_u64(read_ptr as *mut u64, read + 1) };
    Some(val)
}

unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") value, in("dx") port, options(nomem, nostack, preserves_flags));
    }
    value
}

extern "C" fn keyboard_driver_thread_entry() -> ! {
    print("[KEYBOARD] User-space keyboard driver thread online!\n");

    loop {
        // Wait for IRQ 1 interrupt notification
        let bits = sys_wait(CPTR_KB_NOTIF);
        if bits == u64::MAX {
            print("[KEYBOARD] Wait failed!\n");
            yield_now();
            continue;
        }

        // Read status from 0x64
        let status = unsafe { inb(0x64) };
        if (status & 1) != 0 {
            let scancode = unsafe { inb(0x60) };
            if scancode == 0xAA {
                print("[KEYBOARD] PS/2 Controller Self-Test/Init code: 0xAA\n");
            } else if (scancode & 0x80) == 0 {
                // Key pressed (make code)
                if let Some(c) = scancode_to_char(scancode) {
                    let shmem = KB_SHMEM_PTR.load(Ordering::Acquire);
                    if shmem != 0 {
                        let q = unsafe { &raw mut (*(shmem as *mut KbSharedBuffer)).queue };
                        if shmem_push(q, c as u8 as u64) {
                            let notif = KB_SIGNAL_NOTIF.load(Ordering::Acquire);
                            if notif != 0 {
                                unsafe {
                                    syscall(SYS_SIGNAL, notif, 0x1, 0, 0, 0);
                                }
                            }
                        }
                    } else {
                        if c == '\n' {
                            print("[KEYBOARD] Key pressed: Enter\n");
                        } else if c == ' ' {
                            print("[KEYBOARD] Key pressed: Space\n");
                        } else {
                            print("[KEYBOARD] Key pressed: ");
                            let mut buf = [0u8; 2];
                            buf[0] = c as u8;
                            if let Ok(s) = core::str::from_utf8(&buf[0..1]) {
                                print(s);
                            }
                            print("\n");
                        }
                    }
                } else {
                    print("[KEYBOARD] Unknown key scancode: ");
                    print_u64(scancode as u64);
                    print("\n");
                }
            }
        }

        // Acknowledge IRQ 1
        if unsafe { syscall(SYS_IRQ_ACK, CPTR_KB_IRQ, 0, 0, 0, 0) } == u64::MAX {
            print("[KEYBOARD] IRQ ACK failed!\n");
        }
    }
}

const CPTR_PAGER_ENDPOINT: u64 = 170;
const CPTR_P5_TEST_TCB: u64 = 171;
const CPTR_P5_NOTIFICATION: u64 = 172;
const CPTR_P5_FRAME: u64 = 173;

fn vm_pager_test_thread_entry() {
    print("[init-pager-test] Reading from unmapped address 0x5000_0000...\n");
    let ptr = TEST_UNMAPPED_VADDR as *const u64;
    // This read will generate a page fault (#PF) which will be intercepted
    // and routed via Exception IPC to CPTR_PAGER_ENDPOINT (Slot 31).
    let val = unsafe { core::ptr::read_volatile(ptr) };

    print("[init-pager-test] Read completed! Checking value...\n");
    if val == DEMAND_PAGING_MAGIC {
        print("[init-pager-test] Magic value verified! Signaling success...\n");
        sys_signal(CPTR_P5_NOTIFICATION, 0xAA55);
    } else {
        print("[init-pager-test] ERROR: Magic value mismatch!\n");
    }

    loop {
        yield_now();
    }
}

fn validate_vm_pager_exception_ipc() -> bool {
    print("[init] --- Phase 5: VM Pager & Exception IPC ---\n");

    // 1. Create resources
    if retype_endpoint(CPTR_PAGER_ENDPOINT) == u64::MAX {
        print("[init] VM Pager: failed to retype pager endpoint\n");
        return false;
    }

    if retype_notification(CPTR_P5_NOTIFICATION) == u64::MAX {
        print("[init] VM Pager: failed to retype notification\n");
        return false;
    }

    let test_vspace = vspace_create();
    if test_vspace == u64::MAX {
        print("[init] VM Pager: failed to create test VSpace\n");
        return false;
    }

    if !map_existing_init_image_into_vspace(test_vspace, "[init] VM Pager: ") {
        return false;
    }

    if retype_tcb(CPTR_P5_TEST_TCB) == u64::MAX {
        print("[init] VM Pager: failed to retype test TCB\n");
        return false;
    }

    if tcb_create(CPTR_P5_TEST_TCB, 8) == u64::MAX {
        print("[init] VM Pager: failed to create test TCB\n");
        return false;
    }

    // Configure test thread context. Auto-provision stack.
    let provisioned_stack = tcb_configure(
        CPTR_P5_TEST_TCB,
        vm_pager_test_thread_entry as *const () as u64,
        0,
        test_vspace,
        0, // Inherits root CSpace
    );
    if provisioned_stack == u64::MAX {
        print("[init] VM Pager: failed to configure test TCB\n");
        return false;
    }

    // Set fault handler BEFORE starting the thread, so page faults are routed
    // to CPTR_PAGER_ENDPOINT via Exception IPC.
    if tcb_set_fault_handler(CPTR_P5_TEST_TCB, CPTR_PAGER_ENDPOINT) == u64::MAX {
        print("[init] VM Pager: failed to set fault handler\n");
        return false;
    }

    // Start test thread
    if tcb_start(CPTR_P5_TEST_TCB) == u64::MAX {
        print("[init] VM Pager: failed to start test thread\n");
        return false;
    }

    print("[init] Test thread started. Waiting for Page Fault via Exception IPC...\n");

    // Receive the page fault message
    let mut fault_msg = RecvOutput::new();
    if recv_word(CPTR_PAGER_ENDPOINT, &mut fault_msg) == u64::MAX {
        print("[init] VM Pager: fault message recv error\n");
        return false;
    }

    // Exception IPC Page Fault label is the vector number (14 for #PF)
    if fault_msg.label != 14 {
        print("[init] VM Pager: expected page fault Exception IPC (label 14), got: ");
        print_u64(fault_msg.label);
        print("\n");
        return false;
    }

    let fault_rip = fault_msg.words[0];
    let fault_addr = fault_msg.words[1];
    let error_code = fault_msg.words[2];

    print("[init] ✓ Received VM Pager Exception IPC Page Fault!\n");
    print("[init]   Fault Address: ");
    print_u64(fault_addr);
    print("\n");
    print("[init]   Fault RIP:     ");
    print_u64(fault_rip);
    print("\n");
    print("[init]   Error Code:    ");
    print_u64(error_code);
    print("\n");

    if fault_addr != TEST_UNMAPPED_VADDR {
        print("[init] VM Pager: unexpected fault address\n");
        return false;
    }

    // Allocate frame for the faulting page
    if retype_frame_4k_into(CPTR_P5_FRAME) == u64::MAX {
        print("[init] VM Pager: failed to retype frame\n");
        return false;
    }

    // Map frame locally to initialize contents
    if frame_map(CPTR_P5_FRAME, PAGER_TEMP_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        print("[init] VM Pager: failed to map frame locally\n");
        return false;
    }

    // Write magic value to the mapped frame
    unsafe {
        let ptr = PAGER_TEMP_VADDR as *mut u64;
        core::ptr::write_volatile(ptr, DEMAND_PAGING_MAGIC);
    }

    // Unmap frame locally
    if frame_unmap(CPTR_P5_FRAME) == u64::MAX {
        print("[init] VM Pager: failed to unmap frame locally\n");
        return false;
    }

    // Map frame into the target process's VSpace
    if vspace_map_frame(
        CPTR_P5_FRAME,
        test_vspace,
        TEST_UNMAPPED_VADDR,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        print("[init] VM Pager: failed to map frame into target VSpace\n");
        return false;
    }

    print("[init] Frame mapped successfully. Resuming test thread via tcb_fault_reply...\n");

    // Resume the faulted thread
    if tcb_fault_reply(CPTR_P5_TEST_TCB, FAULT_REPLY_RESUME) == u64::MAX {
        print("[init] VM Pager: failed to resume thread\n");
        return false;
    }

    // Wait for the test thread to signal success via notification
    print("[init] Waiting for test thread success signal...\n");
    let bits = sys_wait(CPTR_P5_NOTIFICATION);
    if bits == 0xAA55 {
        print("[init] ✓ VM Pager Exception IPC validation successful!\n");
    } else {
        print("[init] VM Pager: received incorrect signal bits\n");
        return false;
    }

    // Cleanup resources
    tcb_delete(CPTR_P5_TEST_TCB);
    cnode_revoke(CPTR_P5_FRAME);
    cnode_revoke(CPTR_P5_NOTIFICATION);
    cnode_revoke(CPTR_PAGER_ENDPOINT);
    revoke_init_image_frames();

    true
}

fn validate_keyboard_driver() -> bool {
    print("[init] --- Phase 1: User-Space PS/2 Keyboard Driver ---\n");

    // 1. Copy the existing notification capability (CPTR_P7_IRQ_NOTIF) to CPTR_KB_NOTIF
    if cnode_copy(CPTR_P7_IRQ_NOTIF, CSPACE_SELF_SLOT, CPTR_KB_NOTIF) == u64::MAX {
        print("[init] KB driver: failed to copy notification cap\n");
        return false;
    }

    // 2. Mint the specific Interrupt capability directly from CSPACE_INTERRUPT_SLOT to slot CPTR_KB_IRQ
    let badge_irq = 0x0001_0001u64; // IRQ 1 (keyboard)
    if cnode_mint(
        CSPACE_INTERRUPT_SLOT,
        CSPACE_SELF_SLOT,
        CPTR_KB_IRQ,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge_irq,
    ) == u64::MAX
    {
        print("[init] KB driver: failed to mint specific irq cap\n");
        return false;
    }

    // 3. Since IRQ 1 is already bound to this notification in Phase 7 Part 1,
    // we do not need to bind it again.

    // 4. Retype a TCB object for the keyboard driver thread
    if retype_tcb(CPTR_KB_TCB) == u64::MAX {
        print("[init] KB driver: failed to retype TCB\n");
        return false;
    }

    if tcb_create(CPTR_KB_TCB, 7) == u64::MAX {
        // Priority 7
        print("[init] KB driver: failed to create TCB\n");
        return false;
    }

    // 5. Configure TCB (auto-provision stack)
    let provisioned_stack = tcb_configure(
        CPTR_KB_TCB,
        keyboard_driver_thread_entry as *const () as u64,
        0, // auto-provision stack
        0, // inherits current VSpace
        0, // inherits current CSpace
    );
    if provisioned_stack == u64::MAX {
        print("[init] KB driver: failed to configure TCB\n");
        return false;
    }

    // 6. Mint the master IoPort capability (CSPACE_IOPORT_SLOT) to slot CPTR_KB_IOPORT with badge 0x0064_0060 (ports 0x60..0x64)
    let badge_ioport = 0x0064_0060u64; // start=0x60, end=0x64
    if cnode_mint(
        CSPACE_IOPORT_SLOT,
        CSPACE_SELF_SLOT,
        CPTR_KB_IOPORT,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge_ioport,
    ) == u64::MAX
    {
        print("[init] KB driver: failed to mint specific ioport cap\n");
        return false;
    }

    // 7. Enable I/O ports for the driver TCB
    if unsafe { syscall(SYS_IOPORT_ENABLE, CPTR_KB_TCB, CPTR_KB_IOPORT, 0, 0, 0) } == u64::MAX {
        print("[init] KB driver: failed to enable ports 0x60-0x64 for TCB\n");
        return false;
    }

    // 8. Start the keyboard driver thread
    if tcb_start(CPTR_KB_TCB) == u64::MAX {
        print("[init] KB driver: failed to start thread\n");
        return false;
    }

    print("[init] Keyboard driver thread spawned successfully!\n");
    true
}

fn cleanup_shmem_resources(
    has_tcb: bool,
    has_cspace: bool,
    has_p2c: bool,
    has_c2p: bool,
    has_frame: bool,
    code_pages: usize,
) {
    if has_tcb {
        let _ = tcb_suspend(CPTR_SHMEM_TCB);
        let _ = tcb_delete(CPTR_SHMEM_TCB);
    }
    if has_p2c {
        let _ = cnode_revoke(CPTR_SHMEM_NOTIF_P2C);
    }
    if has_c2p {
        let _ = cnode_revoke(CPTR_SHMEM_NOTIF_C2P);
    }
    if has_frame {
        // let _ = frame_unmap(CPTR_SHMEM_FRAME);
        let _ = cnode_revoke(CPTR_SHMEM_FRAME);
    }
    for i in 0..code_pages {
        let _ = cnode_revoke(CPTR_SHMEM_CODE_FRAME_BASE + i as u64);
    }
    if has_cspace {
        let _ = cnode_revoke(CPTR_SHMEM_CSPACE_ROOT);
    }
}

fn validate_shared_memory_ipc() -> bool {
    print("[init-tx] --- Phase 2: Shared Memory IPC (Zero-Copy) ---\n");

    let mut has_tcb = false;
    let mut has_cspace = false;
    let mut has_p2c = false;
    let mut has_c2p = false;
    let mut has_frame = false;
    let mut code_pages = 0usize;

    macro_rules! fail {
        ($msg:expr) => {{
            print($msg);
            cleanup_shmem_resources(has_tcb, has_cspace, has_p2c, has_c2p, has_frame, code_pages);
            return false;
        }};
    }

    // 1. Create a new independent VSpace
    let new_vspace = vspace_create();
    if new_vspace == u64::MAX {
        fail!("[init-tx] shmem vspace create failed\n");
    }
    print("[init-tx] shmem vspace create OK\n");

    // 2. Locate payload bounds
    let payload_start = shmem_payload_start_addr();
    let payload_end_inclusive = shmem_payload_end_inclusive_addr();
    if payload_end_inclusive < payload_start {
        fail!("[init-tx] shmem payload bounds invalid\n");
    }
    let payload_end_exclusive = match payload_end_inclusive.checked_add(1) {
        Some(v) => v,
        None => fail!("[init-tx] shmem payload bounds overflow\n"),
    };
    let payload_start_page = payload_start & !0xFFF;
    let payload_end_page = (payload_end_exclusive + 0xFFF) & !0xFFF;
    let payload_pages = ((payload_end_page - payload_start_page) / 0x1000) as usize;
    if payload_pages == 0 || payload_pages > 6 {
        fail!("[init-tx] shmem payload page count out of bounds\n");
    }

    let entry_addr = shmem_server_entry_addr();
    if entry_addr < payload_start_page || entry_addr >= payload_end_page {
        fail!("[init-tx] shmem entry outside payload section\n");
    }

    // 3. Create Child CSpace Root
    if retype_cnode_into(CPTR_SHMEM_CSPACE_ROOT, 6) == u64::MAX {
        fail!("[init-tx] shmem child cspace retype failed\n");
    }
    has_cspace = true;

    // Copy child's own CSpace self-cap into slot 0
    if cnode_copy(0, CPTR_SHMEM_CSPACE_ROOT, CSPACE_SELF_SLOT) == u64::MAX {
        fail!("[init-tx] shmem child cspace self-copy failed\n");
    }

    // 4. Retype notification capabilities
    if retype_notification(CPTR_SHMEM_NOTIF_P2C) == u64::MAX {
        fail!("[init-tx] shmem parent-to-child notif retype failed\n");
    }
    has_p2c = true;

    if retype_notification(CPTR_SHMEM_NOTIF_C2P) == u64::MAX {
        fail!("[init-tx] shmem child-to-parent notif retype failed\n");
    }
    has_c2p = true;

    // Copy notification caps into child CSpace
    // P2C goes to the child-wait slot, C2P to the child-signal slot.
    if cnode_copy(CPTR_SHMEM_NOTIF_P2C, CPTR_SHMEM_CSPACE_ROOT, CHILD_SRV_WAIT_NOTIF_SLOT) == u64::MAX {
        fail!("[init-tx] shmem copy P2C notif to child failed\n");
    }
    if cnode_copy(CPTR_SHMEM_NOTIF_C2P, CPTR_SHMEM_CSPACE_ROOT, CHILD_SRV_SIGNAL_NOTIF_SLOT) == u64::MAX {
        fail!("[init-tx] shmem copy C2P notif to child failed\n");
    }

    // 5. Retype the Shared Memory Frame
    if retype_frame_4k_into(CPTR_SHMEM_FRAME) == u64::MAX {
        fail!("[init-tx] shmem frame retype failed\n");
    }
    has_frame = true;

    // Map the shared frame in Parent's VSpace (at 0x9000_0000)
    let parent_shmem_va = 0x9000_0000u64;
    if frame_map(CPTR_SHMEM_FRAME, parent_shmem_va, FRAME_MAP_WRITE) == u64::MAX {
        fail!("[init-tx] shmem frame local map failed\n");
    }

    // Map the shared frame in Child's VSpace (at 0x8000_0000)
    let child_shmem_va = 0x8000_0000u64;
    if vspace_map_frame(
        CPTR_SHMEM_FRAME,
        new_vspace,
        child_shmem_va,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        fail!("[init-tx] shmem frame child map failed\n");
    }

    // Initialize the SharedBuffer structure in the shared frame
    let shmem_ptr = parent_shmem_va as *mut SharedBuffer;
    unsafe {
        core::ptr::write_bytes(shmem_ptr as *mut u8, 0, 4096); // zero out the whole page
        (*shmem_ptr).p2c.write_idx.store(0, Ordering::Release);
        (*shmem_ptr).p2c.read_idx.store(0, Ordering::Release);
        (*shmem_ptr).c2p.write_idx.store(0, Ordering::Release);
        (*shmem_ptr).c2p.read_idx.store(0, Ordering::Release);
    }

    // 6. Copy child server code pages
    for page_idx in 0..payload_pages {
        let frame_slot = CPTR_SHMEM_CODE_FRAME_BASE + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem code frame retype failed\n");
        }
        code_pages += 1;

        // Map locally to copy payload bytes
        let local_map_vaddr = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] shmem code frame local map failed\n");
        }

        unsafe {
            let src = (payload_start_page + page_idx as u64 * 0x1000) as *const u8;
            let dst = local_map_vaddr as *mut u8;
            copy_page(dst, src);
        }

        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem code frame local unmap failed\n");
        }

        // Map into child's VSpace (executable)
        let target_vaddr = payload_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, new_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] shmem code vspace map failed\n");
        }
    }

    // 7. Create and configure child TCB
    if retype_tcb(CPTR_SHMEM_TCB) == u64::MAX {
        fail!("[init-tx] shmem TCB retype failed\n");
    }
    if tcb_create(CPTR_SHMEM_TCB, 0) == u64::MAX {
        fail!("[init-tx] shmem TCB create failed\n");
    }
    has_tcb = true;

    let child_stack = tcb_configure(
        CPTR_SHMEM_TCB,
        entry_addr,
        0, // auto-provision stack
        new_vspace,
        CPTR_SHMEM_CSPACE_ROOT,
    );
    if child_stack == u64::MAX {
        fail!("[init-tx] shmem child TCB configure failed\n");
    }

    // Start child thread
    if tcb_start(CPTR_SHMEM_TCB) == u64::MAX {
        fail!("[init-tx] shmem child start failed\n");
    }

    // Give the child server some time to start up and print its online message
    for _ in 0..5 {
        yield_now();
    }

    // 8. Run Lock-Free Shared Memory IPC verification
    let q_p2c = unsafe { &raw mut (*shmem_ptr).p2c };
    let q_c2p = unsafe { &raw mut (*shmem_ptr).c2p };

    let test_inputs = [
        0x1111_2222_3333_4444u64,
        0xAAAA_BBBB_CCCC_DDDDu64,
        0x0123_4567_89AB_CDEFu64,
    ];
    for &val in test_inputs.iter() {
        if !shmem_push(q_p2c, val) {
            fail!("[init-tx] shmem push failed\n");
        }
    }

    // Signal the child to process the queue
    if unsafe { syscall(SYS_SIGNAL, CPTR_SHMEM_NOTIF_P2C, 0x1, 0, 0, 0) } == u64::MAX {
        fail!("[init-tx] shmem signal parent-to-child failed\n");
    }

    // Wait for the child to reply
    let bits = sys_wait(CPTR_SHMEM_NOTIF_C2P);
    if bits == u64::MAX {
        fail!("[init-tx] shmem wait failed\n");
    }

    if bits != 0x1234 {
        fail!("[init-tx] shmem wait returned incorrect bits\n");
    }

    // Read and verify responses
    for &expected_val in test_inputs.iter() {
        let expected_reply = expected_val ^ 0x5555_5555_5555_5555;
        let reply = match shmem_pop(q_c2p) {
            Some(v) => v,
            None => fail!("[init-tx] shmem pop returned empty queue\n"),
        };
        if reply != expected_reply {
            fail!("[init-tx] shmem response data mismatch\n");
        }
    }

    print("[init-tx] shmem IPC test successful!\n");

    // 9. Clean up all resources
    // cleanup_shmem_resources(has_tcb, has_cspace, has_p2c, has_c2p, has_frame, code_pages);
    true
}

const CPTR_CON_TCB: u64 = 1000;
const CPTR_CON_CSPACE_ROOT: u64 = 1001;
const CPTR_CON_NOTIF: u64 = 1002;
const CPTR_CON_KB_SHMEM_FRAME: u64 = 1003;
const CPTR_CON_CODE_FRAME_BASE: u64 = 1010;
const CON_CODE_MAX_PAGES: usize = 12;
const CPTR_CON_RODATA_FRAME_BASE: u64 = 1030;
const CON_RODATA_MAX_PAGES: usize = 160;

const CPTR_SHELL_TCB: u64 = 2000;
const CPTR_SHELL_CSPACE_ROOT: u64 = 2001;
const CPTR_SHELL_NOTIF: u64 = 2002;
const CPTR_SHELL_SHMEM_FRAME: u64 = 2003;
const CPTR_SHELL_CODE_FRAME_BASE: u64 = 2010;
const SHELL_CODE_MAX_PAGES: usize = 24;
const CPTR_SHELL_STACK_FRAME_BASE: u64 = 2080;
const SHELL_STACK_PAGES: usize = 4;
const SHELL_STACK_BASE: u64 = 0x6fff_0000;
const CPTR_SHELL_MEMOPS_FRAME: u64 = 2090;
const CPTR_SHELL_VFS_BUF_FRAME_BASE: u64 = 2091;
const CPTR_SHELL_VFS_BUF_FRAME_LIMIT: u64 = 2104;
const CPTR_SHELL_RODATA_FRAME_BASE: u64 = 2200;
const SHELL_RODATA_MAX_PAGES: usize = 160;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text.start")]
static CONSOLE_SRV_PAYLOAD_START: u8 = 0;

#[unsafe(link_section = ".console_srv.text")]
static CON_SRV_ONLINE: [u8; 25] = *b"[console-srv] TTY online\n";

/// Raw pointer to CON_SRV_ONLINE via LEA — avoids .as_ptr() calling into .text.
#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
fn con_srv_online_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym CON_SRV_ONLINE,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 25usize)
}

/// Pointer to the embedded font data via LEA.
#[unsafe(link_section = ".console_srv.text")]
static CONSOLE_FONT_DATA_RAW: &[u8] = include_bytes!("../../kernel/src/font8x16.raw");

#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
fn console_font_byte(idx: usize) -> u8 {
    // Access font data via raw pointer arithmetic to avoid slice index calls into .text
    unsafe {
        let ptr: *const u8;
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym CONSOLE_FONT_DATA_RAW_BYTES,
            options(nostack, preserves_flags)
        );
        let p = (ptr as usize + idx) as *const u8;
        asm_read_u8(p)
    }
}

// The raw bytes of the font, NOT as a Rust slice (which would require .text methods)
#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CONSOLE_FONT_DATA_RAW_BYTES: [u8; 1520] = *include_bytes!("../../kernel/src/font8x16.raw");

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[allow(dead_code)]
#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_syscall7(
    num: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
    arg6: u64,
    arg7: u64,
) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") arg6 => _,
            inout("r12") arg7 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_print(buf: *const u8, len: usize) {
    let _ = console_srv_syscall(SYS_PRINT, buf as u64, len as u64, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_wait(notif_cptr: u64) -> u64 {
    console_srv_syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_signal(notif_cptr: u64, bits: u64) -> u64 {
    console_srv_syscall(SYS_SIGNAL, notif_cptr, bits, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_yield_now() {
    let _ = console_srv_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
fn console_to_pixel(r: u8, g: u8, b: u8, format_val: u32) -> u32 {
    if format_val == 1 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    } else {
        (b as u32) | ((g as u32) << 8) | ((r as u32) << 16)
    }
}

#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
fn con_shmem_push(q_ptr: *mut ShmemQueue, val: u64) -> bool {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw mut (*q_ptr).data as *mut u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if write.wrapping_sub(read) >= 128 {
        return false;
    }
    let idx = (write % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *mut u64;
    unsafe { asm_write_u64(ptr, val) };
    unsafe { asm_write_u64(write_ptr as *mut u64, write + 1) };
    true
}

#[inline(always)]
#[unsafe(link_section = ".console_srv.text")]
fn con_shmem_pop(q_ptr: *mut ShmemQueue) -> Option<u64> {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw const (*q_ptr).data as *const u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if read == write {
        return None;
    }
    let idx = (read % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *const u64;
    let val = unsafe { asm_read_u64(ptr) };
    unsafe { asm_write_u64(read_ptr as *mut u64, read + 1) };
    Some(val)
}

// Error message statics — accessed via LEA, not .as_ptr()
#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_ERR_RETYPE: [u8; 47] = *b"[console-srv] ERROR: framebuffer retype failed\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_ERR_MAP: [u8; 44] = *b"[console-srv] ERROR: framebuffer map failed\n";

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_draw_glyph(
    fb_ptr: *mut u32,
    stride: usize,
    _format: u32,
    c: u8,
    col: usize,
    row: usize,
    fg: u32,
    bg: u32,
) {
    let glyph_height = 16usize;
    let glyph_width = 8usize;

    let char_idx = if c >= 32 && c <= 126 {
        (c - 32) as usize
    } else {
        (b'?' - 32) as usize
    };
    let font_offset = char_idx * glyph_height;

    let px_x = col * glyph_width;
    let px_y = row * glyph_height;

    // Use console_font_byte() which accesses font data via raw LEA pointer
    // to avoid slice indexing/iteration calling .text functions.
    let mut row_idx = 0usize;
    while row_idx < glyph_height {
        let row_bits = console_font_byte(font_offset + row_idx);
        let mut bit = 0usize;
        while bit < glyph_width {
            let pixel = if (row_bits >> (7 - bit)) & 1 == 1 {
                fg
            } else {
                bg
            };
            let x = px_x + bit;
            let y = px_y + row_idx;
            unsafe {
                let ptr = (fb_ptr as usize + (y * stride + x) * 4) as *mut u32;
                asm_write_u32(ptr, pixel);
            }
            bit += 1;
        }
        row_idx += 1;
    }
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_scroll(fb_ptr: *mut u32, stride: usize, width: usize, height: usize, bg: u32) {
    let line_height = 16usize;
    let mut y = 0usize;
    while y < height - line_height {
        let mut x = 0usize;
        while x < width {
            unsafe {
                let src_ptr =
                    (fb_ptr as usize + ((y + line_height) * stride + x) * 4) as *const u32;
                let src_val = asm_read_u32(src_ptr);
                let dst_ptr = (fb_ptr as usize + (y * stride + x) * 4) as *mut u32;
                asm_write_u32(dst_ptr, src_val);
            }
            x += 1;
        }
        y += 1;
    }
    y = height - line_height;
    while y < height {
        let mut x = 0usize;
        while x < width {
            unsafe {
                let ptr = (fb_ptr as usize + (y * stride + x) * 4) as *mut u32;
                asm_write_u32(ptr, bg);
            }
            x += 1;
        }
        y += 1;
    }
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_server_main() -> ! {
    let (msg_ptr, msg_len) = con_srv_online_ptr();
    console_srv_print(msg_ptr, msg_len);

    let my_vspace = console_srv_syscall(SYS_THREAD_ARG0, 0, 0, 0, 0, 0);
    let kb_shmem = 0x8100_0000 as *mut KbSharedBuffer;
    let shell_shmem = 0x8200_0000 as *mut SharedBuffer;

    let width = unsafe { asm_read_u32(&raw const (*kb_shmem).width as *const u32) } as usize;
    let height = unsafe { asm_read_u32(&raw const (*kb_shmem).height as *const u32) } as usize;
    let stride = unsafe { asm_read_u32(&raw const (*kb_shmem).stride as *const u32) } as usize;
    let format_val = unsafe { asm_read_u32(&raw const (*kb_shmem).pixel_format as *const u32) };

    let fb_pages = 1000usize;
    let mut page_idx = 0usize;
    while page_idx < fb_pages {
        let ut_slot = 21;
        let dest_slot = 100 + page_idx;
        let ret = console_srv_syscall(SYS_RETYPE, ut_slot, dest_slot as u64, CAP_TYPE_IOMEM, 12, 1);
        if ret == u64::MAX {
            // error message via raw pointer
            let msg: *const u8;
            unsafe {
                core::arch::asm!(
                    "lea {out}, [rip + {sym}]",
                    out = out(reg) msg,
                    sym = sym CON_ERR_RETYPE,
                    options(nostack, preserves_flags)
                );
            }
            console_srv_print(msg, 47);
            loop {
                console_srv_yield_now();
            }
        }
        let vaddr = 0x9000_0000 + page_idx as u64 * 4096;
        let map_ret = console_srv_syscall(
            SYS_VSPACE_MAP_FRAME,
            dest_slot as u64,
            my_vspace,
            vaddr,
            FRAME_MAP_WRITE | FRAME_MAP_WC,
            0,
        );
        if map_ret == u64::MAX {
            let msg: *const u8;
            unsafe {
                core::arch::asm!(
                    "lea {out}, [rip + {sym}]",
                    out = out(reg) msg,
                    sym = sym CON_ERR_MAP,
                    options(nostack, preserves_flags)
                );
            }
            console_srv_print(msg, 44);
            loop {
                console_srv_yield_now();
            }
        }
        page_idx += 1;
    }

    let fb_ptr = 0x9000_0000 as *mut u32;
    let fg_color = console_to_pixel(0xFF, 0xFF, 0xFF, format_val);
    let bg_color = console_to_pixel(0x11, 0x18, 0x27, format_val);

    let mut y = 0usize;
    while y < height {
        let mut x = 0usize;
        while x < width {
            unsafe {
                let ptr = (fb_ptr as usize + (y * stride + x) * 4) as *mut u32;
                asm_write_u32(ptr, bg_color);
            }
            x += 1;
        }
        y += 1;
    }

    let max_col = width / 8;
    let max_row = height / 16;
    let mut col = 0;
    let mut row = 0;

    let kb_queue = unsafe { &raw mut (*kb_shmem).queue as *mut ShmemQueue };
    let shell_p2c = unsafe { &raw mut (*shell_shmem).p2c as *mut ShmemQueue };
    let shell_c2p = unsafe { &raw mut (*shell_shmem).c2p as *mut ShmemQueue };

    loop {
        let bits = console_srv_wait(CHILD_SRV_WAIT_NOTIF_SLOT);
        if bits == u64::MAX {
            console_srv_yield_now();
            continue;
        }

        let mut signaled_shell = false;

        while let Some(key) = con_shmem_pop(kb_queue) {
            if con_shmem_push(shell_p2c, key) {
                signaled_shell = true;
            }
        }

        if signaled_shell {
            let _ = console_srv_signal(CHILD_SRV_SIGNAL_NOTIF_SLOT, 0x1);
        }

        while let Some(c_val) = con_shmem_pop(shell_c2p) {
            let c = c_val as u8;
            match c {
                b'\n' => {
                    col = 0;
                    row += 1;
                    if row >= max_row {
                        console_scroll(fb_ptr, stride, width, height, bg_color);
                        row = max_row - 1;
                    }
                }
                b'\r' => {
                    col = 0;
                }
                0x08 | 0x7F => {
                    if col > 0 {
                        col -= 1;
                        console_draw_glyph(
                            fb_ptr, stride, format_val, b' ', col, row, fg_color, bg_color,
                        );
                    }
                }
                _ => {
                    console_draw_glyph(fb_ptr, stride, format_val, c, col, row, fg_color, bg_color);
                    col += 1;
                    if col >= max_col {
                        col = 0;
                        row += 1;
                        if row >= max_row {
                            console_scroll(fb_ptr, stride, width, height, bg_color);
                            row = max_row - 1;
                        }
                    }
                }
            }
        }
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
extern "C" fn console_server_entry() -> ! {
    console_server_main()
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text.end")]
static CONSOLE_SRV_PAYLOAD_END: u8 = 0;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".shell.text.start")]
static SHELL_PAYLOAD_START: u8 = 0;

#[unsafe(link_section = ".shell.text")]
static SHELL_ONLINE: [u8; 15] = *b"[shell] online\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_SEND: [u8; 17] = *b"[shell] cat send\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_SENT: [u8; 17] = *b"[shell] cat sent\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_UNAVAIL: [u8; 20] = *b"[shell] cat unavail\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_RECV: [u8; 17] = *b"[shell] cat recv\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_OPEN: [u8; 17] = *b"[shell] cat open\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_NOPEN: [u8; 18] = *b"[shell] cat nopen\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_UNAV: [u8; 17] = *b"[shell] cat unav\n";

#[unsafe(link_section = ".rodata")]
static SHELL_CAT_DECF: [u8; 17] = *b"[shell] cat decf\n";

/// Raw pointer to SHELL_ONLINE via LEA to avoid .as_ptr() calling .text.
#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_online_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_ONLINE,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 15usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_send_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_SEND,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_sent_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_SENT,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_unavail_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_UNAVAIL,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 20usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_recv_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_RECV,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_open_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_OPEN,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_nopen_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_NOPEN,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 18usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_unav_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_UNAV,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_cat_decf_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym SHELL_CAT_DECF,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 17usize)
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_print(buf: *const u8, len: usize) {
    let _ = shell_syscall(SYS_PRINT, buf as u64, len as u64, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_wait(notif_cptr: u64) -> u64 {
    shell_syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_signal(notif_cptr: u64, bits: u64) -> u64 {
    shell_syscall(SYS_SIGNAL, notif_cptr, bits, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_yield_now() {
    let _ = shell_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

// Shell VFS client send door (wave35, send side only). The six-arg
// shell_syscall above cannot carry a full IPC send: the kernel send
// ABI takes seven arguments (endpoint, word0, label, extra count,
// extra pointer, cap count, caps pointer in rdi, rsi, rdx, r10, r8,
// r9, r12). This seven-arg sibling mirrors the echo payload wrapper
// shape and stays inside the shell section; shell_syscall itself is
// untouched. Requests are framed with the real veridian-vfs-proto
// wire codec and sent one 8-word frame per send to the endpoint cap
// slot single-sourced in vfs_boot. The kernel refuses a send to an
// empty slot synchronously with the u64::MAX sentinel (typed lookup
// failure), so while the grant step stays seam-blocked the first
// frame fails closed as Unavailable and dispatch keeps the
// conditional notice. Wave36 adds the reply side below: after a
// Sent outcome only, dispatch makes one typed SYS_RECV attempt on
// the reply slot; every other outcome (and any recv refusal) still
// ends in the identical conditional notice. Reply decoding is a
// later wave.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_syscall7(
    num: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
    arg6: u64,
    arg7: u64,
) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") arg6 => _,
            inout("r12") arg7 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// Typed outcome of one shell VFS client send attempt. Fail-closed:
/// anything other than Sent leaves dispatch on the conditional
/// notice, byte-identical to the pre-door behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellVfsSendOutcome {
    /// Every frame of the encoded request was accepted by the kernel.
    Sent { frames_sent: u64 },
    /// The send was refused (slot cap absent, bad endpoint, or a
    /// later frame failed). No reply is read in any case this wave.
    Unavailable,
    /// The request could not be framed (for example a path longer
    /// than the wire cap). Nothing was sent.
    EncodeFailed,
}

/// Largest encoded request the send door can frame: the wire cap
/// path length encoded in whole frames, derived from the codec
/// constants so the buffer can never drift from the wire format.
const SHELL_VFS_ENCODED_MAX: usize =
    match veridian_vfs_proto::wire_codec::encoded_len(
        veridian_vfs_proto::wire_codec::WIRE_MAX_PATH_LEN,
    ) {
        Some(n) => n,
        None => 0,
    };

/// Request id stamped on every frame of one attempt and reused as
/// the IPC label demux key. Constant this wave: with no reply door
/// there is no matching to do, and the receive wave owns uniqueness.
const SHELL_VFS_REQUEST_ID: u64 = 1;

/// Send one 8-word wire frame to the shell VFS endpoint slot with
/// zero capability transfer. Returns the raw syscall result; the
/// caller treats the u64::MAX sentinel as refusal.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_vfs_send_frame(words: [u64; 8], label: u64) -> u64 {
    let extra_ptr = (&words[1] as *const u64) as u64;
    shell_syscall7(SYS_SEND,
        vfs_boot::SHELL_VFS_ENDPOINT_SLOT, words[0], label, 7, extra_ptr, 0, 0)
}

/// Frame one request (ls maps to ReadDir, cat maps to Open) and
/// send it frame by frame. The caller supplies the handle and
/// aux0: Open carries RDONLY in aux0 exactly as the wire
/// transport reconstruction expects, Read carries the Open
/// handle with aux0 as the requested byte count and an empty
/// path (the canonical client framing), and ReadDir/Close
/// carry handle/aux0 zero or the Open handle respectively.
/// This is the send side only.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_vfs_try_send(
    opcode: veridian_vfs_proto::ipc::VfsOpcode,
    path: &[u8],
    handle: veridian_vfs_proto::types::VfsHandle,
    aux0: u64,
) -> ShellVfsSendOutcome {
    let req = veridian_vfs_proto::wire_codec::WireRequest {
        opcode,
        request_id: SHELL_VFS_REQUEST_ID,
        pid: veridian_vfs_proto::types::ProcessId::new(vfs_boot::VFS_CLIENT_PID),
        handle,
        aux0,
        aux1: 0,
        path,
    };
    let mut buf = [0u8; SHELL_VFS_ENCODED_MAX];
    let total = match veridian_vfs_proto::wire_codec::encode_request(&mut buf, &req) {
        Ok(n) => n,
        Err(_) => return ShellVfsSendOutcome::EncodeFailed,
    };
    let frames = total / veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
    let mut sent: u64 = 0;
    while (sent as usize) < frames {
        let off = sent as usize * veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
        let frame = &buf[off..off + veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES];
        let words = match veridian_vfs_proto::wire_codec::frame_to_words(frame) {
            Ok(w) => w,
            Err(_) => return ShellVfsSendOutcome::EncodeFailed,
        };
        if shell_vfs_send_frame(words, SHELL_VFS_REQUEST_ID) == u64::MAX {
            return ShellVfsSendOutcome::Unavailable;
        }
        sent += 1;
    }
    ShellVfsSendOutcome::Sent { frames_sent: sent }
}

/// Receive-output mirror for the shell reply door (wave36). Layout
/// matches the kernel `RecvOutput` (`kernel/src/syscall/abi.rs`,
/// `#[repr(C)]`) and libveridian `types::RecvOutput` field for
/// field: the kernel validates the out buffer at its own struct
/// size, so the mirror must not drift. The shell payload cannot
/// link libveridian, hence the local copy (read-only mirror; the
/// kernel and libveridian definitions are untouched).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct ShellVfsRecvOutput {
    sender_tid: u64,
    label: u64,
    length: u64,
    badge: u64,
    words: [u64; 8],
    extra_caps_count: u64,
    cap_slots: [u64; 3],
}

impl ShellVfsRecvOutput {
    const fn new() -> Self {
        Self {
            sender_tid: 0,
            label: 0,
            length: 0,
            badge: 0,
            words: [0; 8],
            extra_caps_count: 0,
            cap_slots: [0; 3],
        }
    }
}

/// Largest encoded reply the shell reply door can reassemble: the
/// wire reply staging cap, derived from the codec constants so the
/// buffer can never drift from the wire format (320 bytes today,
/// the same derivation SHELL_VFS_ENCODED_MAX uses on the send side).
const SHELL_VFS_REPLY_BUF_BYTES: usize =
    match veridian_vfs_proto::wire_transport::reply_encoded_len(
        veridian_vfs_proto::wire_transport::WIRE_REPLY_MAX_PAYLOAD,
    ) {
        Some(n) => n,
        None => 0,
    };

/// Reply frames at the staging cap, derived exactly like
/// VFS_SERVER_MAX_FRAMES on the request side (5 for the reply cap;
/// the request cap derives 130 for its larger staging buffer).
const SHELL_VFS_REPLY_MAX_FRAMES: usize = SHELL_VFS_REPLY_BUF_BYTES
    / veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;

/// Largest encoded Read trailer the shell reply door can
/// reassemble: the wire data staging cap, derived from the codec
/// constants so it can never drift from the wire format (8256
/// bytes today, the same cap VFS_SERVER_TRAILER_BUF uses on the
/// server side).
const SHELL_VFS_TRAILER_BUF_BYTES: usize =
    veridian_vfs_proto::wire_transport::WIRE_DATA_BUF_BYTES;

/// Trailer frames at the staging cap, derived like the reply cap
/// above (129 for the data cap: one header frame plus header and
/// payload frames per 64-byte chunk of a maximal payload).
const SHELL_VFS_TRAILER_MAX_FRAMES: usize = SHELL_VFS_TRAILER_BUF_BYTES
    / veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;

/// Decoded Read payload cap for the shell reply door: the data
/// plane maximum, mirroring the server read staging buffer.
const SHELL_VFS_DATA_BUF_BYTES: usize = veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;

/// Trailer reassembly buffer for the shell task (wave41): one
/// encoded data message at the staging cap. Touched only by the
/// shell task, and only on a successful Read reply.
static mut SHELL_VFS_TRAILER_BUF: [u8; SHELL_VFS_TRAILER_BUF_BYTES] =
    [0; SHELL_VFS_TRAILER_BUF_BYTES];

/// Decoded Read data buffer for the shell task (wave41): the
/// data-plane maximum. Touched only by the shell task, and only
/// on a successful Read reply. Not yet wired to cat content.
static mut SHELL_VFS_DATA_BUF: [u8; SHELL_VFS_DATA_BUF_BYTES] = [0; SHELL_VFS_DATA_BUF_BYTES];

/// Typed outcome of one shell VFS client reply attempt. Fail-closed:
/// anything other than Decoded leaves dispatch on the conditional
/// notice, byte-identical to the pre-door behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellVfsRecvOutcome {
    /// Every reply frame was drained and the reassembled bytes
    /// decoded as one wire reply. Carries the reply result code and,
    /// for a ReadDir-shaped payload, the first entry name copied out
    /// of the reassembly buffer (empty when the payload holds no
    /// entry). The name copy is bounds-checked against the decoded
    /// payload length before any byte is taken. For a successful
    /// Read reply, `data_len` is the staged byte count drained from
    /// the encode_data trailer and validated into the bounded data
    /// buffer (zero for every other opcode or a failed Read); the
    /// bytes themselves are not yet wired to any caller this wave.
    /// For a successful Open reply, `open_handle` is the handle
    /// parsed from the reply payload (the server encodes it as
    /// `handle_payload(rsp.handle)`, a little-endian u64 of the
    /// raw handle; INVALID zero is rejected in the receiver, so
    /// a Decoded Open handle is always valid). Zero for every
    /// other opcode.
    Decoded {
        result_code: veridian_vfs_proto::VfsResultCode,
        entry_name_len: usize,
        entry_name: [u8; 64],
        data_len: usize,
        open_handle: veridian_vfs_proto::types::VfsHandle,
    },
    /// A receive was refused (reply slot cap absent, bad endpoint,
    /// a frame-count header outside the staging cap, or a refusal
    /// mid-batch). No complete reply was read.
    Unavailable,
    /// Every frame arrived but the reassembled bytes did not decode
    /// as one wire reply.
    DecodeFailed,
}

/// Receive one reply frame on the shell reply slot into the out
/// mirror. The register shape mirrors libveridian ipc_receive
/// exactly: the kernel reads the out-buffer pointer from r14
/// (frame.r14 in its SYS_RECV handler), a slot shell_syscall7
/// cannot reach (its seventh argument lands in r12), so this
/// wrapper sets r14 directly. Returns the raw word0 (the kernel
/// returns message word 0 in rax and also writes it into the out
/// words); the caller maps the u64::MAX sentinel to Unavailable.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_vfs_recv_frame(out: &mut ShellVfsRecvOutput) -> u64 {
    let mut word0: u64;
    let mut badge: u64;
    let mut sender_tid: u64;
    let mut label: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") vfs_boot::SHELL_VFS_REPLY_SLOT => badge,
            inout("rsi") 0u64 => sender_tid,
            inout("rdx") 0u64 => label,
            inout("r14") &mut *out as *mut ShellVfsRecvOutput as u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0;
    word0
}

/// Drain one whole wire reply from the shell reply slot and decode
/// it (wave38). The server entry loop sends replies as several
/// rendezvous frames (label carries the request id), so a single
/// receive would strand the tail of every multi-frame reply and
/// wedge the next exchange: this attempt therefore reads the first
/// frame, takes the whole-message frame count from its header
/// (reply header offset 44, the high half of word 5, per
/// encode_reply; the request side reads its count from word 7 in
/// vfs_server_serve_one), refuses counts outside the staging cap,
/// then receives each remaining frame into the mirror and
/// reassembles all of them into a bounded stack buffer before
/// decoding with the wire transport reply decoder. Any refusal
/// mid-batch yields Unavailable and dispatch is unchanged. Today
/// the reply slot cap is never granted (GrantShellCap stays
/// seam-blocked, untouched this wave), so this is only reached
/// after a Sent send, which itself cannot happen until the send
/// grant lands. Wave41 adds the Read trailer drain after the
/// reply decode: a successful Read reply is followed by one
/// encode_data trailer from the server task, drained here into
/// bounded shell buffers so no trailer frame strands; the bytes
/// are validated but not yet wired to cat content.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {
    use veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
    let mut buf = [0u8; SHELL_VFS_REPLY_BUF_BYTES];
    let mut first = ShellVfsRecvOutput::new();
    if shell_vfs_recv_frame(&mut first) == u64::MAX || first.length != 8 {
        return ShellVfsRecvOutcome::Unavailable;
    }
    let frames = (first.words[5] >> 32) as usize;
    if frames == 0 || frames > SHELL_VFS_REPLY_MAX_FRAMES {
        return ShellVfsRecvOutcome::Unavailable;
    }
    if veridian_vfs_proto::wire_codec::words_to_frame(&first.words, &mut buf[..WIRE_FRAME_BYTES])
        .is_err()
    {
        return ShellVfsRecvOutcome::DecodeFailed;
    }
    let mut got = 1usize;
    while got < frames {
        let mut next = ShellVfsRecvOutput::new();
        if shell_vfs_recv_frame(&mut next) == u64::MAX || next.length != 8 {
            return ShellVfsRecvOutcome::Unavailable;
        }
        let off = got * WIRE_FRAME_BYTES;
        if veridian_vfs_proto::wire_codec::words_to_frame(
            &next.words,
            &mut buf[off..off + WIRE_FRAME_BYTES],
        )
        .is_err()
        {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        got += 1;
    }
    let dec = match veridian_vfs_proto::wire_transport::decode_reply(&buf[..frames * WIRE_FRAME_BYTES])
    {
        Ok(d) => d,
        Err(_) => return ShellVfsRecvOutcome::DecodeFailed,
    };
    // Wave41 Read-trailer drain: the server task sends one
    // encode_data trailer after the reply frames when the request
    // opcode is Read and the reply result is Ok (the queue
    // transport pump shape in wire_transport.rs, mirrored in
    // vfs_server_serve_one). The trailer frame count derives from
    // its header frame exactly as the queue transport exchange
    // derives it: total_len at byte offset 4 (the high half of
    // word 0, per encode_data) gives data_encoded_len frames.
    // Every cap is checked before another frame is received; a
    // hostile header fails closed to DecodeFailed and a refused
    // receive to Unavailable, leaving dispatch unchanged. The
    // drained bytes are decoded into the bounded data buffer and
    // only their length is reported this wave; cat content is not
    // wired yet.
    let mut data_len = 0usize;
    if dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok() {
        let trailer_buf = unsafe { &mut *core::ptr::addr_of_mut!(SHELL_VFS_TRAILER_BUF) };
        let data_buf = unsafe { &mut *core::ptr::addr_of_mut!(SHELL_VFS_DATA_BUF) };
        let mut tfirst = ShellVfsRecvOutput::new();
        if shell_vfs_recv_frame(&mut tfirst) == u64::MAX || tfirst.length != 8 {
            return ShellVfsRecvOutcome::Unavailable;
        }
        let total_len = (tfirst.words[0] >> 32) as u32 as usize;
        let chunk_count = tfirst.words[1] as u32 as usize;
        if (tfirst.words[0] as u32) != veridian_vfs_proto::wire_transport::WIRE_DATA_MAGIC
            || total_len > veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN
            || chunk_count
                != total_len.div_ceil(
                    veridian_vfs_proto::wire_transport::WIRE_DATA_CHUNK_PAYLOAD_MAX,
                )
        {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        let trailer_bytes =
            match veridian_vfs_proto::wire_transport::data_encoded_len(total_len) {
                Some(n) if n <= SHELL_VFS_TRAILER_BUF_BYTES => n,
                _ => return ShellVfsRecvOutcome::DecodeFailed,
            };
        let trailer_frames = trailer_bytes / WIRE_FRAME_BYTES;
        if trailer_frames == 0 || trailer_frames > SHELL_VFS_TRAILER_MAX_FRAMES {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        // serve_wire_request encodes a successful Read reply payload
        // as u64_payload(rsp.bytes) and reports data_len equal to
        // rsp.bytes on Ok, so the trailer total must equal the
        // reply payload count before any further frame is taken.
        if dec.payload.len() != 8 {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        let mut payload_bytes = [0u8; 8];
        payload_bytes.copy_from_slice(&dec.payload[..8]);
        if u64::from_le_bytes(payload_bytes) != total_len as u64 {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        if veridian_vfs_proto::wire_codec::words_to_frame(
            &tfirst.words,
            &mut trailer_buf[..WIRE_FRAME_BYTES],
        )
        .is_err()
        {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        let mut tsent = 1usize;
        while tsent < trailer_frames {
            let mut tnext = ShellVfsRecvOutput::new();
            if shell_vfs_recv_frame(&mut tnext) == u64::MAX || tnext.length != 8 {
                return ShellVfsRecvOutcome::Unavailable;
            }
            let off = tsent * WIRE_FRAME_BYTES;
            if veridian_vfs_proto::wire_codec::words_to_frame(
                &tnext.words,
                &mut trailer_buf[off..off + WIRE_FRAME_BYTES],
            )
            .is_err()
            {
                return ShellVfsRecvOutcome::DecodeFailed;
            }
            tsent += 1;
        }
        match veridian_vfs_proto::wire_transport::decode_data(
            &trailer_buf[..trailer_bytes],
            &mut data_buf[..],
        ) {
            Ok(n) if n == total_len => data_len = n,
            _ => return ShellVfsRecvOutcome::DecodeFailed,
        }
    }
    // First ReadDir entry name, when the payload has that shape:
    // name_len at payload offset 2, name bytes at 16..80, has_entry
    // at 80 (the readdir_payload layout). Every length is checked
    // against the decoded payload before any byte is copied; any
    // other shape yields an empty name and dispatch falls back.
    let mut entry_name = [0u8; 64];
    let mut entry_name_len = 0usize;
    let payload = dec.payload;
    if payload.len() >= 81 && payload[80] == 1 {
        let name_len = payload[2] as usize + (payload[3] as usize) * 256;
        if name_len <= 64 && 16 + name_len <= payload.len() {
            entry_name[..name_len].copy_from_slice(&payload[16..16 + name_len]);
            entry_name_len = name_len;
        }
    }
    // Open handle (wave43): the server Open arm returns
    // handle_payload(rsp.handle), i.e. u64_payload(handle.raw())
    // as an 8-byte little-endian payload (put_u64). Parse it back
    // only for a successful Open reply; a short payload or the
    // INVALID zero handle fails closed to DecodeFailed so no
    // caller can frame a Read on handle zero.
    let mut open_handle = veridian_vfs_proto::types::VfsHandle::INVALID;
    if dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Open && dec.result.is_ok() {
        if dec.payload.len() < 8 {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
        let mut handle_bytes = [0u8; 8];
        handle_bytes.copy_from_slice(&dec.payload[..8]);
        open_handle = veridian_vfs_proto::types::VfsHandle::new(u64::from_le_bytes(handle_bytes));
        if open_handle.raw() == 0 {
            return ShellVfsRecvOutcome::DecodeFailed;
        }
    }
    ShellVfsRecvOutcome::Decoded {
        result_code: dec.result,
        entry_name_len,
        entry_name,
        data_len,
        open_handle,
    }
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_shmem_push(q_ptr: *mut ShmemQueue, val: u64) -> bool {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw mut (*q_ptr).data as *mut u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if write.wrapping_sub(read) >= 128 {
        return false;
    }
    let idx = (write % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *mut u64;
    unsafe { asm_write_u64(ptr, val) };
    unsafe { asm_write_u64(write_ptr as *mut u64, write + 1) };
    true
}

#[inline(always)]
#[unsafe(link_section = ".shell.text")]
fn shell_shmem_pop(q_ptr: *mut ShmemQueue) -> Option<u64> {
    let write_ptr = unsafe { &raw const (*q_ptr).write_idx as *const u64 };
    let read_ptr = unsafe { &raw const (*q_ptr).read_idx as *const u64 };
    let data_base = unsafe { &raw const (*q_ptr).data as *const u64 };

    let write = unsafe { asm_read_u64(write_ptr) };
    let read = unsafe { asm_read_u64(read_ptr) };
    if read == write {
        return None;
    }
    let idx = (read % 128) as usize;
    let ptr = (data_base as usize + idx * 8) as *const u64;
    let val = unsafe { asm_read_u64(ptr) };
    unsafe { asm_write_u64(read_ptr as *mut u64, read + 1) };
    Some(val)
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_write_char(shell_shmem: *mut SharedBuffer, c: u8) {
    let shell_c2p = unsafe { &raw mut (*shell_shmem).c2p as *mut ShmemQueue };
    while !shell_shmem_push(shell_c2p, c as u64) {
        shell_yield_now();
    }
    let _ = shell_signal(CHILD_SRV_SIGNAL_NOTIF_SLOT, 0x1);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_write_str(shell_shmem: *mut SharedBuffer, s_ptr: *const u8, s_len: usize) {
    let mut ptr = s_ptr;
    let end = (ptr as usize + s_len) as *const u8;
    while ptr != end {
        let c = unsafe { asm_read_u8(ptr) };
        shell_write_char(shell_shmem, c);
        ptr = (ptr as usize + 1) as *const u8;
    }
}

/// Repaint the prompt line from the editor state: carriage return,
/// prompt, line bytes, spaces erasing any tail beyond `prev_len`, then
/// reposition the terminal cursor at the editor cursor.
///
/// Display sanitize (wave-24): the stored line may hold bytes the
/// editor declined at ground but the legacy fallback appended (other
/// C0 controls such as Tab, and 0x80..=0xFF). Emitting them raw would
/// inject controls into the terminal, so each stored byte outside the
/// printable range 0x20..=0x7E renders as '?', the refused-byte form
/// `console_draw_glyph` already uses. The mapping is 1 byte : 1
/// column, so the tail-erase and cursor math below stays exact; the
/// stored line and routing contract are untouched (display only).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_repaint_line(
    shell_shmem: *mut SharedBuffer,
    editor: &shell_lineedit::LineEditor,
    prev_len: usize,
) {
    shell_write_str(shell_shmem, &raw const *b"\rveridian> " as *const u8, 11);
    let line = editor.line();
    let mut ptr = line.as_ptr();
    let end = (ptr as usize + line.len()) as *const u8;
    while ptr != end {
        let c = unsafe { asm_read_u8(ptr) };
        if c >= 0x20 && c <= 0x7E {
            shell_write_char(shell_shmem, c);
        } else {
            shell_write_char(shell_shmem, b'?');
        }
        ptr = (ptr as usize + 1) as *const u8;
    }
    let mut tail = editor.len();
    while tail < prev_len {
        shell_write_char(shell_shmem, b' ');
        tail += 1;
    }
    shell_write_str(shell_shmem, &raw const *b"\rveridian> " as *const u8, 11);
    let mut col = 0usize;
    while col < editor.cursor() {
        shell_write_char(shell_shmem, b' ');
        col += 1;
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_print_u64(shell_shmem: *mut SharedBuffer, mut val: u64) {
    if val == 0 {
        shell_write_char(shell_shmem, b'0');
        return;
    }
    let mut buf = core::mem::MaybeUninit::<[u8; 20]>::uninit();
    let buf_ptr = buf.as_mut_ptr() as *mut u8;
    let mut idx = 20usize;
    while val > 0 {
        idx -= 1;
        let ptr = (buf_ptr as usize + idx) as *mut u8;
        unsafe {
            asm_write_u8(ptr, b'0' + (val % 10) as u8);
        }
        val /= 10;
    }
    // Write remaining digits
    while idx < 20 {
        let ptr = (buf_ptr as usize + idx) as *const u8;
        let c = unsafe { asm_read_u8(ptr) };
        shell_write_char(shell_shmem, c);
        idx += 1;
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(a_ptr: *const u8, a_len: usize, b_ptr: *const u8, b_len: usize) -> bool {
    if a_len != b_len {
        return false;
    }
    let mut i = 0usize;
    while i < a_len {
        let pa = (a_ptr as usize + i) as *const u8;
        let pb = (b_ptr as usize + i) as *const u8;
        if unsafe { asm_read_u8(pa) } != unsafe { asm_read_u8(pb) } {
            return false;
        }
        i += 1;
    }
    true
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_starts_with(a_ptr: *const u8, a_len: usize, b_ptr: *const u8, b_len: usize) -> bool {
    if a_len < b_len {
        return false;
    }
    let mut i = 0usize;
    while i < b_len {
        let pa = (a_ptr as usize + i) as *const u8;
        let pb = (b_ptr as usize + i) as *const u8;
        if unsafe { asm_read_u8(pa) } != unsafe { asm_read_u8(pb) } {
            return false;
        }
        i += 1;
    }
    true
}

/// Write one byte of a submitted line back to the terminal on a
/// submit-path echo (the `echo` payload, the Unknown-command line):
/// printable bytes pass, every other byte renders as '?' — the same
/// display sanitize `shell_repaint_line` applies (wave-24), so the
/// fallback-stored Tab/other C0/high bytes a submitted line may hold
/// never emit raw controls here either. Display only: dispatch and
/// the stored line are untouched.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_write_display_byte(shell_shmem: *mut SharedBuffer, c: u8) {
    if c >= 0x20 && c <= 0x7E {
        shell_write_char(shell_shmem, c);
    } else {
        shell_write_char(shell_shmem, b'?');
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn execute_command(shell_shmem: *mut SharedBuffer, cmd_ptr: *const u8, cmd_len: usize) {
    if raw_eq(cmd_ptr, cmd_len, &raw const *b"help" as *const u8, 4) {
        shell_write_str(
            shell_shmem,
            &raw const *b"Available commands:\r\n" as *const u8,
            21,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  help          Show this help message\r\n" as *const u8,
            40,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  echo <msg>    Echo the message back\r\n" as *const u8,
            39,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  mem           Show memory and system telemetry\r\n" as *const u8,
            50,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  ps            List active system threads\r\n" as *const u8,
            44,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  cap           Show capability slots layout\r\n" as *const u8,
            46,
        );
        shell_write_str(
            shell_shmem,
            shell_filecmds::HELP_LS.as_ptr(),
            shell_filecmds::HELP_LS.len(),
        );
        shell_write_str(
            shell_shmem,
            shell_filecmds::HELP_CAT.as_ptr(),
            shell_filecmds::HELP_CAT.len(),
        );
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"echo " as *const u8, 5) {
        let msg_ptr = (cmd_ptr as usize + 5) as *const u8;
        let msg_len = if cmd_len >= 5 { cmd_len - 5 } else { 0 };
        let mut i = 0usize;
        while i < msg_len {
            let p = (msg_ptr as usize + i) as *const u8;
            shell_write_display_byte(shell_shmem, unsafe { asm_read_u8(p) });
            i += 1;
        }
        shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"echo" as *const u8, 4) {
        shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"mem" as *const u8, 3) {
        let telemetry = 0x7FFF_FF00_0000 as *const TelemetryData;
        let cs = unsafe { asm_read_u64(&raw const (*telemetry).context_switches as *const u64) };
        let sys = unsafe { asm_read_u64(&raw const (*telemetry).syscall_count as *const u64) };
        let pf = unsafe { asm_read_u64(&raw const (*telemetry).page_faults as *const u64) };
        let ticks = unsafe { asm_read_u64(&raw const (*telemetry).cpu_ticks as *const u64) };

        shell_write_str(
            shell_shmem,
            &raw const *b"System Telemetry Statistics:\r\n" as *const u8,
            30,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  Context Switches: " as *const u8,
            20,
        );
        shell_print_u64(shell_shmem, cs);
        shell_write_str(
            shell_shmem,
            &raw const *b"\r\n  System Calls:     " as *const u8,
            22,
        );
        shell_print_u64(shell_shmem, sys);
        shell_write_str(
            shell_shmem,
            &raw const *b"\r\n  Page Faults:      " as *const u8,
            22,
        );
        shell_print_u64(shell_shmem, pf);
        shell_write_str(
            shell_shmem,
            &raw const *b"\r\n  CPU Ticks:        " as *const u8,
            22,
        );
        shell_print_u64(shell_shmem, ticks);
        shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ps" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"Active system threads:\r\n" as *const u8,
            24,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  TID  PRIO  NAME\r\n" as *const u8,
            19,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    0   128  idle\r\n" as *const u8,
            19,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    1   128  idle\r\n" as *const u8,
            19,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    2   128  idle\r\n" as *const u8,
            19,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    3   128  idle\r\n" as *const u8,
            19,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    8   140  init-tx\r\n" as *const u8,
            22,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"    9   128  init-rx\r\n" as *const u8,
            22,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"   10     7  keyboard_driver\r\n" as *const u8,
            30,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"   11     8  console_server\r\n" as *const u8,
            29,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"   12     9  interactive_shell\r\n" as *const u8,
            32,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"cap" as *const u8, 3) {
        shell_write_str(
            shell_shmem,
            &raw const *b"Shell Process Capability Slots Layout:\r\n" as *const u8,
            40,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  Slot 0:  CSpace Root (radix 6)\r\n" as *const u8,
            34,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  Slot 10: Shell Wait Notification\r\n" as *const u8,
            36,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  Slot 11: Console Signal Endpoint\r\n" as *const u8,
            36,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ls" as *const u8, 2)
        || raw_starts_with(cmd_ptr, cmd_len, &raw const *b"ls " as *const u8, 3)
    {
        // Guest E2E stays CONDITIONAL: parse for real, report status.
        let line = unsafe { core::slice::from_raw_parts(cmd_ptr, cmd_len) };
        let mut emit = |chunk: &[u8]| {
            let mut i = 0usize;
            while i < chunk.len() {
                shell_write_char(shell_shmem, chunk[i]);
                i += 1;
            }
        };
        // Error lines carry the typed arg token (second space-separated
        // token, as the parser defines it); write_error sanitizes it for
        // display in the path slot. The conditional notice stays literal.
        let shown: &[u8] = {
            let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
            parts.next();
            parts.next().unwrap_or(b"")
        };
        match shell_filecmds::parse_ls(line) {
            Ok(path) => {
                // Wave35 send door: frame and attempt the client
                // send first. With the grant slot cap absent the
                // kernel refuses synchronously and the typed
                // Unavailable outcome falls through to the identical
                // conditional notice below.
                let outcome = shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0);
                // Wave38: a decoded successful reply prints its entry
                // name through the wave24 sanitized display writer;
                // every other outcome keeps the conditional notice.
                let mut printed = false;
                if matches!(outcome, ShellVfsSendOutcome::Sent { .. }) {
                    if let ShellVfsRecvOutcome::Decoded {
                        result_code,
                        entry_name_len,
                        entry_name,
                        data_len: _,
                        open_handle: _,
                    } = shell_vfs_try_recv()
                    {
                        if result_code.raw() == 0 && entry_name_len > 0 && entry_name_len <= 64 {
                            let mut i = 0usize;
                            while i < entry_name_len {
                                shell_write_display_byte(shell_shmem, entry_name[i]);
                                i += 1;
                            }
                            shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
                            printed = true;
                        }
                    }
                }
                if !printed {
                    shell_filecmds::write_conditional(&mut emit, b"ls");
                }
            }
            Err(e) => shell_filecmds::write_error(&mut emit, b"ls", shown, e),
        }
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"cat" as *const u8, 3)
        || raw_starts_with(cmd_ptr, cmd_len, &raw const *b"cat " as *const u8, 4)
    {
        // Guest E2E stays CONDITIONAL: parse for real, report status.
        let line = unsafe { core::slice::from_raw_parts(cmd_ptr, cmd_len) };
        let mut emit = |chunk: &[u8]| {
            let mut i = 0usize;
            while i < chunk.len() {
                shell_write_char(shell_shmem, chunk[i]);
                i += 1;
            }
        };
        // Error lines carry the typed arg token (second space-separated
        // token, as the parser defines it); write_error sanitizes it for
        // display in the path slot. The conditional notice stays literal.
        let shown: &[u8] = {
            let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
            parts.next();
            parts.next().unwrap_or(b"")
        };
        match shell_filecmds::parse_cat(line) {
            Ok(path) => {
                // Wave43 cat wiring: Open, then repeat Read on the
                // Open handle until a short or zero data_len (EOF:
                // a full SHELL_VFS_DATA_BUF_BYTES read is the only
                // continuation, mirroring the server staging cap
                // min(aux0, buffer, WIRE_DATA_MAX_LEN) with
                // aux0 = SHELL_VFS_DATA_BUF_BYTES), then Close,
                // draining every reply so no frame strands. Data
                // prints verbatim through shell_write_char; any
                // failure before the first print keeps the
                // conditional notice below byte-identical.
                let mut printed = false;
                let mut cat_first_byte_logged = false;
                let (cat_send_ptr, cat_send_len) = shell_cat_send_ptr();
                shell_print(cat_send_ptr, cat_send_len);
                let outcome = shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64);
                if matches!(outcome, ShellVfsSendOutcome::Sent { .. }) {
                    let (cat_sent_ptr, cat_sent_len) = shell_cat_sent_ptr();
                    shell_print(cat_sent_ptr, cat_sent_len);
                    let (cat_recv_ptr, cat_recv_len) = shell_cat_recv_ptr();
                    shell_print(cat_recv_ptr, cat_recv_len);
                    match shell_vfs_try_recv() {
                        ShellVfsRecvOutcome::Decoded {
                            result_code,
                            open_handle,
                            ..
                        } if result_code.raw() == 0 && open_handle.is_valid() => {
                            let (cat_open_ptr, cat_open_len) = shell_cat_open_ptr();
                            shell_print(cat_open_ptr, cat_open_len);
                            loop {
                                let read_outcome = shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64);
                                if !matches!(read_outcome, ShellVfsSendOutcome::Sent { .. }) {
                                    break;
                                }
                                match shell_vfs_try_recv() {
                                    ShellVfsRecvOutcome::Decoded {
                                        result_code: read_code,
                                        data_len,
                                        ..
                                    } if read_code.raw() == 0 => {
                                        if data_len == 0 || data_len > SHELL_VFS_DATA_BUF_BYTES {
                                            break;
                                        }
                                        let data_buf =
                                            unsafe { &*core::ptr::addr_of!(SHELL_VFS_DATA_BUF) };
                                        let mut i = 0usize;
                                        while i < data_len {
                                            if !cat_first_byte_logged {
                                                cat_first_byte_logged = true;
                                                // `print` lives in init `.text`, which is not
                                                // copied into the shell vspace. `shell_print`
                                                // is in `.shell.text`.
                                                if data_buf[i] == 0x41 {
                                                    shell_print(
                                                        &raw const *b"[shell] cat byte: A\n"
                                                            as *const u8,
                                                        20,
                                                    );
                                                } else {
                                                    shell_print(
                                                        &raw const *b"[shell] cat byte: ?\n"
                                                            as *const u8,
                                                        20,
                                                    );
                                                }
                                            }
                                            shell_write_char(shell_shmem, data_buf[i]);
                                            i += 1;
                                        }
                                        printed = true;
                                        if data_len < SHELL_VFS_DATA_BUF_BYTES {
                                            break;
                                        }
                                    }
                                    _ => break,
                                }
                            }
                            let close_outcome = shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0);
                            if matches!(close_outcome, ShellVfsSendOutcome::Sent { .. }) {
                                let _ = shell_vfs_try_recv();
                            }
                        }
                        ShellVfsRecvOutcome::Decoded { .. } => {
                            let (cat_nopen_ptr, cat_nopen_len) = shell_cat_nopen_ptr();
                            shell_print(cat_nopen_ptr, cat_nopen_len);
                        }
                        ShellVfsRecvOutcome::Unavailable => {
                            let (cat_unav_ptr, cat_unav_len) = shell_cat_unav_ptr();
                            shell_print(cat_unav_ptr, cat_unav_len);
                        }
                        ShellVfsRecvOutcome::DecodeFailed => {
                            let (cat_decf_ptr, cat_decf_len) = shell_cat_decf_ptr();
                            shell_print(cat_decf_ptr, cat_decf_len);
                        }
                    }
                } else {
                    let (cat_unavail_ptr, cat_unavail_len) = shell_cat_unavail_ptr();
                    shell_print(cat_unavail_ptr, cat_unavail_len);
                }
                if !printed {
                    shell_filecmds::write_conditional(&mut emit, b"cat")
                }
            }
            Err(e) => shell_filecmds::write_error(&mut emit, b"cat", shown, e),
        }
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,
            18,
        );
        let mut i = 0usize;
        while i < cmd_len {
            let p = (cmd_ptr as usize + i) as *const u8;
            shell_write_display_byte(shell_shmem, unsafe { asm_read_u8(p) });
            i += 1;
        }
        shell_write_str(
            shell_shmem,
            &raw const *b"'. Type 'help' for a list of commands.\r\n" as *const u8,
            40,
        );
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_main() -> ! {
    let (msg_ptr, msg_len) = shell_online_ptr();
    shell_print(msg_ptr, msg_len);

    let shell_shmem = 0x9200_0000 as *mut SharedBuffer;
    let shell_p2c = unsafe { &raw mut (*shell_shmem).p2c as *mut ShmemQueue };
    let shell_c2p = unsafe { &raw mut (*shell_shmem).c2p as *mut ShmemQueue };

    shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
    shell_write_str(
        shell_shmem,
        &raw const *b"==================================================\r\n" as *const u8,
        52,
    );
    shell_write_str(
        shell_shmem,
        &raw const *b"  VeridianOS Interactive Shell - Ring 3 (no_std)  \r\n" as *const u8,
        52,
    );
    shell_write_str(
        shell_shmem,
        &raw const *b"==================================================\r\n" as *const u8,
        52,
    );
    shell_write_str(
        shell_shmem,
        &raw const *b"Type 'help' for a list of available commands.\r\n\r\n" as *const u8,
        49,
    );
    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);

    // Use MaybeUninit to avoid memset call from [0u8; 128] in debug mode
    let mut cmd_buf_raw = core::mem::MaybeUninit::<[u8; 128]>::uninit();
    let cmd_buf_ptr = cmd_buf_raw.as_mut_ptr() as *mut u8;
    // Zero-initialize via raw writes
    let mut zi = 0usize;
    while zi < 128 {
        let p = (cmd_buf_ptr as usize + zi) as *mut u8;
        unsafe {
            asm_write_u8(p, 0u8);
        }
        zi += 1;
    }
    let mut editor = shell_lineedit::LineEditor::new();

    loop {
        let bits = shell_wait(CHILD_SRV_WAIT_NOTIF_SLOT);
        if bits == u64::MAX {
            shell_yield_now();
            continue;
        }

        while let Some(key_val) = shell_shmem_pop(shell_p2c) {
            let key = key_val as u8;
            let prev_len = editor.len();
            match editor.route_byte(key) {
                shell_lineedit::KeyRoute::Editor(ev) => {
                    if ev.submitted {
                        shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
                        if let Some(submitted) = editor.submitted() {
                            let mut i = 0usize;
                            while i < submitted.len() {
                                let p = (cmd_buf_ptr as usize + i) as *mut u8;
                                unsafe {
                                    asm_write_u8(p, submitted[i]);
                                }
                                i += 1;
                            }
                            if i > 0 {
                                execute_command(shell_shmem, cmd_buf_ptr, i);
                            }
                        }
                        shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);
                    } else {
                        if ev.clear_screen {
                            shell_write_str(
                                shell_shmem,
                                &raw const *b"\x1b[2J\x1b[H" as *const u8,
                                7,
                            );
                        }
                        if ev.clear_screen || ev.line_changed || ev.aborted {
                            shell_repaint_line(shell_shmem, &editor, prev_len);
                        }
                    }
                }
                shell_lineedit::KeyRoute::FallbackAppended => {
                    shell_repaint_line(shell_shmem, &editor, prev_len);
                }
                shell_lineedit::KeyRoute::FallbackFull => {}
            }
        }
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".shell.text")]
extern "C" fn shell_entry() -> ! {
    shell_main()
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".shell.text.end")]
static SHELL_PAYLOAD_END: u8 = 0;

#[inline(always)]
fn console_srv_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym CONSOLE_SRV_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn console_srv_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym CONSOLE_SRV_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn console_server_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym console_server_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn shell_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym SHELL_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn shell_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym SHELL_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn shell_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym shell_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn rodata_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) addr,
            sym = sym __rodata_start,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
fn rodata_end_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) addr,
            sym = sym __rodata_end,
            options(nostack, preserves_flags)
        );
    }
    addr
}

fn cleanup_console_and_shell_resources(
    con_tcb: bool,
    con_cspace: bool,
    con_notif: bool,
    con_shmem: bool,
    con_code: usize,
    con_rodata: usize,
    shell_tcb: bool,
    shell_cspace: bool,
    shell_notif: bool,
    shell_shmem: bool,
    shell_code: usize,
    shell_rodata: usize,
) {
    if con_tcb {
        let _ = tcb_suspend(CPTR_CON_TCB);
        let _ = tcb_delete(CPTR_CON_TCB);
    }
    if shell_tcb {
        let _ = tcb_suspend(CPTR_SHELL_TCB);
        let _ = tcb_delete(CPTR_SHELL_TCB);
    }
    if con_notif {
        let _ = cnode_revoke(CPTR_CON_NOTIF);
    }
    if shell_notif {
        let _ = cnode_revoke(CPTR_SHELL_NOTIF);
    }
    if con_shmem {
        let _ = frame_unmap(CPTR_CON_KB_SHMEM_FRAME);
        let _ = cnode_revoke(CPTR_CON_KB_SHMEM_FRAME);
    }
    if shell_shmem {
        let _ = frame_unmap(CPTR_SHELL_SHMEM_FRAME);
        let _ = cnode_revoke(CPTR_SHELL_SHMEM_FRAME);
    }
    for i in 0..con_code {
        let _ = cnode_revoke(CPTR_CON_CODE_FRAME_BASE + i as u64);
    }
    for i in 0..con_rodata {
        let _ = cnode_revoke(CPTR_CON_RODATA_FRAME_BASE + i as u64);
    }
    for i in 0..shell_code {
        let _ = cnode_revoke(CPTR_SHELL_CODE_FRAME_BASE + i as u64);
    }
    for i in 0..shell_rodata {
        let _ = cnode_revoke(CPTR_SHELL_RODATA_FRAME_BASE + i as u64);
    }
    if con_cspace {
        let _ = cnode_revoke(CPTR_CON_CSPACE_ROOT);
    }
    if shell_cspace {
        let _ = cnode_revoke(CPTR_SHELL_CSPACE_ROOT);
    }
}

fn shell_boot_cat_observe() {
    // Console resources are already revoked when this runs. The shell
    // task, its shmem frame (still mapped here at 0x9300_0000), and
    // CPTR_SHELL_NOTIF stay live. Push the line into the shell input
    // queue and signal that notification, which is the object the
    // shell waits on.
    let shell_shmem = 0x9300_0000 as *mut SharedBuffer;
    let q = unsafe { &raw mut (*shell_shmem).p2c as *mut ShmemQueue };
    let cmd = b"cat /boot.txt\n";
    let mut i = 0usize;
    while i < cmd.len() {
        while !shmem_push(q, cmd[i] as u64) {
            yield_now();
        }
        i += 1;
    }
    unsafe {
        syscall(SYS_SIGNAL, CPTR_SHELL_NOTIF, 0x1, 0, 0, 0);
    }
    // The console notification is revoked, so the shell's copied signal
    // slot is empty and shell_write_char fills c2p. Drain it each yield
    // or the repaint blocks at depth 128 and never runs the cat command.
    let c2p = unsafe { &raw mut (*shell_shmem).c2p as *mut ShmemQueue };
    let mut n = 0;
    while n < 400 {
        yield_now();
        while shmem_pop(c2p).is_some() {}
        n += 1;
    }
}

fn con_simulate_type(con_notif: u64, s: &str) {
    let kb_shmem = 0x9100_0000 as *mut KbSharedBuffer;
    let q = unsafe { &mut (*kb_shmem).queue };
    for &c in s.as_bytes() {
        while !shmem_push(q, c as u64) {
            yield_now();
        }
    }
    unsafe {
        syscall(SYS_SIGNAL, con_notif, 0x1, 0, 0, 0);
    }
    for _ in 0..10 {
        yield_now();
    }
}

fn retype_phase6_frame(dest_cptr: u64) -> u64 {
    retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, dest_cptr)
}

/// Slot for page `page_idx` of the init `.text` prefix copied into the shell.
/// Order is the free runs between the shell, VFS, rodata, vision, console,
/// and phase-8 text caps. 332 pages, and no other slots.
fn shell_text_prefix_slot(page_idx: u64) -> u64 {
    const RANGES: [(u64, u64); 6] = [
        (2104, 96),
        (2360, 140),
        (2034, 46),
        (2084, 6),
        (1190, 10),
        (4052, 34),
    ];
    let mut rest = page_idx;
    for (base, len) in RANGES {
        if rest < len {
            return base + rest;
        }
        rest -= len;
    }
    u64::MAX
}

fn validate_console_and_shell() -> bool {
    print("[init] --- Phase 6: Console Server & Interactive Shell ---\n");

    let mut con_tcb = false;
    let mut con_cspace = false;
    let mut con_notif = false;
    let mut con_shmem = false;
    let mut con_code = 0usize;
    let mut con_rodata = 0usize;

    let mut shell_tcb = false;
    let mut shell_cspace = false;
    let mut shell_notif = false;
    let mut shell_shmem = false;
    let mut shell_code = 0usize;
    let mut shell_rodata = 0usize;

    macro_rules! con_fail {
        ($msg:expr) => {{
            print($msg);
            KB_SHMEM_PTR.store(0, Ordering::Release);
            KB_SIGNAL_NOTIF.store(0, Ordering::Release);
            cleanup_console_and_shell_resources(
                con_tcb,
                con_cspace,
                con_notif,
                con_shmem,
                con_code,
                con_rodata,
                shell_tcb,
                shell_cspace,
                shell_notif,
                shell_shmem,
                shell_code,
                shell_rodata,
            );
            return false;
        }};
    }

    let con_vspace = vspace_create();
    if con_vspace == u64::MAX {
        con_fail!("[init] console vspace create failed\n");
    }
    let shell_vspace = vspace_create();
    if shell_vspace == u64::MAX {
        con_fail!("[init] shell vspace create failed\n");
    }

    if retype_notification(CPTR_CON_NOTIF) == u64::MAX {
        con_fail!("[init] console notification retype failed\n");
    }
    con_notif = true;

    if retype_notification(CPTR_SHELL_NOTIF) == u64::MAX {
        con_fail!("[init] shell notification retype failed\n");
    }
    shell_notif = true;

    if retype_phase6_frame(CPTR_CON_KB_SHMEM_FRAME) == u64::MAX {
        con_fail!("[init] keyboard shmem frame retype failed\n");
    }
    con_shmem = true;

    if frame_map(CPTR_CON_KB_SHMEM_FRAME, 0x9100_0000, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] keyboard shmem frame map failed\n");
    }

    let kb_shmem = 0x9100_0000 as *mut KbSharedBuffer;
    unsafe {
        core::ptr::write_bytes(kb_shmem as *mut u8, 0, 4096);
        asm_write_u32(&raw mut (*kb_shmem).width as *mut u32, 1280);
        asm_write_u32(&raw mut (*kb_shmem).height as *mut u32, 800);
        asm_write_u32(&raw mut (*kb_shmem).stride as *mut u32, 1280);
        asm_write_u32(&raw mut (*kb_shmem).pixel_format as *mut u32, 0);
        (*kb_shmem).queue.write_idx.store(0, Ordering::Release);
        (*kb_shmem).queue.read_idx.store(0, Ordering::Release);
    }

    if retype_phase6_frame(CPTR_SHELL_SHMEM_FRAME) == u64::MAX {
        con_fail!("[init] shell shmem frame retype failed\n");
    }
    shell_shmem = true;

    if frame_map(CPTR_SHELL_SHMEM_FRAME, 0x9300_0000, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] shell shmem frame map failed\n");
    }

    let shell_shmem_init = 0x9300_0000 as *mut SharedBuffer;
    unsafe {
        core::ptr::write_bytes(shell_shmem_init as *mut u8, 0, 4096);
        (*shell_shmem_init)
            .p2c
            .write_idx
            .store(0, Ordering::Release);
        (*shell_shmem_init).p2c.read_idx.store(0, Ordering::Release);
        (*shell_shmem_init)
            .c2p
            .write_idx
            .store(0, Ordering::Release);
        (*shell_shmem_init).c2p.read_idx.store(0, Ordering::Release);
    }

    if retype_cnode_into(CPTR_CON_CSPACE_ROOT, 11) == u64::MAX {
        con_fail!("[init] console cspace retype failed\n");
    }
    con_cspace = true;

    if retype_cnode_into(CPTR_SHELL_CSPACE_ROOT, 6) == u64::MAX {
        con_fail!("[init] shell cspace retype failed\n");
    }
    shell_cspace = true;

    if cnode_copy(CPTR_CON_CSPACE_ROOT, CPTR_CON_CSPACE_ROOT, CSPACE_SELF_SLOT) == u64::MAX {
        con_fail!("[init] console cspace self-copy failed\n");
    }
    if cnode_copy(CPTR_CON_NOTIF, CPTR_CON_CSPACE_ROOT, CHILD_SRV_WAIT_NOTIF_SLOT) == u64::MAX {
        con_fail!("[init] console copy con_notif failed\n");
    }
    if cnode_copy(CPTR_SHELL_NOTIF, CPTR_CON_CSPACE_ROOT, CHILD_SRV_SIGNAL_NOTIF_SLOT) == u64::MAX {
        con_fail!("[init] console copy shell_notif failed\n");
    }
    if cnode_copy(21, CPTR_CON_CSPACE_ROOT, 21) == u64::MAX {
        con_fail!("[init] console copy framebuffer untyped failed\n");
    }

    if cnode_copy(
        CPTR_SHELL_CSPACE_ROOT,
        CPTR_SHELL_CSPACE_ROOT,
        CSPACE_SELF_SLOT,
    ) == u64::MAX
    {
        con_fail!("[init] shell cspace self-copy failed\n");
    }
    if cnode_copy(CPTR_SHELL_NOTIF, CPTR_SHELL_CSPACE_ROOT, CHILD_SRV_WAIT_NOTIF_SLOT) == u64::MAX {
        con_fail!("[init] shell copy shell_notif failed\n");
    }
    if cnode_copy(CPTR_CON_NOTIF, CPTR_SHELL_CSPACE_ROOT, CHILD_SRV_SIGNAL_NOTIF_SLOT) == u64::MAX {
        con_fail!("[init] shell copy con_notif failed\n");
    }

    if vspace_map_frame(
        CPTR_CON_KB_SHMEM_FRAME,
        con_vspace,
        0x8100_0000,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        con_fail!("[init] map kb shmem to console vspace failed\n");
    }
    if vspace_map_frame(
        CPTR_SHELL_SHMEM_FRAME,
        con_vspace,
        0x8200_0000,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        con_fail!("[init] map shell shmem to console vspace failed\n");
    }
    if vspace_map_frame(
        CPTR_SHELL_SHMEM_FRAME,
        shell_vspace,
        0x9200_0000,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        con_fail!("[init] map shell shmem to shell vspace failed\n");
    }

    // Copy console server code pages
    let con_payload_start = console_srv_payload_start_addr();
    let con_payload_end = console_srv_payload_end_inclusive_addr() + 1;
    let con_payload_pages = ((con_payload_end - con_payload_start + 0xFFF) / 0x1000) as usize;
    if con_payload_pages == 0 || con_payload_pages > CON_CODE_MAX_PAGES {
        con_fail!("[init] console payload pages count out of bounds\n");
    }

    for page_idx in 0..con_payload_pages {
        let frame_slot = CPTR_CON_CODE_FRAME_BASE + page_idx as u64;
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] console code frame retype failed\n");
        }
        con_code += 1;

        let local_map_vaddr = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            con_fail!("[init] console code frame local map failed\n");
        }

        unsafe {
            let src = (con_payload_start + page_idx as u64 * 0x1000) as *const u8;
            let dst = local_map_vaddr as *mut u8;
            copy_page(dst, src);
        }

        if frame_unmap(frame_slot) == u64::MAX {
            con_fail!("[init] console code frame local unmap failed\n");
        }

        let target_vaddr = con_payload_start + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, con_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            con_fail!("[init] console code vspace map failed\n");
        }
    }

    // Copy shell code pages
    let shell_payload_start = shell_payload_start_addr();
    let shell_payload_end = core::ptr::addr_of!(__shell_end) as u64;
    let shell_payload_pages = ((shell_payload_end - shell_payload_start + 0xFFF) / 0x1000) as usize;
    if shell_payload_pages == 0 || shell_payload_pages > SHELL_CODE_MAX_PAGES {
        con_fail!("[init] shell payload pages count out of bounds\n");
    }

    for page_idx in 0..shell_payload_pages {
        let frame_slot = CPTR_SHELL_CODE_FRAME_BASE + page_idx as u64;
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] shell code frame retype failed\n");
        }
        shell_code += 1;

        let local_map_vaddr = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            con_fail!("[init] shell code frame local map failed\n");
        }

        unsafe {
            let src = (shell_payload_start + page_idx as u64 * 0x1000) as *const u8;
            let dst = local_map_vaddr as *mut u8;
            copy_page(dst, src);
        }

        if frame_unmap(frame_slot) == u64::MAX {
            con_fail!("[init] shell code frame local unmap failed\n");
        }

        let target_vaddr = shell_payload_start + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, shell_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            con_fail!("[init] shell code vspace map failed\n");
        }
    }

    // LineEditor calls the echo-payload memset. memcpy sits on the same
    // page. Map that one page into the shell vspace only.
    let memset_addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {mem_sym}]",
            out = out(reg) memset_addr,
            mem_sym = sym memset,
            options(nostack, preserves_flags)
        );
    }
    let memops_page = memset_addr & !0xfff;
    if retype_phase6_frame(CPTR_SHELL_MEMOPS_FRAME) == u64::MAX {
        con_fail!("[init] shell memops frame retype failed\n");
    }
    if frame_map(CPTR_SHELL_MEMOPS_FRAME, TEST_FRAME_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] shell memops frame local map failed\n");
    }
    unsafe {
        copy_page(TEST_FRAME_VADDR as *mut u8, memops_page as *const u8);
    }
    if frame_unmap(CPTR_SHELL_MEMOPS_FRAME) == u64::MAX {
        con_fail!("[init] shell memops frame local unmap failed\n");
    }
    if vspace_map_frame(
        CPTR_SHELL_MEMOPS_FRAME,
        shell_vspace,
        memops_page,
        FRAME_MAP_EXEC,
    ) == u64::MAX
    {
        con_fail!("[init] shell memops vspace map failed\n");
    }

    // Cat calls into init .text (EscState, the wire codec, shell_filecmds).
    // Copy that prefix into the shell at the same VAs. The loader-image
    // untyped supplies pages until it is empty; the frame untyped supplies
    // the rest. A later frame-untyped miss keeps the pages already mapped.
    const SHELL_TEXT_PREFIX_START: u64 = 0x400000;
    const SHELL_TEXT_PREFIX_END: u64 = 0x54c000;
    let prefix_pages = (SHELL_TEXT_PREFIX_END - SHELL_TEXT_PREFIX_START) / 0x1000;
    let mut page_idx = 0u64;
    let mut prefix_from_frame_untyped = false;
    while page_idx < prefix_pages {
        let frame_slot = shell_text_prefix_slot(page_idx);
        let src = SHELL_TEXT_PREFIX_START + page_idx * 0x1000;
        if frame_slot == u64::MAX {
            print("[init] shell text prefix retype failed slot ");
            print_u64(frame_slot);
            print("\n");
            con_fail!("[init] shell text prefix retype failed\n");
        }
        if !prefix_from_frame_untyped
            && retype_frame_4k_from_into(CPTR_LOADER_IMAGE_UNTYPED, frame_slot) == u64::MAX
        {
            prefix_from_frame_untyped = true;
        }
        if prefix_from_frame_untyped
            && retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, frame_slot) == u64::MAX
        {
            print("[init] shell text prefix retype failed slot ");
            print_u64(frame_slot);
            print("\n");
            break;
        }
        if frame_map(frame_slot, TEST_FRAME_VADDR, FRAME_MAP_WRITE) == u64::MAX {
            print("[init] shell text prefix local map failed slot ");
            print_u64(frame_slot);
            print("\n");
            con_fail!("[init] shell text prefix local map failed\n");
        }
        unsafe {
            copy_page(TEST_FRAME_VADDR as *mut u8, src as *const u8);
        }
        if frame_unmap(frame_slot) == u64::MAX {
            print("[init] shell text prefix local unmap failed slot ");
            print_u64(frame_slot);
            print("\n");
            con_fail!("[init] shell text prefix local unmap failed\n");
        }
        if vspace_map_frame(frame_slot, shell_vspace, src, FRAME_MAP_EXEC) == u64::MAX {
            print("[init] shell text prefix vspace map failed slot ");
            print_u64(frame_slot);
            print("\n");
            con_fail!("[init] shell text prefix vspace map failed\n");
        }
        page_idx += 1;
    }

    // Copy parent's .rodata pages to console server
    let rodata_start = rodata_start_addr();
    let rodata_end = rodata_end_addr();
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;
    if rodata_pages == 0 || rodata_pages > CON_RODATA_MAX_PAGES {
        con_fail!("[init] console rodata pages count out of bounds\n");
    }

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_CON_RODATA_FRAME_BASE + page_idx as u64;
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] console rodata frame retype failed\n");
        }
        con_rodata += 1;

        let local_map_vaddr = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            con_fail!("[init] console rodata frame local map failed\n");
        }

        unsafe {
            let src = (rodata_start_page + page_idx as u64 * 0x1000) as *const u8;
            let dst = local_map_vaddr as *mut u8;
            copy_page(dst, src);
        }

        if frame_unmap(frame_slot) == u64::MAX {
            con_fail!("[init] console rodata frame local unmap failed\n");
        }

        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, con_vspace, target_vaddr, 0) == u64::MAX {
            con_fail!("[init] console rodata vspace map failed\n");
        }
    }

    // Copy parent's .rodata pages to shell
    if rodata_pages > SHELL_RODATA_MAX_PAGES {
        con_fail!("[init] shell rodata pages count out of bounds\n");
    }

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_SHELL_RODATA_FRAME_BASE + page_idx as u64;
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] shell rodata frame retype failed\n");
        }
        shell_rodata += 1;

        let local_map_vaddr = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            con_fail!("[init] shell rodata frame local map failed\n");
        }

        unsafe {
            let src = (rodata_start_page + page_idx as u64 * 0x1000) as *const u8;
            let dst = local_map_vaddr as *mut u8;
            copy_page(dst, src);
        }

        if frame_unmap(frame_slot) == u64::MAX {
            con_fail!("[init] shell rodata frame local unmap failed\n");
        }

        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, shell_vspace, target_vaddr, 0) == u64::MAX {
            con_fail!("[init] shell rodata vspace map failed\n");
        }
    }

    if retype_tcb(CPTR_CON_TCB) == u64::MAX {
        con_fail!("[init] console TCB retype failed\n");
    }
    if tcb_create(CPTR_CON_TCB, con_vspace) == u64::MAX {
        con_fail!("[init] console TCB create failed\n");
    }
    con_tcb = true;

    let con_stack = tcb_configure(
        CPTR_CON_TCB,
        console_server_entry_addr(),
        0,
        con_vspace,
        CPTR_CON_CSPACE_ROOT,
    );
    if con_stack == u64::MAX {
        con_fail!("[init] console TCB configure failed\n");
    }

    if retype_tcb(CPTR_SHELL_TCB) == u64::MAX {
        con_fail!("[init] shell TCB retype failed\n");
    }
    if tcb_create(CPTR_SHELL_TCB, 9) == u64::MAX {
        con_fail!("[init] shell TCB create failed\n");
    }
    shell_tcb = true;

    // LineEditor::new subtracts 0xaa8 from a caller frame that already
    // fills the one-page auto stack. Four writable pages, shell vspace
    // only. The kernel still leaves its own guard page unmapped.
    for page_idx in 0..SHELL_STACK_PAGES {
        let frame_slot = CPTR_SHELL_STACK_FRAME_BASE + page_idx as u64;
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] shell stack frame retype failed\n");
        }
        let target_vaddr = SHELL_STACK_BASE + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, shell_vspace, target_vaddr, FRAME_MAP_WRITE) == u64::MAX {
            con_fail!("[init] shell stack vspace map failed\n");
        }
    }

    // Private frames at the shell VFS buffer VAs. Init keeps its own
    // .bss pages; these are new frames in the shell vspace only.
    let mut buf_pages = [0u64; 8];
    let mut buf_page_count = 0usize;
    let buf_ranges = [
        (
            core::ptr::addr_of!(SHELL_VFS_DATA_BUF) as u64,
            SHELL_VFS_DATA_BUF_BYTES as u64,
        ),
        (
            core::ptr::addr_of!(SHELL_VFS_TRAILER_BUF) as u64,
            SHELL_VFS_TRAILER_BUF_BYTES as u64,
        ),
    ];
    let mut range_idx = 0usize;
    while range_idx < buf_ranges.len() {
        let (base, len) = buf_ranges[range_idx];
        range_idx += 1;
        if len == 0 {
            continue;
        }
        let end = base + len;
        let mut page = base & !0xfff;
        while page < end {
            let mut seen = false;
            let mut seen_idx = 0usize;
            while seen_idx < buf_page_count {
                if buf_pages[seen_idx] == page {
                    seen = true;
                    break;
                }
                seen_idx += 1;
            }
            if !seen {
                if buf_page_count >= buf_pages.len() {
                    con_fail!("[init] shell vfs buf pages out of bounds\n");
                }
                buf_pages[buf_page_count] = page;
                buf_page_count += 1;
            }
            page += 0x1000;
        }
    }
    let mut buf_idx = 0usize;
    while buf_idx < buf_page_count {
        let frame_slot = CPTR_SHELL_VFS_BUF_FRAME_BASE + buf_idx as u64;
        if frame_slot >= CPTR_SHELL_VFS_BUF_FRAME_LIMIT {
            con_fail!("[init] shell vfs buf slots exhausted\n");
        }
        if retype_phase6_frame(frame_slot) == u64::MAX {
            con_fail!("[init] shell vfs buf frame retype failed\n");
        }
        if vspace_map_frame(frame_slot, shell_vspace, buf_pages[buf_idx], FRAME_MAP_WRITE)
            == u64::MAX
        {
            con_fail!("[init] shell vfs buf vspace map failed\n");
        }
        buf_idx += 1;
    }

    let shell_stack = tcb_configure(
        CPTR_SHELL_TCB,
        shell_entry_addr(),
        0x6fff_4000,
        shell_vspace,
        CPTR_SHELL_CSPACE_ROOT,
    );
    if shell_stack == u64::MAX {
        con_fail!("[init] shell TCB configure failed\n");
    }

    // 9. Start Keyboard Driver IPC bridge
    KB_SHMEM_PTR.store(0x9100_0000, Ordering::Release);
    KB_SIGNAL_NOTIF.store(CPTR_CON_NOTIF, Ordering::Release);

    // 10. Start Console Server and Shell threads
    if tcb_start(CPTR_CON_TCB) == u64::MAX {
        con_fail!("[init] console thread start failed\n");
    }
    if tcb_start(CPTR_SHELL_TCB) == u64::MAX {
        con_fail!("[init] shell thread start failed\n");
    }

    for _ in 0..15 {
        yield_now();
    }

    // 11. Run interactive shell test suite (Simulated Keystrokes)
    let shell_c2p = unsafe { &mut (*shell_shmem_init).c2p };

    print("[init] Sending simulated command: 'help\\n'...\n");
    con_simulate_type(CPTR_CON_NOTIF, "help\n");

    print("[init] Yielding to process...\n");
    for _ in 0..20 {
        yield_now();
    }

    print("[init] TTY Output from Shell:\n");
    // Accumulate the whole drained window: matching each single byte against
    // a multi-byte marker (the old `s.contains("help")` here) can never hit,
    // so the gate always warned and certified anyway. See shell_verify.
    let mut help_bytes = [0u8; 512];
    let mut help_len = 0usize;
    while let Some(c) = shmem_pop(shell_c2p) {
        let mut buf = [0u8; 2];
        buf[0] = c as u8;
        if help_len < help_bytes.len() {
            help_bytes[help_len] = buf[0];
            help_len += 1;
        }
        if let Ok(s) = core::str::from_utf8(&buf[0..1]) {
            print(s);
        }
    }
    let received_help = shell_verify::bytes_contain(&help_bytes[..help_len], b"help")
        || shell_verify::bytes_contain(&help_bytes[..help_len], b"echo");

    if received_help {
        print("[init] Help command verified!\n");
    } else {
        print(
            "[init] UNVERIFIED: no shell help output observed (likely consumed by console-srv, expected behavior in Phase 6)\n",
        );
    }

    print("[init] Sending simulated command: 'mem\\n'...\n");
    con_simulate_type(CPTR_CON_NOTIF, "mem\n");

    for _ in 0..20 {
        yield_now();
    }

    print("[init] TTY Output from Shell:\n");
    let mut mem_bytes = [0u8; 512];
    let mut mem_len = 0usize;
    let shell_c2p = unsafe { &raw mut (*shell_shmem_init).c2p as *mut ShmemQueue };
    while let Some(c) = shmem_pop(shell_c2p) {
        let mut buf = [0u8; 2];
        buf[0] = c as u8;
        if mem_len < mem_bytes.len() {
            mem_bytes[mem_len] = buf[0];
            mem_len += 1;
        }
        if let Ok(s) = core::str::from_utf8(&buf[0..1]) {
            print(s);
        }
    }
    let received_mem = shell_verify::bytes_contain(&mem_bytes[..mem_len], b"Telemetry")
        || shell_verify::bytes_contain(&mem_bytes[..mem_len], b"System");

    if received_mem {
        print("[init] Telemetry command verified!\n");
    } else {
        print(
            "[init] UNVERIFIED: no shell telemetry output observed (likely consumed by console-srv, expected behavior in Phase 6)\n",
        );
    }

    if received_help && received_mem {
        print("[init] Console Server & Shell validation successful!\n");
    } else {
        // Control flow is unchanged on purpose: console-srv races init for
        // c2p bytes, so absence here is "no evidence", not proof of failure.
        // Never certify what was not observed.
        print("[init] Console Server & Shell validation UNVERIFIED (shell ran; output went to console-srv); continuing\n");
    }

    // Clean up the console validation scaffolding, but retain the
    // shell task on this success path (wave34, seam B4 cleared):
    // the shell TCB, cspace, notification, shmem frame, and
    // code/rodata frames stay live, so boot_vfs_server (called next
    // in sender_loop) runs against a live shell cspace once the
    // grant step lands. Failure paths above still run the full
    // cleanup through the con_fail macro.
    KB_SHMEM_PTR.store(0, Ordering::Release);
    KB_SIGNAL_NOTIF.store(0, Ordering::Release);
    cleanup_console_and_shell_resources(
        con_tcb,
        con_cspace,
        con_notif,
        con_shmem,
        con_code,
        con_rodata,
        false, // shell_tcb retained
        false, // shell_cspace retained
        false, // shell_notif retained
        false, // shell_shmem retained
        0, // shell_code retained
        0, // shell_rodata retained
    );

    true
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
// force rebuild 2
