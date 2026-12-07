//! `console_srv` twin payload — the `.console_srv.text` in-image TTY service.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2), including the `font8x16.raw` include_bytes (identical
//! `../../kernel/src/...` relative path, same directory depth).

use crate::fb_geometry::{drawable_rows, framebuffer_pages};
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
static CON_ERR_RETYPE: [u8; 28] = *b"[console-srv] retype refused";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_ERR_MAP: [u8; 25] = *b"[console-srv] map refused";

// SEC02-NARROW-1 step 1a (review F1/F2): the page count is geometry-derived
// and the first retype/map refusal ends the retype loop with a report --
// the console keeps serving the pages it did map. The slot-21 untyped's
// size_bits is NOT queryable from this cspace (`SYS_RETYPE` returns only
// 0/MAX, there is no cap-info verb, and no bootinfo/inventory page is
// mapped into the console vspace), so that refusal is the only extent
// bound signal available payload-side.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_FB_PAGES: [u8; 52] = *b"[console-srv] framebuffer pages (geometry-derived): ";

// F2: states the one fact observed -- the retype of page 0 returned
// success. It does NOT assert Display ownership: the record leg runs only
// with an inventory tree installed, which the console vspace does not map.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_RETYPE0_ADMITTED: [u8; 40] = *b"[console-srv] slot-21 retype 0 admitted\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_ERR_GEOM: [u8; 50] = *b"[console-srv] ERROR: framebuffer geometry invalid\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_AT_PAGE: [u8; 9] = *b" at page ";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_OF: [u8; 1] = *b"/";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_NL: [u8; 1] = *b"\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_DRAW_PREFIX: [u8; 30] = *b" -- drawing the mapped prefix\n";

#[unsafe(no_mangle)]
#[unsafe(link_section = ".console_srv.text")]
static CON_NO_PAGES: [u8; 30] = *b" -- no mapped pages; stopping\n";

/// Print a static message via LEA (no slice/format machinery, whose code
/// lives outside the payload's mapped section).
macro_rules! con_print {
    ($sym:ident) => {{
        let msg: *const u8;
        unsafe {
            core::arch::asm!(
                "lea {out}, [rip + {sym}]",
                out = out(reg) msg,
                sym = sym $sym,
                options(nostack, preserves_flags)
            );
        }
        console_srv_print(msg, $sym.len());
    }};
}

/// Decimal u64 in the payload's own section (`core::fmt` is not mapped
/// here); same raw-pointer shape as `payload_shell::shell_print_u64`.
#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_srv_print_u64(mut val: u64) {
    let mut buf = core::mem::MaybeUninit::<[u8; 20]>::uninit();
    let buf_ptr = buf.as_mut_ptr() as *mut u8;
    let mut idx = 20usize;
    if val == 0 {
        idx -= 1;
        unsafe { asm_write_u8((buf_ptr as usize + idx) as *mut u8, b'0') };
    }
    while val > 0 {
        idx -= 1;
        unsafe { asm_write_u8((buf_ptr as usize + idx) as *mut u8, b'0' + (val % 10) as u8) };
        val /= 10;
    }
    console_srv_print((buf_ptr as usize + idx) as *const u8, 20 - idx);
}

/// Typed stop, used ONLY when a retype/map refusal leaves ZERO mapped
/// pages: leave the domain instead of the old `loop { yield }`.
/// `SYS_PROCESS_EXIT` never returns on success; if it is refused, block on
/// the console notification -- never a busy spin.
#[inline(never)]
#[unsafe(link_section = ".console_srv.text")]
fn console_stop(exit_code: u64) -> ! {
    let _ = console_srv_syscall(SYS_PROCESS_EXIT, exit_code, 0, 0, 0, 0);
    loop {
        let _ = console_srv_wait(10);
    }
}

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

    // SEC02-NARROW-1 step 1a (review F1): derive the retype count from the
    // geometry this console actually draws. The slot-21 untyped's size_bits
    // is not readable here, so the first refusal is the extent bound: it is
    // reported, retyping stops, and the console keeps serving the mapped
    // prefix (a zero-page result still takes the typed stop).
    let fb_pages = match framebuffer_pages(width as u32, height as u32, stride as u32) {
        Some(pages) => pages,
        None => {
            con_print!(CON_ERR_GEOM);
            console_stop(3);
        }
    };
    con_print!(CON_FB_PAGES);
    console_srv_print_u64(fb_pages as u64);
    con_print!(CON_NL);

    let mut page_idx = 0usize;
    while page_idx < fb_pages {
        let ut_slot = 21;
        let dest_slot = 100 + page_idx;
        let ret = console_srv_syscall(SYS_RETYPE, ut_slot, dest_slot as u64, CAP_TYPE_IOMEM, 12, 1);
        if ret == u64::MAX {
            con_print!(CON_ERR_RETYPE);
            con_print!(CON_AT_PAGE);
            console_srv_print_u64(page_idx as u64);
            con_print!(CON_OF);
            console_srv_print_u64(fb_pages as u64);
            if page_idx == 0 {
                con_print!(CON_NO_PAGES);
                console_stop(1);
            }
            con_print!(CON_DRAW_PREFIX);
            break;
        }
        if page_idx == 0 {
            // F2: only the observed admission is reported -- page-0 success
            // does not prove Display ownership (the record leg needs an
            // inventory tree this vspace does not map).
            con_print!(CON_RETYPE0_ADMITTED);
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
            con_print!(CON_ERR_MAP);
            con_print!(CON_AT_PAGE);
            console_srv_print_u64(page_idx as u64);
            con_print!(CON_OF);
            console_srv_print_u64(fb_pages as u64);
            if page_idx == 0 {
                con_print!(CON_NO_PAGES);
                console_stop(2);
            }
            con_print!(CON_DRAW_PREFIX);
            break;
        }
        page_idx += 1;
    }

    // F1: draw only the mapped prefix -- rows past `page_idx` pages fault.
    let drawn_height = drawable_rows(height as u32, stride as u32, page_idx) as usize;

    let fb_ptr = 0x9000_0000 as *mut u32;
    let fg_color = console_to_pixel(0xFF, 0xFF, 0xFF, format_val);
    let bg_color = console_to_pixel(0x11, 0x18, 0x27, format_val);

    let mut y = 0usize;
    while y < drawn_height {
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
    let max_row = drawn_height / 16;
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
                    if max_row > 0 && row >= max_row {
                        console_scroll(fb_ptr, stride, width, drawn_height, bg_color);
                        row = max_row - 1;
                    }
                }
                b'\r' => {
                    col = 0;
                }
                0x08 | 0x7F => {
                    if col > 0 {
                        col -= 1;
                        if max_row > 0 {
                            console_draw_glyph(
                                fb_ptr, stride, format_val, b' ', col, row, fg_color, bg_color,
                            );
                        }
                    }
                }
                _ => {
                    if max_row > 0 {
                        console_draw_glyph(
                            fb_ptr, stride, format_val, c, col, row, fg_color, bg_color,
                        );
                    }
                    col += 1;
                    if col >= max_col {
                        col = 0;
                        row += 1;
                        if max_row > 0 && row >= max_row {
                            console_scroll(fb_ptr, stride, width, drawn_height, bg_color);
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
