//! `shmem_srv` twin payload — the `.shmem_srv.text` in-image test service.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2). `shmem_push`/`shmem_pop` stay in `.shmem_srv.text` and are also
//! called by init's keyboard/shmem staging legs.

use crate::payload_common::*;
use veridian_shared::syscall_abi::*;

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
            inout("r12") 0u64 => _,
            out("r13") _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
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
fn shmem_srv_signal(notif_cptr: u64) -> u64 {
    // IPC-FASE4: the kernel ORs the cap's own badge — the parent
    // minted this slot-11 copy with badge 0x1234.
    shmem_srv_syscall(SYS_SIGNAL, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shmem_srv.text")]
fn shmem_server_main() -> ! {
    shmem_srv_print(&raw const SHMEM_SRV_ONLINE as *const u8, 19);

    let shmem_ptr = 0x8000_0000 as *mut SharedBuffer;

    loop {
        // Wait for notification from parent
        // SHMEM_NOTIF_P2C_SLOT = 10
        let bits = shmem_srv_wait(10);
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

        // Signal parent back
        // SHMEM_NOTIF_C2P_SLOT = 11 — badged 0x1234 at the mint.
        let _ = shmem_srv_signal(11);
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
pub fn shmem_payload_start_addr() -> u64 {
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
pub fn shmem_payload_end_inclusive_addr() -> u64 {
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
pub fn shmem_server_entry_addr() -> u64 {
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

#[inline(always)]
#[unsafe(link_section = ".shmem_srv.text")]
pub fn shmem_push(q_ptr: *mut ShmemQueue, val: u64) -> bool {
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
pub fn shmem_pop(q_ptr: *mut ShmemQueue) -> Option<u64> {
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
