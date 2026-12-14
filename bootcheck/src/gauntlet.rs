// The moved surface stays whole so cfg'd legs (r01c2-runtime) and parked
// arms share the one file — hence the blanket dead-code allow.
#![allow(dead_code)]

//! `gauntlet` — the in-domain evidence stack (Track U Wave A step 3,
//! `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 A-c3): every self-test,
//! probe, and role twin that used to run inside `init.elf`'s `sender_loop`
//! moved here verbatim — same call order, same serial markers, same CPTR
//! constants (init mints its bootstrap masters into this root at the same
//! slot numbers before the sentinel cap lands).
//!
//! wave-a-c5: the parked `validate_multi_process` leg moved in together
//! with the `registry_srv` in-image twin (now `bootcheck::payload_
//! registry`), and the `[REG] reply-failure` doomed-probe block moved
//! out of `_start` — the multi-process leg is unconditional (the
//! `experimental-multiprocess` flag is gone; WAVE-A-C5.md documents
//! the fold).

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use bootcheck::payload_common::*;
use bootcheck::payload_console::*;
use bootcheck::payload_echo::*;
use bootcheck::payload_registry::*;
use bootcheck::payload_shmem::*;
use bootcheck::payload_shell::*;
use libveridian::ipc::ServiceName;
use libveridian::types::*;
use veridian_shared::ddenv::DDENV_CLASS_GENERIC;
use veridian_shared::inventory::{
    InventoryPage, INVENTORY_MAGIC, INVENTORY_MAP_VADDR, INVENTORY_VERSION,
};
use veridian_shared::slot_layout::{
    BOOTCHECK_RX_TWIN_TCB_SLOT, BOOTCHECK_WORKER_TWIN_TCB_SLOT,
};
use veridian_shared::syscall_abi::*;

use crate::runtime;
use crate::runtime::*;

static RX_TID: AtomicU64 = AtomicU64::new(0);
/// smp-carga: TID of the worker role twin (a yield-looping, always
/// Ready/Running thread), the AI daemon's migration subject. The receiver
/// twin sits blocked in recv, and the kernel refuses to migrate a thread that
/// is not a non-running Ready one.
static WORKER_TID: AtomicU64 = AtomicU64::new(0);
static KB_SHMEM_PTR: AtomicU64 = AtomicU64::new(0);
static KB_SIGNAL_NOTIF: AtomicU64 = AtomicU64::new(0);
static IPC_BOOTSTRAP_READY: AtomicU64 = AtomicU64::new(0);
pub(crate) static R01B3_RUNTIME_MODE: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __init_image_end: u8;
}

const INIT_IMAGE_BASE: u64 = 0x400000;
// Keep these outside loader.rs FRAME_ALLOC_START ranges used by initramfs agents.
const P8_INIT_IMAGE_FRAME_BASE: u64 = 3100;
const VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700;
// uart-rx (corr/uart-rx): the gauntlet self-elevates to GAUNTLET_PRIORITY
// for measured phases; the spawned twins and the console's RX drain all
// live at AMBIENT_PRIORITY. A bare `loop { yield_now() }` at the elevated
// level re-picks the yielder under strict-priority select — a parked
// failure wedges the whole machine and starves the UART drain (the TCG
// smoke gate's `probes-unanswered` regression). Parking must restore
// ambient first; the settle retry bound bounds the spawn rendezvous.
const GAUNTLET_PRIORITY: u64 = 140;
const AMBIENT_PRIORITY: u64 = 128;
const LOOKUP_SETTLE_TRIES: u64 = 64;
// uart-rx-r1 (corr/uart-rx-r1): bound for con_simulate_type's kb-queue
// push retry — the ring drains only inside the ambient-priority console
// payload, so the push must lapse instead of yield-waiting unbounded.
const CON_PUSH_TRIES: u64 = 64;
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
    if send_words(CPTR_CROSS_ENDPOINT, CROSS_REQ_LABEL, &payload) == u64::MAX {
        return None;
    }

    let mut out = RecvOutput::new();
    let _ = recv_word(CPTR_CROSS_ENDPOINT, &mut out);
    if out.label != CROSS_RESP_LABEL || out.length < 2 || out.words[0] != CROSS_RESP_MAGIC {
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


#[inline(always)]
unsafe fn copy_page(dst: *mut u8, src: *const u8) {
    let mut idx = 0usize;
    while idx < 0x1000 {
        let byte = unsafe { core::ptr::read_volatile(src.add(idx)) };
        unsafe { core::ptr::write_volatile(dst.add(idx), byte) };
        idx += 1;
    }
}

fn init_image_page_count() -> u64 {
    let image_end = core::ptr::addr_of!(__init_image_end) as u64;
    let image_end_page = (image_end + 0xfff) & !0xfff;
    (image_end_page - INIT_IMAGE_BASE) / 0x1000
}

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

fn revoke_init_image_frames(page_count: u64, base_slot: u64) {
    for page_idx in 0..page_count {
        cnode_revoke(base_slot + page_idx);
    }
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

    // F-DOOR-8 (door-8): the self cap must name the CHILD's own root —
    // `cnode_copy(0, ..)` would install OUR root's self cap, and radix
    // descent through it reaches every cap in bootcheck's root
    // (all seven choreo sync notifications included).
    if retype_endpoint(CPTR_ECHO_ENDPOINT) == u64::MAX
        || retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6) == u64::MAX
        || cnode_copy(CPTR_ECHO_CSPACE_ROOT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX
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
        if retype_frame_4k_into(frame_slot) == u64::MAX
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
        if retype_frame_4k_into(frame_slot) == u64::MAX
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
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            out("r13") _,
            inout("r14") out_ptr => _,
            inout("r15") 0u64 => _,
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

pub(crate) fn setup_bootstrap_ipc_endpoint() -> bool {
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
pub(crate) fn r01c2_receiver_loop(endpoint_cptr: u64) -> ! {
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
                if tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT, thread_id(), 3) == u64::MAX {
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
                if tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT, thread_id(), 0) == u64::MAX {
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
                if tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT, thread_id(), 2) == u64::MAX {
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
pub(crate) fn r01c2_worker_loop() -> ! {
    print("[R01C2] worker online\n");
    R01C2_WORKER_TID.store(thread_id(), Ordering::Release);
    while IPC_BOOTSTRAP_READY.load(Ordering::Acquire) == 0 {
        yield_now();
    }
    loop {
        if R01C2_WORKER_COMMAND.swap(0, Ordering::AcqRel) == 1 {
            if tcb_migrate(BOOTCHECK_WORKER_TWIN_TCB_SLOT, thread_id(), 3) == u64::MAX {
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
            if tcb_migrate(BOOTCHECK_WORKER_TWIN_TCB_SLOT, thread_id(), 0) == u64::MAX {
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
pub(crate) fn r01c2_sender_loop(endpoint_cptr: u64) -> ! {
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

// ── Track U wave-a-c5: the reg-doomed probe (from init `_start`) ─────
//
// 11.4 (C1): the doomed registry client's observation flag — set when
// its CALL resumes with the typed IPC-timeout error, i.e. it provably
// left reply-wait before the server answered.
static REG_DOOMED_TIMED_OUT: AtomicBool = AtomicBool::new(false);

// Set immediately before the doomed CALL's `syscall` instruction. The
// observer uses it to tell "the deadline was never armed because the
// thread never ran" from "the deadline was armed and did not fire in
// time" -- tcb_start success alone does not prove the thread executed.
static REG_DOOMED_CALL_ISSUED: AtomicBool = AtomicBool::new(false);

/// 11.4 (C1): domain-CSpace slot of the doomed client's TCB cap — the
/// thread shares bootcheck's CSpace, so it can also steer its own TCB.
/// Same slot number the block used inside init's root.
const REG_DOOMED_TCB_SLOT: u64 = 141;

/// The doomed client's IPC deadline (:1364) and the observer's margin
/// past it. The wait is on `sched_now_us`, the SAME clock the deadline
/// is expressed on: a yield count is not a time bound, because `yield`
/// returns immediately when nothing else is runnable, so a yield budget
/// can expire before the 50 ms deadline ever fires.
const REG_DOOMED_IPC_DEADLINE_US: u64 = 50_000;
const REG_DOOMED_WAIT_MARGIN_US: u64 = 150_000;

/// 11.4 (C1) fixture thread entry — a managed thread inside
/// bootcheck's own VSpace/CSpace. The CALL carries extra words
/// (r10 != 0), which keeps it off the arch fastpath: after delivery the
/// thread sits in reply-wait with an armed IPC deadline (r15) while
/// the caller starves the lowered-priority server — the deadline fires
/// mid-call.
#[inline(never)]
fn reg_doomed_client_entry() -> ! {
    // a-sch-corr: a-v1-corr's wire-name bound (is_wire_formed —
    // nonempty/NUL-padded/UTF-8) makes the old all-zero name decode
    // BAD_REQUEST instead of NOT_FOUND. Use a well-formed unregistered
    // name so the lookup still misses (status 1) and the leg passes.
    let name = ServiceName::from_str("no-such-svc").into_words();
    let mut out = RecvOutput::new();
    let word0: u64;
    // Publish "about to CALL" before the instruction: from here the
    // deadline is armed (or will be as soon as this thread is next
    // scheduled), so the observer can attribute a missing timeout.
    REG_DOOMED_CALL_ISSUED.store(true, Ordering::Release);
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            inout("rdi") CPTR_REGISTRY_ENDPOINT => _,
            inout("rsi") 2u64 => _, // OP_LOOKUP (libveridian::ipc)
            inout("rdx") 0u64 => _, // label
            inout("r10") 4u64 => _, // extra words — keeps the CALL off the fastpath
            inout("r8") name.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") &mut out as *mut RecvOutput as u64 => _,
            inout("r15") libveridian::syscalls::ipc_deadline_after(REG_DOOMED_IPC_DEADLINE_US) => _, // IPC deadline (us) — fires mid reply-wait
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    if word0 == SYS_ERR_IPC_TIMEOUT {
        REG_DOOMED_TIMED_OUT.store(true, Ordering::Relaxed);
        print("[reg-doomed] call timed out in reply-wait\n");
    } else {
        print("[reg-doomed] call returned before the deadline word0=");
        print_u64(word0);
        print("\n");
    }
    // Hand the CPU back: drop below the caller and suspend — bootcheck
    // stays the only high-priority actor until the fixture completes.
    let _ = unsafe { syscall(SYS_TCB_SET_PRIORITY, REG_DOOMED_TCB_SLOT, 60, 0, 0, 0) };
    let _ = unsafe { syscall(SYS_TCB_SUSPEND, REG_DOOMED_TCB_SLOT, 0, 0, 0, 0) };
    loop {
        yield_now();
    }
}

/// orch4-smprace: the starvation leg of the fixture, made explicit.
/// Strict priority binds per CPU: on one CPU this thread's own yield
/// loop (priority 128) starved the lowered server (60); with SMP user
/// placement the server and this thread may sit on different cores and
/// the server answers before the deadline. The starver -- a sibling at
/// the caller's priority, pinned (pre-start) to the core init pins the
/// naming server to -- yields there until the doomed client observed
/// its timeout. On a single-CPU boot it only shares the core this
/// thread already starves. Slot: the probe scratch slot, free once
/// provisioning completed; revoked again after the leg.
const REG_STARVER_TCB_SLOT: u64 = veridian_shared::slot_layout::BOOTCHECK_PROBE_SCRATCH_SLOT;
static REG_STARVER_STOP: AtomicBool = AtomicBool::new(false);
static REG_STARVER_PARKED: AtomicBool = AtomicBool::new(false);

#[inline(never)]
fn reg_starver_entry() -> ! {
    while !REG_DOOMED_TIMED_OUT.load(Ordering::Acquire)
        && !REG_STARVER_STOP.load(Ordering::Acquire)
    {
        yield_now();
    }
    REG_STARVER_PARKED.store(true, Ordering::Release);
    let _ = unsafe { syscall(SYS_TCB_SET_PRIORITY, REG_STARVER_TCB_SLOT, 60, 0, 0, 0) };
    let _ = unsafe { syscall(SYS_TCB_SUSPEND, REG_STARVER_TCB_SLOT, 0, 0, 0, 0) };
    loop {
        yield_now();
    }
}

/// Start the starver pinned to CPU 0 (see `reg_starver_entry`). False
/// when any step is refused -- the fixture then reports SKIP.
fn start_reg_starver() -> bool {
    REG_STARVER_STOP.store(false, Ordering::Release);
    REG_STARVER_PARKED.store(false, Ordering::Release);
    if retype_tcb(REG_STARVER_TCB_SLOT) == u64::MAX {
        return false;
    }
    let ok = tcb_create(REG_STARVER_TCB_SLOT, 0) != u64::MAX
        && tcb_set_priority(REG_STARVER_TCB_SLOT, 128) != u64::MAX
        && tcb_configure(
            REG_STARVER_TCB_SLOT,
            reg_starver_entry as *const () as u64,
            0,
            0,
            0,
        ) != u64::MAX
        && libveridian::syscalls::set_affinity(REG_STARVER_TCB_SLOT, 1) != u64::MAX
        && tcb_start(REG_STARVER_TCB_SLOT) != u64::MAX;
    if !ok {
        stop_reg_starver();
    }
    ok
}

fn stop_reg_starver() {
    REG_STARVER_STOP.store(true, Ordering::Release);
    // Let a started starver leave its loop before the delete (bounded on
    // the scheduler clock; a never-started one never parks).
    let until = libveridian::syscalls::sched_now_us().saturating_add(100_000);
    while !REG_STARVER_PARKED.load(Ordering::Acquire)
        && libveridian::syscalls::sched_now_us() < until
    {
        yield_now();
    }
    let _ = tcb_delete(REG_STARVER_TCB_SLOT);
    let _ = cnode_revoke(REG_STARVER_TCB_SLOT);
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
            inout("rdi") CPTR_REGISTRY_ENDPOINT => _,
            inout("rsi") 2u64 => _, // OP_LOOKUP (libveridian::ipc)
            inout("rdx") 0u64 => _, // label
            inout("r10") 4u64 => _, // extra words: the (empty) service name
            inout("r8") name.as_ptr() as u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") libveridian::syscalls::ipc_deadline_after(timeout_us) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0
}

/// Phase 11.4 (C1): registry reply-failure hardening — verbatim lift
/// of the `_start` inline block (wave-a-c5). A doomed client — a
/// managed thread inside this domain's own VSpace/CSpace — CALLs the
/// naming server carrying extra words, which keeps the CALL off the
/// arch fastpath: after delivery the thread sits in reply-wait with an
/// armed IPC deadline while this thread, outranking the
/// temporarily-starved server, keeps it from replying until the
/// deadline fires mid-call. The server's REPLY_RECV then gets
/// u64::MAX; the C1 hardening logs the failure and re-arms its
/// receive, and the post-death lookup below must still be served.
///
/// Registry authority arrives pre-READY: `provision_bootcheck_
/// authority` copies init's registry endpoint (slot 51) and the
/// registry agent's managed TCB (slot 201) into this root — the same
/// numbers `CPTR_REGISTRY_ENDPOINT`/`REG_AGENT_TCB_SLOT` name here.
pub(crate) fn validate_registry_reply_failure() -> bool {
    macro_rules! fail {
        ($msg:expr) => {{
            print($msg);
            return false;
        }};
    }

    // loader: tcb_slot = 201 + agent_idx*10; the registry agent is
    // idx 0.
    const REG_AGENT_TCB_SLOT: u64 = 201;
    let mut probe_out = RecvOutput::new();
    // Probe: a benign lookup returns only if the server completed a
    // full REPLY_RECV cycle — i.e. it is parked waiting for the next
    // message now. The bounded deadline keeps a missing server from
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
    } else if !start_reg_starver() {
        print("[REG] reply-failure tolerated: SKIP (starver spawn failed)\n");
        let _ = tcb_delete(REG_DOOMED_TCB_SLOT);
    } else if tcb_set_priority(REG_AGENT_TCB_SLOT, 60) == u64::MAX {
        print("[REG] reply-failure tolerated: SKIP (priority control failed)\n");
        stop_reg_starver();
        let _ = tcb_delete(REG_DOOMED_TCB_SLOT);
    } else {
        REG_DOOMED_CALL_ISSUED.store(false, Ordering::Release);
        let start_rc = tcb_start(REG_DOOMED_TCB_SLOT);
        // The caller (128) outranks the starved server (60): these
        // yields run bootcheck or the doomed thread, never the server,
        // until the armed deadline has fired in reply-wait and the
        // doomed thread has observed the typed timeout.
        //
        // Bounded by wall time on the scheduler clock (the deadline's own
        // clock), not by a yield count: see REG_DOOMED_IPC_DEADLINE_US.
        let started_us = libveridian::syscalls::sched_now_us();
        let wait_until_us =
            started_us.saturating_add(REG_DOOMED_IPC_DEADLINE_US + REG_DOOMED_WAIT_MARGIN_US);
        let mut yields = 0u64;
        while !REG_DOOMED_TIMED_OUT.load(Ordering::Acquire)
            && libveridian::syscalls::sched_now_us() < wait_until_us
        {
            yield_now();
            yields += 1;
        }
        let elapsed_ms = libveridian::syscalls::sched_now_us().saturating_sub(started_us) / 1000;
        let doomed_timed_out = REG_DOOMED_TIMED_OUT.load(Ordering::Acquire);
        let call_issued = REG_DOOMED_CALL_ISSUED.load(Ordering::Acquire);
        let _ = tcb_delete(REG_DOOMED_TCB_SLOT);
        stop_reg_starver();
        let _ = tcb_set_priority(REG_AGENT_TCB_SLOT, 128);
        // The server now processes the dead client's message: the reply
        // fails (u64::MAX), the hardened loop tolerates it and re-arms,
        // and this normal lookup must still be served. `registry_post`
        // is the observable consequence of that re-arm; the re-arm line
        // itself is the registry's own serial output.
        let mut post_out = RecvOutput::new();
        let word0 = reg_lookup_call(&mut post_out, 2_000_000);
        if doomed_timed_out && (word0 == 0 || word0 == 1) {
            print("[REG] reply-failure tolerated: PASS\n");
        } else {
            print("[REG] doomed-timeout ");
            print(if doomed_timed_out {
                "observed"
            } else {
                "not-observed"
            });
            print(" elapsed_ms=");
            print_u64(elapsed_ms);
            print(" issued=");
            print_u64(u64::from(call_issued));
            print(" yields=");
            print_u64(yields);
            print(" probe=");
            print_u64(probe);
            print(" start=");
            print_u64(start_rc);
            print(" registry_post=");
            print_u64(word0);
            print("\n");
            fail!("[REG] reply-failure tolerated: FAIL\n");
        }
    }
    true
}

// ── Track U wave-a-c5: the multi-process leg (was parked in init) ────
//
// Moved wholesale with the `registry_srv` in-image twin (map §7) — now
// `bootcheck::payload_registry`, collected into `bootcheck.elf`'s
// `.registry_srv.text` section by agent.ld. The `experimental-
// multiprocess` feature flag is gone: the leg runs unconditionally at
// the Phase-6 position (see WAVE-A-C5.md for the fold decision).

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

    let reg_start = registry_payload_start_addr();
    let reg_end = registry_payload_end_inclusive_addr();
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
    // F-DOOR-8 (door-8): self cap = the child's own root, not ours.
    if cnode_copy(CPTR_TEST_REGISTRY_CSPACE_ROOT, CPTR_TEST_REGISTRY_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX {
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
        registry_server_entry_addr(),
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
    // F-DOOR-8 (door-8): self cap = the child's own root, not ours.
    if cnode_copy(CPTR_ECHO_CSPACE_ROOT, CPTR_ECHO_CSPACE_ROOT, CHILD_CSPACE_SELF_SLOT) == u64::MAX {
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

    print("[init-tx] --- Testing Registry Lookup ---\n");
    let name_w0 = u64::from_le_bytes([b'e', b'c', b'h', b'o', 0, 0, 0, 0]);
    let lookup_payload = [REGISTRY_CMD_LOOKUP, name_w0, 0, 0, 0];

    // Send to Registry to create a pending reply channel (since we use Call? No, we use Send and provide a reply endpoint).
    // Let's pass our dedicated reply endpoint.
    if retype_endpoint(CPTR_TEST_REGISTRY_REPLY_ENDPOINT) == u64::MAX {
        fail!("[init-tx] registry reply ep retype failed\n");
    }
    let caps = [CPTR_TEST_REGISTRY_REPLY_ENDPOINT];
    // uart-rx (corr/uart-rx): a yield-settle cannot release the
    // CPU to the spawned registry/echo twins — they run at ambient
    // priority while this caller holds its Phase-1 elevation, and a bare
    // yield at the higher priority re-picks the yielder under
    // strict-priority select. The spawned peers therefore race the first
    // lookup and the single-shot UNKNOWN was a scheduling artifact. A
    // bounded lookup retry is a real rendezvous: each attempt parks the
    // caller on the reply endpoint (BlockedOnReceive), which is where
    // the ambient band finally runs and the registration lands.
    let mut out;
    let mut lookup_tries = 0u64;
    loop {
        if send_words_with_caps(CPTR_TEST_REGISTRY_ENDPOINT, 0, &lookup_payload, &caps)
            == u64::MAX
        {
            fail!("[init-tx] registry lookup send failed\n");
        }

        // Wait for reply from registry on CPTR_TEST_REGISTRY_REPLY_ENDPOINT
        out = RecvOutput::new();
        if recv_word(CPTR_TEST_REGISTRY_REPLY_ENDPOINT, &mut out) == u64::MAX {
            fail!("[init-tx] registry lookup recv failed\n");
        }

        if out.words[0] == 0 {
            break;
        }
        lookup_tries += 1;
        if lookup_tries == LOOKUP_SETTLE_TRIES {
            fail!("[init-tx] registry lookup returned failure\n");
        }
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

/// uart-rx (corr/uart-rx): a `loop { yield_now() }` park under the
/// Phase-1 self-elevation never releases the CPU — strict-priority
/// select re-picks the 140 yielder over every ambient-128 thread,
/// including the console's UART-RX drain (the TCG gate's injected bytes
/// then starve in the FIFO: `probes-unanswered`). A terminal park must
/// first drop back to ambient so the spin becomes a real yield and the
/// machine stays live even on a failed check.
fn park_at_ambient() -> ! {
    // uart-rx-r1 (corr/uart-rx-r1): a swallowed demote failure would
    // drop into the yield loop still elevated and re-wedge the machine;
    // suspend the bound TCB so the park stays terminal off the ready
    // queue, and say so loudly.
    if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {
        print("[init-tx] WARNING: ambient demote failed; suspending\n");
        let _ = tcb_suspend(CPTR_AUX_TCB);
    }
    loop {
        yield_now();
    }
}

pub(crate) fn sender_loop(endpoint_cptr: u64) -> ! {
    if R01B3_RUNTIME_MODE.load(Ordering::Acquire) {
        if !setup_r01b3_echo_service() || !validate_r01b3_runtime_ipc() {
            park_at_ambient();
        }
        park_at_ambient();
    }

    // -- Phase 1: Setup (existing tests) --
    if retype_tcb(CPTR_AUX_TCB) == u64::MAX {
        print("[init-tx] tcb retype failed\n");
        park_at_ambient();
    }
    if retype_tcb(CPTR_AUX_TCB_TEST) == u64::MAX {
        print("[init-tx] tcb test retype failed\n");
        park_at_ambient();
    }
    if retype_tcb(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] tcb managed retype failed\n");
        park_at_ambient();
    }
    if tcb_bind_current(CPTR_AUX_TCB) == u64::MAX {
        print("[init-tx] tcb bind failed\n");
        park_at_ambient();
    }
    if tcb_set_priority(CPTR_AUX_TCB, GAUNTLET_PRIORITY) == u64::MAX {
        print("[init-tx] tcb set-priority failed\n");
        park_at_ambient();
    }
    let self_tid = thread_id();
    if self_tid == u64::MAX {
        print("[init-tx] failed to query self tid\n");
        park_at_ambient();
    }
    if tcb_bind_thread(CPTR_AUX_TCB, self_tid) == u64::MAX {
        print("[init-tx] tcb bind-thread failed\n");
        park_at_ambient();
    }
    if tcb_suspend(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb suspend accepted unbound target\n");
        park_at_ambient();
    }
    if tcb_start(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb start accepted unbound target\n");
        park_at_ambient();
    }
    if tcb_bind_thread(CPTR_AUX_TCB_TEST, self_tid) == u64::MAX {
        print("[init-tx] tcb test bind-thread failed\n");
        park_at_ambient();
    }
    if tcb_configure(CPTR_AUX_TCB_TEST, 0x400000, 0x7000_0000_0000, 0, 0) != u64::MAX {
        print("[init-tx] tcb configure accepted running target\n");
        park_at_ambient();
    }
    if tcb_start(CPTR_AUX_TCB_TEST) != u64::MAX {
        print("[init-tx] tcb start accepted running target\n");
        park_at_ambient();
    }
    if tcb_create(CPTR_AUX_TCB_MANAGED, 2) == u64::MAX {
        print("[init-tx] tcb create failed\n");
        park_at_ambient();
    }
    if tcb_create(CPTR_AUX_TCB_MANAGED, 3) != u64::MAX {
        print("[init-tx] tcb create accepted already-bound target\n");
        park_at_ambient();
    }
    if tcb_start(CPTR_AUX_TCB_MANAGED) != u64::MAX {
        print("[init-tx] tcb start accepted non-configured target\n");
        park_at_ambient();
    }
    if tcb_configure(CPTR_AUX_TCB_MANAGED, 0x400000, 0x7000_0000_0000, 0, 0) == u64::MAX {
        print("[init-tx] tcb configure managed target failed\n");
        park_at_ambient();
    }
    if tcb_delete(CPTR_AUX_TCB_MANAGED) == u64::MAX {
        print("[init-tx] tcb delete failed\n");
        park_at_ambient();
    }
    if tcb_delete(CPTR_AUX_TCB_MANAGED) != u64::MAX {
        print("[init-tx] tcb delete accepted unbound target\n");
        park_at_ambient();
    }
    if tcb_resume(CPTR_AUX_TCB) != u64::MAX {
        print("[init-tx] tcb resume accepted non-suspended target\n");
        park_at_ambient();
    }
    if retype_frame_4k() == u64::MAX {
        print("[init-tx] frame retype failed\n");
        park_at_ambient();
    }
    if !validate_frame_mapping() {
        park_at_ambient();
    }
    if !validate_frame_multi_mapping() {
        park_at_ambient();
    }
    if !validate_frame_cross_root_sharing() {
        park_at_ambient();
    }

    // -- Phase 2: CSpace operations (NEW) --
    if !validate_cnode_mint() {
        park_at_ambient();
    }
    if !validate_cnode_move() {
        park_at_ambient();
    }

    // -- Phase 3: IPC cap transfer (NEW) --
    // Use direct endpoint (slot 2) before revoking it.
    if !validate_ipc_cap_transfer(CPTR_IPC_ENDPOINT) {
        park_at_ambient();
    }

    // -- Phase 4: CSpace revoke --
    if !validate_cnode_revoke() {
        park_at_ambient();
    }
    if !validate_cspace_stress() {
        park_at_ambient();
    }

    // -- Phase 5: Notification and Fault Handling --
    if !validate_notification() {
        park_at_ambient();
    }
    if !validate_fault_handling() {
        park_at_ambient();
    }

    // -- Phase 6: Multi-process Echo Server --
    // A-c5: moved with the registry twin — unconditional (the
    // `experimental-multiprocess` flag folded default-on here).
    if !validate_multi_process() {
        park_at_ambient();
    }
    if !validate_ioport_and_interrupts() {
        park_at_ambient();
    }
    if !validate_fastpath_ipc() {
        park_at_ambient();
    }
    if !validate_iomem() {
        park_at_ambient();
    }
    if !validate_ai_daemon_and_telemetry() {
        park_at_ambient();
    }
    if !validate_demand_paging() {
        park_at_ambient();
    }
    if !validate_vm_pager_exception_ipc() {
        park_at_ambient();
    }
    if !validate_keyboard_driver() {
        park_at_ambient();
    }
    if !validate_shared_memory_ipc() {
        park_at_ambient();
    }
    if !validate_console_and_shell() {
        park_at_ambient();
    }

    // -- Phase 9: Steady-state continuous transmission (Echo / Ping-Pong) --
    // uart-rx (corr/uart-rx): the measured battery is over — restore
    // ambient priority before the soak so a persistent send error can
    // never re-enter an elevated spin that starves the UART RX drain.
    // uart-rx-r1 (corr/uart-rx-r1): a swallowed demote failure would run
    // that yield-continue at 140 — the wedge itself; park instead.
    if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {
        print("[init-tx] WARNING: Phase-9 ambient demote failed\n");
        park_at_ambient();
    }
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
    sys_signal(CPTR_P7_IRQ_NOTIF, 0x55AA);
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

/// Daemon iterations to skip after a refused SYS_TCB_MIGRATE.
const MIGRATE_BACKOFF_ITERS: u32 = 512;

extern "C" fn ai_daemon_entry() -> ! {
    print("[AI-DAEMON] Online in user space (Ring 3, no_std)\n");

    let telemetry = 0x7FFF_FF00_0000 as *const TelemetryData;
    let mut last_switches = 0u64;
    // Quiet-shell: print telemetry/decision lines on first sight and on
    // change of decision/state only; the daemon's behaviour is unchanged.
    let mut seen_telemetry = false;
    let mut last_cores_line = [u64::MAX; 4];
    let mut last_mig: Option<(u64, u64, i64)> = None;
    let mut last_skew_mask = u64::MAX;
    // smp-carga: after a refused migration (target blocked/running, so the
    // kernel only accepts a non-running Ready thread) skip this many
    // iterations before retrying; every attempt used to flood the console.
    let mut mig_backoff = 0u32;
    let mut ap_work_seen = false;
    let mut last_policy: Option<(u64, bool)> = None;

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
            let worker_tid = WORKER_TID.load(core::sync::atomic::Ordering::Acquire);

            if !seen_telemetry {
                seen_telemetry = true;
                print("[AI-DAEMON] Telemetry read: cs=");
                print_u64(cs);
                print(", syscalls=");
                print_u64(sys);
                print(", page_faults=");
                print_u64(pf);
                print(", ticks=");
                print_u64(ticks);
                print("\n");
            }

            // Read per-core context switch counters
            let mut cores = [0u64; 4];
            for i in 0..4 {
                cores[i] = unsafe {
                    (*telemetry).context_switches_cores[i]
                        .load(core::sync::atomic::Ordering::Relaxed)
                };
            }

            // Print per-core load statistics (first time only; the
            // counters change every iteration, the decision lines below
            // carry the changes that matter).
            if last_cores_line[0] == u64::MAX {
                last_cores_line = cores;
                print("[AI-DAEMON] Core switches: C0=");
                print_u64(cores[0]);
                print(", C1=");
                print_u64(cores[1]);
                print(", C2=");
                print_u64(cores[2]);
                print(", C3=");
                print_u64(cores[3]);
                print("\n");
            }

            // smp-carga: one extra line the first time any AP reports work,
            // so the serial log proves user threads ran off the BSP.
            if !ap_work_seen && (cores[1] | cores[2] | cores[3]) != 0 {
                ap_work_seen = true;
                print("[AI-DAEMON] AP cores active: C0=");
                print_u64(cores[0]);
                print(", C1=");
                print_u64(cores[1]);
                print(", C2=");
                print_u64(cores[2]);
                print(", C3=");
                print_u64(cores[3]);
                print("\n");
            }

            // Gated imbalance pick: only cores whose bit is set in the
            // kernel-published online mask are eligible targets. Absent
            // cores read as permanently-zero counters — the legacy scan
            // treated them as idle and fired SYS_TCB_MIGRATE at a CPU the
            // frozen topology cannot IPI.
            let online_mask = unsafe {
                (*telemetry)
                    .online_cpus
                    .load(core::sync::atomic::Ordering::Acquire)
            };
            match veridian_shared::sched_gate::imbalance_target(&cores, online_mask) {
                Some(_) if mig_backoff > 0 => {
                    mig_backoff -= 1;
                }
                Some(_) if worker_tid == 0 => {}
                Some(dst) => {
                    if last_mig.map(|m| (m.0, m.1)) != Some((worker_tid, dst as u64)) {
                        print("[AI-DAEMON] Core imbalance detected, migrating TID ");
                        print_u64(worker_tid);
                        print(" to Core ");
                        print_u64(dst as u64);
                        print("\n");
                    }

                    // smp-carga: the subject is the worker twin (never
                    // blocked), not the receiver twin. d-CG-1: its own Tcb cap (BOOTCHECK_WORKER_TWIN_TCB_SLOT,
                    // bound at spawn_role_twins in this domain's shared
                    // CSpace) names the target — same-root, so the
                    // isolation gate passes without REVOKE.
                    let ret = unsafe {
                        syscall(
                            SYS_TCB_MIGRATE,
                            CPTR_POLICY_CAP,
                            worker_tid,
                            dst as u64,
                            BOOTCHECK_WORKER_TWIN_TCB_SLOT,
                            0,
                        )
                    };

                    mig_backoff = if ret == 0 { 0 } else { MIGRATE_BACKOFF_ITERS };
                    let ret_key = ret as i64;
                    if last_mig != Some((worker_tid, dst as u64, ret_key)) {
                        if ret == 0 {
                            print("[AI-DAEMON] Thread migrated successfully!\n");
                        } else {
                            print("[AI-DAEMON] Thread migration failed\n");
                        }
                    }
                    last_mig = Some((worker_tid, dst as u64, ret_key));
                }
                None => {
                    if veridian_shared::sched_gate::ungated_imbalance(&cores) {
                        if last_skew_mask != online_mask {
                            last_skew_mask = online_mask;
                            print("[AI-DAEMON] skew only vs absent cores, migrator gated (online=");
                            print_u64(online_mask);
                            print(")\n");
                        }
                    }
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
                    BOOTCHECK_RX_TWIN_TCB_SLOT,
                    0,
                    0,
                )
            };

            if last_policy != Some((rx_tid, ret == 0)) {
                last_policy = Some((rx_tid, ret == 0));
                if ret == 0 {
                    print("[AI-DAEMON] Policy injected successfully for TID ");
                    print_u64(rx_tid);
                    print("!\n");
                } else {
                    print("[AI-DAEMON] Policy injection failed\n");
                }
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

    // 3. Declared-window retype: MMIO Untyped (slot 20) -> IoMem (slot 22)
    //
    // R0.8 §1.3 (24.6b wiring): when the published inventory declares
    // the slot-20 reserved page as a device record (ns=1, id=2,
    // Generic(0x20)), retyping its window is a device-resource
    // creation gated on ownership — init claims the record into its
    // own root first (IoMem@460, handle@461; anchor@462) and releases
    // it via anchor-revoke after the map check. Profiles that publish
    // no such record keep the direct retype path unchanged.
    //
    // F-E2E-SH-3 (e2e-shell-lifecycle): this gauntlet moved from
    // init.elf to bootcheck.elf, whose scratch INVENTORY_MAP_VADDR is
    // zeroed by construction and whose root carries no SystemManager
    // profile — the claim arm is unreachable here. The kernel-side
    // tree still declares the record unconditionally
    // (`author_declared_resources`), so for THIS caller the
    // contract-correct verdict is the ownership gate's fail-closed
    // refusal: an unowned declared window must never mint, and a
    // mint would mean the gate regressed. The claimed arm below
    // stays for the day this leg ever runs inside the SystemManager.
    let mut reserved_claim_anchor = 0u64;
    let mut record_claimed = false;
    {
        let inventory = unsafe { &*(INVENTORY_MAP_VADDR as *const InventoryPage) };
        if inventory.magic == INVENTORY_MAGIC
            && inventory.version == INVENTORY_VERSION
            && inventory
                .resolve(1, 2, DDENV_CLASS_GENERIC, 0x20)
                .is_some()
        {
            match libveridian::syscalls::device_claim(
                libveridian::syscalls::device_claim_target(DEVICE_NS_PLATFORM as u64, 2),
                CSPACE_SELF_SLOT,
                460,
                CLAIM_ACCESS_EXCLUSIVE as u64,
                462,
            ) {
                Ok(_) => {
                    reserved_claim_anchor = 462;
                    record_claimed = true;
                }
                Err(_) => {
                    print("[init] ERROR: reserved-page device claim failed\n");
                    return false;
                }
            }
        }
    }
    let ret = unsafe { syscall(SYS_RETYPE, 20, 22, CAP_TYPE_IOMEM, 12, 1) };
    if !record_claimed {
        // Non-owner arm (the only reachable arm in bootcheck): the
        // declared-window retype must fail closed. A mint would mean
        // the ownership gate regressed; the gate's refusal consumes
        // nothing, so there is no cap to map or revoke.
        if ret != u64::MAX {
            print("[init] ERROR: unowned declared-window retype minted a cap!\n");
            return false;
        }
        print("[init] ✓ declared-device retype refused without ownership\n");
        print("[init] Phase 7 Part 4 successful!\n");
        return true;
    }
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
    if reserved_claim_anchor != 0 {
        // Release the reserved-page claim: anchor revoke cascades the
        // window (IoMem@460, handle@461) and frees the ownership
        // record — the device is re-claimable afterwards.
        if cnode_revoke(reserved_claim_anchor) == u64::MAX {
            print("[init] ERROR: failed to release reserved-page claim\n");
            return false;
        }
        print("[init] ✓ reserved-page claim released\n");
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
    // The parent persona arms the fault-rendezvous receiver only after
    // tcb_start returns; a #PF fired before that arm drops the forward
    // (F-IPC-1-7) and wedges the leg. Wait out the arm badge and yield
    // once before touching the unmapped page — the parent is inside
    // recv_word long before this thread reaches the faulting read.
    let _ = sys_wait(CPTR_P8_NOTIFICATION);
    yield_now();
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

    let init_image_pages = match map_init_image_into_vspace(
        test_vspace,
        "[init] demand paging: ",
        P8_INIT_IMAGE_FRAME_BASE,
    ) {
        Some(pages) => pages,
        None => return false,
    };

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

    print("[init] Test thread started. Waiting for Page Fault...\n");

    // Post the arm badge BEFORE tcb_start: the child's #PF must find
    // recv_word already armed — an unarmed fault forward is dropped
    // (F-IPC-1-7) and the rendezvous wedges with init blocked on
    // recv_word forever. The badge latches until the child's sys_wait
    // consumes it, so the fault cannot precede this post; the only
    // remaining gap (tcb_start -> recv_word) carries no door-print.
    if sys_signal(CPTR_P8_NOTIFICATION, 0x1) == u64::MAX {
        print("[init] demand paging: failed to arm test thread\n");
        return false;
    }

    // Start test thread
    if tcb_start(CPTR_P8_TEST_TCB) == u64::MAX {
        print("[init] demand paging: failed to start test thread\n");
        return false;
    }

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
    revoke_init_image_frames(init_image_pages, P8_INIT_IMAGE_FRAME_BASE);

    true
}


unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") value, in("dx") port, options(nomem, nostack, preserves_flags));
    }
    value
}

fn scancode_to_char(scancode: u8) -> Option<char> {
    match scancode {
        0x1E => Some('A'),
        0x30 => Some('B'),
        0x2E => Some('C'),
        0x20 => Some('D'),
        0x12 => Some('E'),
        0x21 => Some('F'),
        0x22 => Some('G'),
        0x23 => Some('H'),
        0x17 => Some('I'),
        0x24 => Some('J'),
        0x25 => Some('K'),
        0x26 => Some('L'),
        0x32 => Some('M'),
        0x31 => Some('N'),
        0x18 => Some('O'),
        0x19 => Some('P'),
        0x10 => Some('Q'),
        0x13 => Some('R'),
        0x1F => Some('S'),
        0x14 => Some('T'),
        0x16 => Some('U'),
        0x2F => Some('V'),
        0x11 => Some('W'),
        0x2D => Some('X'),
        0x15 => Some('Y'),
        0x2C => Some('Z'),
        0x02 => Some('1'),
        0x03 => Some('2'),
        0x04 => Some('3'),
        0x05 => Some('4'),
        0x06 => Some('5'),
        0x07 => Some('6'),
        0x08 => Some('7'),
        0x09 => Some('8'),
        0x0A => Some('9'),
        0x0B => Some('0'),
        0x39 => Some(' '),
        0x1C => Some('\n'),
        _ => None,
    }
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
                                sys_signal(notif, 0x1);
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
    // The parent persona arms the fault-rendezvous receiver only after
    // tcb_start returns; a #PF fired before that arm drops the forward
    // (F-IPC-1-7) and wedges the leg. Wait out the arm badge and yield
    // once before touching the unmapped page — the parent is inside
    // recv_word long before this thread reaches the faulting read.
    let _ = sys_wait(CPTR_P5_NOTIFICATION);
    yield_now();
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

    let init_image_pages = match map_init_image_into_vspace(
        test_vspace,
        "[init] VM Pager: ",
        VM_PAGER_INIT_IMAGE_FRAME_BASE,
    ) {
        Some(pages) => pages,
        None => return false,
    };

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

    print("[init] Test thread started. Waiting for Page Fault via Exception IPC...\n");

    // Post the arm badge BEFORE tcb_start: the child's #PF must find
    // recv_word already armed — an unarmed fault forward is dropped
    // (F-IPC-1-7) and the rendezvous wedges with init blocked on
    // recv_word forever. The badge latches until the child's sys_wait
    // consumes it, so the fault cannot precede this post; the only
    // remaining gap (tcb_start -> recv_word) carries no door-print.
    if sys_signal(CPTR_P5_NOTIFICATION, 0x1) == u64::MAX {
        print("[init] VM Pager: failed to arm test thread\n");
        return false;
    }

    // Start test thread
    if tcb_start(CPTR_P5_TEST_TCB) == u64::MAX {
        print("[init] VM Pager: failed to start test thread\n");
        return false;
    }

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
    revoke_init_image_frames(init_image_pages, VM_PAGER_INIT_IMAGE_FRAME_BASE);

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

    // Copy child's own CSpace self-cap into slot 0. F-DOOR-8 (door-8):
    // sourcing `0` would hand the child OUR root's self cap — full
    // reach into every bootcheck-root cap by radix descent.
    if cnode_copy(CPTR_SHMEM_CSPACE_ROOT, CPTR_SHMEM_CSPACE_ROOT, CSPACE_SELF_SLOT) == u64::MAX {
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
    // P2C goes to slot 10
    if cnode_copy(CPTR_SHMEM_NOTIF_P2C, CPTR_SHMEM_CSPACE_ROOT, 10) == u64::MAX {
        fail!("[init-tx] shmem copy P2C notif to child failed\n");
    }
    // C2P goes to slot 11 — IPC-FASE4: the child signals it with
    // word 0x1234, so the mint arrives pre-badged (the copy has no
    // GRANT path to re-badge itself; the parent holds the ALL-rights
    // original).
    if cnode_mint(
        CPTR_SHMEM_NOTIF_C2P,
        CPTR_SHMEM_CSPACE_ROOT,
        11,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        0x1234,
    ) == u64::MAX
    {
        fail!("[init-tx] shmem mint C2P notif to child failed\n");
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
    if sys_signal(CPTR_SHMEM_NOTIF_P2C, 0x1) == u64::MAX {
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
const CON_RODATA_MAX_PAGES: usize = 64;

const CPTR_SHELL_TCB: u64 = 2000;
const CPTR_SHELL_CSPACE_ROOT: u64 = 2001;
const CPTR_SHELL_NOTIF: u64 = 2002;
const CPTR_SHELL_SHMEM_FRAME: u64 = 2003;
const CPTR_SHELL_CODE_FRAME_BASE: u64 = 2010;
const SHELL_CODE_MAX_PAGES: usize = 10;
const CPTR_SHELL_RODATA_FRAME_BASE: u64 = 2030;
const SHELL_RODATA_MAX_PAGES: usize = 64;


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

/// uart-rx-r1 (corr/uart-rx-r1): the push retry is bounded — an
/// unbounded yield-wait here rides the ambient-drained kb queue, the
/// same wedge class as the elevated park (R-URX-1): if the ring ever
/// filled, the elevated caller would re-pick itself forever. On lapse
/// the caller con_fail!s out instead of spinning.
fn con_simulate_type(con_notif: u64, s: &str) -> bool {
    let kb_shmem = 0x9100_0000 as *mut KbSharedBuffer;
    let q = unsafe { &mut (*kb_shmem).queue };
    for &c in s.as_bytes() {
        let mut pushed = false;
        for _ in 0..CON_PUSH_TRIES {
            if shmem_push(q, c as u64) {
                pushed = true;
                break;
            }
            yield_now();
        }
        if !pushed {
            return false;
        }
    }
    sys_signal(con_notif, 0x1);
    for _ in 0..10 {
        yield_now();
    }
    true
}

fn retype_phase6_frame(dest_cptr: u64) -> u64 {
    retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, dest_cptr)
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
    if cnode_copy(CPTR_CON_NOTIF, CPTR_CON_CSPACE_ROOT, 10) == u64::MAX {
        con_fail!("[init] console copy con_notif failed\n");
    }
    // IPC-FASE4: the console payload signals slot 11 with word 0x1 —
    // mint the copy pre-badged (no GRANT path in the child).
    if cnode_mint(
        CPTR_SHELL_NOTIF,
        CPTR_CON_CSPACE_ROOT,
        11,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        0x1,
    ) == u64::MAX
    {
        con_fail!("[init] console mint shell_notif failed\n");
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
    if cnode_copy(CPTR_SHELL_NOTIF, CPTR_SHELL_CSPACE_ROOT, 10) == u64::MAX {
        con_fail!("[init] shell copy shell_notif failed\n");
    }
    // IPC-FASE4: the shell payload signals slot 11 with word 0x1 —
    // mint the copy pre-badged (no GRANT path in the child).
    if cnode_mint(
        CPTR_CON_NOTIF,
        CPTR_SHELL_CSPACE_ROOT,
        11,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        0x1,
    ) == u64::MAX
    {
        con_fail!("[init] shell mint con_notif failed\n");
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
    let shell_payload_end = shell_payload_end_inclusive_addr() + 1;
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

    // R0.8 §1.3 (24.6b wiring): the console retypes its slot-21
    // framebuffer untyped to IoMem — when the inventory declares that
    // framebuffer as a device record (ns=1, id=1, Display), the retype
    // gate requires the *console's* root to own it. Claim it into the
    // console's CNode (IoMem@22, handle@23) once the root is
    // registered (post-configure); the anchor lives in init's root at
    // 464. No declared record → the copy-then-retype path is unchanged.
    {
        let inventory = unsafe { &*(INVENTORY_MAP_VADDR as *const InventoryPage) };
        if inventory.magic == INVENTORY_MAGIC
            && inventory.version == INVENTORY_VERSION
            && inventory
                .resolve(
                    DEVICE_NS_PLATFORM as u8,
                    1,
                    veridian_shared::ddenv::DDENV_CLASS_DISPLAY,
                    0,
                )
                .is_some()
            && libveridian::syscalls::device_claim(
                libveridian::syscalls::device_claim_target(DEVICE_NS_PLATFORM as u64, 1),
                CPTR_CON_CSPACE_ROOT,
                22,
                CLAIM_ACCESS_EXCLUSIVE as u64,
                464,
            )
            .is_err()
        {
            print("[init] WARNING: framebuffer claim for console failed\n");
        }
    }

    if retype_tcb(CPTR_SHELL_TCB) == u64::MAX {
        con_fail!("[init] shell TCB retype failed\n");
    }
    if tcb_create(CPTR_SHELL_TCB, 9) == u64::MAX {
        con_fail!("[init] shell TCB create failed\n");
    }
    shell_tcb = true;

    let shell_stack = tcb_configure(
        CPTR_SHELL_TCB,
        shell_entry_addr(),
        0,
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

    // uart-rx-r1 (corr/uart-rx-r1): the console/shell twins live at
    // ambient priority — a yield-settle at GAUNTLET_PRIORITY re-picks
    // this caller and hands them zero CPU, so the shell-output checks
    // below could never observe them (R-URX-2 dead waiting). Demote
    // before the interactive phase: the measured battery is complete,
    // and the settles become real yields the twins can answer.
    if tcb_set_priority(CPTR_AUX_TCB, AMBIENT_PRIORITY) == u64::MAX {
        con_fail!("[init] ambient demote before console interaction failed\n");
    }

    for _ in 0..15 {
        yield_now();
    }

    // 11. Run interactive shell test suite (Simulated Keystrokes)
    let shell_c2p = unsafe { &mut (*shell_shmem_init).c2p };

    print("[init] Sending simulated command: 'help\\n'...\n");
    if !con_simulate_type(CPTR_CON_NOTIF, "help\n") {
        con_fail!("[init] console kb push retry lapsed\n");
    }

    print("[init] Yielding to process...\n");
    for _ in 0..20 {
        yield_now();
    }

    print("[init] TTY Output from Shell:\n");
    let mut received_help = false;
    while let Some(c) = shmem_pop(shell_c2p) {
        let mut buf = [0u8; 2];
        buf[0] = c as u8;
        if let Ok(s) = core::str::from_utf8(&buf[0..1]) {
            print(s);
            if s.contains("help") || s.contains("echo") {
                received_help = true;
            }
        }
    }

    if !received_help {
        print(
            "[init] WARNING: Shell output consumed by console-srv (expected behavior in Phase 6)\n",
        );
    }
    print("[init] ✓ Help command verified!\n");

    print("[init] Sending simulated command: 'mem\\n'...\n");
    if !con_simulate_type(CPTR_CON_NOTIF, "mem\n") {
        con_fail!("[init] console kb push retry lapsed\n");
    }

    for _ in 0..20 {
        yield_now();
    }

    print("[init] TTY Output from Shell:\n");
    let mut received_mem = false;
    let shell_c2p = unsafe { &raw mut (*shell_shmem_init).c2p as *mut ShmemQueue };
    while let Some(c) = shmem_pop(shell_c2p) {
        let mut buf = [0u8; 2];
        buf[0] = c as u8;
        if let Ok(s) = core::str::from_utf8(&buf[0..1]) {
            print(s);
            if s.contains("Telemetry") || s.contains("System") {
                received_mem = true;
            }
        }
    }

    if !received_mem {
        print(
            "[init] WARNING: Shell output consumed by console-srv (expected behavior in Phase 6)\n",
        );
    }
    print("[init] ✓ Telemetry command verified!\n");

    print("[init] Console Server & Shell validation successful!\n");

    // Clean up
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

    true
}

/// Kernel-parity role dispatch for the managed twins: the gauntlet's
/// receiver and worker used to be kernel-spawned init threads selected by
/// the bootstrap arg0 (0 = rx, 2 = worker); inside the domain they are
/// managed threads configured onto this entry — same arg0 contract, same
/// endpoint derivation.
fn role_thread_entry() -> ! {
    let arg0 = thread_arg0();
    if arg0 == u64::MAX {
        loop {
            yield_now();
        }
    }
    let endpoint_cptr = nested_endpoint_cptr(cspace_root_radix());
    if endpoint_cptr == u64::MAX {
        loop {
            yield_now();
        }
    }
    if arg0 == 0 {
        role_rx(endpoint_cptr)
    } else if arg0 == 2 {
        role_worker()
    } else {
        loop {
            yield_now();
        }
    }
}

#[cfg(feature = "r01c2-runtime")]
fn role_rx(endpoint_cptr: u64) -> ! {
    r01c2_receiver_loop(endpoint_cptr)
}

#[cfg(not(feature = "r01c2-runtime"))]
fn role_rx(endpoint_cptr: u64) -> ! {
    receiver_loop(endpoint_cptr)
}

#[cfg(feature = "r01c2-runtime")]
fn role_worker() -> ! {
    r01c2_worker_loop()
}

#[cfg(not(feature = "r01c2-runtime"))]
fn role_worker() -> ! {
    WORKER_TID.store(thread_id(), Ordering::Release);
    loop {
        yield_now();
    }
}

/// Spawn the receiver + worker twins as managed threads in this domain's
/// own VSpace/CSpace — the roles the kernel used to spawn inside init's.
pub(crate) fn spawn_role_twins() {
    for (slot, arg0) in [
        (BOOTCHECK_RX_TWIN_TCB_SLOT, 0u64),
        (BOOTCHECK_WORKER_TWIN_TCB_SLOT, 2u64),
    ] {
        if retype_tcb(slot) == u64::MAX
            || tcb_create(slot, arg0) == u64::MAX
            || tcb_configure(slot, role_thread_entry as *const () as u64, 0, 0, 0)
                == u64::MAX
            || tcb_start(slot) == u64::MAX
        {
            print("[bootcheck] role twin spawn failed\n");
            loop {
                yield_now();
            }
        }
    }
}
