use core::mem::MaybeUninit;
use veridian_shared::syscall_abi::*;

const CHILD_CSPACE_REGISTRY_SLOT: u64 = 1;
const REGISTRY_SERVICE_CAPACITY: usize = 16;
const RECV_SENDER_TID_OFFSET: usize = 0;
const RECV_BADGE_OFFSET: usize = 24;
const RECV_WORDS_OFFSET: usize = 32;
const RECV_EXTRA_CAPS_COUNT_OFFSET: usize = 96;
const RECV_CAP_SLOTS_OFFSET: usize = 104;

// Lane-07 lifecycle: reply statuses for DEREGISTER (and the embedded
// twin of registry.elf's authorization contract). 0 = OK (removed),
// 1 = NOT_FOUND (name absent), 5 = DENIED (sender is neither the
// recorded owner tid nor the supervisor badge). The badge constant
// itself is `REGISTRY_SUPERVISOR_BADGE` in shared/src/syscall_abi.rs —
// only init can mint it, so no agent send can forge it.

#[repr(C)]
struct RegistryRecvOutput {
    sender_tid: u64,
    label: u64,
    length: u64,
    badge: u64,
    words: [u64; 8],
    extra_caps_count: u64,
    cap_slots: [u64; IPC_MAX_EXTRA_CAPS],
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text.start")]
static REGISTRY_SRV_PAYLOAD_START: u8 = 0;

// NOTE: We do NOT use a Rust slice .as_ptr() here because in debug mode that can
// emit a call to a core function in .text which is not mapped in the registry VSpace.
// Instead we obtain the pointer via inline assembly.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text")]
static REGISTRY_SRV_ONLINE: [u8; 22] = *b"[registry-srv] online\n";

/// Get a raw pointer to REGISTRY_SRV_ONLINE without calling any .text function.
#[inline(always)]
fn registry_srv_online_ptr() -> (*const u8, usize) {
    let ptr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) ptr,
            sym = sym REGISTRY_SRV_ONLINE,
            options(nostack, preserves_flags)
        );
    }
    (ptr as *const u8, 22usize)
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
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
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _, // B5: kernel reads this reg; never pass stale
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_syscall7(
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
            in("r15") 0u64, // C1: never arm an IPC deadline from stale r15
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_print(ptr: *const u8, len: usize) {
    let _ = registry_srv_syscall(SYS_PRINT, ptr as u64, len as u64, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_yield_now() {
    let _ = registry_srv_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_recv_word(endpoint_cptr: u64, out: *mut RegistryRecvOutput) -> u64 {
    let mut word0: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") endpoint_cptr => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r14") out as u64 => _,
            in("r15") 0u64, // C1: block forever — never arm a stale deadline
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_send_raw(
    endpoint_cptr: u64,
    label: u64,
    word0: u64,
    extra_caps: u64,
    caps_ptr: u64,
) -> u64 {
    registry_srv_syscall7(
        SYS_SEND,
        endpoint_cptr,
        word0,
        label,
        0,
        0,
        extra_caps,
        caps_ptr,
    )
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_load_u64(base: *const RegistryRecvOutput, byte_offset: usize) -> u64 {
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

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_store_u64(base: *mut u64, index: usize, value: u64) {
    let addr = base as u64;
    let offset = (index * core::mem::size_of::<u64>()) as u64;
    unsafe {
        core::arch::asm!(
            "add {addr}, {offset}",
            "mov qword ptr [{addr}], {value}",
            addr = inout(reg) addr => _,
            offset = in(reg) offset,
            value = in(reg) value,
            options(nostack, preserves_flags)
        );
    }
}

/// Lane-07 lazy liveness: swap-remove binding `idx` — the tail entry
/// moves into the freed slot. Shared by the DEREGISTER arm and the
/// LOOKUP-arm tombstone of a dead-owner binding.
#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_remove_at(
    names_ptr: *mut u64,
    cptrs_ptr: *mut u64,
    owners_ptr: *mut u64,
    count: usize,
    idx: usize,
) {
    let last = count - 1;
    if idx != last {
        let tail_base = last * REGISTRY_MAX_NAME_WORDS;
        let mut w = 0usize;
        while w < REGISTRY_MAX_NAME_WORDS {
            let v = registry_srv_load_indexed_u64(names_ptr, tail_base + w);
            registry_srv_store_u64(names_ptr, idx * REGISTRY_MAX_NAME_WORDS + w, v);
            w += 1;
        }
        let tail_cap = registry_srv_load_indexed_u64(cptrs_ptr, last);
        registry_srv_store_u64(cptrs_ptr, idx, tail_cap);
        let tail_owner = registry_srv_load_indexed_u64(owners_ptr, last);
        registry_srv_store_u64(owners_ptr, idx, tail_owner);
    }
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_srv_load_indexed_u64(base: *const u64, index: usize) -> u64 {
    let mut value: u64;
    let addr = base as u64;
    let offset = (index * core::mem::size_of::<u64>()) as u64;
    unsafe {
        core::arch::asm!(
            "add {addr}, {offset}",
            "mov {value}, qword ptr [{addr}]",
            addr = inout(reg) addr => _,
            offset = in(reg) offset,
            value = out(reg) value,
            options(nostack, preserves_flags)
        );
    }
    value
}

#[inline(never)]
#[unsafe(link_section = ".registry_srv.text")]
fn registry_server_main() -> ! {
    let (msg_ptr, msg_len) = registry_srv_online_ptr();
    registry_srv_print(msg_ptr, msg_len);

    let mut names =
        MaybeUninit::<[[u64; REGISTRY_MAX_NAME_WORDS]; REGISTRY_SERVICE_CAPACITY]>::uninit();
    let mut cptrs = MaybeUninit::<[u64; REGISTRY_SERVICE_CAPACITY]>::uninit();
    let mut owners = MaybeUninit::<[u64; REGISTRY_SERVICE_CAPACITY]>::uninit();
    let names_ptr = names.as_mut_ptr() as *mut u64;
    let cptrs_ptr = cptrs.as_mut_ptr() as *mut u64;
    let owners_ptr = owners.as_mut_ptr() as *mut u64;
    let mut count: usize = 0;

    loop {
        let mut out = MaybeUninit::<RegistryRecvOutput>::uninit();
        let out_ptr = out.as_mut_ptr();
        // Slot 1 is CHILD_CSPACE_REGISTRY_SLOT
        let word = registry_srv_recv_word(CHILD_CSPACE_REGISTRY_SLOT, out_ptr);
        if word == u64::MAX {
            registry_srv_yield_now();
            continue;
        }

        let cmd = word;
        let word1 = registry_srv_load_u64(out_ptr, RECV_WORDS_OFFSET + 8);
        let word2 = registry_srv_load_u64(out_ptr, RECV_WORDS_OFFSET + 16);
        let word3 = registry_srv_load_u64(out_ptr, RECV_WORDS_OFFSET + 24);
        let word4 = registry_srv_load_u64(out_ptr, RECV_WORDS_OFFSET + 32);
        // Lane-07 lifecycle: kernel-delivered sender identity + cap badge —
        // both unforgeable by the sender (badge lives on the endpoint cap;
        // sender_tid is filled by the kernel at delivery).
        let sender_tid = registry_srv_load_u64(out_ptr, RECV_SENDER_TID_OFFSET);
        let sender_badge = registry_srv_load_u64(out_ptr, RECV_BADGE_OFFSET);
        let supervisor = sender_badge == REGISTRY_SUPERVISOR_BADGE;

        // Name match helper state: index of the binding, if present.
        let mut found_idx: usize = usize::MAX;
        let mut i = 0usize;
        while i < count {
            let base = i * REGISTRY_MAX_NAME_WORDS;
            if registry_srv_load_indexed_u64(names_ptr, base) == word1
                && registry_srv_load_indexed_u64(names_ptr, base + 1) == word2
                && registry_srv_load_indexed_u64(names_ptr, base + 2) == word3
                && registry_srv_load_indexed_u64(names_ptr, base + 3) == word4
            {
                found_idx = i;
                break;
            }
            i += 1;
        }

        if cmd == REGISTRY_CMD_REGISTER {
            let extra_caps_count = registry_srv_load_u64(out_ptr, RECV_EXTRA_CAPS_COUNT_OFFSET);
            if extra_caps_count >= 1 {
                let cap_slot = registry_srv_load_u64(out_ptr, RECV_CAP_SLOTS_OFFSET);
                if found_idx != usize::MAX {
                    // Replace-on-register: the recorded owner tid or the
                    // supervisor badge only — a stranger cannot squat a
                    // bound (possibly dead) service name.
                    let owner = registry_srv_load_indexed_u64(owners_ptr, found_idx);
                    if supervisor || owner == sender_tid {
                        registry_srv_store_u64(cptrs_ptr, found_idx, cap_slot);
                        registry_srv_store_u64(owners_ptr, found_idx, sender_tid);
                    }
                } else if count < REGISTRY_SERVICE_CAPACITY {
                    let base = count * REGISTRY_MAX_NAME_WORDS;
                    registry_srv_store_u64(names_ptr, base, word1);
                    registry_srv_store_u64(names_ptr, base + 1, word2);
                    registry_srv_store_u64(names_ptr, base + 2, word3);
                    registry_srv_store_u64(names_ptr, base + 3, word4);
                    registry_srv_store_u64(cptrs_ptr, count, cap_slot);
                    registry_srv_store_u64(owners_ptr, count, sender_tid);
                    count += 1;
                }
            }
        } else if cmd == REGISTRY_CMD_LOOKUP {
            // Lane-07 lazy liveness: probe the binding's recorded owner
            // tid via SYS_TCB_STATE — a dead owner (absent slot, dying,
            // or permanently Inactive) makes the deposited endpoint a
            // dead letter, so the binding is tombstoned in place and the
            // lookup answers NOT_FOUND with no explicit DEREGISTER.
            // Suspended/faulted owners stay bound — a supervisor can
            // still resume them.
            if found_idx != usize::MAX {
                let owner = registry_srv_load_indexed_u64(owners_ptr, found_idx);
                if registry_srv_syscall(SYS_TCB_STATE, owner, 0, 0, 0, 0) == u64::MAX {
                    registry_srv_remove_at(names_ptr, cptrs_ptr, owners_ptr, count, found_idx);
                    count -= 1;
                    found_idx = usize::MAX;
                }
            }
            let extra_caps_count = registry_srv_load_u64(out_ptr, RECV_EXTRA_CAPS_COUNT_OFFSET);
            if extra_caps_count >= 1 {
                let reply_ep = registry_srv_load_u64(out_ptr, RECV_CAP_SLOTS_OFFSET);
                if found_idx != usize::MAX {
                    let cap = registry_srv_load_indexed_u64(cptrs_ptr, found_idx);
                    let _ = registry_srv_send_raw(reply_ep, 0, 0, 1, &cap as *const u64 as u64);
                } else {
                    let _ = registry_srv_send_raw(reply_ep, 0, 1, 0, 0);
                }
            }
        } else if cmd == REGISTRY_CMD_DEREGISTER {
            // Reply protocol matches LOOKUP: status word0 to the
            // requester-supplied reply endpoint (extra cap slot 0).
            //   0 = removed, 1 = NOT_FOUND, 5 = DENIED.
            let mut status: u64 = 1;
            if found_idx != usize::MAX {
                let owner = registry_srv_load_indexed_u64(owners_ptr, found_idx);
                if supervisor || owner == sender_tid {
                    // swap-remove: the binding count shrinks, the tail
                    // entry moves into the freed slot.
                    registry_srv_remove_at(names_ptr, cptrs_ptr, owners_ptr, count, found_idx);
                    count -= 1;
                    status = 0;
                } else {
                    status = 5; // DENIED
                }
            }
            let extra_caps_count = registry_srv_load_u64(out_ptr, RECV_EXTRA_CAPS_COUNT_OFFSET);
            if extra_caps_count >= 1 {
                let reply_ep = registry_srv_load_u64(out_ptr, RECV_CAP_SLOTS_OFFSET);
                let _ = registry_srv_send_raw(reply_ep, 0, status, 0, 0);
            }
        }
    }
}

#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text")]
extern "C" fn registry_server_entry() -> ! {
    registry_server_main()
}

#[inline(always)]
pub fn registry_payload_start_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym REGISTRY_SRV_PAYLOAD_START,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".registry_srv.text.end")]
static REGISTRY_SRV_PAYLOAD_END: u8 = 0;

#[inline(always)]
pub fn registry_payload_end_inclusive_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {payload_sym}]",
            out = out(reg) addr,
            payload_sym = sym REGISTRY_SRV_PAYLOAD_END,
            options(nostack, preserves_flags)
        );
    }
    addr
}

#[inline(always)]
pub fn registry_server_entry_addr() -> u64 {
    let addr: u64;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {entry_sym}]",
            out = out(reg) addr,
            entry_sym = sym registry_server_entry,
            options(nostack, preserves_flags)
        );
    }
    addr
}
