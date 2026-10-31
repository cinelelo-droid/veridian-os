//! Read-only VFS transport backed by a fixed-layout D1 block image.
//!
//! The caller supplies the sector reader, so this module remains `no_std` and
//! does not depend on a particular disk driver. Sector zero contains the D1
//! superblock and up to [`D1_MAX_ENTRIES`] flat, regular-file entries.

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
use crate::types::{FileMode, FileStat, FileType, OpenFlags, ProcessId, SeekWhence, VfsHandle};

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
    /// Open-intent flags sealed at `send_open`; `send_write` requires
    /// `can_write()` on the handle, not just the entry mask bit.
    flags: OpenFlags,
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
        if sector[unused_offset..].iter().any(|&byte| byte != 0) {
            return Err(VfsError::InvalidInput);
        }

        Ok(Self {
            read_sectors,
            write_sectors,
            entries,
            entry_count,
            handles: [None; D1_MAX_OPEN_HANDLES],
            next_handle: 1,
        })
    }

    fn handle_index(&self, handle: VfsHandle, owner: ProcessId) -> Option<usize> {
        self.handles.iter().position(|slot| {
            slot.is_some_and(|open| open.handle == handle && open.owner == owner)
        })
    }

    /// Track U.6 (A-U6-VFS): mounted-entry enumeration for the flat
    /// superblock — the D3_VFS_LS/STAT ops need it and `readdir` stays
    /// `Unsupported` on this fixed-layout transport (there is no
    /// directory object to open). `i` indexes 0..`entry_count`.
    pub fn entry_count(&self) -> usize {
        self.entry_count
    }

    /// Entry `i`'s `(name bytes, byte_len, writable)` — `None` out of
    /// range. Names longer than the 32-byte wire field truncate
    /// there at serve time (the D3_VFS_LS contract).
    pub fn entry_at(&self, i: usize) -> Option<(&[u8], u64, bool)> {
        if i >= self.entry_count {
            return None;
        }
        let e = &self.entries[i];
        Some((&e.name[..e.name_len as usize], e.byte_len, e.writable))
    }

    /// The mounted entry matching `name` (byte-exact, the flat
    /// superblock's own shape) — the D3_VFS_STAT lookup path.
    pub fn entry_by_name(&self, name: &[u8]) -> Option<(u64, bool)> {
        self.entries[..self.entry_count]
            .iter()
            .find(|e| &e.name[..e.name_len as usize] == name)
            .map(|e| (e.byte_len, e.writable))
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

        // ADR-0008: write-in-place only — creating, truncating, and
        // appending are format-level rejections forever.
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
            flags: req.flags,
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
        // The handle itself must carry write intent — a writable entry
        // does not rescue an open that was read-only.
        if !open.flags.can_write() {
            return fail(VfsError::PermissionDenied);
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
        let start = open.offset;
        let first_sector = start / D1_SECTOR_SIZE as u64;
        let last_sector = (end - 1) / D1_SECTOR_SIZE as u64;
        let head_within = (start % D1_SECTOR_SIZE as u64) as usize;
        let tail_full = end % D1_SECTOR_SIZE as u64 == 0;
        let lba_of = |sector_delta: u64| -> Option<u64> {
            entry.lba_start.checked_add(sector_delta)
        };

        if first_sector == last_sector {
            let lba = match lba_of(first_sector) {
                Some(lba) => lba,
                None => return fail(VfsError::IoError),
            };
            if head_within == 0 && tail_full {
                // The span covers the sector exactly — direct write, no RMW.
                if let Err(error) = (self.write_sectors)(lba, &source[..D1_SECTOR_SIZE]) {
                    return fail(error);
                }
            } else if let Err(error) = self.splice_write_boundary(lba, head_within, source) {
                return fail(error);
            }
        } else {
            if head_within != 0 {
                let lba = match lba_of(first_sector) {
                    Some(lba) => lba,
                    None => return fail(VfsError::IoError),
                };
                let head_bytes = D1_SECTOR_SIZE - head_within;
                if let Err(error) =
                    self.splice_write_boundary(lba, head_within, &source[..head_bytes])
                {
                    return fail(error);
                }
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
                let lba = match lba_of(sector) {
                    Some(lba) => lba,
                    None => return fail(VfsError::IoError),
                };
                let src_end = src_off + batch_sectors as usize * D1_SECTOR_SIZE;
                if let Err(error) = (self.write_sectors)(lba, &source[src_off..src_end]) {
                    return fail(error);
                }
                sector += batch_sectors;
            }
            if !tail_full {
                let lba = match lba_of(last_sector) {
                    Some(lba) => lba,
                    None => return fail(VfsError::IoError),
                };
                let tail_off = (last_sector * D1_SECTOR_SIZE as u64 - start) as usize;
                if let Err(error) = self.splice_write_boundary(lba, 0, &source[tail_off..]) {
                    return fail(error);
                }
            }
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
        // A-V1-3: tmpfs parity — the seek target clamps into the
        // file (`0..=byte_len`) instead of erroring: underflow lands
        // at 0 and positive overflow (incl. past `i64::MAX`) lands at
        // `byte_len`, so the wire's `clamped to the file` contract
        // holds for both signs.
        let new_offset = base + req.offset as i128;
        let clamped =
            new_offset.clamp(0, entry.byte_len.min(i64::MAX as u64) as i128);
        self.handles[index].as_mut().unwrap().offset = clamped as u64;
        SeekResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Seek,
                req.header.request_id,
                req.header.pid,
                SeekResponse::payload_size(),
            ),
            offset: clamped as i64,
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
}
