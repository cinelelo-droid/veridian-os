//! `memhog` — Lane-09 r6 per-row spawn-quota evidence payload.
//!
//! Staged into the initramfs as `memhog.elf` and refused by the init
//! spawn service on `run memhog`: this image deliberately carries a
//! 2 MiB `.bss` arena (`HOG` below — agent.ld folds `.bss` into the RW
//! `data` PT_LOAD), so its whole mapped footprint —
//!
//!     image PT_LOAD pages + 4 stack + 64 heap (+ argv page)
//!
//! lands at ~580 pages, over `frameut::ROW_QUOTA_PAGES` = 256 (the
//! 4 MiB spawn pool's per-row fair share: 1024 pool pages /
//! DYN_SPAWN_MAX = 4). `run memhog` therefore fails BEFORE the first
//! carve with the typed edge:
//!
//!     [loader] spawn refused: per-row quota — [MM] quota need=N cap=256
//!     [MM] quota row <i> refused need=N cap=256 name=memhog
//!     run: quota refused - image footprint over the 256-page per-row cap
//!
//! and `tasks`/`mem` render the row `quota-refused` with `need=N`.
//!
//! Why the bound is AT SPAWN and not per-allocation (honest audit,
//! init/src/frameut.rs carries the same block):
//!   * a `run` child gets every page pre-mapped at spawn — ELF
//!     PT_LOADs, the 4-page stack, the fixed 64-page heap — and holds
//!     NO untyped cap, so `SYS_RETYPE` / `SYS_VSPACE_MAP_FRAME` /
//!     `SYS_FRAME_MAP` cannot mint it new frames;
//!   * `SYS_VSPACE_MAP_ANON` (39) exists only behind the kernel's
//!     dev-only `vspace-map-anon` feature — OFF in every production
//!     build profile, so even a willing child cannot grow;
//!   * there is no demand paging: a user #PF on an unmapped page
//!     parks the thread `Faulted` — the fault never allocates.
//! With no reachable post-spawn growth path, "bounded allocs until
//! refused" reduces to "footprint until refused": the image's own
//! BSS IS the alloc request, and the loader refuses it before the
//! entry point ever runs.
//!
//! If a growth syscall is ever enabled for `run` children, `_start`
//! below is the live witness: it touches one `HOG` page per pass
//! (bounded: at most 512 touches, never unbounded) then reports. On
//! this build it is dead code BY DESIGN — the spawn never commits.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

const SYS_PRINT: u64 = 4;

fn print(s: &[u8]) {
    unsafe {
        asm!(
            "syscall",
            inout("rax") SYS_PRINT => _,
            in("rdi") s.as_ptr(),
            in("rsi") s.len(),
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
}

/// The over-quota footprint: 2 MiB of `.bss` inside the RW `data`
/// PT_LOAD (agent.ld: `KEEP(*(.bss .bss.*))` under `:data`). At 4 KiB
/// pages this alone is ~512 image pages — more than twice the
/// 256-page per-row cap before stack/heap are even counted.
const HOG_LEN: usize = 2 * 1024 * 1024;
static mut HOG: [u8; HOG_LEN] = [0; HOG_LEN];

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    // Bounded-alloc witness: one page-touch per pass over HOG. Dead
    // code on this build — the spawn is refused before entry — but
    // kept honest: if a mapped-growth path ever opens for `run`
    // children, this loop is the thing it must bound.
    let mut touched: u64 = 0;
    unsafe {
        let base = &raw mut HOG as *mut u8;
        let mut off = 0usize;
        while off < HOG_LEN {
            let p = base.add(off);
            p.write_volatile(0x5A);
            let _ = p.read_volatile();
            touched += 1;
            off += 4096;
        }
    }
    print(b"[memhog] reached entry: quota not engaged (build regression?)\n");
    print(b"[memhog] touched pages (bounded pass over HOG)\n");
    let _ = touched;
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}
