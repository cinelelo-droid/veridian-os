//! `memhog2` — Lane-09 r7 post-spawn growth evidence payload.
//!
//! `memhog` is refused AT SPAWN (its 2 MiB .bss is the over-cap
//! footprint itself). `memhog2` is the opposite witness: a SMALL image
//! that spawns successfully, then calls `SYS_VSPACE_MAP_ANON` (39) one
//! page at a time — the only post-spawn mapped-frame growth a `run`
//! child could ever reach — until the kernel refuses.
//!
//! Two honest verdicts, one per build profile:
//!
//!   * **default profile (`vspace-map-anon` OFF)** — the first call
//!     returns `u64::MAX` and the kernel logs
//!     `[SYSCALL] SYS_VSPACE_MAP_ANON: feature disabled`; this probe
//!     reports `refused after 0 pages`. The spawn-time 256-page quota
//!     is then the whole story: no growth path exists.
//!
//!   * **`--features vspace-map-anon`** — each page maps until the
//!     arm's r7 gate fires: `count_user_leaf_pages(caller_root)`
//!     derives the row's whole mapped footprint from the live tables
//!     and refuses `mapped + num_pages > MAP_ANON_VSPACE_BUDGET` (256,
//!     the kernel mirror of `frameut::ROW_QUOTA_PAGES`) BEFORE the
//!     first allocation. The kernel line is the typed edge:
//!
//!         [MM] map-anon quota refused: vspace=.. mapped=N need=.. cap=256
//!
//!     and the probe reports the granted count — expected around
//!     `256 - (image + stack + heap + argv)` ≈ 181–185 pages — while
//!     `mem` renders the row's charged ledger at the cap.
//!
//! The growth region starts at `MAP_BASE`, well clear of the image,
//! stack, and 64-page spawn heap. The loop is BOUNDED (512 attempts
//! max) — a runaway map path is itself the bug this payload exists
//! to catch.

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
const SYS_VSPACE_MAP_ANON: u64 = 39;

/// Refused / not-implemented sentinel — the dispatch arm's failure word.
const REFUSED: u64 = u64::MAX;

/// FRAME_MAP_WRITE — a writable user leaf (MAP_ANON_KNOWN_BITS bit 0).
const MAP_WRITE: u64 = 1;

/// Growth VA base: canonical user-half, far above image+stack+heap.
const MAP_BASE: u64 = 0x0000_6000_0000_0000;
const PAGE: u64 = 4096;
/// Hard bound on map attempts — well past the 256-page row cap, so a
/// broken gate that keeps admitting still terminates the probe.
const MAX_ATTEMPTS: u64 = 512;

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

fn map_anon(vaddr: u64, size: u64, flags: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inout("rax") SYS_VSPACE_MAP_ANON => ret,
            in("rdi") vaddr,
            in("rsi") size,
            in("rdx") flags,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// u64 → decimal into a fixed scratch (no allocator in a no_std probe).
fn fmt_u64(mut n: u64, buf: &mut [u8; 20]) -> usize {
    if n == 0 {
        buf[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 20];
    let mut i = 0;
    while n > 0 {
        tmp[i] = b'0' + (n % 10) as u8;
        n /= 10;
        i += 1;
    }
    for j in 0..i {
        buf[j] = tmp[i - 1 - j];
    }
    i
}

fn print_u64(label: &[u8], n: u64, tail: &[u8]) {
    let mut buf = [0u8; 20];
    let len = fmt_u64(n, &mut buf);
    print(label);
    print(&buf[..len]);
    print(tail);
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[memhog2] entry: one-page map-anon loop (cap 256/row)\n");
    let mut mapped: u64 = 0;
    loop {
        if mapped >= MAX_ATTEMPTS {
            // The gate must have refused long before this — a probe
            // that reaches here means the budget check is broken.
            print_u64(
                b"[memhog2] BUG: ran past attempt bound mapped=",
                mapped,
                b"\n",
            );
            loop {
                unsafe { asm!("hlt", options(nomem, nostack)) }
            }
        }
        let va = MAP_BASE + mapped * PAGE;
        if map_anon(va, PAGE, MAP_WRITE) == REFUSED {
            break;
        }
        // Prove the leaf is real: write + read back the first byte.
        unsafe {
            let p = va as *mut u8;
            p.write_volatile(0x5A);
            let _ = p.read_volatile();
        }
        mapped += 1;
        if mapped % 32 == 0 {
            print_u64(b"[memhog2] mapped=", mapped, b" pages so far\n");
        }
    }
    if mapped == 0 {
        // Feature-disabled profile: nothing could ever map.
        print(b"[memhog2] map-anon refused at 0 pages (feature off or invalid)\n");
        print(b"[MM] memhog2 post-spawn growth refused pages=0\n");
    } else {
        print_u64(b"[memhog2] map-anon quota refused after ", mapped, b" pages\n");
        print_u64(b"[MM] memhog2 post-spawn growth refused pages=", mapped, b"\n");
    }
    // Park: the driver greps the serial log; exiting cleanly would
    // also be fine but a parked probe keeps `tasks`/`mem` showing
    // the LIVE row with its charged ledger.
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}
