//! Pure VRD1FS superblock name lookup for the storage-d1 evidence path.
//!
//! No syscalls, no `unsafe`, no allocation: host-tested and fuzzed by
//! `#[path]` from `tools/fuzz` (the `d1_lookup` target).
//!
//! Layout (ADR-0006): magic[8] at 0, `entry_count` u32 at 8, then up to
//! [`D1_MAX_ENTRIES`] 80-byte entries from offset 16 — `name[64]`
//! (NUL-padded), `lba_start` u64, `byte_len` u64.
//!
//! The driver used to walk `0..entry_count` straight off the device: a
//! superblock with the right magic and `entry_count > 6` indexed past the
//! 512-byte sector (slice-index panic in the ring-3 driver) before
//! `BlockVfsTransport::new` could reject the image. The count is now bounded
//! by the layout's six slots and an out-of-range count is a miss.

/// Entry slots the 512-byte superblock carries (`D1_MAX_ENTRIES` in
/// `veridian-vfs-core`'s block transport).
pub const D1_MAX_ENTRIES: usize = 6;
const ENTRIES_OFFSET: usize = 16;
const ENTRY_SIZE: usize = 80;
const NAME_LEN: usize = 64;

/// Find `name` in the superblock directory. Returns `(lba_start, byte_len)`
/// of the LAST entry whose NUL-terminated name equals `name` (the
/// previous loop's last-match-wins semantics), or `None` when it is
/// absent or the declared `entry_count` exceeds the layout.
pub fn find_entry(superblock: &[u8; 512], name: &[u8]) -> Option<(u64, u64)> {
    let entry_count = u32::from_le_bytes([
        superblock[8],
        superblock[9],
        superblock[10],
        superblock[11],
    ]) as usize;
    if entry_count > D1_MAX_ENTRIES {
        return None;
    }
    let mut found = None;
    for index in 0..entry_count {
        let base = ENTRIES_OFFSET + index * ENTRY_SIZE;
        let raw = &superblock[base..base + NAME_LEN];
        let name_len = raw.iter().position(|&byte| byte == 0).unwrap_or(NAME_LEN);
        if &raw[..name_len] == name {
            let mut lba = [0u8; 8];
            let mut len = [0u8; 8];
            lba.copy_from_slice(&superblock[base + NAME_LEN..base + NAME_LEN + 8]);
            len.copy_from_slice(&superblock[base + NAME_LEN + 8..base + ENTRY_SIZE]);
            found = Some((u64::from_le_bytes(lba), u64::from_le_bytes(len)));
        }
    }
    found
}
