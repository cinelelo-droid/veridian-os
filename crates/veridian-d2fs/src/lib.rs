//! # veridian-d2fs — the D2 persistent block filesystem (VRD2FS v1)
//!
//! ADR-0014 / `kernel/docs/phase7/D2-PERSISTENT-FS.md`: a bounded,
//! `no_std`, journaled filesystem over a [`BlockStore`] of 512-byte
//! sectors. Every mutating operation is ONE physical redo-journal
//! transaction with an explicit device-flush commit point; mount
//! replays a committed transaction exactly once and fails closed on
//! corruption. Handles are `(ino, generation)` pairs — a stale handle
//! is a typed refusal, never an alias onto a reused slot.
//!
//! The crate is pure logic: the vfs server supplies the store over its
//! D3 provider legs; host tests supply an in-memory sector array with
//! fault injection at every write/flush ordinal.

#![cfg_attr(not(test), no_std)]

pub mod format;
pub mod fs;

pub use fs::{mkfs, D2Dirent, D2Fs, D2Handle, D2SeekWhence, MountOpts};
pub use format::{D2Geometry, D2Superblock};

use veridian_shared::d2_contract as d2c;

/// Sector size everywhere in D2.
pub const SECTOR: usize = d2c::D2_SECTOR_SIZE;

// ── Errors ───────────────────────────────────────────────────────────────

/// Typed refusals — every failure names its cause; nothing is silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D2Error {
    /// The store leg failed (device I/O).
    Io,
    /// Superblock magic/version/CRC/geometry invalid on BOTH copies.
    CorruptSuperblock,
    /// Post-replay metadata inconsistency (extent overlap, bitmap leak,
    /// broken dirent stream, inode self-field mismatch…).
    CorruptMetadata,
    /// A committed journal chain with a CRC-invalid entry: the device
    /// violated the flush contract. Mount refuses; never partial replay.
    CorruptJournal,
    /// `format_version` is a different (future) major.
    VersionUnsupported,
    /// `total_blocks` exceeds the store's capacity.
    GeometryMismatch,
    /// Data region / inode table / handle table exhausted.
    NoSpace,
    /// One directory's dirent stream is full (64 live entries).
    DirFull,
    /// Path miss.
    NotFound,
    /// Create/mkdir target already exists (as a directory where the op
    /// requires a fresh name).
    Exists,
    /// A path component that must be a directory is not.
    NotDir,
    /// OPEN/READ subject is a directory.
    IsDir,
    /// Handle token stale (generation mismatch) or not open.
    StaleHandle,
    /// Handle table full.
    TooManyHandles,
    /// Name or path violates the format bounds (length, separators,
    /// empty, `.`/`..`).
    NameInvalid,
    /// Path longer than `D2_PATH_MAX`.
    PathTooLong,
    /// Mutating op on a read-only mount.
    ReadOnly,
    /// Seek target beyond the file (writes are contiguous-only, v1).
    InvalidOffset,
    /// Rename target inside the renamed subtree.
    RenameCycle,
    /// Transaction staging bound exceeded (`D2_TX_STAGE_SECTORS`).
    TxTooLarge,
}

pub type D2Result<T> = Result<T, D2Error>;

// ── CRC-32 (reflected, poly 0xEDB88332 → 0xEDB88320) ────────────────────

/// CRC-32/ISO-HDLC (the zlib CRC). Table-less bitwise loop: compact and
/// constant-time per byte, fast enough for metadata and one-shot image
/// builds (the mkfs/host-scan budget is sectors, not bytes).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

// ── The store contract ──────────────────────────────────────────────────

/// The 512-byte block store D2 runs on. `write_block`/`flush` are only
/// called by the transaction engine (every durable write is journaled
/// or is a checkpoint/recovery invalidation — see the format spec).
pub trait BlockStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> D2Result<()>;
    fn write_block(&mut self, lba: u64, data: &[u8; SECTOR]) -> D2Result<()>;
    /// Device barrier: when this returns, previously written blocks are
    /// durable per the device's flush contract.
    fn flush(&mut self) -> D2Result<()>;
    /// Capacity in 512-byte blocks (the mount validates geometry
    /// against it; requests never exceed it).
    fn capacity_blocks(&self) -> u64;
    /// Diagnostic counters `(writes, flushes)` — the fault-injection
    /// harness budgets crash ordinals with it; production stores
    /// report zeros.
    fn counters(&self) -> (u64, u64) {
        (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"a"), 0xE8B7_BE43);
        assert_eq!(crc32(b"abc"), 0x3524_41C2);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"The quick brown fox jumps over the lazy dog"), 0x414F_A339);
    }
}
