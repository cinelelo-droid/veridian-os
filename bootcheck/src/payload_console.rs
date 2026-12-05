//! `console_srv` twin payload — the `.console_srv.text` in-image TTY service.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2), including the `font8x16.raw` include_bytes (identical
//! `../../kernel/src/...` relative path, same directory depth).

use crate::payload_common::*;
use veridian_shared::syscall_abi::*;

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
fn console_srv_signal(notif_cptr: u64) -> u64 {
    // IPC-FASE4: the kernel ORs the cap's own badge — the parent
    // minted this slot-11 copy with badge 0x1.
    console_srv_syscall(SYS_SIGNAL, notif_cptr, 0, 0, 0, 0)
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_yield_now() {
    let _ = console_srv_syscall(SYS_YIELD, 0, 0, 0, 0, 0);
}

#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_display_claim_failed() -> ! {
    let msg: *const u8;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) msg,
            sym = sym CON_ERR_DISPLAY_CLAIM,
            options(nostack, preserves_flags)
        );
    }
    console_srv_print(msg, 48);
    loop {}
}

/// SEC02-NARROW-1 step 1: claim the Display record before the framebuffer
/// retype loop so the §1.3 ownership gate admits console retypes.
#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_claim_display_before_retype() {
    let ret = console_srv_syscall(
        SYS_DEVICE_CLAIM,
        DISPLAY_DEVICE_CLAIM_TARGET,
        CSPACE_SELF_SLOT,
        DISPLAY_CLAIM_IOMEM_BASE,
        CLAIM_ACCESS_EXCLUSIVE,
        DISPLAY_CLAIM_ANCHOR_SLOT,
    );
    if ret == SYS_ERR_DEVICE_UNKNOWN {
        // No declared Display record — the legacy copy-then-retype path.
        return;
    }
    if ret != 0 {
        console_srv_display_claim_failed();
    }
    let msg: *const u8;
    unsafe {
        core::arch::asm!(
            "lea {out}, [rip + {sym}]",
            out = out(reg) msg,
            sym = sym CON_OK_DISPLAY_CLAIM,
            options(nostack, preserves_flags)
        );
    }
    console_srv_print(msg, 40);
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

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_ERR_DISPLAY_CLAIM: [u8; 48] =
    *b"[console-srv] ERROR: Display device claim failed\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_OK_DISPLAY_CLAIM: [u8; 40] = *b"[console-srv] Display device claim ok\n";

/// Platform namespace-1 Display record (`DeviceType::Display`, record id 1).
const DISPLAY_DEVICE_CLAIM_TARGET: u64 = (DEVICE_NS_PLATFORM << 56) | 1;
/// IoMem window + claim-anchor slots in the console root (slot 21 stays fb untyped).
const DISPLAY_CLAIM_IOMEM_BASE: u64 = 22;
const DISPLAY_CLAIM_ANCHOR_SLOT: u64 = 23;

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

    console_srv_claim_display_before_retype();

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
        let bits = console_srv_wait(10);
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
            let _ = console_srv_signal(11);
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

#[inline(always)]
pub fn console_srv_payload_start_addr() -> u64 {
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
pub fn console_srv_payload_end_inclusive_addr() -> u64 {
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
pub fn console_server_entry_addr() -> u64 {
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
