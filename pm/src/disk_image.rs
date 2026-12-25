//! orch5-exec: the `disk:` program source of the spawn door.
//!
//! `run disk:<file>` names a file of the persistent namespace. pm reads it
//! through the `blkfs` door like any other client (a lookup-scoped endpoint
//! taken from the registry for one load and revoked after it), into frames
//! only pm maps, and validates the copy with `elf_image::validate`. The disk
//! is never read again for that spawn: the loader maps exactly the bytes
//! that were checked.
//!
//! The design and its alternatives: `docs/design/2026-12-25-exec-disk.md`.

use core::sync::atomic::{AtomicBool, Ordering};

use elf_image::{validate, Limits, Refusal};
use libveridian::ipc::ServiceName;
use userland_rt::{call_words, call_words_deadline, lookup_service};
use veridian_shared::d3_contract as d3;
use veridian_shared::pm_pack::PM_REGISTRY_ENDPOINT_SLOT;
use veridian_shared::spawn_contract as sc;

use crate::runtime::{cnode_revoke, frame_map, print, retype_frame_4k_into};
use crate::spawn_pool::{SPAWNED_STAGE_SLOTS, SPAWN_POOL_LIMIT};

/// Frames of the image buffer: 128 KiB. A program may map at most 24 pages
/// (96 KiB), so this leaves 32 KiB for headers, padding and symbols.
const IMAGE_FRAMES: u64 = 32;
/// Largest `disk:` program file, in bytes.
pub(crate) const IMAGE_MAX: usize = IMAGE_FRAMES as usize * 4096;
/// pm-root slots of the buffer frames: the free run right above the program
/// bands (3888..3920; nothing else in pm's root lives past the pool).
const IMAGE_SLOT_BASE: u64 = SPAWN_POOL_LIMIT;
/// pm's root is radix 12, like init's (`INIT_ROOT_SLOTS`).
const _: () = assert!(IMAGE_SLOT_BASE + IMAGE_FRAMES <= 1 << 12);
/// pm-side address of the buffer: clear of the pack (0x7500_...) and of the
/// loader's scratch window (0x7000_...).
const IMAGE_VADDR: u64 = 0x0000_7400_0000_0000;

/// What a `disk:` program may map: the link range of the user programs, far
/// from the stack, the DDENV page and the telemetry page.
const LIMITS: Limits = Limits {
    vaddr_min: 0x1_0000,
    vaddr_max: 0x4000_0000,
    // 4 stack pages + 1 DDENV page share the band's stage span.
    max_pages: SPAWNED_STAGE_SLOTS - 5,
};

/// One READ_BULK makes blkfs read 8 sectors through the blk lease (hundreds
/// of round trips under TCG), so it gets a longer deadline than a plain call.
const BULK_DEADLINE_US: u64 = 10_000_000;
/// Whole-window retries one load may spend.
const READ_RETRIES: u32 = 3;
const LOOKUP_RETRIES: u32 = 4;

static READY: AtomicBool = AtomicBool::new(false);

/// Carve and map the buffer once, before the door serves: a load then never
/// allocates, so looping `run disk:x` cannot drift the Untyped or the PMM.
pub(crate) fn init() {
    for i in 0..IMAGE_FRAMES {
        let slot = IMAGE_SLOT_BASE + i;
        if retype_frame_4k_into(slot) == u64::MAX
            || frame_map(
                slot,
                IMAGE_VADDR + i * 4096,
                veridian_shared::syscall_abi::FRAME_MAP_WRITE,
            ) == u64::MAX
        {
            print("[SPAWN] disk image buffer unavailable; disk: programs refused\n");
            return;
        }
    }
    READY.store(true, Ordering::Relaxed);
}

/// Read and validate `file`. `Err` is the `SPAWN_ERR_*` payload.
///
/// The slice stays valid until the next `load`; the door guarantees no load
/// happens between a RUNV arm and its commit (any non-ARG op of the holder
/// lapses the stage, everyone else is refused).
pub(crate) fn load(file: &[u8]) -> Result<&'static [u8], u64> {
    if !READY.load(Ordering::Relaxed) {
        return Err(sc::SPAWN_ERR_IO);
    }
    let ep = lookup_service(PM_REGISTRY_ENDPOINT_SLOT, "blkfs", LOOKUP_RETRIES);
    if ep == u64::MAX {
        // No persistent disk in this boot: the namespace is empty.
        return Err(sc::SPAWN_ERR_NO_SUCH_PROGRAM);
    }
    // SAFETY: `init` mapped IMAGE_MAX writable bytes here, pm has one thread
    // and the previous slice is dead (see above).
    let buf = unsafe { core::slice::from_raw_parts_mut(IMAGE_VADDR as *mut u8, IMAGE_MAX) };
    let read = read_file(ep, file, buf);
    let _ = call_words(ep, &[d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = cnode_revoke(ep);
    let len = match read {
        Ok(len) => len,
        Err(code) => {
            if code == sc::SPAWN_ERR_IO {
                print("[SPAWN] disk image read failed\n");
            }
            return Err(code);
        }
    };
    let image: &'static [u8] = &buf[..len];
    match validate(image, &LIMITS) {
        Ok(_) => Ok(image),
        Err(r) => {
            print("[SPAWN] disk image refused reason=");
            print(r.tag());
            print("\n");
            Err(if r == Refusal::TooManyPages {
                sc::SPAWN_ERR_PROGRAM_TOO_LARGE
            } else {
                sc::SPAWN_ERR_BAD_ELF
            })
        }
    }
}

fn read_file(ep: u64, file: &[u8], buf: &mut [u8]) -> Result<usize, u64> {
    let io = sc::SPAWN_ERR_IO;
    if call_words(ep, &[d3::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) != d3::D3_OP_ACK {
        return Err(io);
    }
    let name = core::str::from_utf8(file).map_err(|_| sc::SPAWN_ERR_MALFORMED)?;
    let n = ServiceName::from_str(name).into_words();
    let fd = call_words(ep, &[d3::D3_VFS_OPEN, n[0], n[1], n[2], n[3], 0, 0, 0]);
    if fd >= d3::D3_VFS_MAX_FDS as u64 {
        return Err(if fd == d3::d3_vfs_err(d3::D3_VFS_ERR_NOT_FOUND) {
            sc::SPAWN_ERR_NO_SUCH_PROGRAM
        } else {
            io
        });
    }
    let end = seek(ep, fd, d3::D3_VFS_SEEK_END, 0).ok_or(io)?;
    if end > buf.len() as u64 {
        return Err(sc::SPAWN_ERR_PROGRAM_TOO_LARGE);
    }
    let len = end as usize;
    let mut off = 0usize;
    let mut retries = READ_RETRIES;
    while off < len {
        let want = (len - off).min(d3::D3_BULK_MAX);
        // An explicit seek per window makes a retry idempotent.
        if seek(ep, fd, d3::D3_VFS_SEEK_SET, off as u64) == Some(off as u64)
            && read_window(ep, fd, &mut buf[off..off + want])
        {
            off += want;
        } else if retries == 0 {
            return Err(io);
        } else {
            retries -= 1;
        }
    }
    Ok(len)
}

fn seek(ep: u64, fd: u64, whence: u64, off: u64) -> Option<u64> {
    let r = call_words(ep, &[d3::D3_VFS_SEEK, fd, whence, off, 0, 0, 0, 0]);
    (r & 0xffff_ffff == d3::D3_OP_ACK).then(|| d3::d3_vfs_val_payload(r))
}

/// Fill `out` exactly from the fd cursor; `false` on any refusal, lapse,
/// short or long window.
fn read_window(ep: u64, fd: u64, out: &mut [u8]) -> bool {
    let req = [d3::D3_VFS_READ_BULK, fd, out.len() as u64, 0, 0, 0, 0, 0];
    if call_words_deadline(ep, &req, BULK_DEADLINE_US) != d3::D3_OP_CHUNK {
        return false;
    }
    let next = || call_words(ep, &[d3::D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0]);
    let mut got = 0usize;
    while got < out.len() {
        match d3::d3_tag_unpack(next()) {
            Some((b, n)) if got + n <= out.len() => {
                out[got..got + n].copy_from_slice(&b[..n]);
                got += n;
            }
            _ => return false,
        }
    }
    next() == d3::D3_OP_DONE
}
