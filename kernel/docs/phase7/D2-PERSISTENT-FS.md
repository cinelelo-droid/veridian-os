# D2 persistent block filesystem (VRD2FS)

Status: implemented for the D2 persistent-storage phase (ADR-0014). This is
the task-order "D2" phase: a persistent, journaled, hierarchical filesystem
served by a Ring 3 VFS server over real IPC, on top of the virtio-blk driver.
It is a **new format** — the D1 fixed-layout image (ADR-0006, ADR-0008
write-in-place) is untouched and continues to mount through its own transport.
The historical in-tree name "D2 write-in-place" (PLAN-PHASE9 9.4, ADR-0008)
referred to masked in-place writes inside VRD1FS; this document's D2 is the
persistent filesystem and shares no on-disk structure with it.

Not POSIX. Not a general on-disk ABI commitment beyond D2 v1.

## 1. Geometry

- Raw image, default 8 MiB (any size ≥ 256 KiB works; the mount validates
  geometry against the device capacity reported by the driver).
- Logical sector: 512 bytes, all integers little-endian.
- Region layout (LBAs):

| Region | Default (8 MiB image) | Contents |
|---|---|---|
| 0, 1 | 2 sectors | superblock, primary + secondary (identical) |
| 2..66 | 64 sectors | inode table: 256 inodes × 128 B |
| 66..70 | 4 sectors | allocation bitmap, 1 bit per data block |
| 70..134 | 64 sectors | journal |
| 134..end | 16250 sectors | data region |

The superblock is authoritative for every boundary; the defaults above are
what `tools/build_d2_disk.py` produces. `total_blocks × 512` must be ≤ the
device capacity (the driver bounds every request by capacity as well).

## 2. Superblock (one per copy, 512 B)

| Offset | Size | Field |
|---:|---:|---|
| 0 | 8 | magic `VRD2FS\0\0` |
| 8 | 4 | `format_version` = 1 |
| 12 | 4 | `block_bytes` = 512 (only 512 supported in v1) |
| 16 | 8 | `total_blocks` |
| 24 | 8 | `inode_table_start` |
| 32 | 4 | `inode_count` (≤ 4096) |
| 36 | 4 | reserved, zero |
| 40 | 8 | `bitmap_start` |
| 48 | 8 | `bitmap_blocks` |
| 56 | 8 | `journal_start` (≥ 2) |
| 64 | 8 | `journal_blocks` (≥ 8) |
| 72 | 8 | `data_start` |
| 80 | 4 | `root_inode` = 1 |
| 84 | 4 | `flags` (bit 0 = clean-shutdown diagnostic; **advisory only**, never authoritative) |
| 88 | 8 | `fs_uuid` |
| 96 | 4 | `sb_crc32` — CRC-32/ISO-HDLC over bytes 0..96 |
| 100 | 412 | reserved, zero |

Mount validates: magic, version, block size, CRC, non-overlapping regions in
table order (`2 ≤ inode_table_start`, `bitmap`/`journal`/`data` contiguous
boundaries are not required but disjointness and containment in
`total_blocks` are), `total_blocks ≤ device_capacity`, and
`bitmap_blocks == ceil((total_blocks − data_start)/8/512)`. The primary copy
is used when valid; otherwise the secondary; both invalid → typed
`CorruptSuperblock`, mount refuses. The two copies are always written as two
journal entries in the same transaction.

## 3. Inodes (128 B each, in the inode table)

| Offset | Size | Field |
|---:|---:|---|
| 0 | 4 | `ino` — self check; must equal its table index |
| 4 | 4 | `generation` — bumped (saturating) whenever the slot is reused |
| 8 | 1 | `type`: 0 = free, 1 = file, 2 = directory |
| 9 | 3 | reserved, zero |
| 12 | 4 | `link_count` |
| 16 | 8 | `size` in bytes (directories: bytes of the dirent stream) |
| 24 | 4 | `ext_count` ≤ 10 |
| 28 | 4 | reserved, zero |
| 32 | 80 | 10 extents × { `start` u32 block, `blocks` u32 } (block = LBA) |
| 112 | 4 | `inode_crc32` over bytes 0..112 |
| 116 | 12 | reserved, zero |

Free inodes are all-zero (no CRC). Every extent must lie inside the data
region; extents of one inode are stored in ascending, non-adjacent order
(the allocator merges neighbours, so two extents of one inode never touch).
A file's blocks are its extents' coverage; `ceil(size/512) ≤ Σ extent.blocks`
(trailing bytes inside the last block are undefined after truncate-shrink).

Stale-handle protection: a D2 handle is `(ino, generation)`. Freeing an inode
bumps its generation; a handle whose generation disagrees with the table is
the typed `StaleHandle` refusal, never an alias onto a new occupant.

## 4. Directories

A directory is a file (type 2) whose content is a stream of 64-byte dirents:

| Offset | Size | Field |
|---:|---:|---|
| 0 | 4 | `ino` (0 = tombstone slot) |
| 4 | 4 | `generation` copied at link time |
| 8 | 1 | `type` (1 file, 2 dir) |
| 9 | 1 | `name_len` (1..=48) |
| 10 | 6 | reserved, zero |
| 16 | 48 | name bytes (length-delimited; no NUL, no `/`, no `.`/`..`) |

Limits in v1 (bounded, no_std): one directory holds at most 64 live entries
(4096 B of dirent stream — `DirFull` is typed, not silent); names ≤ 48 bytes;
paths ≤ 128 bytes with no `.`/`..` components (clients resolve those);
unlink/rename tombstone the slot in place (first-fit reuse); directory
content never compacts and directories cannot be removed in v1. Creating a
file with an existing name truncates it in place (the D3 CREATE semantics).

## 5. Journal and the commit point

The journal is a physical redo log over sector images. One transaction
(a single mutating filesystem operation — create, write-flush, rename,
truncate, unlink, mkdir) proceeds:

1. All new sector images (inode, bitmap, dirent block, data blocks,
   superblock copies) are built first; if the entry count would exceed the
   journal region (or the in-memory staging bound, `D2_TX_STAGE_SECTORS`
   = 24) the operation refuses — `NoSpace`/`TxTooLarge` — **before any
   write**.
2. **Intent**: each target sector is written as a journal entry (2 sectors:
   entry header + payload, see below), sequentially, no flush between them.
3. `flush()` — the intent is durable.
4. **Commit record** (1 sector) is written.
5. `flush()` — **the commit point**. When this flush returns, the
   transaction is committed: every later mount must replay it. Before it,
   the transaction is nothing (partial or torn intent entries are inert).
6. **Apply**: each payload is written to its target LBA.
7. `flush()` — the apply is durable.
8. **Checkpoint**: the commit record is invalidated (one zeroed sector
   write) and flushed. The journal head returns to `journal_start`.

Journal entry header sector (payload follows in the next sector):

| Offset | Size | Field |
|---:|---:|---|
| 0 | 8 | magic `VRD2JENT` |
| 8 | 8 | `tx_id` (mount-local, monotone from 1) |
| 16 | 8 | `entry_index` (0-based, dense) |
| 24 | 8 | `target_lba` |
| 32 | 4 | `data_crc32` over the 512-byte payload |
| 36 | 476 | reserved, zero |

Commit record sector:

| Offset | Size | Field |
|---:|---:|---|
| 0 | 8 | magic `VRD2JCMT` |
| 8 | 8 | `tx_id` |
| 16 | 8 | `entry_count` |
| 24 | 4 | `entries_crc32` over the concatenated `target_lba` list |
| 28 | 484 | reserved, zero |

### Recovery

At mount, after superblock selection: the journal is scanned for a commit
record whose `entries_crc32` matches the entry chain with the same `tx_id`
(dense indices from 0, each entry's own CRC valid). If a fully valid
committed chain exists, it is replayed (payloads written to targets, flush,
commit record invalidated, flush — idempotent). If the commit record is
absent, torn, or fails CRC, the transaction never happened; leftover intent
entries are dead (no commit record names them) and are simply overwritten by
the next transaction. A commit record that is valid but whose entry chain
contains a CRC-invalid entry is **post-commit device corruption** (the device
violated the flush contract): mount fails closed with `CorruptJournal`,
never partially replays.

Crash windows (all tested by host fault injection):
- crash before step 5's flush → pre-transaction state;
- crash after step 5, during apply/checkpoint → the committed transaction is
  replayed exactly once → post-transaction state.

Durability claim boundary: the contract holds exactly as long as the device
honours flush as a write-ordering + durability barrier (virtio-blk FLUSH on
QEMU raw files = host `fdatasync`). A flush that lies is outside the model
and is detected only as post-commit corruption above. Clean shutdown is NOT
assumed anywhere: every mount expects a possible replay.

## 6. Consistency scan at mount

After recovery the mount walks every used inode and fails closed
(`CorruptMetadata`) unless: `ino` matches its slot; extents lie inside the
data region; extents are pairwise disjoint **across all inodes** (overlap
detection); `ceil(size/512) ≤ Σ blocks`; the bitmap is exactly the set
union of all extents (no leaks, no double allocation); the root inode exists
and is a directory; every directory stream parses with unique live names.

## 7. BlockStore trait and handles

```rust,ignore
pub trait BlockStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<(), D2Error>;
    fn write_block(&mut self, lba: u64, data: &[u8; 512]) -> Result<(), D2Error>;
    fn flush(&mut self) -> Result<(), D2Error>;
    fn capacity_blocks(&self) -> u64;
}
```

The vfs server implements this over the D3 provider ops (tagged reads,
chunked writes, `FLUSH_DEV`). Host tests run it over an in-memory sector
array with fault injection at every write/flush ordinal. Handles are
bounded (32), validated by generation, and closed individually; a backend
instance belongs to exactly one server thread (single-requester, matching
the D3 discipline).

## 8. mkfs

`tools/build_d2_disk.py` produces the deterministic empty image (fixed
default `fs_uuid`, zero-filled). `--size-mib`, `--seed`, and `--file
NAME=PATH` initial fixtures are supported. Every run prints the image
SHA-256 and per-file content SHA-256, matching the D1 tool's evidence
convention.
