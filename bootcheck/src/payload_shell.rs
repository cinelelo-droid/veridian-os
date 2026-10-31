//! `shell` twin payload — the `.shell.text` in-image interactive shell.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2).

use crate::payload_common::*;
use veridian_shared::syscall_abi::*;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".shell.text.start")]
static SHELL_PAYLOAD_START: u8 = 0;

#[unsafe(link_section = ".shell.text")]
static SHELL_ONLINE: [u8; 15] = *b"[shell] online\n";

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
fn shell_signal(notif_cptr: u64) -> u64 {
    // IPC-FASE4: the kernel ORs the cap's own badge — the parent
    // minted this slot-11 copy with badge 0x1.
    shell_syscall(SYS_SIGNAL, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_yield_now() {
    let _ = shell_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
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
    let _ = shell_signal(11);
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
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"echo " as *const u8, 5) {
        let msg_ptr = (cmd_ptr as usize + 5) as *const u8;
        let msg_len = if cmd_len >= 5 { cmd_len - 5 } else { 0 };
        let mut i = 0usize;
        while i < msg_len {
            let p = (msg_ptr as usize + i) as *const u8;
            shell_write_char(shell_shmem, unsafe { asm_read_u8(p) });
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
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,
            18,
        );
        let mut i = 0usize;
        while i < cmd_len {
            let p = (cmd_ptr as usize + i) as *const u8;
            shell_write_char(shell_shmem, unsafe { asm_read_u8(p) });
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
    let mut cmd_len = 0usize;

    loop {
        let bits = shell_wait(10);
        if bits == u64::MAX {
            shell_yield_now();
            continue;
        }

        while let Some(key_val) = shell_shmem_pop(shell_p2c) {
            let key = key_val as u8;
            match key {
                b'\n' | b'\r' => {
                    shell_write_str(shell_shmem, &raw const *b"\r\n" as *const u8, 2);
                    if cmd_len > 0 {
                        execute_command(shell_shmem, cmd_buf_ptr, cmd_len);
                        cmd_len = 0;
                    }
                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);
                }
                0x08 | 0x7F => {
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        shell_write_char(shell_shmem, 0x08);
                    }
                }
                _ => {
                    if cmd_len < 128 {
                        let p = (cmd_buf_ptr as usize + cmd_len) as *mut u8;
                        unsafe {
                            asm_write_u8(p, key);
                        }
                        cmd_len += 1;
                        shell_write_char(shell_shmem, key);
                    }
                }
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
pub fn shell_payload_start_addr() -> u64 {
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
pub fn shell_payload_end_inclusive_addr() -> u64 {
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
pub fn shell_entry_addr() -> u64 {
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
