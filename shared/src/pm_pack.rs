//! Track U Wave C (C-pm): the init→pm **delegation pack** — the
//! read-only payload init stages for the process-manager domain at
//! spawn, carrying everything the moved spawn door needs that init
//! can no longer mint access to (the kernel maps the initramfs by
//! physical address into init's vspace only — init holds no frame
//! caps for it, so program bytes cannot be minted; they are COPIED
//! into pm-owned frames instead).
//!
//! ## Shape
//!
//! `PM_PACK_FRAME_BASE + i` in pm's root CNode holds frame `i` of the
//! pack, `i in 0..frame_count`, moved (not minted — pm owns them
//! outright; a pm-cnode revoke reclaims them). pm self-maps them
//! read-only at `PM_PACK_VADDR` for its lifetime.
//!
//! Frame 0 is the header page; frames 1.. carry a minimal ustar of
//! the initramfs's `user-*.elf` members (the only spawnable class —
//! the door's `program_preflight` resolve is unchanged, it just
//! reads the pack instead of the initramfs).
//!
//! ## Header page (frame 0), little-endian u64 words
//!
//! ```text
//! [0]  PM_PACK_MAGIC
//! [1]  PM_PACK_VERSION
//! [2]  frame_count          (total pack frames incl. this header)
//! [3]  n_proc_seeds         (proc-table seed rows — the boot census)
//! [4]  n_tid_seeds          (BOOT_DOMAIN_TIDS seed rows)
//! [5]  tar_len              (byte length of the tar at frame 1)
//! [6..8] reserved zero
//! [8 .. 8 + 5*n_proc]       proc seeds: { name[32] LE words, band_base }
//! [...  + 5*n_tid]          tid seeds:  { tid, name[32] LE words }
//! ```
//!
//! A proc seed row = 5 words: `name` as four LE u64 words (the
//! 32-byte field) + `band_base`. A tid seed row = 5 words: `tid` +
//! the same 32-byte name. pm replays proc seeds through
//! `proc_table::record` (pid order preserved — the boot census is
//! append-order) and tid seeds through `spawn_door`'s boot-domain
//! table (the pm-caller-class gate + post-split sweep set).

/// pm-root slot init mints the **unbadged WRITE** copy of the
/// registry endpoint into — pm's own service surface (OP_REGISTER
/// "pm", OP_LOOKUP for `pm_open`'s HELLO path, OP_NOTIFY_EXIT lease
/// reports) and the mint source for the badged client copies the
/// spawn path injects at `DOMAIN_SERVICE_REGISTRY_SLOT` (96) — the
/// same shape init used to mint out of `CPTR_REGISTRY_ENDPOINT`.
pub const PM_REGISTRY_ENDPOINT_SLOT: u64 = 5;

/// pm-root slot where pack frame 0 lands (`PM_PACK_FRAME_BASE + i`
/// for frame `i`). Above the bootstrap band (0/1/96..103) and clear
/// of the door/pool territories.
pub const PM_PACK_FRAME_BASE: u64 = 64;

/// Hard cap on pack size in frames (frame 0 header + tar frames).
/// `user-*.elf` members are small (release ≈ 15 KiB each); 192
/// frames ≈ 768 KiB covers ~10 programs with headroom. An overflow
/// denies the WHOLE pack — `frame_count > PM_PACK_MAX_FRAMES` fails
/// the build outright, no sentinel is minted, and pm never
/// provisions; there is no per-member skip.
pub const PM_PACK_MAX_FRAMES: usize = 192;

/// pm-side VSpace address the pack frames are self-mapped at,
/// read-only. Clear of the ELF/stack band and the DDENV page.
pub const PM_PACK_VADDR: u64 = 0x0000_7500_0000_0000;

/// init-root scratch slot the pack is built through — retype →
/// scratch-map → fill → unmap → `cnode_move` into pm's root. C-pm-r1
/// (C-PM-1): 944 collided with bootcheck's `cnode_slot` — the build
/// aborted on frame 0 on every bootcheck-staged profile. 1062 is the
/// first free slot of the vacated door band: pm's own spawn consumed
/// the ex-door EP/TCB/stack-head slots 1059..1061, the watch's
/// refusal-classifier probe is minted at 1063 by `spawn_pm` before
/// the build runs, and a survey of every init-root consumer (the
/// `DRIVER_DOMAINS` specs, stage spans, sync pairs, grant stores,
/// agent bands, frame bands) leaves 1064..1129 empty at pack-build
/// time.
pub const PM_PACK_SCRATCH_SLOT: u64 = 1062;

/// init-side VSpace staging address for pack frames.
pub const PM_PACK_SCRATCH_VADDR: u64 = 0x0000_7600_0000_0000;

/// `"PM_PACK1"` as a little-endian tag word.
pub const PM_PACK_MAGIC: u64 = 0x314B_4341_505F_4D50;

/// Pack format version — pm refuses a mismatched header.
pub const PM_PACK_VERSION: u64 = 1;

/// Header word offsets (see the layout comment above).
pub const PM_PACK_W_MAGIC: usize = 0;
pub const PM_PACK_W_VERSION: usize = 1;
pub const PM_PACK_W_FRAMES: usize = 2;
pub const PM_PACK_W_NPROC: usize = 3;
pub const PM_PACK_W_NTIDS: usize = 4;
pub const PM_PACK_W_TAR_LEN: usize = 5;
pub const PM_PACK_W_SEEDS: usize = 8;

/// Words per seed row (name[32] as 4 LE words + one field word).
pub const PM_PACK_SEED_WORDS: usize = 5;

/// The `user-*.elf` member selector — the spawnable class the pack
/// carries (same `user-`/`​.elf` shape `program_preflight` resolves).
pub fn pm_pack_member_name(name: &[u8]) -> bool {
    name.len() > 9 && name.starts_with(b"user-") && name.ends_with(b".elf")
}
