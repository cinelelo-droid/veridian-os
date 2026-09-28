//! pm-side delegation-pack mount (C-pm): init moves pack frames into
//! pm's root at `PM_PACK_FRAME_BASE + i` before starting pm; the
//! entry thread self-maps them read-only at `PM_PACK_VADDR`, validates
//! the header, replays the seed rows (boot proc census + boot-domain
//! tid map — the caller-class gate's input and the post-split sweep
//! set), then binds the tar region as the door's program source.
//!
//! The mapping is permanent — a `&'static` borrow of pack bytes is
//! sound (the frames are pm-owned and never revoked while pm runs).

use core::sync::atomic::Ordering;

use userland_rt::halt;
use veridian_shared::pm_pack::*;

use crate::proc_table;
use crate::runtime::*;
use crate::spawn_door::{self};

/// Probe `PM_PACK_FRAME_BASE` (a `cnode_copy` to a scratch slot —
/// present iff init delegated), map the header, validate, map the
/// remaining frames, replay the seed rows, and bind the tar region
/// for `program_preflight`. C-pm-r1 (M-PM-1): every failure here is
/// FATAL — pm halts rather than serve an empty census as if it were
/// truth. Halting before `serve` means the door endpoint is never
/// minted and "pm" never registers, so clients get a clean lookup
/// refusal instead of a wedged door.
pub(crate) fn mount() {
    // Ready sentinel — init mints `PM_REGISTRY_ENDPOINT_SLOT` LAST,
    // after every pack frame lands, so a present cap here means the
    // whole delegation is delivered (the bootcheck
    // wait-for-provisioning idiom). Bounded spin; C-pm-r1: timeout is
    // a defined fail-fast (init withholds the sentinel when the pack
    // build fails), never a silent empty manifest.
    const PROBE_SLOT: u64 = 6; // free scratch slot in pm's root
    let mut provisioned = false;
    for _ in 0..1_000_000u32 {
        if cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT) != u64::MAX {
            let _ = cnode_revoke(PROBE_SLOT);
            provisioned = true;
            break;
        }
        yield_now();
    }
    if !provisioned {
        print("[SPAWN] FATAL: delegation sentinel absent; pm unprovisioned — halting\n");
        halt();
    }

    if cnode_copy(PM_PACK_FRAME_BASE, 0, PROBE_SLOT) == u64::MAX {
        print("[SPAWN] FATAL: delegation pack absent after sentinel — halting\n");
        halt();
    }
    let _ = cnode_revoke(PROBE_SLOT);

    if frame_map(PM_PACK_FRAME_BASE, PM_PACK_VADDR, 0) == u64::MAX {
        print("[SPAWN] FATAL: delegation pack header map failed — halting\n");
        halt();
    }
    let hdr = PM_PACK_VADDR as *const u64;
    let magic = unsafe { *hdr.add(PM_PACK_W_MAGIC) };
    let version = unsafe { *hdr.add(PM_PACK_W_VERSION) };
    let frame_count = unsafe { *hdr.add(PM_PACK_W_FRAMES) } as usize;
    let n_proc = unsafe { *hdr.add(PM_PACK_W_NPROC) } as usize;
    let n_tids = unsafe { *hdr.add(PM_PACK_W_NTIDS) } as usize;
    let tar_len = unsafe { *hdr.add(PM_PACK_W_TAR_LEN) } as usize;
    if magic != PM_PACK_MAGIC
        || version != PM_PACK_VERSION
        || frame_count > PM_PACK_MAX_FRAMES
        || frame_count == 0
        // Seed rows live on the header page: 8 header words + 5 per row
        // must fit 512 words; the tar must fit the remaining frames.
        // corr/pm-internals-r1 (F-PMINT-3): checked arithmetic —
        // n_proc/n_tids are untrusted producer fields; a wrapping
        // bound would pass a wild count and the replay loops would
        // read past the header page.
        || PM_PACK_SEED_WORDS
            .checked_mul(n_proc.checked_add(n_tids).unwrap_or(usize::MAX))
            .and_then(|words| words.checked_add(8))
            .map_or(true, |words| words > 512)
        || tar_len > (frame_count - 1) * 0x1000
    {
        print("[SPAWN] FATAL: delegation pack malformed — halting\n");
        halt();
    }
    for i in 1..frame_count {
        if frame_map(PM_PACK_FRAME_BASE + i as u64, PM_PACK_VADDR + i as u64 * 0x1000, 0)
            == u64::MAX
        {
            print("[SPAWN] FATAL: delegation pack frame map failed — halting\n");
            halt();
        }
    }

    // Proc seeds — replay through the moved proc_table in record
    // order so pid assignment and the boot census are identical to
    // the init-side sequence.
    let seeds = unsafe { hdr.add(PM_PACK_W_SEEDS) };
    for i in 0..n_proc {
        let row = unsafe { seeds.add(i * PM_PACK_SEED_WORDS) };
        // name[32] as four LE words at row+0..4; band_base at row+4.
        let name_bytes: &'static [u8] =
            unsafe { core::slice::from_raw_parts(row as *const u8, 32) };
        let band_base = unsafe { *row.add(4) };
        let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
        let name = core::str::from_utf8(&name_bytes[..name_len]).unwrap_or("?");
        // corr/door-3-l1 (L-D3R-1): `record` refuses a sentinel-shaped
        // name field (and a full table) — an unrecordable seed row
        // diverges the boot census from init's record order, so the
        // mount's failure domain applies: halt, never serve a
        // partial census as truth.
        // corr/pm-internals-r1 (F-PMINT-2): seed rows record with
        // `spawned = false` — their band_base numbers are init-root
        // anchors, never pm-pool slots; KILL/mark_* gate on the flag.
        if proc_table::record(name, band_base, false) == 0 {
            print("[SPAWN] FATAL: delegation pack seed row unrecordable — halting\n");
            halt();
        }
    }

    // Tid seeds — the boot-domain tid→name map (caller-class gate +
    // post-split sweep set). The names borrow the permanently-mapped
    // pack page, so the `&'static str` table shape is unchanged.
    let tid_rows = unsafe { seeds.add(n_proc * PM_PACK_SEED_WORDS) };
    for i in 0..n_tids {
        let row = unsafe { tid_rows.add(i * PM_PACK_SEED_WORDS) };
        let tid = unsafe { *row };
        let name_bytes: &'static [u8] =
            unsafe { core::slice::from_raw_parts(row.add(1) as *const u8, 32) };
        let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
        let name: &'static str = match core::str::from_utf8(&name_bytes[..name_len]) {
            Ok(s) => unsafe {
                core::mem::transmute::<&str, &'static str>(s)
            },
            Err(_) => "?",
        };
        spawn_door::record_boot_domain(tid, name);
    }

    spawn_door::PACK_BASE.store(PM_PACK_VADDR as usize + 0x1000, Ordering::Relaxed);
    spawn_door::PACK_LEN.store(tar_len, Ordering::Relaxed);
    print("[SPAWN] delegation pack mapped (frames+seeds)\n");
}
