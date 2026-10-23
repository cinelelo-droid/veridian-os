//! VFS transport backed by a fixed-layout D1 block image.
//!
//! The caller supplies the sector accessors, so this module remains `no_std`
//! and does not depend on a particular disk driver. Sector zero contains the
//! D1 superblock and up to [`D1_MAX_ENTRIES`] flat, regular-file entries.
//! Reads are bounded streams over the declared extents; mutations are
//! table-level ops — create, delete, grow-append, rename/rename-over, and
//! the truncate-to-length in-place rewrite — each persisted through the
//! writer before the mounted table commits (fail-closed).

use crate::error::{VfsError, VfsResult};
use crate::ipc::{
    AcknowledgeHandleClaimRequest, AcknowledgeHandleClaimResponse, AcknowledgeHandleMoveRequest,
    AcknowledgeHandleMoveResponse, CancelHandleRequest, CancelHandleResponse, ClaimHandleRequest,
    ClaimHandleResponse, CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest,
    MkdirResponse, ObserveHandleMoveRequest, ObserveHandleMoveResponse, OfferHandleRequest,
    OfferHandleResponse, OpenRequest, OpenResponse, ReadDirRequest, ReadDirResponse, ReadRequest,
    ReadResponse, RenameRequest, RenameResponse, RmdirRequest, RmdirResponse, SeekRequest,
    SeekResponse, StatRequest, StatResponse, UnlinkRequest, UnlinkResponse, VfsDirEntry, VfsOpcode,
    VfsReplyHeader, WriteRequest, WriteResponse, VFS_DIRENT_NAME_MAX,
};
use crate::mock_transport::VfsTransport;
use crate::types::{FileMode, FileStat, FileType, ProcessId, SeekWhence, VfsHandle};

/// Size of every sector in a D1 filesystem image.
pub const D1_SECTOR_SIZE: usize = 512;
/// Maximum number of files represented by the D1 superblock.
pub const D1_MAX_ENTRIES: usize = 6;
/// Maximum number of simultaneously open D1 files.
pub const D1_MAX_OPEN_HANDLES: usize = 16;

const D1_MAGIC: &[u8; 8] = b"VRD1FS\0\0";
const D1_NAME_LEN: usize = 64;
const D1_ENTRY_SIZE: usize = 80;
const D1_ENTRIES_OFFSET: usize = 16;
/// Superblock offset of the extension `total_sectors` field: the u64 at
/// `D1_ENTRIES_OFFSET + D1_MAX_ENTRIES * D1_ENTRY_SIZE` (496) records the
/// device extent the image was formatted for, so `df`-class probes can
/// report capacity/free-tail honestly instead of fabricating a bound.
/// Pre-extension images carry 0 here (the field sits inside the mount
/// probe's zero-checked tail) — 0 means "capacity unknown", never 0
/// sectors. Bytes 504..512 stay reserved and zero-checked.
const D1_TOTAL_SECTORS_OFFSET: usize = D1_ENTRIES_OFFSET + D1_MAX_ENTRIES * D1_ENTRY_SIZE;
const D1_RESERVED_TAIL_OFFSET: usize = D1_TOTAL_SECTORS_OFFSET + 8;

#[derive(Clone, Copy)]
struct D1Entry {
    name: [u8; D1_NAME_LEN],
    name_len: u8,
    lba_start: u64,
    byte_len: u64,
    /// ADR-0008: superblock mask bit i — write-in-place is permitted on
    /// this entry (fixed length, no metadata changes). Unmasked entries
    /// reject every write fail-closed.
    writable: bool,
}

const EMPTY_ENTRY: D1Entry = D1Entry {
    name: [0; D1_NAME_LEN],
    name_len: 0,
    lba_start: 0,
    byte_len: 0,
    writable: false,
};

#[derive(Clone, Copy)]
struct OpenFile {
    handle: VfsHandle,
    owner: ProcessId,
    entry: u8,
    offset: u64,
}

/// A `no_std`, mask-governed [`VfsTransport`] over caller-provided sector
/// accessors (ADR-0008, PLAN-PHASE9 9.4; ADR-0009, PLAN-PHASE10 10.5).
///
/// The reader fills a range of whole 512-byte sectors from a starting LBA
/// (`out.len() == count * D1_SECTOR_SIZE` is the closure contract); the
/// writer stores whole 512-byte sectors from an LBA (`data.len()` is a
/// nonzero multiple of `D1_SECTOR_SIZE`). Construction reads and validates
/// sector zero immediately. Entries whose superblock mask bit (offset 12)
/// is set accept bounded write-in-place (fixed length); everything else
/// stays read-only by construction. Reads batch up to
/// [`D3_MAX_STREAM_SECTORS`] sectors per accessor call; writes take the
/// read-modify-write path only at the span's boundary sectors and stream
/// every full interior sector directly (ADR-0009 §2).
pub const D3_MAX_STREAM_SECTORS: usize = 4;

/// Bound on a created entry's declared fixed length — the value the D3
/// wire contract carries as `D3_VFS_CREATE_MAX_BYTES`: a created file's
/// whole extent always fits the write-stream stage geometry (and one
/// streaming batch), so create→write never needs a multi-commit span.
pub const D1_CREATE_MAX_BYTES: u64 = (D3_MAX_STREAM_SECTORS * D1_SECTOR_SIZE) as u64;

pub struct BlockVfsTransport<F, G>
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    read_sectors: F,
    write_sectors: G,
    entries: [D1Entry; D1_MAX_ENTRIES],
    entry_count: usize,
    handles: [Option<OpenFile>; D1_MAX_OPEN_HANDLES],
    next_handle: u64,
    /// The superblock's recorded device extent in sectors (the
    /// extension field at [`D1_TOTAL_SECTORS_OFFSET`]); 0 on a
    /// pre-extension image — bounds checks treat 0 as "unrecorded",
    /// never as a zero-capacity volume.
    total_sectors: u64,
}

impl<F, G> BlockVfsTransport<F, G>
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    /// Read and validate the D1/D2 superblock, retaining both sector
    /// accessors. The reserved u32 at offset 12 is the ADR-0008 writable
    /// mask (bit i = entry i writable); a D1 image (mask 0) mounts fully
    /// read-only, byte-compatible with the previous contract.
    pub fn new(mut read_sectors: F, write_sectors: G) -> VfsResult<Self> {
        let mut sector = [0u8; D1_SECTOR_SIZE];
        read_sectors(0, 1, &mut sector)?;

        if &sector[0..8] != D1_MAGIC {
            return Err(VfsError::InvalidInput);
        }
        let writable_mask = u32::from_le_bytes(sector[12..16].try_into().unwrap());
        let entry_count = u32::from_le_bytes(sector[8..12].try_into().unwrap()) as usize;
        if entry_count > D1_MAX_ENTRIES {
            return Err(VfsError::InvalidInput);
        }

        let mut entries = [EMPTY_ENTRY; D1_MAX_ENTRIES];
        for index in 0..entry_count {
            let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
            let raw_name = &sector[base..base + D1_NAME_LEN];
            let name_len = raw_name.iter().position(|&byte| byte == 0).unwrap_or(D1_NAME_LEN);
            if name_len == 0
                || raw_name[..name_len]
                    .iter()
                    .any(|&byte| !byte.is_ascii() || byte == b'/')
                || raw_name[name_len..].iter().any(|&byte| byte != 0)
            {
                return Err(VfsError::InvalidInput);
            }
            if entries[..index]
                .iter()
                .any(|entry| entry.name_len as usize == name_len && entry.name[..name_len] == raw_name[..name_len])
            {
                return Err(VfsError::InvalidInput);
            }

            let lba_start = u64::from_le_bytes(
                sector[base + D1_NAME_LEN..base + D1_NAME_LEN + 8]
                    .try_into()
                    .unwrap(),
            );
            let byte_len = u64::from_le_bytes(
                sector[base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE]
                    .try_into()
                    .unwrap(),
            );
            let sector_count = byte_len
                .checked_add((D1_SECTOR_SIZE - 1) as u64)
                .ok_or(VfsError::InvalidInput)?
                / D1_SECTOR_SIZE as u64;
            let lba_end = lba_start
                .checked_add(sector_count)
                .ok_or(VfsError::InvalidInput)?;
            if lba_start == 0 {
                return Err(VfsError::InvalidInput);
            }
            for previous in &entries[..index] {
                let previous_sectors = previous
                    .byte_len
                    .checked_add((D1_SECTOR_SIZE - 1) as u64)
                    .ok_or(VfsError::InvalidInput)?
                    / D1_SECTOR_SIZE as u64;
                let previous_end = previous
                    .lba_start
                    .checked_add(previous_sectors)
                    .ok_or(VfsError::InvalidInput)?;
                if sector_count != 0
                    && previous_sectors != 0
                    && lba_start < previous_end
                    && previous.lba_start < lba_end
                {
                    return Err(VfsError::InvalidInput);
                }
            }

            entries[index].name.copy_from_slice(raw_name);
            entries[index].name_len = name_len as u8;
            entries[index].lba_start = lba_start;
            entries[index].byte_len = byte_len;
            // Bits beyond entry_count are structurally unreachable (only
            // real entries are ever addressed) — no masking needed.
            entries[index].writable = (writable_mask >> index) & 1 == 1;
        }
        let unused_offset = D1_ENTRIES_OFFSET + entry_count * D1_ENTRY_SIZE;
        // Unused entry slots stay zero-checked; the extension
        // `total_sectors` field at D1_TOTAL_SECTORS_OFFSET is parsed, and
        // the 8-byte reserved tail after it keeps the zero discipline.
        if sector[unused_offset..D1_TOTAL_SECTORS_OFFSET]
            .iter()
            .any(|&byte| byte != 0)
        {
            return Err(VfsError::InvalidInput);
        }
        let total_sectors = u64::from_le_bytes(
            sector[D1_TOTAL_SECTORS_OFFSET..D1_RESERVED_TAIL_OFFSET]
                .try_into()
                .unwrap(),
        );
        if sector[D1_RESERVED_TAIL_OFFSET..]
            .iter()
            .any(|&byte| byte != 0)
        {
            return Err(VfsError::InvalidInput);
        }

        Ok(Self {
            read_sectors,
            write_sectors,
            entries,
            entry_count,
            handles: [None; D1_MAX_OPEN_HANDLES],
            next_handle: 1,
            total_sectors,
        })
    }

    /// Directory enumeration (the D3_VFS_LIST wire op's backend): `emit`
    /// fires once per mounted entry in superblock order as
    /// `(name, byte_len)`. A pure probe — no handle is minted and open
    /// state is untouched. Returns the live entry count.
    pub fn for_each_entry(&self, mut emit: impl FnMut(&[u8], u64)) -> usize {
        for entry in &self.entries[..self.entry_count] {
            emit(&entry.name[..entry.name_len as usize], entry.byte_len);
        }
        self.entry_count
    }

    /// Name → `(byte_len, writable)` for the D3_VFS_STAT wire op: a pure
    /// directory probe — no handle is minted, so a stat can never
    /// exhaust the handle table or perturb open state. `None` = the
    /// name is not in the mount (the wire's clean error). A single
    /// leading '/' is stripped, matching `send_open`'s normalization.
    pub fn stat_name(&self, name: &[u8]) -> Option<(u64, bool)> {
        self.stat_name_full(name)
            .map(|(byte_len, writable, _)| (byte_len, writable))
    }

    /// [`Self::stat_name`] plus the entry's live open-handle count — the
    /// D3_VFS_STAT reply's word5 — as `(byte_len, writable,
    /// open_handles)`.
    pub fn stat_name_full(&self, name: &[u8]) -> Option<(u64, bool, u64)> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty() || name.len() > D1_NAME_LEN {
            return None;
        }
        let index = self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
            })?;
        let entry = self.entries[index];
        Some((entry.byte_len, entry.writable, self.open_handles_on(index)))
    }

    /// Live open-handle count on entry `index` — stat's `open_handles`
    /// field and the volume probe both read it.
    fn open_handles_on(&self, index: usize) -> u64 {
        self.handles
            .iter()
            .flatten()
            .filter(|open| open.entry as usize == index)
            .count() as u64
    }

    /// Volume metadata for the `D3_VFS_VSTAT` wire op (`df`/`vfsfree`):
    /// `(entry_count, tail_lba, file_bytes, total_sectors, open_handles)`.
    /// `tail_lba` is [`Self::next_free_lba`]'s allocation high-water —
    /// `tail_lba * 512` bytes of device tail are claimed, and because
    /// the layout carries no free-space map, delete-abandoned extents
    /// stay inside it (an honest "allocated" bound, never a fabricated
    /// free-space map). `total_sectors` is the superblock's recorded
    /// device extent verbatim — 0 means the field was absent
    /// (a pre-extension image), which callers render as unknown
    /// capacity rather than a fake zero.
    pub fn volume_stat(&self) -> (u64, u64, u64, u64, u64) {
        let tail = self.next_free_lba().unwrap_or(0);
        let file_bytes: u64 = self.entries[..self.entry_count]
            .iter()
            .map(|entry| entry.byte_len)
            .sum();
        let open = self.handles.iter().flatten().count() as u64;
        (
            self.entry_count as u64,
            tail,
            file_bytes,
            self.total_sectors,
            open,
        )
    }

    /// The lowest unallocated LBA at the table's tail — the maximum
    /// extent end across the mounted entries. The fixed layout carries
    /// no free-space map, so delete-abandoned interior extents are not
    /// reused: allocation is monotone (never below 1 — LBA 0 is the
    /// superblock).
    fn next_free_lba(&self) -> VfsResult<u64> {
        let mut next = 1u64;
        for entry in &self.entries[..self.entry_count] {
            let sectors = entry
                .byte_len
                .checked_add((D1_SECTOR_SIZE - 1) as u64)
                .ok_or(VfsError::InvalidInput)?
                / D1_SECTOR_SIZE as u64;
            let end = entry
                .lba_start
                .checked_add(sectors)
                .ok_or(VfsError::InvalidInput)?;
            next = core::cmp::max(next, end);
        }
        Ok(next)
    }

    /// Persist a CANDIDATE directory table: serialize it into a fresh
    /// superblock sector image and write it through the writer at
    /// LBA 0. Callers pass the candidate and only commit it to `self`
    /// on `Ok`, so a failed device write leaves the mounted table and
    /// the on-disk superblock in agreement (fail-closed). The writable
    /// mask re-derives from each entry's flag at its candidate index —
    /// compaction moves a surviving entry's bit with it — and the
    /// zero-filled tail preserves the mount probe's unused-region
    /// invariant.
    fn persist_entries(
        &mut self,
        entries: &[D1Entry; D1_MAX_ENTRIES],
        entry_count: usize,
    ) -> VfsResult<()> {
        if entry_count > D1_MAX_ENTRIES {
            return Err(VfsError::InvalidInput);
        }
        let mut sector = [0u8; D1_SECTOR_SIZE];
        sector[0..8].copy_from_slice(D1_MAGIC);
        sector[8..12].copy_from_slice(&(entry_count as u32).to_le_bytes());
        let mut writable_mask = 0u32;
        for (index, entry) in entries[..entry_count].iter().enumerate() {
            let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
            sector[base..base + entry.name_len as usize]
                .copy_from_slice(&entry.name[..entry.name_len as usize]);
            sector[base + D1_NAME_LEN..base + D1_NAME_LEN + 8]
                .copy_from_slice(&entry.lba_start.to_le_bytes());
            sector[base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE]
                .copy_from_slice(&entry.byte_len.to_le_bytes());
            if entry.writable {
                writable_mask |= 1 << index;
            }
        }
        sector[12..16].copy_from_slice(&writable_mask.to_le_bytes());
        // The extension field rides every rebuild — a persist that
        // dropped it would silently shrink the recorded device extent.
        sector[D1_TOTAL_SECTORS_OFFSET..D1_RESERVED_TAIL_OFFSET]
            .copy_from_slice(&self.total_sectors.to_le_bytes());
        (self.write_sectors)(0, &sector)
    }

    /// The `D3_VFS_CREATE` wire op's backend: mint a fresh entry named
    /// `name` — declared fixed length `byte_len`, allocated at the next
    /// free tail LBA ([`Self::next_free_lba`]), writable by
    /// construction (create implies write intent; the entry's mask bit
    /// lands set in the persisted superblock). The minted extent is
    /// zero-filled through the writer before the rebuilt superblock
    /// persists, then the candidate table commits to memory — a failure
    /// at either device step leaves the mounted table untouched and the
    /// on-disk superblock uncommitted or unchanged (fail-closed).
    /// Rejections: an empty, over-long, non-ASCII, or '/'-carrying name
    /// (`InvalidInput`), `byte_len` 0 (`InvalidInput`) or past
    /// [`D1_CREATE_MAX_BYTES`] (`FileTooLarge`), a name already present
    /// (`AlreadyExists`), a full table (`NoSpace`). Mints no handle —
    /// the created file opens through the usual `send_open` path.
    pub fn create_entry(&mut self, name: &[u8], byte_len: u64) -> VfsResult<()> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty()
            || name.len() > D1_NAME_LEN
            || name.iter().any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        if byte_len == 0 {
            return Err(VfsError::InvalidInput);
        }
        if byte_len > D1_CREATE_MAX_BYTES {
            return Err(VfsError::FileTooLarge);
        }
        if self.entry_count >= D1_MAX_ENTRIES {
            return Err(VfsError::NoSpace);
        }
        if self.entries[..self.entry_count].iter().any(|entry| {
            entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
        }) {
            return Err(VfsError::AlreadyExists);
        }
        let lba_start = self.next_free_lba()?;
        let sector_count = byte_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        // Zero-fill the minted extent before the directory commits —
        // a fresh file can never surface an abandoned extent's stale
        // bytes. The span is free space by construction, so a failed
        // zeroing only ever scorches unallocated sectors. Batches stay
        // under the provider stage's whole-chunk coverage: a chunk is
        // only staged when `off + 48 <= 2048`, so a 2048-byte write
        // leaves its tail [2016, 2048) unstaged — stale bytes would
        // land on a 4-sector extent. Three sectors (1536 B) always fit.
        const ZERO_BATCH_SECTORS: u64 = 3;
        let zeroed = [0u8; ZERO_BATCH_SECTORS as usize * D1_SECTOR_SIZE];
        let mut filled = 0u64;
        while filled < sector_count {
            let batch = core::cmp::min(ZERO_BATCH_SECTORS, sector_count - filled);
            (self.write_sectors)(
                lba_start + filled,
                &zeroed[..batch as usize * D1_SECTOR_SIZE],
            )?;
            filled += batch;
        }
        let mut candidate = self.entries;
        let slot = self.entry_count;
        candidate[slot].name[..name.len()].copy_from_slice(name);
        candidate[slot].name_len = name.len() as u8;
        candidate[slot].lba_start = lba_start;
        candidate[slot].byte_len = byte_len;
        candidate[slot].writable = true;
        self.persist_entries(&candidate, slot + 1)?;
        self.entries = candidate;
        self.entry_count = slot + 1;
        Ok(())
    }

    /// The `D3_VFS_DELETE` wire op's backend: remove the entry named
    /// `name`. The directory table compacts in superblock order (the
    /// mount probe rejects interior holes), the writable mask
    /// re-derives inside the rebuilt superblock, and the candidate
    /// persists through the writer BEFORE the live table commits — a
    /// failed device write leaves both sides untouched. A live handle
    /// on the victim refuses (`Busy` — it would alias a shifted
    /// entry); handles on later entries re-index with the compaction,
    /// so a delete never orphans a surviving open. The victim's extent
    /// is abandoned — the layout carries no free-space map and tail
    /// allocation never needs it. Returns the removed entry's
    /// `(byte_len, writable)` for the wire's tagged reply. Mints and
    /// consumes no handle.
    pub fn delete_entry(&mut self, name: &[u8]) -> VfsResult<(u64, bool)> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty() || name.len() > D1_NAME_LEN {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        if self
            .handles
            .iter()
            .flatten()
            .any(|open| open.entry as usize == index)
        {
            return Err(VfsError::Busy);
        }
        let victim = self.entries[index];
        let mut candidate = self.entries;
        for slot in index..self.entry_count - 1 {
            candidate[slot] = candidate[slot + 1];
        }
        candidate[self.entry_count - 1] = EMPTY_ENTRY;
        self.persist_entries(&candidate, self.entry_count - 1)?;
        // The device accepted — commit the table and re-index handles
        // past the removed slot (the entries moved down).
        self.entries = candidate;
        self.entry_count -= 1;
        for open in self.handles.iter_mut().flatten() {
            if open.entry as usize > index {
                open.entry -= 1;
            }
        }
        Ok((victim.byte_len, victim.writable))
    }

    /// The `D3_VFS_APPEND` wire op's backend: grow the entry named
    /// `name` by `payload.len()` and land the payload at the old end —
    /// VRD1FS has no handle-level length mutation (the `send_write`
    /// `byte_len` ceiling stays byte-exact), so append is an explicit
    /// table mutation in the [`Self::create_entry`]/[`Self::delete_entry`]
    /// family. Ordering mirrors create: the payload lands in the grown
    /// span FIRST (RMW at the shared head sector, whole-sector writes
    /// interior — [`Self::write_span`]), then the candidate superblock
    /// persists through the writer, then the live table commits — a
    /// device failure leaves stray bytes in unclaimed space and the
    /// mounted table untouched, fail-closed. Live handles are
    /// unaffected: read/write re-resolve `entries[open.entry]` per op,
    /// so a handle open across the append simply observes the grown
    /// `byte_len` (the POSIX append visibility rule).
    ///
    /// Grow constraints — every refusal lands before any sector moves:
    /// the name must resolve (`NotFound`), the entry must be writable
    /// (`ReadOnly`), `byte_len + payload.len()` must stay within
    /// [`D1_CREATE_MAX_BYTES`] so every file keeps fitting one bounded
    /// read stream (`FileTooLarge`; an empty payload is a no-op
    /// success), the grown extent must not intersect another live
    /// entry's extent — monotone tail allocation means only the
    /// tail-most entry, or one growing into a delete-abandoned gap,
    /// can grow (`NoSpace`) — and when the superblock records a
    /// nonzero `total_sectors` the grown extent must fit inside it
    /// (`NoSpace`). Mints and consumes no handle. Returns the grown
    /// `byte_len` for the wire's tagged reply.
    pub fn append_entry(&mut self, name: &[u8], payload: &[u8]) -> VfsResult<u64> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty()
            || name.len() > D1_NAME_LEN
            || name.iter().any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        let entry = self.entries[index];
        if !entry.writable {
            return Err(VfsError::ReadOnly);
        }
        let add = payload.len() as u64;
        let new_len = entry
            .byte_len
            .checked_add(add)
            .ok_or(VfsError::FileTooLarge)?;
        if new_len > D1_CREATE_MAX_BYTES {
            return Err(VfsError::FileTooLarge);
        }
        if add == 0 {
            // A zero-length append is a metadata no-op: the size check
            // above already passed, nothing moves on the device.
            return Ok(entry.byte_len);
        }
        // The grown extent must not intersect another live entry's
        // extent (the mount-probe invariant carried forward), and must
        // fit inside a recorded device extent when the superblock
        // carries one.
        let new_sectors = new_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        let new_end = entry
            .lba_start
            .checked_add(new_sectors)
            .ok_or(VfsError::InvalidInput)?;
        for (other_index, other) in self.entries[..self.entry_count].iter().enumerate() {
            if other_index == index {
                continue;
            }
            let other_sectors = other
                .byte_len
                .checked_add((D1_SECTOR_SIZE - 1) as u64)
                .ok_or(VfsError::InvalidInput)?
                / D1_SECTOR_SIZE as u64;
            let other_end = other
                .lba_start
                .checked_add(other_sectors)
                .ok_or(VfsError::InvalidInput)?;
            if entry.lba_start < other_end && other.lba_start < new_end {
                return Err(VfsError::NoSpace);
            }
        }
        if self.total_sectors != 0 && new_end > self.total_sectors {
            return Err(VfsError::NoSpace);
        }
        // Land the payload in the grown span BEFORE the table commits —
        // a failed device write leaves the superblock and the mounted
        // table in agreement, and stray bytes only ever scorch
        // unclaimed space (or the entry's own post-`byte_len` slack,
        // which reads can never reach).
        self.write_span(entry.lba_start, entry.byte_len, payload)?;
        let mut candidate = self.entries;
        candidate[index].byte_len = new_len;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        Ok(new_len)
    }

    /// The `D3_VFS_RENAME` wire op's backend: rename the entry named
    /// `old_name` to `new_name` — a pure metadata mutation. VRD1FS
    /// carries the name inline in the superblock's 80-byte entry, so a
    /// rename rewrites that field in the candidate table and persists
    /// it through the writer BEFORE the live table commits (the
    /// [`Self::create_entry`]/[`Self::delete_entry`]/[`Self::append_entry`]
    /// ordering): a failed device write leaves the mounted table and
    /// the on-disk superblock in agreement, fail-closed. Nothing else
    /// moves — the extent keeps its `lba_start`/`byte_len`, the
    /// writable-mask bit rides the entry's flag inside the rebuilt
    /// superblock, and live handles are unaffected: reads/writes
    /// re-resolve `entries[open.entry]` per op and the slot index never
    /// changes (the POSIX rename-over-open-file semantics — no busy
    /// gate, no re-indexing, no aliasing hazard like the compacting
    /// delete). Monotone tail allocation is untouched: no copy means
    /// no fresh tail extent and no abandoned source extent inside the
    /// high-water, which a client-side copy+delete could never claim.
    ///
    /// Rejections — all before any sector moves: either name empty,
    /// over-long, non-ASCII, or '/'-carrying (`InvalidInput`); the
    /// source not in the table (`NotFound`); the destination name
    /// already present (`AlreadyExists` — the flat layout's create
    /// uniqueness carried into rename, so `mv` can never silently
    /// clobber and a rename to the SAME name refuses here too: the
    /// destination resolves — to the source itself). The writable
    /// mask does not gate rename (it governs data writes, not table
    /// mutations — [`Self::delete_entry`] checks no mask bit either).
    /// Returns the renamed entry's `(byte_len, writable)` for the
    /// wire's tagged reply. Mints and consumes no handle.
    pub fn rename_entry(&mut self, old_name: &[u8], new_name: &[u8]) -> VfsResult<(u64, bool)> {
        self.rename_impl(old_name, new_name, false)
    }

    /// [`Self::rename_entry`] with the `D3_VFS_RENAME_REPLACE` flag:
    /// a destination name that already resolves is removed and the
    /// source renamed inside the SAME candidate table — ONE persisted
    /// superblock sector, so the pair mutation is atomic at the
    /// directory's write granularity (no delete+create window where a
    /// crash could strand the destination name while the source kept
    /// its old one). The removed entry's extent is abandoned — the
    /// layout carries no free-space map — and a live handle ON the
    /// destination refuses (`Busy`: it would alias a shifted entry,
    /// the [`Self::delete_entry`] gate); handles after the removed
    /// slot re-index with the compaction, and a handle on the renamed
    /// source keeps its (possibly shifted) slot. A self-rename under
    /// REPLACE is a no-op success (POSIX `mv f f`) rather than the
    /// plain rename's `AlreadyExists`. All other rejections are the
    /// plain rename's.
    pub fn rename_entry_over(
        &mut self,
        old_name: &[u8],
        new_name: &[u8],
    ) -> VfsResult<(u64, bool)> {
        self.rename_impl(old_name, new_name, true)
    }

    fn rename_impl(
        &mut self,
        old_name: &[u8],
        new_name: &[u8],
        replace: bool,
    ) -> VfsResult<(u64, bool)> {
        let old_name = old_name.strip_prefix(b"/").unwrap_or(old_name);
        let new_name = new_name.strip_prefix(b"/").unwrap_or(new_name);
        if new_name.is_empty()
            || new_name.len() > D1_NAME_LEN
            || new_name
                .iter()
                .any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        if old_name.is_empty() || old_name.len() > D1_NAME_LEN {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == old_name.len()
                    && entry.name[..old_name.len()] == *old_name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        let victim = self.entries[..self.entry_count].iter().position(|entry| {
            entry.name_len as usize == new_name.len()
                && entry.name[..new_name.len()] == *new_name
        });
        match victim {
            Some(v) if v == index => {
                // The destination resolves to the source itself: the
                // plain rename refuses (create uniqueness — mv can
                // never silently clobber), REPLACE no-ops it.
                if !replace {
                    return Err(VfsError::AlreadyExists);
                }
                let entry = self.entries[index];
                return Ok((entry.byte_len, entry.writable));
            }
            Some(_) if !replace => return Err(VfsError::AlreadyExists),
            Some(v) => {
                // Rename-over: a live handle on the victim refuses —
                // it would alias a shifted entry, the delete gate.
                if self
                    .handles
                    .iter()
                    .flatten()
                    .any(|open| open.entry as usize == v)
                {
                    return Err(VfsError::Busy);
                }
                // ONE candidate: rename the source AND compact the
                // victim away, then the single persisted sector makes
                // the pair atomic at the directory's write
                // granularity. The rename lands before the shift so
                // entries[v + 1..] (including the renamed source when
                // v < index) carry the new name into place.
                let mut candidate = self.entries;
                candidate[index].name = [0; D1_NAME_LEN];
                candidate[index].name[..new_name.len()].copy_from_slice(new_name);
                candidate[index].name_len = new_name.len() as u8;
                for slot in v..self.entry_count - 1 {
                    candidate[slot] = candidate[slot + 1];
                }
                candidate[self.entry_count - 1] = EMPTY_ENTRY;
                self.persist_entries(&candidate, self.entry_count - 1)?;
                self.entries = candidate;
                self.entry_count -= 1;
                for open in self.handles.iter_mut().flatten() {
                    if open.entry as usize > v {
                        open.entry -= 1;
                    }
                }
                let renamed = if v < index { index - 1 } else { index };
                let entry = self.entries[renamed];
                return Ok((entry.byte_len, entry.writable));
            }
            None => {}
        }
        let mut candidate = self.entries;
        candidate[index].name = [0; D1_NAME_LEN];
        candidate[index].name[..new_name.len()].copy_from_slice(new_name);
        candidate[index].name_len = new_name.len() as u8;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        let entry = self.entries[index];
        Ok((entry.byte_len, entry.writable))
    }

    /// The `D3_VFS_TRUNCATE` wire op's backend: an in-place REWRITE of
    /// the named entry — the truncate semantics the fixed layout
    /// documented as its overwrite gap. `byte_len` is a plain field
    /// of the 80-byte superblock entry, so it resizes through the same
    /// candidate-table mutation [`Self::append_entry`] grows by: a
    /// SHRINK claims no new space and frees nothing the layout can
    /// express — VRD1FS carries no free-space map, so the released
    /// tail sectors stay abandoned inside the allocation high-water
    /// exactly like a deleted extent (the `df` tail accounting stays
    /// honest about it). A GROW must satisfy the append constraints —
    /// the new extent must not intersect another live entry's extent
    /// and must fit inside a recorded device extent — and the newly
    /// claimed sectors are ZERO-FILLED before the table moves (the
    /// [`Self::create_entry`] discipline: a failed zeroing only ever
    /// scorches unclaimed space, and a crash after the persist can
    /// never surface abandoned-extent garbage inside the grown file).
    ///
    /// Ordering — shrink first, then the WRITE path: the candidate
    /// `byte_len` persists through the writer BEFORE the staged
    /// payload lands at file offset 0 through [`Self::write_span`].
    /// The documented crash window is the interval between the
    /// persist and the last payload sector: a shrunk file reads as
    /// the truncation of its own old content, a grown file reads as
    /// old prefix + zeros — bounded stale reads of the file's own
    /// former bytes, never another entry's bytes and never a torn
    /// length. A payload-write device failure after the persist
    /// reports the error honestly: `byte_len` stays committed and the
    /// content is partial — the same state a POSIX truncate+write
    /// leaves mid-flight.
    ///
    /// Rejections — all before any sector moves: name empty,
    /// over-long, non-ASCII, or '/'-carrying (`InvalidInput`); name
    /// not in the table (`NotFound`); writable-mask bit clear
    /// (`ReadOnly`); `payload.len()` past [`D1_CREATE_MAX_BYTES`]
    /// (`FileTooLarge`); a grow whose extent intersects a live
    /// neighbour or overruns a recorded `total_sectors` (`NoSpace`).
    /// An empty payload is a real truncate-to-empty (`byte_len` 0 —
    /// the mount probe tolerates it: zero sectors never intersect).
    /// Live handles are unaffected: they re-resolve
    /// `entries[open.entry]` per op, so a handle open across the
    /// rewrite observes the new `byte_len` — a parked offset past
    /// the new length reads EOF and writes refuse the ceiling (the
    /// POSIX truncate visibility rule). Mints and consumes no
    /// handle. Returns the entry's new `byte_len`.
    pub fn rewrite_entry(&mut self, name: &[u8], payload: &[u8]) -> VfsResult<u64> {
        let name = name.strip_prefix(b"/").unwrap_or(name);
        if name.is_empty()
            || name.len() > D1_NAME_LEN
            || name.iter().any(|&byte| !byte.is_ascii() || byte == b'/')
        {
            return Err(VfsError::InvalidInput);
        }
        let index = match self.entries[..self.entry_count]
            .iter()
            .position(|entry| {
                entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
            }) {
            Some(index) => index,
            None => return Err(VfsError::NotFound),
        };
        let entry = self.entries[index];
        if !entry.writable {
            return Err(VfsError::ReadOnly);
        }
        let new_len = payload.len() as u64;
        if new_len > D1_CREATE_MAX_BYTES {
            return Err(VfsError::FileTooLarge);
        }
        let old_sectors = entry
            .byte_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        let new_sectors = new_len
            .checked_add((D1_SECTOR_SIZE - 1) as u64)
            .ok_or(VfsError::InvalidInput)?
            / D1_SECTOR_SIZE as u64;
        if new_sectors > old_sectors {
            // The grow arm — append's feasibility gate carried to a
            // length-preserving rewrite: the grown extent must not
            // intersect another live entry's extent, and must fit a
            // recorded device extent when the superblock carries one.
            let new_end = entry
                .lba_start
                .checked_add(new_sectors)
                .ok_or(VfsError::InvalidInput)?;
            for (other_index, other) in self.entries[..self.entry_count].iter().enumerate() {
                if other_index == index {
                    continue;
                }
                let other_sectors = other
                    .byte_len
                    .checked_add((D1_SECTOR_SIZE - 1) as u64)
                    .ok_or(VfsError::InvalidInput)?
                    / D1_SECTOR_SIZE as u64;
                let other_end = other
                    .lba_start
                    .checked_add(other_sectors)
                    .ok_or(VfsError::InvalidInput)?;
                if entry.lba_start < other_end && other.lba_start < new_end {
                    return Err(VfsError::NoSpace);
                }
            }
            if self.total_sectors != 0 && new_end > self.total_sectors {
                return Err(VfsError::NoSpace);
            }
            // Zero-fill the newly claimed sectors BEFORE the directory
            // moves — create's ordering: a failed zeroing only ever
            // scorches unclaimed space, and a crash between the
            // persist and the payload write shows zeros, never
            // abandoned-extent bytes. Batches stay under the provider
            // stage's whole-chunk coverage (the create_entry bound).
            const ZERO_BATCH_SECTORS: u64 = 3;
            let zeroed = [0u8; ZERO_BATCH_SECTORS as usize * D1_SECTOR_SIZE];
            let mut filled = old_sectors;
            while filled < new_sectors {
                let batch = core::cmp::min(ZERO_BATCH_SECTORS, new_sectors - filled);
                (self.write_sectors)(
                    entry.lba_start + filled,
                    &zeroed[..batch as usize * D1_SECTOR_SIZE],
                )?;
                filled += batch;
            }
        }
        // Shrink first: the resized byte_len persists through the
        // writer BEFORE the payload lands — a failed device write
        // leaves the mounted table and the on-disk superblock in
        // agreement (the metadata leg is fail-closed).
        let mut candidate = self.entries;
        candidate[index].byte_len = new_len;
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        // ... then the WRITE path: the staged payload lands at offset
        // 0 inside the resized extent — boundary RMW + whole-sector
        // streaming, the send_write/append discipline.
        if !payload.is_empty() {
            self.write_span(entry.lba_start, 0, payload)?;
        }
        Ok(new_len)
    }

    /// The `D3_VFS_COMPACT` wire op's backend: reclaim the space the
    /// free-map-less layout abandons — delete's vacated extents,
    /// rename-over's victim extent, a rewrite-shrink's released tail
    /// sectors — by repacking every live extent contiguously from
    /// LBA 1 and dropping the allocation high-water to the packed
    /// end. This is the only reclaim the format can express honestly:
    /// there is no free-space map (the superblock's 8 reserved bytes
    /// could hold 64 sector bits — a 16 Ki-sector device would need a
    /// second map sector and a two-sector atomic commit the ordering
    /// cannot express, and every abandoning op would have to journal
    /// map+table together), so instead of tracking holes the table
    /// itself is moved so there are none. After the pass
    /// [`Self::next_free_lba`] recomputes the packed end: the
    /// reclaimed span rejoins the allocatable pool, `df`'s tail
    /// accounting reflects it, and a mint/grow's existing zero-fill
    /// discipline clears the stale bytes the reclaimed span still
    /// carries (they are unreachable by name until then — the same
    /// state abandoned extents already hold inside the high-water).
    ///
    /// Method — a two-phase move through the free tail as bounce
    /// space, with every PERSISTED superblock a self-consistent
    /// layout (the candidate-persist-first ordering carried to a
    /// multi-step op):
    ///   1. BOUNCE: copy each live extent into the unallocated span
    ///      `[old_tail, old_tail + live_sectors)`, packed in table
    ///      order. Every write lands in space the on-disk superblock
    ///      has never allocated, so the persisted table stays valid
    ///      for the whole phase — a crash or a device failure mid-copy
    ///      scorches only free sectors.
    ///   2. PERSIST the candidate with `lba_start` at each entry's
    ///      bounce position and commit it to the mounted table
    ///      immediately — device and memory now agree on the bounce
    ///      layout, a complete filesystem in its own right.
    ///   3. PACK: copy the contiguous bounce span
    ///      `[old_tail, old_tail + live_sectors)` down to `[1,
    ///      1 + live_sectors)` — writes land only on the OLD extents,
    ///      which are dead under the persisted bounce table; the live
    ///      bounce data is never touched (the spans are disjoint: the
    ///      packed end never exceeds the old high-water).
    ///   4. PERSIST the final candidate — `lba_start` rewrites to the
    ///      packed positions inside the same entry slots — and commit.
    /// A crash in any phase lands on a self-consistent superblock
    /// (old, bounce, or final); the only residual window is a torn
    /// sector-0 write itself, the single-sector atomicity every
    /// mutation already rests on. A device failure inside step 3/4
    /// reports the error honestly with device and mounted table both
    /// on the valid bounce layout — the op is re-runnable.
    ///
    /// Rejections — all before a sector moves: none while the packed
    /// end already equals the high-water (a no-op success reporting
    /// `(tail, 0)`), and `NoSpace` when the superblock records a
    /// device extent the bounce cannot fit inside (`old_tail +
    /// live_sectors > total_sectors` — live data has nowhere to
    /// park). A pre-extension image (`total_sectors == 0`) cannot
    /// pre-prove the bounce fits: the pass proceeds and lets the
    /// writer bound it — an overrun fails a copy inside the bounce
    /// phase before a live sector is ever touched, fail-closed.
    ///
    /// Live handles are unaffected: they re-resolve
    /// `entries[open.entry]` per op and the table slots never move —
    /// the [`Self::rename_entry`] semantics, only `lba_start` fields
    /// change. Mints and consumes no handle. Returns
    /// `(new_tail_lba, reclaimed_sectors)` — `reclaimed` is the drop
    /// in the allocation high-water the wire reply reports.
    pub fn compact_layout(&mut self) -> VfsResult<(u64, u64)> {
        let mut sectors = [0u64; D1_MAX_ENTRIES];
        let mut live_total = 0u64;
        for (index, entry) in self.entries[..self.entry_count].iter().enumerate() {
            let s = entry
                .byte_len
                .checked_add((D1_SECTOR_SIZE - 1) as u64)
                .ok_or(VfsError::InvalidInput)?
                / D1_SECTOR_SIZE as u64;
            sectors[index] = s;
            live_total = live_total.checked_add(s).ok_or(VfsError::InvalidInput)?;
        }
        let old_tail = self.next_free_lba()?;
        let new_tail = live_total.checked_add(1).ok_or(VfsError::InvalidInput)?;
        if new_tail >= old_tail {
            // Packed already (or an empty table): the high-water is
            // the packed end — nothing to reclaim, nothing to move.
            return Ok((old_tail, 0));
        }
        // The bounce span sits wholly inside the free tail: when the
        // superblock records the device extent it must fit inside it —
        // a refusal lands before a sector moves (`NoSpace`). A
        // pre-extension image lets the writer bound the span instead:
        // an overrun fails a bounce copy while only free sectors were
        // touched.
        let bounce_start = old_tail;
        if self.total_sectors != 0
            && bounce_start
                .checked_add(live_total)
                .ok_or(VfsError::InvalidInput)?
                > self.total_sectors
        {
            return Err(VfsError::NoSpace);
        }
        // Bounce phase: each live extent climbs into the free tail in
        // packed (table) order. Batches stay under the provider
        // stage's whole-chunk coverage — the create_entry bound
        // (three sectors, 1536 B).
        const COPY_BATCH_SECTORS: u64 = 3;
        let mut copy_buf = [0u8; COPY_BATCH_SECTORS as usize * D1_SECTOR_SIZE];
        let mut packed_off = 0u64;
        for index in 0..self.entry_count {
            let dst = bounce_start
                .checked_add(packed_off)
                .ok_or(VfsError::InvalidInput)?;
            let mut done = 0u64;
            while done < sectors[index] {
                let batch = core::cmp::min(COPY_BATCH_SECTORS, sectors[index] - done);
                (self.read_sectors)(
                    self.entries[index]
                        .lba_start
                        .checked_add(done)
                        .ok_or(VfsError::InvalidInput)?,
                    batch,
                    &mut copy_buf[..batch as usize * D1_SECTOR_SIZE],
                )?;
                (self.write_sectors)(
                    dst + done,
                    &copy_buf[..batch as usize * D1_SECTOR_SIZE],
                )?;
                done += batch;
            }
            packed_off += sectors[index];
        }
        // Bounce persist + commit: the mounted table and the device
        // superblock now agree on the bounce layout — a complete,
        // mountable filesystem already.
        let mut candidate = self.entries;
        let mut packed_off = 0u64;
        for index in 0..self.entry_count {
            candidate[index].lba_start = bounce_start
                .checked_add(packed_off)
                .ok_or(VfsError::InvalidInput)?;
            packed_off += sectors[index];
        }
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        // Pack phase: the contiguous bounce span drops onto the dead
        // old extents as ONE span — same order, same offsets, just
        // rebased from `bounce_start` to LBA 1.
        let mut done = 0u64;
        while done < live_total {
            let batch = core::cmp::min(COPY_BATCH_SECTORS, live_total - done);
            (self.read_sectors)(
                bounce_start + done,
                batch,
                &mut copy_buf[..batch as usize * D1_SECTOR_SIZE],
            )?;
            (self.write_sectors)(1 + done, &copy_buf[..batch as usize * D1_SECTOR_SIZE])?;
            done += batch;
        }
        // Final persist + commit: entry slots are stable; only the
        // lba_start fields re-point at the packed extents.
        let mut candidate = self.entries;
        let mut packed_off = 0u64;
        for index in 0..self.entry_count {
            candidate[index].lba_start = packed_off
                .checked_add(1)
                .ok_or(VfsError::InvalidInput)?;
            packed_off += sectors[index];
        }
        self.persist_entries(&candidate, self.entry_count)?;
        self.entries = candidate;
        Ok((new_tail, old_tail - new_tail))
    }

    fn handle_index(&self, handle: VfsHandle, owner: ProcessId) -> Option<usize> {
        self.handles.iter().position(|slot| {
            slot.is_some_and(|open| open.handle == handle && open.owner == owner)
        })
    }

    fn error_header(
        opcode: VfsOpcode,
        request_id: u64,
        pid: ProcessId,
        error: VfsError,
    ) -> VfsReplyHeader {
        VfsReplyHeader::err(opcode, request_id, pid, error)
    }

    /// ADR-0009 §2: the boundary-sector write path — read the whole sector,
    /// splice `src` at `[lo..lo+len)`, write the whole sector back (the
    /// ADR-0008 read-modify-write, now used only at span boundaries).
    fn splice_write_boundary(&mut self, lba: u64, lo: usize, src: &[u8]) -> VfsResult<()> {
        let mut sector = [0u8; D1_SECTOR_SIZE];
        (self.read_sectors)(lba, 1, &mut sector)?;
        sector[lo..lo + src.len()].copy_from_slice(src);
        (self.write_sectors)(lba, &sector)?;
        Ok(())
    }

    /// Device-level span write shared by `send_write` (handle-gated,
    /// in-place within the declared `byte_len`) and `append_entry`
    /// (table-gated grow): `source` lands at file offset `start` inside
    /// the extent at `lba_start`, boundary sectors take the
    /// read-modify-write path, and full interior sectors stream
    /// directly in batches of at most [`D3_MAX_STREAM_SECTORS`]
    /// (ADR-0009 §2). Callers own the bounds proof — this helper writes
    /// whatever the caller validated, never re-checks `byte_len`.
    fn write_span(&mut self, lba_start: u64, start: u64, source: &[u8]) -> VfsResult<()> {
        let end = start + source.len() as u64;
        let first_sector = start / D1_SECTOR_SIZE as u64;
        let last_sector = (end - 1) / D1_SECTOR_SIZE as u64;
        let head_within = (start % D1_SECTOR_SIZE as u64) as usize;
        let tail_full = end % D1_SECTOR_SIZE as u64 == 0;
        let lba_of = |sector_delta: u64| -> Option<u64> {
            lba_start.checked_add(sector_delta)
        };

        if first_sector == last_sector {
            let lba = lba_of(first_sector).ok_or(VfsError::IoError)?;
            if head_within == 0 && tail_full {
                // The span covers the sector exactly — direct write, no RMW.
                (self.write_sectors)(lba, &source[..D1_SECTOR_SIZE])?;
            } else {
                self.splice_write_boundary(lba, head_within, source)?;
            }
        } else {
            if head_within != 0 {
                let lba = lba_of(first_sector).ok_or(VfsError::IoError)?;
                let head_bytes = D1_SECTOR_SIZE - head_within;
                self.splice_write_boundary(lba, head_within, &source[..head_bytes])?;
            }
            let interior_first = if head_within == 0 {
                first_sector
            } else {
                first_sector + 1
            };
            let interior_last = if tail_full { last_sector } else { last_sector - 1 };
            let mut sector = interior_first;
            while sector <= interior_last {
                let batch_sectors = core::cmp::min(
                    D3_MAX_STREAM_SECTORS as u64,
                    interior_last - sector + 1,
                );
                let src_off = (sector * D1_SECTOR_SIZE as u64 - start) as usize;
                let lba = lba_of(sector).ok_or(VfsError::IoError)?;
                let src_end = src_off + batch_sectors as usize * D1_SECTOR_SIZE;
                (self.write_sectors)(lba, &source[src_off..src_end])?;
                sector += batch_sectors;
            }
            if !tail_full {
                let lba = lba_of(last_sector).ok_or(VfsError::IoError)?;
                let tail_off = (last_sector * D1_SECTOR_SIZE as u64 - start) as usize;
                self.splice_write_boundary(lba, 0, &source[tail_off..])?;
            }
        }
        Ok(())
    }

    fn unsupported_header(opcode: VfsOpcode, request_id: u64, pid: ProcessId) -> VfsReplyHeader {
        Self::error_header(opcode, request_id, pid, VfsError::Unsupported)
    }

    fn readonly_header(opcode: VfsOpcode, request_id: u64, pid: ProcessId) -> VfsReplyHeader {
        Self::error_header(opcode, request_id, pid, VfsError::ReadOnly)
    }
}

impl<F, G> VfsTransport for BlockVfsTransport<F, G>
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
        let fail = |error| OpenResponse {
            header: Self::error_header(
                VfsOpcode::Open,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            handle: VfsHandle::INVALID,
        };

        // ADR-0008: write-in-place only — create/truncate/append flag
        // bits stay format-level rejections. Mutation happens through
        // the named table ops (`create_entry`/`delete_entry`/
        // `append_entry`), never through open flags: a handle is a
        // bounded stream over the declared extent, so an APPEND open
        // has no honest offset to seed (the handle write ceiling stays
        // byte-exact at `byte_len`).
        if req.flags.is_create() || req.flags.is_truncate() || req.flags.is_append() {
            return fail(VfsError::ReadOnly);
        }
        if req.flags.is_directory() {
            return fail(VfsError::NotDirectory);
        }
        if req.path.validate().is_err() || !req.path.is_valid() {
            return fail(VfsError::InvalidPath);
        }

        let path_len = req.path.len as usize;
        if path_len > D1_NAME_LEN + 1 {
            return fail(VfsError::NotFound);
        }
        // PathRef explicitly names memory in the caller address space. This
        // transport runs in that address space and only dereferences after the
        // null, length, and integer-width checks above.
        let path = unsafe { core::slice::from_raw_parts(req.path.ptr as *const u8, path_len) };
        let name = path.strip_prefix(b"/").unwrap_or(path);
        if name.is_empty() || name.len() > D1_NAME_LEN {
            return fail(VfsError::NotFound);
        }
        let entry_index = match self.entries[..self.entry_count].iter().position(|entry| {
            entry.name_len as usize == name.len()
                && entry.name[..name.len()] == *name
        }) {
            Some(index) => index,
            None => return fail(VfsError::NotFound),
        };
        // ADR-0008: write intent is granted only by the entry's mask bit.
        if req.flags.can_write() && !self.entries[entry_index].writable {
            return fail(VfsError::ReadOnly);
        }
        let slot = match self.handles.iter().position(Option::is_none) {
            Some(slot) => slot,
            None => return fail(VfsError::TooManyOpenFiles),
        };
        let raw_handle = self.next_handle;
        self.next_handle = match self.next_handle.checked_add(1) {
            Some(next) => next,
            None => return fail(VfsError::InternalError),
        };
        let handle = VfsHandle::new(raw_handle);
        self.handles[slot] = Some(OpenFile {
            handle,
            owner: req.header.pid,
            entry: entry_index as u8,
            offset: 0,
        });

        OpenResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Open,
                req.header.request_id,
                req.header.pid,
                OpenResponse::payload_size(),
            ),
            handle,
        }
    }

    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
        let header = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => {
                self.handles[index] = None;
                VfsReplyHeader::ok(
                    VfsOpcode::Close,
                    req.header.request_id,
                    req.header.pid,
                    CloseResponse::payload_size(),
                )
            }
            None => Self::error_header(
                VfsOpcode::Close,
                req.header.request_id,
                req.header.pid,
                VfsError::BadHandle,
            ),
        };
        CloseResponse { header }
    }

    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
        let fail = |error| ReadResponse {
            header: Self::error_header(
                VfsOpcode::Read,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            bytes: 0,
        };
        if req.buf.validate().is_err() || !req.buf.is_valid() {
            return fail(VfsError::InvalidBuffer);
        }
        let handle_index = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => index,
            None => return fail(VfsError::BadHandle),
        };
        let open = self.handles[handle_index].unwrap();
        let entry = self.entries[open.entry as usize];
        let available = entry.byte_len.saturating_sub(open.offset);
        let count = core::cmp::min(available, u64::from(req.buf.len)) as usize;
        if count == 0 {
            return ReadResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::Read,
                    req.header.request_id,
                    req.header.pid,
                    ReadResponse::payload_size(),
                ),
                bytes: 0,
            };
        }

        let destination = unsafe {
            core::slice::from_raw_parts_mut(req.buf.ptr as *mut u8, count)
        };
        let mut copied = 0usize;
        // ADR-0009 §2: batch the request's sector span into accessor calls
        // of at most D3_MAX_STREAM_SECTORS whole sectors; the first batch
        // may start mid-sector (the copy trims at within_sector).
        let mut batch = [0u8; D3_MAX_STREAM_SECTORS * D1_SECTOR_SIZE];
        while copied < count {
            let file_offset = open.offset + copied as u64;
            let within_sector = (file_offset % D1_SECTOR_SIZE as u64) as usize;
            let sector_delta = file_offset / D1_SECTOR_SIZE as u64;
            let lba = match entry.lba_start.checked_add(sector_delta) {
                Some(lba) => lba,
                None => return fail(VfsError::IoError),
            };
            let remaining = (count - copied) as u64;
            let last_sector = (file_offset + remaining - 1) / D1_SECTOR_SIZE as u64;
            let span_sectors = last_sector - sector_delta + 1;
            let batch_sectors =
                core::cmp::min(D3_MAX_STREAM_SECTORS as u64, span_sectors) as usize;
            if let Err(error) = (self.read_sectors)(
                lba,
                batch_sectors as u64,
                &mut batch[..batch_sectors * D1_SECTOR_SIZE],
            ) {
                return fail(error);
            }
            let chunk = core::cmp::min(
                count - copied,
                batch_sectors * D1_SECTOR_SIZE - within_sector,
            );
            destination[copied..copied + chunk]
                .copy_from_slice(&batch[within_sector..within_sector + chunk]);
            copied += chunk;
        }
        self.handles[handle_index].as_mut().unwrap().offset += copied as u64;

        ReadResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Read,
                req.header.request_id,
                req.header.pid,
                ReadResponse::payload_size(),
            ),
            bytes: copied as u64,
        }
    }

    /// ADR-0008 write-in-place: the handle's entry must carry its mask bit,
    /// and the whole request must fit inside the entry's fixed length —
    /// writes beyond `byte_len` reject (`NoSpace`), they never truncate.
    /// ADR-0009 §2: only the span's boundary sectors are read, spliced, and
    /// written whole (read-modify-write); full interior sectors are written
    /// directly in batches of at most [`D3_MAX_STREAM_SECTORS`]. The
    /// directory sector (LBA 0) is never touched by construction
    /// (`lba_start != 0` is a mount invariant).
    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        let fail = |error| WriteResponse {
            header: Self::error_header(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            bytes: 0,
        };
        if req.buf.validate().is_err() || !req.buf.is_valid() {
            return fail(VfsError::InvalidBuffer);
        }
        let handle_index = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => index,
            None => return fail(VfsError::BadHandle),
        };
        let open = self.handles[handle_index].unwrap();
        let entry = self.entries[open.entry as usize];
        if !entry.writable {
            return fail(VfsError::ReadOnly);
        }
        let count = u64::from(req.buf.len);
        let end = match open.offset.checked_add(count) {
            Some(end) => end,
            None => return fail(VfsError::NoSpace),
        };
        if end > entry.byte_len {
            return fail(VfsError::NoSpace);
        }
        if count == 0 {
            return WriteResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::Write,
                    req.header.request_id,
                    req.header.pid,
                    WriteResponse::payload_size(),
                ),
                bytes: 0,
            };
        }

        let source = unsafe { core::slice::from_raw_parts(req.buf.ptr as *const u8, count as usize) };
        // ADR-0009 §2 streaming write: only the span's boundary sectors take
        // the read-modify-write path; every full sector goes out directly in
        // batches of at most D3_MAX_STREAM_SECTORS.
        if let Err(error) = self.write_span(entry.lba_start, open.offset, source) {
            return fail(error);
        }
        self.handles[handle_index].as_mut().unwrap().offset = end;

        WriteResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
                WriteResponse::payload_size(),
            ),
            bytes: count,
        }
    }

    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        let fail = |error, offset| SeekResponse {
            header: Self::error_header(
                VfsOpcode::Seek,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            offset,
        };
        let index = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => index,
            None => return fail(VfsError::BadHandle, 0),
        };
        let open = self.handles[index].unwrap();
        let entry = self.entries[open.entry as usize];
        let base = match req.whence {
            SeekWhence::Set => 0i128,
            SeekWhence::Cur => open.offset as i128,
            SeekWhence::End => entry.byte_len as i128,
        };
        let new_offset = base + req.offset as i128;
        if new_offset < 0 || new_offset > i64::MAX as i128 {
            return fail(VfsError::InvalidInput, open.offset.min(i64::MAX as u64) as i64);
        }
        self.handles[index].as_mut().unwrap().offset = new_offset as u64;
        SeekResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Seek,
                req.header.request_id,
                req.header.pid,
                SeekResponse::payload_size(),
            ),
            offset: new_offset as i64,
        }
    }

    fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
        let index = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => index,
            None => {
                return StatResponse {
                    header: Self::error_header(
                        VfsOpcode::Stat,
                        req.header.request_id,
                        req.header.pid,
                        VfsError::BadHandle,
                    ),
                    stat: FileStat::new(FileType::Unknown, 0, FileMode::empty(), 0),
                }
            }
        };
        let open = self.handles[index].unwrap();
        let entry = self.entries[open.entry as usize];
        StatResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Stat,
                req.header.request_id,
                req.header.pid,
                StatResponse::payload_size(),
            ),
            stat: FileStat::new(
                FileType::File,
                entry.byte_len,
                FileMode::new_regular(0o444),
                1,
            ),
        }
    }

    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        ReadDirResponse {
            header: Self::unsupported_header(
                VfsOpcode::ReadDir,
                req.header.request_id,
                req.header.pid,
            ),
            entry: VfsDirEntry {
                file_type: FileType::Unknown,
                name_len: 0,
                reserved: 0,
                size: 0,
                name: [0; VFS_DIRENT_NAME_MAX],
            },
            has_entry: 0,
            end_of_dir: 0,
            reserved: 0,
        }
    }

    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
        CreateResponse {
            header: Self::readonly_header(
                VfsOpcode::Create,
                req.header.request_id,
                req.header.pid,
            ),
            handle: VfsHandle::INVALID,
        }
    }

    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
        MkdirResponse {
            header: Self::readonly_header(
                VfsOpcode::Mkdir,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
        UnlinkResponse {
            header: Self::readonly_header(
                VfsOpcode::Unlink,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
        RmdirResponse {
            header: Self::readonly_header(
                VfsOpcode::Rmdir,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
        RenameResponse {
            header: Self::readonly_header(
                VfsOpcode::Rename,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
        OfferHandleResponse {
            header: Self::unsupported_header(
                VfsOpcode::OfferHandle,
                req.header.request_id,
                req.header.pid,
            ),
            delivery_id: 0,
        }
    }

    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
        ClaimHandleResponse {
            header: Self::unsupported_header(
                VfsOpcode::ClaimHandle,
                req.header.request_id,
                req.header.pid,
            ),
            handle: VfsHandle::INVALID,
            flags: 0,
            granted_rights: 0,
            mode: 0,
            reserved: [0; 6],
        }
    }

    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
        CancelHandleResponse {
            header: Self::unsupported_header(
                VfsOpcode::CancelHandle,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse {
        ObserveHandleMoveResponse {
            header: Self::unsupported_header(
                VfsOpcode::ObserveHandleMove,
                req.header.request_id,
                req.header.pid,
            ),
            delivery_id: req.delivery_id,
            source_handle: req.source_handle,
            status: 0,
            reserved0: 0,
            reserved1: 0,
        }
    }

    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse {
        AcknowledgeHandleMoveResponse {
            header: Self::unsupported_header(
                VfsOpcode::AcknowledgeHandleMove,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }

    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse {
        AcknowledgeHandleClaimResponse {
            header: Self::unsupported_header(
                VfsOpcode::AcknowledgeHandleClaim,
                req.header.request_id,
                req.header.pid,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::ipc::{VfsMessageHeader, VfsReplyHeader};
    use crate::types::{BufferRef, FileMode, OpenFlags, PathRef};
    use std::vec;
    use std::vec::Vec;

    const PID: ProcessId = ProcessId::new(7);

    fn image(files: &[(&[u8], u64, &[u8])]) -> Vec<[u8; D1_SECTOR_SIZE]> {
        let max_sector = files
            .iter()
            .map(|(_, lba, data)| *lba as usize + data.len().div_ceil(D1_SECTOR_SIZE))
            .max()
            .unwrap_or(0);
        let mut sectors = vec![[0u8; D1_SECTOR_SIZE]; core::cmp::max(1, max_sector)];
        sectors[0][0..8].copy_from_slice(D1_MAGIC);
        sectors[0][8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
        for (index, (name, lba, data)) in files.iter().enumerate() {
            let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
            sectors[0][base..base + name.len()].copy_from_slice(name);
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80]
                .copy_from_slice(&(data.len() as u64).to_le_bytes());
            for (offset, byte) in data.iter().copied().enumerate() {
                sectors[*lba as usize + offset / D1_SECTOR_SIZE][offset % D1_SECTOR_SIZE] = byte;
            }
        }
        sectors
    }

    fn transport(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> BlockVfsTransport<
        impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        impl FnMut(u64, &[u8]) -> VfsResult<()>,
    > {
        let read_sectors = sectors.clone();
        let write_sectors = sectors;
        BlockVfsTransport::new(
            move |lba, count, output| {
                assert_eq!(output.len(), count as usize * D1_SECTOR_SIZE);
                for index in 0..count as usize {
                    let source = read_sectors
                        .get(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(source);
                }
                Ok(())
            },
            move |lba, input| {
                assert!(input.len() % D1_SECTOR_SIZE == 0 && !input.is_empty());
                // The caller cannot name the store directly (FnMut closure);
                // a real driver's writer mutates its own backing. Tests that
                // need persisted writes use `store_transport` below.
                let _ = write_sectors.get(lba as usize).ok_or(VfsError::IoError)?;
                let _ = input;
                Ok(())
            },
        )
        .unwrap()
    }

    /// Transport whose WRITER persists into a shared store — the honest D2
    /// test backing: writes through the writer are visible to subsequent
    /// reads through the reader. Returns the store for direct inspection.
    fn writable_transport(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> (
        std::sync::Arc<std::sync::Mutex<Vec<[u8; D1_SECTOR_SIZE]>>>,
        BlockVfsTransport<
            impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
            impl FnMut(u64, &[u8]) -> VfsResult<()>,
        >,
    ) {
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let transport = BlockVfsTransport::new(
            move |lba, count, output| {
                assert_eq!(output.len(), count as usize * D1_SECTOR_SIZE);
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    let source = sectors
                        .get(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(source);
                }
                Ok(())
            },
            move |lba, input| {
                assert!(input.len() % D1_SECTOR_SIZE == 0 && !input.is_empty());
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    let target = sectors
                        .get_mut(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    target.copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        (store, transport)
    }

    fn open<F, G>(transport: &mut BlockVfsTransport<F, G>, path: &[u8]) -> OpenResponse
    where
        F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        G: FnMut(u64, &[u8]) -> VfsResult<()>,
    {
        transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        })
    }

    fn read<F, G>(
        transport: &mut BlockVfsTransport<F, G>,
        handle: VfsHandle,
        output: &mut [u8],
    ) -> ReadResponse
    where
        F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        G: FnMut(u64, &[u8]) -> VfsResult<()>,
    {
        transport.send_read(&ReadRequest {
            header: VfsMessageHeader::new(VfsOpcode::Read, 2, PID, ReadRequest::payload_size()),
            handle,
            buf: BufferRef::new(output.as_mut_ptr() as u64, output.len() as u32),
        })
    }

    fn error(header: VfsReplyHeader) -> Option<VfsError> {
        VfsError::from_result_code(header.result)
    }

    /// ADR-0008 test backing: patch the writable mask (offset 12) onto a
    /// built image so entry `bit` is writable.
    fn with_writable_mask(
        sectors: &mut Vec<[u8; D1_SECTOR_SIZE]>,
        mask: u32,
    ) -> Vec<[u8; D1_SECTOR_SIZE]> {
        sectors[0][12..16].copy_from_slice(&mask.to_le_bytes());
        core::mem::replace(sectors, Vec::new())
    }

    fn open_for<F, G>(
        transport: &mut BlockVfsTransport<F, G>,
        path: &[u8],
        flags: OpenFlags,
    ) -> OpenResponse
    where
        F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        G: FnMut(u64, &[u8]) -> VfsResult<()>,
    {
        transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags,
            mode: FileMode::empty(),
            _pad: [0; 2],
        })
    }

    fn write<F, G>(
        transport: &mut BlockVfsTransport<F, G>,
        handle: VfsHandle,
        data: &[u8],
    ) -> WriteResponse
    where
        F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        G: FnMut(u64, &[u8]) -> VfsResult<()>,
    {
        transport.send_write(&WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 3, PID, WriteRequest::payload_size()),
            handle,
            buf: BufferRef::new(data.as_ptr() as u64, data.len() as u32),
        })
    }

    #[test]
    fn write_rejects_unmasked_entry() {
        let sectors = image(&[(b"hello.txt", 1, b"read-only-content")]);
        // mask 0: everything read-only (D1 image byte-compatibility).
        let (_store, mut transport) = writable_transport(sectors);
        let response = open_for(&mut transport, b"hello.txt", OpenFlags::WRONLY);
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
    }

    #[test]
    fn write_rejects_unmasked_entry_even_via_read_handle() {
        let mut sectors = image(&[(b"hello.txt", 1, b"read-only-content")]);
        // Entry 0 masked OFF deliberately: mask bit 1 set (no entry 1).
        let sectors = with_writable_mask(&mut sectors, 0b10);
        let (_store, mut transport) = writable_transport(sectors);
        let opened = open_for(&mut transport, b"hello.txt", OpenFlags::RDONLY);
        assert!(opened.header.result.is_ok());
        let response = write(&mut transport, opened.handle, b"new-data");
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.bytes, 0);
    }

    #[test]
    fn write_persists_and_reads_back() {
        let mut sectors = image(&[(b"scratch.bin", 2, &[0u8; 512])]);
        let sectors = with_writable_mask(&mut sectors, 0b1);
        let (_store, mut transport) = writable_transport(sectors);
        let opened = open_for(&mut transport, b"scratch.bin", OpenFlags::WRONLY);
        assert!(opened.header.result.is_ok());

        let pattern = b"VERIDIAN-D2-WRITE-PATTERN-0 0123456789ABCDEF";
        let response = write(&mut transport, opened.handle, pattern);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, pattern.len() as u64);

        let reopened = open_for(&mut transport, b"scratch.bin", OpenFlags::RDONLY);
        assert!(reopened.header.result.is_ok());
        let mut output = [0u8; 44];
        let read = read(&mut transport, reopened.handle, &mut output);
        assert!(read.header.result.is_ok());
        assert_eq!(read.bytes, pattern.len() as u64);
        assert_eq!(&output[..pattern.len()], pattern);
    }

    #[test]
    fn write_beyond_fixed_length_rejects_no_space() {
        let mut sectors = image(&[(b"scratch.bin", 2, &[0u8; 512])]);
        let sectors = with_writable_mask(&mut sectors, 0b1);
        let (_store, mut transport) = writable_transport(sectors);
        let opened = open_for(&mut transport, b"scratch.bin", OpenFlags::WRONLY);
        assert!(opened.header.result.is_ok());

        // The full 512-byte sector fits; one byte more must reject whole.
        let full = [0xABu8; 512];
        let response = write(&mut transport, opened.handle, &full);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 512);

        let overflow = [0xCDu8; 8];
        let response = write(&mut transport, opened.handle, &overflow);
        assert_eq!(error(response.header), Some(VfsError::NoSpace));
        assert_eq!(response.bytes, 0);
    }

    #[test]
    fn write_spans_sector_boundaries_without_clobbering_neighbors() {
        // Two-sector entry: write [offset 500, 500+24) spans sectors 0 and 1.
        let mut sectors = image(&[(b"two.bin", 2, &[b'K'; 1024])]);
        let sectors = with_writable_mask(&mut sectors, 0b1);
        let (store, mut transport) = writable_transport(sectors);
        let opened = open_for(&mut transport, b"two.bin", OpenFlags::WRONLY);
        assert!(opened.header.result.is_ok());

        // Advance the WRITER handle's offset to 500 (offsets are per-handle):
        // consume 488 bytes on it, then a 32-byte write spans sectors 0/1.
        let mut scratch = [0u8; 488];
        let consumed = read(&mut transport, opened.handle, &mut scratch);
        assert_eq!(consumed.bytes, 488);

        let bridge = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
        let response = write(&mut transport, opened.handle, bridge);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 32);

        let guard = store.lock().unwrap();
        // The write ran at offset 488 and spans both sectors:
        // sector 0: [488..512) = bridge[0..24); [0..488) untouched.
        assert_eq!(&guard[2][488..512], &bridge[0..24]);
        assert_eq!(&guard[2][..488], &[b'K'; 488]);
        // sector 1: [0..8) = bridge[24..32); [8..512) untouched.
        assert_eq!(&guard[3][..8], &bridge[24..32]);
        assert_eq!(&guard[3][8..512], &[b'K'; 504]);
    }

    /// ADR-0009 §2: a transport whose accessors log every call —
    /// `("read", lba, sector_count)` / `("write", lba, sector_count)` —
    /// while persisting writes into the shared store. The mount's directory
    /// read (lba 0) is visible in the log; streaming assertions filter it.
    fn logging_transport(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> (
        std::sync::Arc<std::sync::Mutex<Vec<(&'static str, u64, u64)>>>,
        std::sync::Arc<std::sync::Mutex<Vec<[u8; D1_SECTOR_SIZE]>>>,
        BlockVfsTransport<
            impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
            impl FnMut(u64, &[u8]) -> VfsResult<()>,
        >,
    ) {
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let log: std::sync::Arc<std::sync::Mutex<Vec<(&'static str, u64, u64)>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let read_log = std::sync::Arc::clone(&log);
        let write_log = std::sync::Arc::clone(&log);
        let transport = BlockVfsTransport::new(
            move |lba, count, output| {
                assert_eq!(output.len(), count as usize * D1_SECTOR_SIZE);
                read_log.lock().unwrap().push(("read", lba, count));
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    let source = sectors
                        .get(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(source);
                }
                Ok(())
            },
            move |lba, input| {
                assert!(input.len() % D1_SECTOR_SIZE == 0 && !input.is_empty());
                write_log
                    .lock()
                    .unwrap()
                    .push(("write", lba, (input.len() / D1_SECTOR_SIZE) as u64));
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    let target = sectors
                        .get_mut(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    target.copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        (log, store, transport)
    }

    #[test]
    fn read_streams_a_two_sector_file_in_one_call() {
        // ADR-0009 §2: an aligned 768-byte read of a 1.5-sector file is ONE
        // accessor call covering both sectors.
        let content: Vec<u8> = (0..768u32).map(|i| (i % 251) as u8).collect();
        let sectors = image(&[(b"multisector.bin", 1, &content)]);
        let (log, _store, mut transport) = logging_transport(sectors);
        let handle = open_for(&mut transport, b"multisector.bin", OpenFlags::RDONLY).handle;
        let mut output = [0u8; 768];
        let response = read(&mut transport, handle, &mut output);
        assert_eq!(response.bytes, 768);
        assert_eq!(&output, &content[..]);
        let calls = log.lock().unwrap();
        let data_calls: Vec<_> = calls.iter().filter(|c| c.1 != 0).collect();
        assert_eq!(data_calls.len(), 1);
        assert_eq!(data_calls[0], &("read", 1, 2));
    }

    #[test]
    fn read_never_exceeds_the_stream_bound() {
        // A 10-sector read batches into calls of at most
        // D3_MAX_STREAM_SECTORS, starting at the span head: 4 + 4 + 2.
        let content: Vec<u8> = (0..5120u32).map(|i| (i % 253) as u8).collect();
        let sectors = image(&[(b"big.bin", 1, &content)]);
        let (log, _store, mut transport) = logging_transport(sectors);
        let handle = open_for(&mut transport, b"big.bin", OpenFlags::RDONLY).handle;
        let mut output = [0u8; 5120];
        let response = read(&mut transport, handle, &mut output);
        assert_eq!(response.bytes, 5120);
        assert_eq!(&output[..], &content[..]);
        let calls = log.lock().unwrap();
        let counts: Vec<u64> = calls.iter().filter(|c| c.1 != 0).map(|c| c.2).collect();
        assert!(counts.iter().all(|count| *count <= D3_MAX_STREAM_SECTORS as u64));
        assert_eq!(counts, vec![4, 4, 2]);
    }

    #[test]
    fn write_streams_interior_and_rmws_only_boundaries() {
        // ADR-0009 §2: a write at [256, 1280) over a 3-sector entry: the
        // head and tail boundary sectors take the read-modify-write path
        // (a read precedes each), the full interior sector goes out
        // directly. The handle's offset is advanced by a 256-byte read
        // first (offsets are per-handle).
        let base: Vec<u8> = vec![b'K'; 1536];
        let mut sectors = image(&[(b"three.bin", 1, &base)]);
        let sectors = with_writable_mask(&mut sectors, 0b1);
        let (log, store, mut transport) = logging_transport(sectors);
        let handle = open_for(&mut transport, b"three.bin", OpenFlags::WRONLY).handle;
        let mut advance = [0u8; 256];
        assert_eq!(read(&mut transport, handle, &mut advance).bytes, 256);

        let pattern: Vec<u8> = (0..1024u32).map(|i| (i % 249) as u8).collect();
        let response = write(&mut transport, handle, &pattern);
        assert_eq!(response.bytes, 1024);

        let calls = log.lock().unwrap();
        // advance read, head RMW read, tail RMW read — in that order.
        let reads: Vec<(&'static str, u64, u64)> = calls
            .iter()
            .filter(|c| c.0 == "read" && c.1 != 0)
            .copied()
            .collect();
        assert_eq!(reads, vec![("read", 1, 1), ("read", 1, 1), ("read", 3, 1)]);
        // Head RMW write, interior direct write, tail RMW write — whole
        // sectors each, in span order.
        let writes: Vec<(&'static str, u64, u64)> = calls
            .iter()
            .filter(|c| c.0 == "write")
            .copied()
            .collect();
        assert_eq!(
            writes,
            vec![("write", 1, 1), ("write", 2, 1), ("write", 3, 1)]
        );
        drop(calls);
        // Content correctness and neighbor preservation.
        let guard = store.lock().unwrap();
        assert_eq!(&guard[1][256..512], &pattern[0..256]);
        assert_eq!(&guard[1][..256], &[b'K'; 256]);
        assert_eq!(&guard[2], &pattern[256..768][..512]);
        assert_eq!(&guard[3][..256], &pattern[768..1024]);
        assert_eq!(&guard[3][256..], &[b'K'; 256]);
    }

    #[test]
    fn aligned_full_sector_write_takes_the_direct_path() {
        // ADR-0009 §2 (recorded contract change vs the D2 per-sector RMW):
        // a span covering a sector exactly is written directly — no
        // preceding data read.
        let mut sectors = image(&[(b"scratch.bin", 2, &[0u8; 512])]);
        let sectors = with_writable_mask(&mut sectors, 0b1);
        let (log, _store, mut transport) = logging_transport(sectors);
        let handle = open_for(&mut transport, b"scratch.bin", OpenFlags::WRONLY).handle;
        let full = [0xABu8; 512];
        let response = write(&mut transport, handle, &full);
        assert_eq!(response.bytes, 512);
        let calls = log.lock().unwrap();
        assert!(calls.iter().all(|c| c.0 == "write" || c.1 == 0));
        let writes: Vec<_> = calls.iter().filter(|c| c.0 == "write").collect();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0], &("write", 2, 1));
    }

    #[test]
    fn opens_with_optional_slash_and_reads_exact_content() {
        let mut transport = transport(image(&[(b"hello.txt", 1, b"D1 filesystem") ]));
        let first = open(&mut transport, b"hello.txt");
        let second = open(&mut transport, b"/hello.txt");
        assert!(first.header.result.is_ok());
        assert!(second.header.result.is_ok());

        let mut output = [0u8; 13];
        let response = read(&mut transport, first.handle, &mut output);
        assert_eq!(response.bytes, 13);
        assert_eq!(&output, b"D1 filesystem");
    }

    #[test]
    fn missing_file_is_not_found_and_write_open_is_read_only() {
        let mut transport = transport(image(&[(b"present", 1, b"x")]));
        assert_eq!(error(open(&mut transport, b"missing").header), Some(VfsError::NotFound));

        let path = b"present";
        let response = transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::RDWR,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
    }

    #[test]
    fn rejects_missing_and_malformed_superblocks() {
        let rejecting_writer = |_, _: &[u8]| Err(VfsError::IoError);
        let missing = BlockVfsTransport::new(
            |_, _, _: &mut [u8]| Err(VfsError::IoError),
            rejecting_writer,
        );
        assert!(matches!(missing, Err(VfsError::IoError)));

        let mut bad_magic = [[0u8; D1_SECTOR_SIZE]; 1];
        bad_magic[0][8..12].copy_from_slice(&1u32.to_le_bytes());
        let malformed = BlockVfsTransport::new(
            move |_, _, output| {
                output.copy_from_slice(&bad_magic[0]);
                Ok(())
            },
            rejecting_writer,
        );
        assert!(matches!(malformed, Err(VfsError::InvalidInput)));

        let mut too_many = [[0u8; D1_SECTOR_SIZE]; 1];
        too_many[0][0..8].copy_from_slice(D1_MAGIC);
        too_many[0][8..12].copy_from_slice(&7u32.to_le_bytes());
        let malformed = BlockVfsTransport::new(
            move |_, _, output| {
                output.copy_from_slice(&too_many[0]);
                Ok(())
            },
            rejecting_writer,
        );
        assert!(matches!(malformed, Err(VfsError::InvalidInput)));
    }

    #[test]
    fn accepts_writable_mask_and_rejects_malformed_names() {
        // ADR-0008: the D1 "reserved must be zero" contract is REPLACED —
        // offset 12 is the writable-entry mask. A nonzero mask must mount;
        // bits beyond entry_count are structurally unreachable.
        let mut reserved = image(&[]);
        reserved[0][12] = 1;
        let rejecting_writer = |_, _: &[u8]| Err(VfsError::IoError);
        assert!(matches!(
            BlockVfsTransport::new(
                move |_, _, output| {
                    output.copy_from_slice(&reserved[0]);
                    Ok(())
                },
                rejecting_writer
            ),
            Ok(_)
        ));

        let mut bad_name = image(&[(b"ok", 1, b"")]);
        let base = D1_ENTRIES_OFFSET;
        bad_name[0][base + 2] = 0;
        bad_name[0][base + 3] = b'x';
        assert!(matches!(
            BlockVfsTransport::new(
                move |_, _, output| {
                    output.copy_from_slice(&bad_name[0]);
                    Ok(())
                },
                rejecting_writer
            ),
            Err(VfsError::InvalidInput)
        ));
    }

    #[test]
    fn eof_and_file_offsets_are_observed() {
        let mut transport = transport(image(&[(b"small", 1, b"abcdef")]));
        let handle = open(&mut transport, b"small").handle;
        let mut first = [0u8; 4];
        assert_eq!(read(&mut transport, handle, &mut first).bytes, 4);
        assert_eq!(&first, b"abcd");

        let mut second = [0u8; 4];
        assert_eq!(read(&mut transport, handle, &mut second).bytes, 2);
        assert_eq!(&second[..2], b"ef");
        assert_eq!(read(&mut transport, handle, &mut second).bytes, 0);
    }

    #[test]
    fn reads_across_sector_boundaries() {
        let data: Vec<u8> = (0..700).map(|index| (index % 251) as u8).collect();
        let mut transport = transport(image(&[(b"large", 3, &data)]));
        let handle = open(&mut transport, b"large").handle;
        let seek = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 3, PID, SeekRequest::payload_size()),
            handle,
            offset: 500,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert_eq!(seek.offset, 500);

        let mut output = [0u8; 100];
        assert_eq!(read(&mut transport, handle, &mut output).bytes, 100);
        assert_eq!(&output, &data[500..600]);
    }

    #[test]
    fn stat_seek_close_and_bad_handle_work() {
        let mut transport = transport(image(&[(b"file", 1, b"12345")]));
        let handle = open(&mut transport, b"file").handle;
        let stat = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 4, PID, StatRequest::payload_size()),
            handle,
        });
        assert_eq!(stat.stat.size, 5);
        assert_eq!(stat.stat.file_type, FileType::File);

        let seek = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 5, PID, SeekRequest::payload_size()),
            handle,
            offset: -2,
            whence: SeekWhence::End,
            _pad: [0; 7],
        });
        assert_eq!(seek.offset, 3);

        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, 6, PID, CloseRequest::payload_size()),
            handle,
        });
        assert!(close.header.result.is_ok());
        let mut output = [0u8; 1];
        assert_eq!(error(read(&mut transport, handle, &mut output).header), Some(VfsError::BadHandle));
    }

    #[test]
    fn handles_are_bounded_and_mutations_are_typed() {
        let mut transport = transport(image(&[(b"file", 1, b"x")]));
        for _ in 0..D1_MAX_OPEN_HANDLES {
            assert!(open(&mut transport, b"file").header.result.is_ok());
        }
        assert_eq!(
            error(open(&mut transport, b"file").header),
            Some(VfsError::TooManyOpenFiles)
        );

        let response = transport.send_write(&WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 7, PID, WriteRequest::payload_size()),
            handle: VfsHandle::INVALID,
            buf: BufferRef::EMPTY,
        });
        // ADR-0008: the blanket read-only rejection is gone — write now
        // validates the handle first, exactly like read/close.
        assert_eq!(error(response.header), Some(VfsError::BadHandle));

        let response = transport.send_readdir(&ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                8,
                PID,
                ReadDirRequest::payload_size(),
            ),
            handle: VfsHandle::INVALID,
        });
        assert_eq!(error(response.header), Some(VfsError::Unsupported));
    }

    // ── D3_VFS_CREATE / D3_VFS_DELETE (lane-02 file mutation) ─────────────
    // The wire ops' backends on the mounted table: `create_entry` mints
    // a writable tail entry and `delete_entry` compacts it away; both
    // persist the rebuilt superblock through the writer BEFORE the
    // in-memory table commits.

    /// Read back the superblock the transport persisted into the store:
    /// (entry_count, writable_mask, [(name, lba_start, byte_len)]).
    fn store_directory(
        store: &std::sync::Arc<std::sync::Mutex<Vec<[u8; D1_SECTOR_SIZE]>>>,
    ) -> (u32, u32, Vec<(Vec<u8>, u64, u64)>) {
        let guard = store.lock().unwrap();
        let sb = &guard[0];
        let count = u32::from_le_bytes(sb[8..12].try_into().unwrap());
        let mask = u32::from_le_bytes(sb[12..16].try_into().unwrap());
        let entries = (0..count as usize)
            .map(|index| {
                let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
                let raw = &sb[base..base + D1_NAME_LEN];
                let name_len = raw.iter().position(|&b| b == 0).unwrap_or(D1_NAME_LEN);
                (
                    raw[..name_len].to_vec(),
                    u64::from_le_bytes(sb[base + 64..base + 72].try_into().unwrap()),
                    u64::from_le_bytes(sb[base + 72..base + 80].try_into().unwrap()),
                )
            })
            .collect();
        (count, mask, entries)
    }

    fn close<F, G>(transport: &mut BlockVfsTransport<F, G>, handle: VfsHandle)
    where
        F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
        G: FnMut(u64, &[u8]) -> VfsResult<()>,
    {
        transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, 9, PID, CloseRequest::payload_size()),
            handle,
        });
    }

    #[test]
    fn create_mints_a_writable_tail_entry_and_persists_it() {
        let mut sectors = image(&[
            (b"hello.txt", 1, b"hello"),
            (b"scratch.bin", 2, &[0u8; 512]),
        ]);
        let mut sectors = with_writable_mask(&mut sectors, 0b10);
        // Free tail sectors for the minted extent to land on.
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        transport.create_entry(b"created.bin", 512).unwrap();
        // In-memory table: the new entry follows in superblock order,
        // writable by construction.
        assert_eq!(transport.stat_name(b"created.bin"), Some((512, true)));
        let mut names = Vec::new();
        assert_eq!(
            transport.for_each_entry(|name, _| names.push(name.to_vec())),
            3
        );
        assert_eq!(names.last().unwrap(), b"created.bin");
        // On-disk superblock: count 3, mask carries the created bit
        // next to scratch.bin's, the record sits at slot 2 on the tail
        // lba (3), and the minted extent is zero-filled.
        let (count, mask, entries) = store_directory(&store);
        assert_eq!((count, mask), (3, 0b110));
        assert_eq!(entries[2], (b"created.bin".to_vec(), 3, 512));
        assert!(store.lock().unwrap()[3].iter().all(|&b| b == 0));
    }

    #[test]
    fn create_write_read_round_trip_on_the_minted_extent() {
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (_store, mut transport) = writable_transport(sectors);
        transport.create_entry(b"created.bin", 512).unwrap();
        // The minted entry is writable-masked: the usual handle path
        // streams onto it exactly like the image's scratch entry.
        let wh = open_for(&mut transport, b"created.bin", OpenFlags::WRONLY).handle;
        let pattern = b"VERIDIAN-D3-CREATED-0 abcdefghijklmnopqrstuvwxyz";
        let written = write(&mut transport, wh, pattern);
        assert!(written.header.result.is_ok());
        assert_eq!(written.bytes, pattern.len() as u64);
        close(&mut transport, wh);
        let rh = open_for(&mut transport, b"created.bin", OpenFlags::RDONLY).handle;
        let mut output = [0u8; 512];
        assert_eq!(read(&mut transport, rh, &mut output).bytes, 512);
        assert_eq!(&output[..pattern.len()], pattern);
        // The rest of the extent is the create-time zero fill — a fresh
        // file never surfaces stale bytes.
        assert!(output[pattern.len()..].iter().all(|&b| b == 0));
    }

    #[test]
    fn create_at_the_bound_zero_fills_the_whole_extent_in_batches() {
        // byte_len = D1_CREATE_MAX_BYTES (2048) → a four-sector extent.
        // The zero fill must cover every sector — and batched under
        // the wire stage's whole-chunk coverage (a 2048-byte write's
        // last chunk lands past the 2016-byte stage ceiling), the
        // writer sees two calls: 3 sectors + 1 sector.
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(16, [0xEEu8; D1_SECTOR_SIZE]); // scorched tail
        let (log, store, mut transport) = logging_transport(sectors);
        transport
            .create_entry(b"max.bin", D1_CREATE_MAX_BYTES)
            .unwrap();
        assert_eq!(
            transport.stat_name(b"max.bin"),
            Some((D1_CREATE_MAX_BYTES, true))
        );
        let calls = log.lock().unwrap();
        let writes: Vec<(&'static str, u64, u64)> = calls
            .iter()
            .filter(|c| c.0 == "write")
            .copied()
            .collect();
        assert_eq!(writes, vec![("write", 2, 3), ("write", 5, 1), ("write", 0, 1)]);
        drop(calls);
        // All four extent sectors (lba 2..6) are zero, never stale.
        let guard = store.lock().unwrap();
        for lba in 2..6 {
            assert!(guard[lba].iter().all(|&b| b == 0), "lba {lba}");
        }
        // A 2047-byte create is also a four-sector extent.
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(16, [0xEEu8; D1_SECTOR_SIZE]);
        let (_l2, store2, mut transport2) = logging_transport(sectors);
        transport2.create_entry(b"max.bin", 2047).unwrap();
        let guard = store2.lock().unwrap();
        for lba in 2..6 {
            assert!(guard[lba].iter().all(|&b| b == 0), "lba {lba}");
        }
    }

    #[test]
    fn create_and_delete_survive_a_remount() {
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        transport.create_entry(b"new.bin", 256).unwrap();
        transport.create_entry(b"gone.bin", 128).unwrap();
        transport.delete_entry(b"gone.bin").unwrap();
        // Rebuild the mount from the store — the remount probe's shape:
        // a fresh superblock read must re-validate the persisted table.
        let persisted = store.lock().unwrap().clone();
        let (_s2, remounted) = writable_transport(persisted);
        assert_eq!(remounted.stat_name(b"new.bin"), Some((256, true)));
        assert_eq!(remounted.stat_name(b"gone.bin"), None);
        assert_eq!(
            remounted.for_each_entry(|_, _| {}),
            2,
            "hello.txt + new.bin only"
        );
    }

    #[test]
    fn create_rejects_bad_names_duplicates_bounds_and_a_full_table() {
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(16, [0u8; D1_SECTOR_SIZE]);
        let (_store, mut transport) = writable_transport(sectors);
        assert_eq!(
            transport.create_entry(b"", 512),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.create_entry(b"a/b", 512),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.create_entry(&[b'n'; D1_NAME_LEN + 1], 512),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.create_entry(&[0xFFu8; 4], 512),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.create_entry(b"zero.bin", 0),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.create_entry(b"big.bin", D1_CREATE_MAX_BYTES + 1),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(
            transport.create_entry(b"hello.txt", 512),
            Err(VfsError::AlreadyExists)
        );
        // Fill the table to the layout ceiling: 1 existing + 5 mints.
        for index in 0..5 {
            let name = [b'f', b'0' + index as u8];
            transport.create_entry(&name, 16).unwrap();
        }
        assert_eq!(
            transport.create_entry(b"over.bin", 16),
            Err(VfsError::NoSpace)
        );
    }

    #[test]
    fn delete_compacts_the_table_and_re_indexes_survivor_handles() {
        let sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        let (_store, mut transport) = writable_transport(sectors);
        let hb = open_for(&mut transport, b"b.bin", OpenFlags::RDONLY).handle;
        let hc = open_for(&mut transport, b"c.bin", OpenFlags::RDONLY).handle;
        // Busy victim refuses — an orphaned handle would alias a
        // shifted entry.
        assert_eq!(transport.delete_entry(b"b.bin"), Err(VfsError::Busy));
        // Deleting a.bin (slot 0) compacts b/c down; both handles stay
        // glued to their entries through the shift.
        assert_eq!(transport.delete_entry(b"a.bin"), Ok((4, false)));
        let mut out = [0u8; 4];
        assert_eq!(read(&mut transport, hb, &mut out).bytes, 4);
        assert_eq!(&out, b"bbbb");
        let mut out = [0u8; 4];
        assert_eq!(read(&mut transport, hc, &mut out).bytes, 4);
        assert_eq!(&out, b"cccc");
        // The persisted table reports the compacted order.
        assert_eq!(
            transport.stat_name(b"a.bin"),
            None,
            "victim is gone from the live table"
        );
        assert_eq!(transport.stat_name(b"c.bin"), Some((4, false)));
    }

    #[test]
    fn delete_rejects_a_miss_and_an_empty_name() {
        let sectors = image(&[(b"hello.txt", 1, b"hi")]);
        let (_store, mut transport) = writable_transport(sectors);
        assert_eq!(
            transport.delete_entry(b"missing.bin"),
            Err(VfsError::NotFound)
        );
        assert_eq!(transport.delete_entry(b""), Err(VfsError::InvalidInput));
        assert!(transport.delete_entry(b"hello.txt").is_ok());
        // A repeat delete is a miss — never a silent success.
        assert_eq!(
            transport.delete_entry(b"hello.txt"),
            Err(VfsError::NotFound)
        );
        assert_eq!(transport.for_each_entry(|_, _| {}), 0);
    }

    #[test]
    fn delete_abandons_the_extent_and_create_stays_at_the_tail() {
        // Interior delete: the freed sector is abandoned (no free-space
        // map) — the next create still lands at the table's max end.
        let mut sectors = image(&[(b"a.bin", 1, b"aaaa"), (b"b.bin", 2, b"bbbb")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        transport.delete_entry(b"a.bin").unwrap();
        transport.create_entry(b"c.bin", 512).unwrap();
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 2, 4));
        // c.bin minted at the tail lba 3 — the hole at lba 1 is leaked,
        // never reused.
        assert_eq!(entries[1], (b"c.bin".to_vec(), 3, 512));
    }

    #[test]
    fn failed_superblock_write_leaves_mount_and_image_untouched() {
        // A writer that fails only the LBA-0 commit: create's extent
        // zeroing may land, but the directory must never commit in
        // memory — the mounted table and the device superblock stay in
        // agreement (fail-closed).
        let mut sectors = image(&[(b"hello.txt", 1, b"hi")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let mut transport = BlockVfsTransport::new(
            move |lba, count, output| {
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(&sectors[lba as usize + index]);
                }
                Ok(())
            },
            move |lba, input| {
                if lba == 0 {
                    return Err(VfsError::IoError);
                }
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    sectors[lba as usize + index].copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            transport.create_entry(b"x.bin", 512),
            Err(VfsError::IoError)
        );
        assert_eq!(transport.stat_name(b"x.bin"), None);
        assert_eq!(store_directory(&store).0, 1);
        assert_eq!(
            transport.delete_entry(b"hello.txt"),
            Err(VfsError::IoError)
        );
        assert!(transport.stat_name(b"hello.txt").is_some());
    }

    #[test]
    fn rename_rewrites_only_the_name_and_persists_the_candidate() {
        // The inline name field is the whole mutation: the entry keeps
        // its slot, lba_start, byte_len and writable bit, and the
        // persisted superblock carries the new name at the SAME slot —
        // the extent's bytes are never touched.
        let mut sectors = image(&[(b"old.bin", 1, b"payload"), (b"keep.bin", 2, b"rest!")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        assert_eq!(
            transport.rename_entry(b"old.bin", b"new.bin"),
            Ok((7, false))
        );
        // Live table: the new name resolves, the old is gone, slot
        // order unchanged.
        assert_eq!(transport.stat_name(b"new.bin"), Some((7, false)));
        assert_eq!(transport.stat_name(b"old.bin"), None);
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], (b"new.bin".to_vec(), 1, 7));
        assert_eq!(entries[1], (b"keep.bin".to_vec(), 2, 5));
        // The extent is untouched — the payload bytes still answer.
        let guard = store.lock().unwrap();
        assert_eq!(&guard[1][..7], b"payload");
    }

    #[test]
    fn rename_rejects_collision_miss_and_bad_names_before_any_persist() {
        let mut sectors = image(&[(b"a.bin", 1, b"aa"), (b"b.bin", 2, b"bb")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        // Destination already present — including the source's own
        // name (the flat layout's create uniqueness carried into
        // rename; there is no POSIX replace).
        assert_eq!(
            transport.rename_entry(b"a.bin", b"b.bin"),
            Err(VfsError::AlreadyExists)
        );
        assert_eq!(
            transport.rename_entry(b"a.bin", b"a.bin"),
            Err(VfsError::AlreadyExists)
        );
        // A missing source is NotFound.
        assert_eq!(
            transport.rename_entry(b"ghost.bin", b"g.bin"),
            Err(VfsError::NotFound)
        );
        // Bad names: empty, '/'-carrying, non-ASCII, over-long.
        assert_eq!(
            transport.rename_entry(b"a.bin", b""),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.rename_entry(b"a.bin", b"a/b"),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.rename_entry(b"a.bin", &[0xFFu8; 4]),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            transport.rename_entry(b"a.bin", &[b'x'; D1_NAME_LEN + 1]),
            Err(VfsError::InvalidInput)
        );
        // Every refusal landed before the candidate persisted — the
        // device superblock is the seed's verbatim.
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0].0, b"a.bin".to_vec());
        assert_eq!(entries[1].0, b"b.bin".to_vec());
    }

    #[test]
    fn rename_failure_on_the_device_commit_stays_uncommitted() {
        // The writer refuses ONLY the LBA-0 superblock commit: the
        // rename's candidate never lands and the live table keeps the
        // old name — the same fail-closed ordering create/delete pin.
        let mut sectors = image(&[(b"old.bin", 1, b"data")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let mut transport = BlockVfsTransport::new(
            move |lba, count, output| {
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(&sectors[lba as usize + index]);
                }
                Ok(())
            },
            move |lba, input| {
                if lba == 0 {
                    return Err(VfsError::IoError);
                }
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    sectors[lba as usize + index].copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            transport.rename_entry(b"old.bin", b"new.bin"),
            Err(VfsError::IoError)
        );
        // Neither side moved: the live table and the device agree on
        // the OLD name.
        assert_eq!(transport.stat_name(b"old.bin"), Some((4, false)));
        assert_eq!(transport.stat_name(b"new.bin"), None);
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0].0, b"old.bin".to_vec());
    }

    #[test]
    fn compact_reclaims_the_interior_gap_and_packs_live_extents() {
        // delete abandons a.bin's extent at lba 1 (no free-space map);
        // compact repacks b/c contiguously from LBA 1, drops the
        // high-water to the packed end, and persists the final table —
        // the reclaimed span answers the next mint.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(10, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.volume_stat().1, 4, "the hole stays under the water");
        assert_eq!(transport.compact_layout(), Ok((3, 1)));
        // The packed table persisted: b/c rebased onto LBA 1/2.
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 1, 4));
        assert_eq!(entries[1], (b"c.bin".to_vec(), 2, 4));
        // Byte-exact through the move.
        let guard = store.lock().unwrap();
        assert_eq!(&guard[1][..4], b"bbbb");
        assert_eq!(&guard[2][..4], b"cccc");
        drop(guard);
        assert_eq!(transport.volume_stat().1, 3, "df's tail accounting drops");
        // The reclaimed span rejoins the allocation pool: the next
        // mint lands inside the old high-water.
        transport.create_entry(b"d.bin", 512).unwrap();
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[2], (b"d.bin".to_vec(), 3, 512));
    }

    #[test]
    fn compact_is_a_no_op_on_an_already_packed_layout() {
        // Packed at mount: the high-water IS the packed end — the pass
        // must not write a sector, and reports (tail, 0).
        let mut sectors = image(&[(b"a.bin", 1, b"aaaa"), (b"b.bin", 2, b"bbbb")]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        let (log, store, mut transport) = logging_transport(sectors);
        assert_eq!(transport.compact_layout(), Ok((3, 0)));
        let calls = log.lock().unwrap();
        let writes: Vec<_> = calls.iter().filter(|c| c.0 == "write").collect();
        assert!(writes.is_empty(), "a packed layout moves nothing");
        drop(calls);
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"a.bin".to_vec(), 1, 4));
        assert_eq!(entries[1], (b"b.bin".to_vec(), 2, 4));
    }

    #[test]
    fn compact_refuses_when_the_bounce_cannot_fit_the_recorded_extent() {
        // total_sectors bounds the device; the bounce span needs the
        // free tail to hold a full copy of every live extent. When it
        // cannot, the refusal lands before a sector moves.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(8, [0u8; D1_SECTOR_SIZE]);
        // Record a 5-sector device: after delete the bounce needs
        // [4, 6) — one sector past the recorded end.
        sectors[0][D1_TOTAL_SECTORS_OFFSET..D1_RESERVED_TAIL_OFFSET]
            .copy_from_slice(&5u64.to_le_bytes());
        let (store, mut transport) = writable_transport(sectors);
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.compact_layout(), Err(VfsError::NoSpace));
        // Nothing moved — live table and device agree on the holed
        // layout.
        assert_eq!(transport.stat_name(b"b.bin"), Some((4, false)));
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 2, 4));
        assert_eq!(entries[1], (b"c.bin".to_vec(), 3, 4));
    }

    #[test]
    fn compact_bounce_failure_leaves_the_old_layout_untouched() {
        // The writer refuses every bounce-span write: the pass fails
        // inside the bounce phase with the device superblock still the
        // pre-compact table and the mounted table unmoved — only free
        // tail sectors were ever targeted.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(10, [0u8; D1_SECTOR_SIZE]);
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let mut transport = BlockVfsTransport::new(
            move |lba, count, output| {
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(&sectors[lba as usize + index]);
                }
                Ok(())
            },
            move |lba, input| {
                // The bounce span is [old_tail=4, ...): fail it.
                if lba >= 4 {
                    return Err(VfsError::IoError);
                }
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    sectors[lba as usize + index].copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.compact_layout(), Err(VfsError::IoError));
        // The mounted table still answers the holed layout.
        assert_eq!(transport.stat_name(b"b.bin"), Some((4, false)));
        assert_eq!(transport.stat_name(b"c.bin"), Some((4, false)));
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 2, 4));
        assert_eq!(entries[1], (b"c.bin".to_vec(), 3, 4));
    }

    #[test]
    fn compact_pack_failure_leaves_a_valid_remountable_bounce_layout() {
        // One-shot fault on the FIRST pack write (lba 1): the bounce
        // persist already landed, so device and mounted table agree on
        // the bounce layout — a complete filesystem that remounts and
        // serves reads, and the op is re-runnable.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(12, [0u8; D1_SECTOR_SIZE]);
        let store = std::sync::Arc::new(std::sync::Mutex::new(sectors));
        let read_store = std::sync::Arc::clone(&store);
        let write_store = std::sync::Arc::clone(&store);
        let armed = std::sync::Arc::new(std::sync::Mutex::new(true));
        let armed_writer = std::sync::Arc::clone(&armed);
        let mut transport = BlockVfsTransport::new(
            move |lba, count, output| {
                let sectors = read_store.lock().unwrap();
                for index in 0..count as usize {
                    output[index * D1_SECTOR_SIZE..(index + 1) * D1_SECTOR_SIZE]
                        .copy_from_slice(&sectors[lba as usize + index]);
                }
                Ok(())
            },
            move |lba, input| {
                if lba == 1 {
                    let mut armed = armed_writer.lock().unwrap();
                    if *armed {
                        *armed = false;
                        return Err(VfsError::IoError);
                    }
                }
                let mut sectors = write_store.lock().unwrap();
                for (index, chunk) in input.chunks(D1_SECTOR_SIZE).enumerate() {
                    sectors[lba as usize + index].copy_from_slice(chunk.try_into().unwrap());
                }
                Ok(())
            },
        )
        .unwrap();
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.compact_layout(), Err(VfsError::IoError));
        // The persisted table is the bounce layout — mounts cleanly
        // and reads byte-exact.
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 4, 4));
        assert_eq!(entries[1], (b"c.bin".to_vec(), 5, 4));
        let persisted = store.lock().unwrap().clone();
        let (_s2, mut remounted) = writable_transport(persisted);
        assert_eq!(remounted.stat_name(b"b.bin"), Some((4, false)));
        let handle = open(&mut remounted, b"b.bin").handle;
        let mut out = [0u8; 4];
        assert_eq!(read(&mut remounted, handle, &mut out).bytes, 4);
        assert_eq!(&out, b"bbbb");
        // Re-runnable: the retry packs from the bounce state to the
        // final contiguous layout.
        assert_eq!(transport.compact_layout(), Ok((3, 3)));
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"b.bin".to_vec(), 1, 4));
        assert_eq!(entries[1], (b"c.bin".to_vec(), 2, 4));
        let guard = store.lock().unwrap();
        assert_eq!(&guard[1][..4], b"bbbb");
        assert_eq!(&guard[2][..4], b"cccc");
    }

    #[test]
    fn compact_preserves_live_handles_and_their_byte_stream() {
        // Handles pin table SLOTS, never lbas — the rename discipline:
        // an open handle keeps answering its file after the pass
        // rebases the extent.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(10, [0u8; D1_SECTOR_SIZE]);
        let (_store, mut transport) = writable_transport(sectors);
        let hb = open_for(&mut transport, b"b.bin", OpenFlags::RDONLY).handle;
        let hc = open_for(&mut transport, b"c.bin", OpenFlags::RDONLY).handle;
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.compact_layout(), Ok((3, 1)));
        let mut out = [0u8; 4];
        assert_eq!(read(&mut transport, hb, &mut out).bytes, 4);
        assert_eq!(&out, b"bbbb");
        let mut out = [0u8; 4];
        assert_eq!(read(&mut transport, hc, &mut out).bytes, 4);
        assert_eq!(&out, b"cccc");
    }

    #[test]
    fn compact_survives_a_remount_and_the_reclaim_is_allocatable() {
        // The persisted final table is the whole contract: a remount
        // reads the packed layout, and the next mint lands inside the
        // reclaimed span.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, b"bbbb"),
            (b"c.bin", 3, b"cccc"),
        ]);
        sectors.resize(10, [0u8; D1_SECTOR_SIZE]);
        let (store, mut transport) = writable_transport(sectors);
        transport.delete_entry(b"a.bin").unwrap();
        assert_eq!(transport.compact_layout(), Ok((3, 1)));
        let persisted = store.lock().unwrap().clone();
        let (store2, mut remounted) = writable_transport(persisted);
        assert_eq!(remounted.stat_name(b"b.bin"), Some((4, false)));
        assert_eq!(remounted.stat_name(b"c.bin"), Some((4, false)));
        assert_eq!(remounted.volume_stat().1, 3);
        remounted.create_entry(b"d.bin", 512).unwrap();
        let (_count, _mask, entries) = store_directory(&store2);
        assert_eq!(entries[2], (b"d.bin".to_vec(), 3, 512));
    }

    #[test]
    fn compact_reclaims_a_rewrite_shrinks_abandoned_tail_sectors() {
        // A shrink inside the high-water abandons the released tail
        // sectors; the pass packs the survivors and reports the whole
        // drop — here a 2-sector shrink of the middle entry frees two.
        let mut sectors = image(&[
            (b"a.bin", 1, b"aaaa"),
            (b"b.bin", 2, &[0xBB; 1536]),
            (b"c.bin", 5, b"cccc"),
        ]);
        sectors.resize(12, [0u8; D1_SECTOR_SIZE]);
        let sectors = with_writable_mask(&mut sectors, 0b111);
        let (store, mut transport) = writable_transport(sectors);
        let shrunk = [0xBBu8; 512];
        transport.rewrite_entry(b"b.bin", &shrunk).unwrap();
        // b's extent still ends at lba 5 under the water — the old
        // sectors 3..5 are abandoned inside it.
        assert_eq!(transport.volume_stat().1, 6);
        assert_eq!(transport.compact_layout(), Ok((4, 2)));
        let (_count, _mask, entries) = store_directory(&store);
        assert_eq!(entries[0], (b"a.bin".to_vec(), 1, 4));
        assert_eq!(entries[1], (b"b.bin".to_vec(), 2, 512));
        assert_eq!(entries[2], (b"c.bin".to_vec(), 3, 4));
        let guard = store.lock().unwrap();
        assert!(guard[2].iter().all(|&byte| byte == 0xBB));
        assert_eq!(&guard[3][..4], b"cccc");
    }
}
