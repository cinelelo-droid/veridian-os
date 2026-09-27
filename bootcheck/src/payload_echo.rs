//! `echo_srv` twin payload — the `.echo_srv.text` in-image test service.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2). This module also carries the `memset`/`memcpy` no-mangle shims
//! that live inside `.echo_srv.text`, and the payload's protocol constants
//! (kept identical to init's own copies in `runtime.rs`/`main.rs`).

use libveridian::types::*;
use veridian_shared::syscall_abi::*;

const ECHO_LABEL: u64 = 0xEC_0000;
const ECHO_NEG_LABEL: u64 = 0xEC_0001;
const ECHO_SERVICE_ENDPOINT_SLOT: u64 = 2; // Was 1, now 2 because 1 is Registry
const ECHO_SENDONLY_ENDPOINT_SLOT: u64 = 3;
const CPTR_FAULT_ENDPOINT: u64 = 13;
const ECHO_SERVICE_NEGATIVE_PROBE_CPTR: u64 = CPTR_FAULT_ENDPOINT;
const R01B3_REQ_LABEL: u64 = 0x5230_3142_335F_5251;
const R01B3_RESP_LABEL_BASE: u64 = 0x5230_3142_335F_5300;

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
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            out("r13") _,
            inout("r14") out as u64 => _,
            inout("r15") 0u64 => _,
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
pub fn echo_payload_start_addr() -> u64 {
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
pub fn echo_payload_end_inclusive_addr() -> u64 {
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
pub fn echo_server_entry_addr() -> u64 {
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

#[unsafe(no_mangle)]
#[unsafe(link_section = ".echo_srv.text.end")]
static ECHO_SRV_PAYLOAD_END: u8 = 0;
