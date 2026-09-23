//! `user/filereader` — the Track U.6 spawned-client evidence program
//! (A-U6-VFS, R-U-4). Where `hello` proved the spawn door, filereader
//! proves the *multi-requester amendment* on the D3_VFS v2 wire:
//!
//!   1. It HELLOs `vfs` AND `tmpfs` — binding its own declared epochs —
//!      reads `hello.txt` off VRD1FS, then *parks while holding both
//!      sessions*. The shell's `cat`/`ls`/`write` legs run against the
//!      same doors while these epochs are held: under the lifted
//!      single-requester policy that is the typed `busy` refusal;
//!      under v2 both requesters are served — that is the evidence.
//!   2. It drives the tmpfs arena to its declared bound: CREATE slots
//!      until `too-many-files`, and one file saturated to the 8KiB
//!      slice until `file-too-large` — both typed refusals verbatim.
//!
//! Budget: `spawn_pool::SPAWNED_STAGE_SLOTS = 29` caps this program at
//! 24 PT_LOAD pages — the code avoids slice/`copy_from_slice` panic
//! paths on purpose: every panic-with-format drags `core::fmt` (and
//! its float machinery) into the link, which alone is over the cap.
//! COM1 `print` markers are the evidence channel, like `hello`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::print;
use userland_rt::{
    call_words, corroborate_ddenv_zero, d3_pull_word, entry_rdi, lookup_service, park,
    print_dec, print_hex, pull_bounded,
};
use veridian_shared::d3_contract::{
    d3_vfs_err_code, d3_vfs_err_reply, D3_OP_ACK, D3_OP_CHUNK, D3_OP_ERR, D3_OP_NEXT,
    D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_HELLO, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_WRITE,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[FR] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// One 8-byte fill word per WRITE op (8-aligned so the wire's word
/// pad never masks byte-exactness).
const FILL: u64 = u64::from_le_bytes(*b"FR6FILLX");

/// Pack a name into the 4-word wire field without slice ops: unrolled
/// fixed indices keep panic sites (and the fmt machinery they pull)
/// out of the link — the 24-page spawn budget depends on it.
fn name_words(name: &str) -> [u64; 4] {
    let b = name.as_bytes();
    let mut words = [0u64; 4];
    let mut i = 0usize;
    while i < 32 {
        let byte = match b.get(i) {
            Some(&c) => c,
            None => 0,
        };
        let wi = i >> 3;
        let sh = (i & 7) * 8;
        words[wi] |= (byte as u64) << sh;
        i += 1;
    }
    words
}

fn err(w: u64) -> bool {
    w & 0xffff_ffff == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

fn hello(ep: u64) -> bool {
    call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK
}

/// Read `hello.txt` off the bound vfs epoch — counts pulled bytes.
fn vfs_read_hello(ep: u64) -> u64 {
    let nw = name_words("hello.txt");
    let fd = call_words(ep, &[D3_VFS_OPEN, nw[0], nw[1], nw[2], nw[3], 0, 0, 0]);
    if err(fd) {
        print("[FR] vfs open hello.txt err code=");
        print_dec(if d3_vfs_err_reply(fd) { d3_vfs_err_code(fd) } else { u64::MAX });
        print("\n");
        return 0;
    }
    let mut total = 0u64;
    loop {
        if call_words(ep, &[D3_VFS_READ, fd, 512, 0, 0, 0, 0, 0]) != D3_OP_CHUNK {
            break;
        }
        let mut window_words = 0u64;
        {
            // a-d3-corr/F-D3-A-4: the drain is the bounded can't-know
            // pull — the byte count counts data words only, a
            // sentinel or lapse ends the pull (same semantics the
            // hand-rolled leg carried).
            pull_bounded(
                || call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
                usize::MAX,
                d3_pull_word,
                |got, _| {
                    window_words = got as u64 + 1;
                },
            );
        }
        total += window_words * 8;
        if window_words == 0 {
            break;
        }
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    total
}

/// CREATE `name` → fd or the typed ERR word.
fn create(ep: u64, name: &str) -> Result<u64, u64> {
    let nw = name_words(name);
    let fd = call_words(ep, &[D3_VFS_CREATE, nw[0], nw[1], nw[2], nw[3], 0, 0, 0]);
    if err(fd) {
        Err(fd)
    } else {
        Ok(fd)
    }
}

/// WRITE one 8-byte fill at the fd cursor — `Ok(())` or ERR word.
fn write8(ep: u64, fd: u64) -> Result<(), u64> {
    let r = call_words(ep, &[D3_VFS_WRITE, fd, 8, FILL, 0, 0, 0, 0]);
    if err(r) {
        Err(r)
    } else {
        Ok(())
    }
}

/// Saturate `fr_big.tmp` to the per-file cap: the byte at which the
/// typed `file-too-large` refusal lands is the bound on the wire.
fn tmpfs_exhaust_file(ep: u64) {
    let fd = match create(ep, "fr_big.tmp") {
        Ok(fd) => fd,
        Err(w) => {
            print("[FR] create fr_big err code=");
            print_dec(if d3_vfs_err_reply(w) { d3_vfs_err_code(w) } else { u64::MAX });
            print("\n");
            return;
        }
    };
    let mut wrote = 0u64;
    for _ in 0..(9000 / 8) {
        match write8(ep, fd) {
            Ok(()) => wrote += 8,
            Err(w) => {
                print("[FR] exhaust write err code=");
                print_dec(if d3_vfs_err_reply(w) { d3_vfs_err_code(w) } else { u64::MAX });
                print(" at-bytes=");
                print_dec(wrote);
                print("\n");
                let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
                return;
            }
        }
    }
    print("[FR] exhaust-no-refusal wrote=");
    print_dec(wrote);
    print("\n");
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
}

/// CREATE `fr_1.tmp`..`fr_8.tmp` — the file-table bound reports where
/// the arena refuses (`too-many-files`), honest about the shell's
/// `hello.tmp` and `fr_big.tmp` already occupying slots: with 8 file
/// slots total, the creates past the sixth land the typed refusal.
fn tmpfs_exhaust_slots(ep: u64) {
    let names = [
        "fr_1.tmp", "fr_2.tmp", "fr_3.tmp", "fr_4.tmp", "fr_5.tmp", "fr_6.tmp",
        "fr_7.tmp", "fr_8.tmp",
    ];
    let mut created = 0u64;
    for name in names {
        match create(ep, name) {
            Ok(fd) => {
                created += 1;
                let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            }
            Err(w) => {
                print("[FR] exhaust create err code=");
                print_dec(if d3_vfs_err_reply(w) { d3_vfs_err_code(w) } else { u64::MAX });
                print(" at-count=");
                print_dec(created);
                print("\n");
                return;
            }
        }
    }
    print("[FR] slots-no-refusal created=");
    print_dec(created);
    print("\n");
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[FR] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[FR] FR_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[FR] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[FR] domain-arm corroborated\n");

    let ep_v = lookup_service(REG, "vfs", 512);
    let ep_t = lookup_service(REG, "tmpfs", 512);
    print("[FR] lookup vfs=");
    print_hex(ep_v);
    print(" tmpfs=");
    print_hex(ep_t);
    print("\n");
    if ep_v == u64::MAX || ep_t == u64::MAX {
        print("[FR] FAIL reason=provider-absent\n");
        park();
    }
    // The multi-requester bind: both epochs held while the shell is a
    // live requester on the same doors.
    let bound_v = hello(ep_v);
    let bound_t = hello(ep_t);
    print("[FR] bound vfs=");
    print_dec(bound_v as u64);
    print(" tmpfs=");
    print_dec(bound_t as u64);
    print("\n");
    if !bound_v || !bound_t {
        print("[FR] FAIL reason=bind-refused\n");
        park();
    }

    let n = vfs_read_hello(ep_v);
    print("[FR] vfs hello.txt bytes=");
    print_dec(n);
    print("\n");

    tmpfs_exhaust_file(ep_t);
    tmpfs_exhaust_slots(ep_t);

    // Hold both epochs past park — the shell's legs that follow run
    // concurrent with these bindings (the A-U6-VFS evidence).
    print("[FR] parking epochs-held vfs+tmpfs\n");
    park()
}
