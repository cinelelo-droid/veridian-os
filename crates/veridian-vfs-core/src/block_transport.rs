//! Read-only VFS transport backed by a fixed-layout D1 block image.
//!
//! The caller supplies the sector reader, so this module remains `no_std` and
//! does not depend on a particular disk driver. Sector zero contains the D1
//! superblock and up to [`D1_MAX_ENTRIES`] flat, regular-file entries.

use alloc::vec::Vec;
use crate::error::{VfsError, VfsResult};
use crate::fs_mock::{InMemoryMockFs, MockNodeId, VFS_MOCK_MAX_FILE_SIZE};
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
use crate::path::normalize_path_bytes;
use crate::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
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

#[derive(Clone, Copy)]
struct D1Entry {
    name: [u8; D1_NAME_LEN],
    name_len: u8,
    lba_start: u64,
    byte_len: u64,
}

const EMPTY_ENTRY: D1Entry = D1Entry {
    name: [0; D1_NAME_LEN],
    name_len: 0,
    lba_start: 0,
    byte_len: 0,
};

#[derive(Clone, Copy)]
struct OpenFile {
    handle: VfsHandle,
    owner: ProcessId,
    entry: u8,
    offset: u64,
    is_dir: bool,
}

/// A `no_std`, read-only [`VfsTransport`] over a caller-provided sector reader.
///
/// The reader receives an LBA and a writable 512-byte sector and returns a VFS
/// error on failure. Construction reads and validates sector zero immediately.
pub struct BlockVfsTransport<F>
where
    F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
{
    read_sector: F,
    entries: [D1Entry; D1_MAX_ENTRIES],
    entry_count: usize,
    handles: [Option<OpenFile>; D1_MAX_OPEN_HANDLES],
    next_handle: u64,
}

/// Parse and validate a D1 superblock sector.
///
/// Shared by the read-only [`BlockVfsTransport`] constructor and by
/// [`D1BlockDriver`], so both stacks accept exactly the same images.
/// Returns the entry table and the live entry count.
fn parse_d1_superblock(
    sector: &[u8; D1_SECTOR_SIZE],
) -> VfsResult<([D1Entry; D1_MAX_ENTRIES], usize)> {
    if &sector[0..8] != D1_MAGIC || sector[12..16] != [0; 4] {
        return Err(VfsError::InvalidInput);
    }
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
    }
    let unused_offset = D1_ENTRIES_OFFSET + entry_count * D1_ENTRY_SIZE;
    if sector[unused_offset..].iter().any(|&byte| byte != 0) {
        return Err(VfsError::InvalidInput);
    }

    Ok((entries, entry_count))
}

impl<F> BlockVfsTransport<F>
where
    F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
{
    /// Read and validate the D1 superblock, retaining `read_sector` for reads.
    pub fn new(mut read_sector: F) -> VfsResult<Self> {
        let mut sector = [0u8; D1_SECTOR_SIZE];
        read_sector(0, &mut sector)?;

        let (entries, entry_count) = parse_d1_superblock(&sector)?;

        Ok(Self {
            read_sector,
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

    fn error_header(
        opcode: VfsOpcode,
        request_id: u64,
        pid: ProcessId,
        error: VfsError,
    ) -> VfsReplyHeader {
        VfsReplyHeader::err(opcode, request_id, pid, error)
    }

    fn unsupported_header(opcode: VfsOpcode, request_id: u64, pid: ProcessId) -> VfsReplyHeader {
        Self::error_header(opcode, request_id, pid, VfsError::Unsupported)
    }

    fn readonly_header(opcode: VfsOpcode, request_id: u64, pid: ProcessId) -> VfsReplyHeader {
        Self::error_header(opcode, request_id, pid, VfsError::ReadOnly)
    }
}

impl<F> VfsTransport for BlockVfsTransport<F>
where
    F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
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

        if req.flags.can_write()
            || req.flags.is_create()
            || req.flags.is_truncate()
            || req.flags.is_append()
        {
            return fail(VfsError::ReadOnly);
        }
        if req.path.validate().is_err() || !req.path.is_valid() {
            return fail(VfsError::InvalidPath);
        }

        let path_len = req.path.len as usize;
        if path_len > D1_NAME_LEN + 1 {
            // The only directory path ("/") is short; anything longer can
            // never name a D1 object.
            return fail(VfsError::NotFound);
        }
        // PathRef explicitly names memory in the caller address space. This
        // transport runs in that address space and only dereferences after the
        // null, length, and integer-width checks above.
        let path = unsafe { core::slice::from_raw_parts(req.path.ptr as *const u8, path_len) };
        let name = path.strip_prefix(b"/").unwrap_or(path);
        // D1 has a single flat root directory containing regular files.
        // `O_DIRECTORY` on "/" (or the empty path after the strip) opens the
        // root for enumeration; any other directory open is NotDirectory and
        // opening the root without `O_DIRECTORY` is IsDirectory.
        if name.is_empty() {
            if req.flags.is_directory() {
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
                    entry: 0,
                    offset: 0,
                    is_dir: true,
                });
                return OpenResponse {
                    header: VfsReplyHeader::ok(
                        VfsOpcode::Open,
                        req.header.request_id,
                        req.header.pid,
                        OpenResponse::payload_size(),
                    ),
                    handle,
                };
            }
            return fail(VfsError::IsDirectory);
        }
        if req.flags.is_directory() {
            return fail(VfsError::NotDirectory);
        }
        if name.len() > D1_NAME_LEN {
            return fail(VfsError::NotFound);
        }
        let entry_index = match self.entries[..self.entry_count].iter().position(|entry| {
            entry.name_len as usize == name.len() && entry.name[..name.len()] == *name
        }) {
            Some(index) => index,
            None => return fail(VfsError::NotFound),
        };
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
            is_dir: false,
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
        if open.is_dir {
            return fail(VfsError::IsDirectory);
        }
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
        let mut sector = [0u8; D1_SECTOR_SIZE];
        while copied < count {
            let file_offset = open.offset + copied as u64;
            let sector_delta = file_offset / D1_SECTOR_SIZE as u64;
            let lba = match entry.lba_start.checked_add(sector_delta) {
                Some(lba) => lba,
                None => return fail(VfsError::IoError),
            };
            if let Err(error) = (self.read_sector)(lba, &mut sector) {
                return fail(error);
            }
            let within_sector = (file_offset % D1_SECTOR_SIZE as u64) as usize;
            let chunk = core::cmp::min(count - copied, D1_SECTOR_SIZE - within_sector);
            destination[copied..copied + chunk]
                .copy_from_slice(&sector[within_sector..within_sector + chunk]);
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

    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        WriteResponse {
            header: Self::readonly_header(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
            ),
            bytes: 0,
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
        if open.is_dir {
            // rewinddir: Seek(Set, 0) resets the enumeration cursor to the
            // first entry. Any other seek on a directory stays unpositionable
            // and fails IsDirectory, keeping the read-only dir guard.
            if req.whence == SeekWhence::Set && req.offset == 0 {
                self.handles[index].as_mut().unwrap().offset = 0;
                return SeekResponse {
                    header: VfsReplyHeader::ok(
                        VfsOpcode::Seek,
                        req.header.request_id,
                        req.header.pid,
                        SeekResponse::payload_size(),
                    ),
                    offset: 0,
                };
            }
            return fail(VfsError::IsDirectory, 0);
        }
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
        if open.is_dir {
            return StatResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::Stat,
                    req.header.request_id,
                    req.header.pid,
                    StatResponse::payload_size(),
                ),
                stat: FileStat::new(
                    FileType::Dir,
                    0,
                    FileMode::new_directory(0o555),
                    2,
                ),
            };
        }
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
        let fail = |error| ReadDirResponse {
            header: Self::error_header(
                VfsOpcode::ReadDir,
                req.header.request_id,
                req.header.pid,
                error,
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
        };
        let index = match self.handle_index(req.handle, req.header.pid) {
            Some(index) => index,
            None => return fail(VfsError::BadHandle),
        };
        let open = self.handles[index].unwrap();
        if !open.is_dir {
            return fail(VfsError::NotDirectory);
        }
        let cursor = open.offset as usize;
        if cursor >= self.entry_count {
            return ReadDirResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::ReadDir,
                    req.header.request_id,
                    req.header.pid,
                    ReadDirResponse::payload_size(),
                ),
                entry: VfsDirEntry {
                    file_type: FileType::Unknown,
                    name_len: 0,
                    reserved: 0,
                    size: 0,
                    name: [0; VFS_DIRENT_NAME_MAX],
                },
                has_entry: 0,
                end_of_dir: 1,
                reserved: 0,
            };
        }
        let entry = self.entries[cursor];
        let mut name = [0u8; VFS_DIRENT_NAME_MAX];
        let name_len = entry.name_len as usize;
        name[..name_len].copy_from_slice(&entry.name[..name_len]);
        self.handles[index].as_mut().unwrap().offset += 1;
        ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                req.header.request_id,
                req.header.pid,
                ReadDirResponse::payload_size(),
            ),
            entry: VfsDirEntry {
                file_type: FileType::File,
                name_len: name_len as u16,
                reserved: 0,
                size: entry.byte_len,
                name,
            },
            has_entry: 1,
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
            // Zeroed error body, matching the typed error shape
            // `ObserveHandleMoveResponse::validate` requires (wave-10).
            delivery_id: 0,
            source_handle: 0,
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

/// In-memory D1 sector image owned by a [`D1BlockDriver`]: the
/// same `Vec<[u8; D1_SECTOR_SIZE]>` shape the host tests use for
/// [`BlockVfsTransport`] sector readers. Owned (not `Rc`-shared)
/// so `VfsServer` stays `Send` and its `Clone` keeps the existing
/// deep-copy semantics of the filesystem pool.
pub type D1SectorImage = Vec<[u8; D1_SECTOR_SIZE]>;

/// Writable block driver composing a D1 sector image with the
/// [`VfsServer`](crate::server::VfsServer) driver registry.
///
/// The server has no `FsDriver` trait: `DriverRegistry` holds the
/// concrete `MockFsDriver` and `FsPool` holds one `InMemoryMockFs`
/// per driver, and every dispatch handler is written against that
/// pair. This driver therefore composes at the registration seam
/// instead of replacing the dispatch seam:
///
/// * [`D1BlockDriver::seed`] parses the sector image with the same
///   validation as the read-only transport and populates the
///   driver's `InMemoryMockFs` from the sectors.
/// * [`D1BlockDriver::flush`] writes the filesystem's root regular
///   files back into the sector image (superblock sector plus data
///   sectors, in place). The block-backed `MockFsDriver` calls it
///   after every successful mutating driver operation (open with
///   create/truncate, create, write, mkdir, unlink, rmdir, rename),
///   so accepted mutations are sector-backed before the operation
///   returns — on both the `VfsServer` handler path and the
///   in-process transport's direct driver path. Reads are served
///   from the seeded filesystem, which is coherent because the
///   image has a single writer (this driver) while mounted.
///
/// Limits inherited from the server filesystem seam: at most
/// [`D1_MAX_ENTRIES`] flat regular files, names up to
/// [`D1_NAME_LEN`] bytes with no `/`, and file contents up to
/// [`VFS_MOCK_MAX_FILE_SIZE`] bytes (4096, the coherent wire/memory
/// bound; a D1 image with at least 9 sectors holds one such file).
/// State the D1 format cannot
/// represent (subdirectories, a seventh file) fails `flush` with
/// [`VfsError::Unsupported`] before any sector is touched; larger
/// D1 files remain available through the standalone read-only
/// [`BlockVfsTransport`].
#[derive(Clone)]
pub struct D1BlockDriver {
    sectors: D1SectorImage,
}

impl D1BlockDriver {
    /// Validate the image superblock, retaining the sectors for
    /// seeding and flushing.
    pub fn new(sectors: D1SectorImage) -> VfsResult<Self> {
        let sector0 = sectors.first().ok_or(VfsError::InvalidInput)?;
        parse_d1_superblock(sector0)?;
        Ok(Self { sectors })
    }

    /// The sector image backing this driver.
    pub fn sectors(&self) -> &D1SectorImage {
        &self.sectors
    }

    /// Consume the driver, returning its sector image (the reopen
    /// or standalone-transport handle).
    pub fn into_sectors(self) -> D1SectorImage {
        self.sectors
    }

    /// Populate `fs` (expected fresh from the pool) with the image
    /// entries, in superblock order, owned by the system principal
    /// with mode `0644` (the D1 format stores no owner or mode).
    ///
    /// # Errors
    ///
    /// * `InvalidInput` if the superblock no longer validates.
    /// * `IoError` if an entry extent falls outside the image.
    /// * `FileTooLarge` if an entry exceeds the server filesystem
    ///   file-size limit; seeding stops at that entry.
    pub fn seed(&self, fs: &mut InMemoryMockFs) -> VfsResult<()> {
        let borrowed = &self.sectors;
        let sector0 = borrowed.first().ok_or(VfsError::InvalidInput)?;
        let (entries, entry_count) = parse_d1_superblock(sector0)?;
        for entry in &entries[..entry_count] {
            if entry.byte_len > VFS_MOCK_MAX_FILE_SIZE as u64 {
                return Err(VfsError::FileTooLarge);
            }
            let name = &entry.name[..entry.name_len as usize];
            let mut data = Vec::with_capacity(entry.byte_len as usize);
            let sector_count =
                entry.byte_len.div_ceil(D1_SECTOR_SIZE as u64);
            for delta in 0..sector_count {
                let lba = entry.lba_start + delta;
                let sector = borrowed
                    .get(lba as usize)
                    .ok_or(VfsError::IoError)?;
                let wanted = core::cmp::min(
                    D1_SECTOR_SIZE as u64,
                    entry.byte_len - data.len() as u64,
                ) as usize;
                data.extend_from_slice(&sector[..wanted]);
            }
            let mut path: Vec<u8> = Vec::with_capacity(name.len() + 1);
            path.push(b'/');
            path.extend_from_slice(name);
            let normalized = normalize_path_bytes(&path)?;
            fs.create_file(
                &normalized,
                FileMode::new_regular(0o644),
                &data,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )?;
        }
        Ok(())
    }

    /// Write the filesystem's root regular files back into the
    /// sector image, in directory order.
    ///
    /// Data sectors are laid out from LBA 1 in that order and the
    /// superblock sector is rewritten last, so the image validates
    /// under [`parse_d1_superblock`] (and therefore under
    /// [`BlockVfsTransport`]) at every observable point. The image
    /// vector is resized in place to the laid-out length.
    ///
    /// # Errors
    ///
    /// * `Unsupported` if the root holds a subdirectory or more
    ///   than [`D1_MAX_ENTRIES`] files, or a name the D1 format
    ///   cannot represent. No sector is modified in this case: the
    ///   whole filesystem is validated and collected first.
    pub fn flush(&mut self, fs: &InMemoryMockFs) -> VfsResult<()> {
        let root = MockNodeId::new(1);
        let mut files: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut index = 0u32;
        while let Some(entry) = fs.read_dir_entry(root, index)? {
            index += 1;
            if entry.file_type != FileType::File {
                return Err(VfsError::Unsupported);
            }
            if entry.name_len == 0 || entry.name_len as usize > D1_NAME_LEN {
                return Err(VfsError::Unsupported);
            }
            let name_len = entry.name_len as usize;
            let name = &entry.name[..name_len];
            if name
                .iter()
                .any(|&byte| !byte.is_ascii() || byte == b'/' || byte == 0)
            {
                return Err(VfsError::Unsupported);
            }
            if files.len() >= D1_MAX_ENTRIES {
                return Err(VfsError::Unsupported);
            }
            let mut path: Vec<u8> = Vec::with_capacity(name_len + 1);
            path.push(b'/');
            path.extend_from_slice(name);
            let normalized = normalize_path_bytes(&path)?;
            let id = fs.lookup(&normalized)?;
            let mut data = alloc::vec![0u8; entry.size as usize];
            let got = fs.read_data(id, 0, &mut data)?;
            data.truncate(got as usize);
            files.push((name.to_vec(), data));
        }

        // Assign contiguous extents from LBA 1 in directory order.
        // A zero-length file keeps the next LBA (which parses fine:
        // the transport only rejects LBA 0 and zero-sector extents
        // never overlap).
        let mut lbas: Vec<u64> = Vec::with_capacity(files.len());
        let mut next_lba = 1u64;
        for (_, data) in &files {
            lbas.push(next_lba);
            next_lba += (data.len() as u64).div_ceil(D1_SECTOR_SIZE as u64);
        }
        let needed = (next_lba as usize).max(1);

        let sectors = &mut self.sectors;
        sectors.resize(needed, [0u8; D1_SECTOR_SIZE]);
        for (file_index, (_, data)) in files.iter().enumerate() {
            let lba = lbas[file_index] as usize;
            for (chunk_index, chunk) in data.chunks(D1_SECTOR_SIZE).enumerate() {
                let sector = &mut sectors[lba + chunk_index];
                sector.fill(0);
                sector[..chunk.len()].copy_from_slice(chunk);
            }
        }
        let mut sector0 = [0u8; D1_SECTOR_SIZE];
        sector0[0..8].copy_from_slice(D1_MAGIC);
        sector0[8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
        for (file_index, ((name, data), lba)) in files.iter().zip(lbas.iter()).enumerate() {
            let base = D1_ENTRIES_OFFSET + file_index * D1_ENTRY_SIZE;
            sector0[base..base + name.len()].copy_from_slice(name);
            sector0[base + D1_NAME_LEN..base + D1_NAME_LEN + 8]
                .copy_from_slice(&lba.to_le_bytes());
            sector0[base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE]
                .copy_from_slice(&(data.len() as u64).to_le_bytes());
        }
        sectors[0] = sector0;
        sectors.truncate(needed);
        Ok(())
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
    ) -> BlockVfsTransport<impl FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>> {
        BlockVfsTransport::new(move |lba, output| {
            let source = sectors.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        })
        .unwrap()
    }

    fn open<F>(transport: &mut BlockVfsTransport<F>, path: &[u8]) -> OpenResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        })
    }

    fn read<F>(
        transport: &mut BlockVfsTransport<F>,
        handle: VfsHandle,
        output: &mut [u8],
    ) -> ReadResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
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
        let missing = BlockVfsTransport::new(|_, _: &mut [u8; D1_SECTOR_SIZE]| {
            Err(VfsError::IoError)
        });
        assert!(matches!(missing, Err(VfsError::IoError)));

        let mut bad_magic = [[0u8; D1_SECTOR_SIZE]; 1];
        bad_magic[0][8..12].copy_from_slice(&1u32.to_le_bytes());
        let malformed = BlockVfsTransport::new(move |_, output| {
            output.copy_from_slice(&bad_magic[0]);
            Ok(())
        });
        assert!(matches!(malformed, Err(VfsError::InvalidInput)));

        let mut too_many = [[0u8; D1_SECTOR_SIZE]; 1];
        too_many[0][0..8].copy_from_slice(D1_MAGIC);
        too_many[0][8..12].copy_from_slice(&7u32.to_le_bytes());
        let malformed = BlockVfsTransport::new(move |_, output| {
            output.copy_from_slice(&too_many[0]);
            Ok(())
        });
        assert!(matches!(malformed, Err(VfsError::InvalidInput)));
    }

    #[test]
    fn rejects_nonzero_reserved_and_malformed_names() {
        let mut reserved = image(&[]);
        reserved[0][12] = 1;
        assert!(matches!(
            BlockVfsTransport::new(move |_, output| {
                output.copy_from_slice(&reserved[0]);
                Ok(())
            }),
            Err(VfsError::InvalidInput)
        ));

        let mut bad_name = image(&[(b"ok", 1, b"")]);
        let base = D1_ENTRIES_OFFSET;
        bad_name[0][base + 2] = 0;
        bad_name[0][base + 3] = b'x';
        assert!(matches!(
            BlockVfsTransport::new(move |_, output| {
                output.copy_from_slice(&bad_name[0]);
                Ok(())
            }),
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
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));

        let response = transport.send_readdir(&ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                8,
                PID,
                ReadDirRequest::payload_size(),
            ),
            handle: VfsHandle::INVALID,
        });
        assert_eq!(error(response.header), Some(VfsError::BadHandle));
    }

    fn open_dir<F>(transport: &mut BlockVfsTransport<F>, path: &[u8]) -> OpenResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 10, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::READ | OpenFlags::DIRECTORY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        })
    }

    fn readdir<F>(transport: &mut BlockVfsTransport<F>, handle: VfsHandle) -> ReadDirResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_readdir(&ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                11,
                PID,
                ReadDirRequest::payload_size(),
            ),
            handle,
        })
    }

    fn dir_name(response: &ReadDirResponse) -> Vec<u8> {
        response.entry.name[..response.entry.name_len as usize].to_vec()
    }

    #[test]
    fn readdir_lists_entries_including_hello_txt() {
        let mut transport = transport(image(&[
            (b"hello.txt", 1, b"hi"),
            (b"second", 2, b"xy"),
        ]));
        let dir = open_dir(&mut transport, b"/");
        assert!(dir.header.result.is_ok());

        let first = readdir(&mut transport, dir.handle);
        assert!(first.header.result.is_ok());
        assert_eq!(first.has_entry, 1);
        assert_eq!(first.end_of_dir, 0);
        assert_eq!(dir_name(&first), b"hello.txt");
        assert_eq!(first.entry.file_type, FileType::File);
        assert_eq!(first.entry.size, 2);
        first.entry.validate().unwrap();

        let second = readdir(&mut transport, dir.handle);
        assert!(second.header.result.is_ok());
        assert_eq!(second.has_entry, 1);
        assert_eq!(dir_name(&second), b"second");

        let eof = readdir(&mut transport, dir.handle);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.has_entry, 0);
        assert_eq!(eof.end_of_dir, 1);
        // Repeated reads at EOF stay at EOF.
        let eof_again = readdir(&mut transport, dir.handle);
        assert_eq!(eof_again.has_entry, 0);
        assert_eq!(eof_again.end_of_dir, 1);
    }

    #[test]
    fn readdir_on_empty_image_reports_eof_immediately() {
        let mut transport = transport(image(&[]));
        let dir = open_dir(&mut transport, b"/");
        assert!(dir.header.result.is_ok());
        let response = readdir(&mut transport, dir.handle);
        assert!(response.header.result.is_ok());
        assert_eq!(response.has_entry, 0);
        assert_eq!(response.end_of_dir, 1);
        response.entry.validate_eof().unwrap();
    }

    #[test]
    fn block_replies_pass_typed_validate() {
        // Wave-10 parity: every success reply leaving the D1 transport
        // passes its typed validate(), including the EOF readdir shape
        // (validate_eof dispatch) and a maximum-length D1 name.
        let long_name: &[u8] = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(long_name.len(), D1_NAME_LEN);
        let mut transport = transport(image(&[(b"hello.txt", 1, b"hi"), (long_name, 2, b"z")]));

        let file = open(&mut transport, b"hello.txt");
        assert!(file.header.result.is_ok() && file.validate().is_ok());
        assert!(file.handle.is_valid());

        let stat = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 20, PID, StatRequest::payload_size()),
            handle: file.handle,
        });
        assert!(stat.header.result.is_ok() && stat.validate().is_ok());

        let seek = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 21, PID, SeekRequest::payload_size()),
            handle: file.handle,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(seek.header.result.is_ok() && seek.validate().is_ok());

        let mut out = [0u8; 2];
        let read = read(&mut transport, file.handle, &mut out);
        assert!(read.header.result.is_ok() && read.validate().is_ok());

        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                22,
                PID,
                CloseRequest::payload_size(),
            ),
            handle: file.handle,
        });
        assert!(close.header.result.is_ok() && close.validate().is_ok());

        let dir = open_dir(&mut transport, b"/");
        assert!(dir.header.result.is_ok() && dir.validate().is_ok());
        let first = readdir(&mut transport, dir.handle);
        assert!(first.header.result.is_ok() && first.validate().is_ok());
        let second = readdir(&mut transport, dir.handle);
        assert!(second.header.result.is_ok() && second.validate().is_ok());
        assert_eq!(second.entry.name_len as usize, D1_NAME_LEN);
        let eof = readdir(&mut transport, dir.handle);
        assert!(eof.header.result.is_ok() && eof.validate().is_ok());
        assert!(eof.entry.validate_eof().is_ok());
    }

    #[test]
    fn block_observe_and_delivery_error_replies_pass_typed_validate() {
        // Wave-10: delivery error replies carry zeroed bodies so the
        // full typed validate() accepts them (observe previously
        // echoed request ids into its error reply).
        let mut transport = transport(image(&[]));

        let observed = transport.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                30,
                PID,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 9,
            source_handle: 77,
        });
        assert_eq!(error(observed.header), Some(VfsError::Unsupported));
        assert_eq!(observed.delivery_id, 0);
        assert_eq!(observed.source_handle, 0);
        assert_eq!(observed.status, 0);
        assert!(observed.validate().is_ok());

        let offered = transport.send_offer_handle(&OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                31,
                PID,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(5),
            target_pid: PID,
            requested_rights: 0,
            delivery_mode: 1,
            reserved: 0,
        });
        assert!(offered.header.result.is_err() && offered.validate().is_ok());

        let claimed = transport.send_claim_handle(&ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                32,
                PID,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: 9,
        });
        assert!(claimed.header.result.is_err() && claimed.validate().is_ok());

        let cancelled = transport.send_cancel_handle(&CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                33,
                PID,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: 9,
        });
        assert!(cancelled.header.result.is_err() && cancelled.validate().is_ok());

        let ack_move = transport.send_acknowledge_handle_move(&AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                34,
                PID,
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: 9,
            source_handle: 77,
            status: 2,
            reserved0: 0,
            reserved1: 0,
        });
        assert!(ack_move.header.result.is_err() && ack_move.validate().is_ok());

        let ack_claim =
            transport.send_acknowledge_handle_claim(&AcknowledgeHandleClaimRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::AcknowledgeHandleClaim,
                    35,
                    PID,
                    AcknowledgeHandleClaimRequest::payload_size(),
                ),
                delivery_id: 9,
                target_handle: 78,
            });
        assert!(ack_claim.header.result.is_err() && ack_claim.validate().is_ok());
    }

    // -- Wave-11 cross-layer validate-clean invariant (block layer) -------
    //
    // Per the wave-9/10 split: a plain-op SUCCESS reply must pass its
    // full typed `validate()`; a plain-op ERROR reply must pass
    // `header.validate()` (payload_size == 0, zeroed body). Delivery
    // replies must pass the full typed `validate()` in both shapes.
    // The helpers below encode exactly that split so every reply the
    // battery elicits is checked the way the client checks it.

    fn wave11_check_plain(header: VfsReplyHeader, typed: VfsResult<()>, ctx: &str) {
        if header.result.is_ok() {
            assert_eq!(
                header.result,
                crate::error::VfsResultCode::SUCCESS,
                "{ctx}"
            );
            assert!(
                typed.is_ok(),
                "{ctx}: plain success reply failed typed validate: {typed:?}"
            );
        } else {
            assert!(
                header.validate().is_ok(),
                "{ctx}: plain error reply failed header validate"
            );
            assert_eq!(header.payload_size, 0, "{ctx}: error payload_size");
        }
    }

    fn wave11_check_delivery(header: VfsReplyHeader, typed: VfsResult<()>, ctx: &str) {
        assert!(
            typed.is_ok(),
            "{ctx}: delivery reply failed typed validate: {typed:?}"
        );
        if header.result.is_err() {
            assert_eq!(header.payload_size, 0, "{ctx}: delivery error payload");
        }
    }

    fn wave11_block_battery<F>(transport: &mut BlockVfsTransport<F>, file: Option<&[u8]>)
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        // Delivery ops: unsupported by construction on the D1 transport,
        // so every reply is the typed error shape (zeroed body).
        let rsp = transport.send_offer_handle(&OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                900,
                PID,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(5),
            target_pid: PID,
            requested_rights: 0,
            delivery_mode: 1,
            reserved: 0,
        });
        wave11_check_delivery(rsp.header, rsp.validate(), "block offer");
        let rsp = transport.send_claim_handle(&ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                901,
                PID,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: 9,
        });
        wave11_check_delivery(rsp.header, rsp.validate(), "block claim");
        let rsp = transport.send_cancel_handle(&CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                902,
                PID,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: 9,
        });
        wave11_check_delivery(rsp.header, rsp.validate(), "block cancel");
        let rsp = transport.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                903,
                PID,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 9,
            source_handle: 77,
        });
        wave11_check_delivery(rsp.header, rsp.validate(), "block observe");
        let rsp = transport.send_acknowledge_handle_move(&AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                904,
                PID,
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: 9,
            source_handle: 77,
            status: 2,
            reserved0: 0,
            reserved1: 0,
        });
        wave11_check_delivery(rsp.header, rsp.validate(), "block ack-move");
        let rsp =
            transport.send_acknowledge_handle_claim(&AcknowledgeHandleClaimRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::AcknowledgeHandleClaim,
                    905,
                    PID,
                    AcknowledgeHandleClaimRequest::payload_size(),
                ),
                delivery_id: 9,
                target_handle: 78,
            });
        wave11_check_delivery(rsp.header, rsp.validate(), "block ack-claim");

        // Read-only plain errors: write/create/mkdir/unlink/rmdir/rename.
        let dummy = b"x";
        let dummy_ref = PathRef::new(dummy.as_ptr() as u64, 1);
        let rsp = transport.send_write(&WriteRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Write,
                910,
                PID,
                WriteRequest::payload_size(),
            ),
            handle: VfsHandle::INVALID,
            buf: BufferRef::EMPTY,
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block write readonly");
        assert_eq!(rsp.bytes, 0);
        let rsp = transport.send_create(&CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                911,
                PID,
                CreateRequest::payload_size(),
            ),
            path: dummy_ref,
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            reserved: 0,
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block create readonly");
        assert_eq!(rsp.handle, VfsHandle::INVALID);
        let rsp = transport.send_mkdir(&MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                912,
                PID,
                MkdirRequest::payload_size(),
            ),
            path: dummy_ref,
            mode: FileMode::empty(),
            reserved: 0,
            _pad: [0; 4],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block mkdir readonly");
        let rsp = transport.send_unlink(&UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                913,
                PID,
                UnlinkRequest::payload_size(),
            ),
            path: dummy_ref,
            flags: 0,
            _pad: [0; 4],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block unlink readonly");
        let rsp = transport.send_rmdir(&RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rmdir,
                914,
                PID,
                RmdirRequest::payload_size(),
            ),
            path: dummy_ref,
            flags: 0,
            _pad: [0; 4],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block rmdir readonly");
        let rsp = transport.send_rename(&RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                915,
                PID,
                RenameRequest::payload_size(),
            ),
            old_path: dummy_ref,
            new_path: dummy_ref,
            flags: 0,
            _pad: [0; 4],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block rename readonly");

        // Missing-name open is a plain error shape on every state.
        let rsp = open(transport, b"__wave11_absent__");
        wave11_check_plain(rsp.header, rsp.validate(), "block open missing");
        assert_eq!(rsp.handle, VfsHandle::INVALID);

        // Directory open + full enumeration: every entry reply (and the
        // final EOF reply) must pass the full typed validate, and the
        // emitted name_len must respect the construction bound. The D1
        // constructor derives name_len from the first NUL in a 64-byte
        // field, so `1..=64` holds by construction ("walker owns
        // names" does not excuse a >64 emission at this layer).
        let dir_rsp = open_dir(transport, b"/");
        wave11_check_plain(dir_rsp.header, dir_rsp.validate(), "block open dir");
        assert!(dir_rsp.header.result.is_ok());
        let dir = dir_rsp.handle;
        let mut saw_eof = false;
        for _ in 0..=D1_MAX_ENTRIES {
            let rsp = readdir(transport, dir);
            wave11_check_plain(rsp.header, rsp.validate(), "block readdir");
            assert!(rsp.header.result.is_ok());
            if rsp.has_entry == 1 {
                assert_eq!(rsp.end_of_dir, 0);
                assert!(
                    (1..=VFS_DIRENT_NAME_MAX as u16).contains(&rsp.entry.name_len),
                    "block readdir name_len {} past construction bound",
                    rsp.entry.name_len
                );
                assert!(
                    rsp.entry.validate().is_ok(),
                    "block readdir entry failed entry validate"
                );
            } else {
                assert_eq!(rsp.has_entry, 0);
                assert_eq!(rsp.end_of_dir, 1);
                assert!(rsp.entry.validate_eof().is_ok());
                saw_eof = true;
                break;
            }
        }
        assert!(saw_eof, "block readdir must reach EOF within MAX+1 reads");

        let rsp = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 920, PID, StatRequest::payload_size()),
            handle: dir,
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block stat dir");
        assert!(rsp.header.result.is_ok());

        // Seek on a directory: rewind (Set 0) succeeds; anything else is
        // a plain error shape.
        let rsp = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 921, PID, SeekRequest::payload_size()),
            handle: dir,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block seek dir rewind");
        assert!(rsp.header.result.is_ok());
        let rsp = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 922, PID, SeekRequest::payload_size()),
            handle: dir,
            offset: 1,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block seek dir nonzero");

        let mut one = [0u8; 1];
        let rsp = read(transport, dir, &mut one);
        wave11_check_plain(rsp.header, rsp.validate(), "block read dir");
        assert_eq!(rsp.bytes, 0);

        let rsp = readdir(transport, VfsHandle::INVALID);
        wave11_check_plain(rsp.header, rsp.validate(), "block readdir bad handle");

        if let Some(name) = file {
            let opened = open(transport, name);
            wave11_check_plain(opened.header, opened.validate(), "block open file");
            assert!(opened.header.result.is_ok() && opened.handle.is_valid());
            let fh = opened.handle;

            let rsp = transport.send_stat(&StatRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Stat,
                    930,
                    PID,
                    StatRequest::payload_size(),
                ),
                handle: fh,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block stat file");
            assert!(rsp.header.result.is_ok());

            // Seek End is adaptive: a corrupt huge byte_len makes the
            // target exceed i64::MAX and the error shape must validate
            // at header level; ordinary files succeed typed-clean.
            let rsp = transport.send_seek(&SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    931,
                    PID,
                    SeekRequest::payload_size(),
                ),
                handle: fh,
                offset: 0,
                whence: SeekWhence::End,
                _pad: [0; 7],
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block seek end");
            let rsp = transport.send_seek(&SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    932,
                    PID,
                    SeekRequest::payload_size(),
                ),
                handle: fh,
                offset: 0,
                whence: SeekWhence::Set,
                _pad: [0; 7],
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block seek set0");
            assert!(rsp.header.result.is_ok());
            let rsp = transport.send_seek(&SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    933,
                    PID,
                    SeekRequest::payload_size(),
                ),
                handle: fh,
                offset: -1,
                whence: SeekWhence::Set,
                _pad: [0; 7],
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block seek negative");

            let mut buf = [0u8; 4];
            let rsp = read(transport, fh, &mut buf);
            wave11_check_plain(rsp.header, rsp.validate(), "block read file");
            if rsp.header.result.is_ok() {
                assert!(rsp.bytes <= 4);
            } else {
                assert_eq!(rsp.bytes, 0);
            }

            let rsp = transport.send_write(&WriteRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Write,
                    934,
                    PID,
                    WriteRequest::payload_size(),
                ),
                handle: fh,
                buf: BufferRef::new(buf.as_ptr() as u64, 1),
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block write file");
            assert_eq!(rsp.bytes, 0);

            let rsp = readdir(transport, fh);
            wave11_check_plain(rsp.header, rsp.validate(), "block readdir file");

            // Bad-handle plain errors on the handle-bound ops.
            let rsp = transport.send_stat(&StatRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Stat,
                    935,
                    PID,
                    StatRequest::payload_size(),
                ),
                handle: VfsHandle::INVALID,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block stat bad handle");
            let rsp = transport.send_seek(&SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    936,
                    PID,
                    SeekRequest::payload_size(),
                ),
                handle: VfsHandle::INVALID,
                offset: 0,
                whence: SeekWhence::Set,
                _pad: [0; 7],
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block seek bad handle");
            let mut probe = [0u8; 1];
            let rsp = read(transport, VfsHandle::INVALID, &mut probe);
            wave11_check_plain(rsp.header, rsp.validate(), "block read bad handle");

            let rsp = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    937,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle: fh,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block close file");
            assert!(rsp.header.result.is_ok());
            let rsp = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    938,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle: fh,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block close closed file");
        } else {
            // Empty image: the bad-handle battery stands in for file ops.
            let mut probe = [0u8; 1];
            let rsp = read(transport, VfsHandle::INVALID, &mut probe);
            wave11_check_plain(rsp.header, rsp.validate(), "block read bad handle empty");
            let rsp = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    940,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle: VfsHandle::INVALID,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block close bad handle empty");
        }

        let rsp = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                941,
                PID,
                CloseRequest::payload_size(),
            ),
            handle: dir,
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block close dir");
        assert!(rsp.header.result.is_ok());
        let rsp = readdir(transport, dir);
        wave11_check_plain(rsp.header, rsp.validate(), "block readdir closed dir");
    }

    #[test]
    fn wave11_block_every_reply_validates_across_driver_states() {
        // Empty image: immediate EOF, no file to open.
        wave11_block_battery(&mut transport(image(&[])), None);
        // Single zero-length file.
        wave11_block_battery(
            &mut transport(image(&[(b"empty", 1, b"")])),
            Some(b"empty"),
        );
        // Full image: D1_MAX_ENTRIES entries, one with a 64-byte name.
        let long_name: &[u8] = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(long_name.len(), D1_NAME_LEN);
        wave11_block_battery(
            &mut transport(image(&[
                (b"f0", 1, b"zero"),
                (b"f1", 2, b""),
                (b"f2", 3, b"abc"),
                (long_name, 4, b"z"),
                (b"f4", 5, b"hello"),
                (b"f5", 6, b"xy"),
            ])),
            Some(b"f0"),
        );
    }

    #[test]
    fn wave11_block_corrupt_extents_still_validate_clean() {
        // Wave-7 boundary byte_len (largest length whose sector rounding
        // does not overflow) constructs; seek-to-end then overflows
        // i64 and must degrade to the header-valid error shape.
        let mut sectors = image(&[(b"alpha", 1, b"aa")]);
        let base0 = D1_ENTRIES_OFFSET;
        sectors[0][base0 + 72..base0 + 80].copy_from_slice(&(u64::MAX - 511).to_le_bytes());
        wave11_block_battery(&mut transport(sectors), Some(b"alpha"));

        // lba_start == u64::MAX with byte_len == 0 constructs (wave-7
        // matrix): reads are zero-length successes, stat is typed-clean.
        let mut sectors = image(&[(b"alpha", 1, b"aa"), (b"beta", 2, b"bb")]);
        let base1 = D1_ENTRIES_OFFSET + D1_ENTRY_SIZE;
        sectors[0][base1 + 64..base1 + 72].copy_from_slice(&u64::MAX.to_le_bytes());
        sectors[0][base1 + 72..base1 + 80].copy_from_slice(&0u64.to_le_bytes());
        wave11_block_battery(&mut transport(sectors.clone()), Some(b"alpha"));
        wave11_block_battery(&mut transport(sectors), Some(b"beta"));
    }

    #[test]
    fn wave11_block_corrupt_count_images_refuse_construction() {
        // Corrupt counts (wave-7 header matrix) refuse in the
        // constructor, so the transport emits no replies at all rather
        // than a malformed one: counts past D1_MAX_ENTRIES trip the
        // count check; counts below/above the two live entries trip
        // the nonzero-tail / zero-name checks.
        let base = image(&[(b"alpha", 1, b"aa"), (b"beta", 2, b"bbb")]);
        for count in [0u32, 1, 3, 6, 7, 8, 100, u32::MAX] {
            let mut mutated = base.clone();
            mutated[0][8..12].copy_from_slice(&count.to_le_bytes());
            assert_constructor_refuses(
                mutated,
                &std::format!("wave11 corrupt count={count}"),
            );
        }
        assert!(assert_constructor_mutation(
            base.clone(),
            "wave11 control count=2"
        ));
    }

    #[test]
    fn wave11_block_full_handle_table_replies_validate() {
        let mut transport = transport(image(&[(b"file", 1, b"x")]));
        let mut handles = Vec::new();
        for _ in 0..D1_MAX_OPEN_HANDLES {
            let rsp = open(&mut transport, b"file");
            wave11_check_plain(rsp.header, rsp.validate(), "block open to full");
            assert!(rsp.header.result.is_ok());
            handles.push(rsp.handle);
        }
        // The (MAX+1)-th open is a header-valid plain error, and the
        // live handles keep answering typed-clean.
        let extra = open(&mut transport, b"file");
        wave11_check_plain(extra.header, extra.validate(), "block open past full");
        assert!(extra.header.result.is_err());
        assert_eq!(extra.handle, VfsHandle::INVALID);
        let rsp = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 950, PID, StatRequest::payload_size()),
            handle: handles[0],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block stat at full");
        assert!(rsp.header.result.is_ok());
        let rsp = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                951,
                PID,
                CloseRequest::payload_size(),
            ),
            handle: handles[0],
        });
        wave11_check_plain(rsp.header, rsp.validate(), "block close at full");
        assert!(rsp.header.result.is_ok());
        let rsp = open(&mut transport, b"file");
        wave11_check_plain(rsp.header, rsp.validate(), "block reopen after close");
        assert!(rsp.header.result.is_ok());
        let reopened = rsp.handle;
        for handle in handles.into_iter().skip(1).chain(core::iter::once(reopened)) {
            let rsp = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    952,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle,
            });
            wave11_check_plain(rsp.header, rsp.validate(), "block drain close");
            assert!(rsp.header.result.is_ok());
        }
    }

    #[test]
    fn readdir_refuses_invalid_and_file_handles() {
        let mut transport = transport(image(&[(b"hello.txt", 1, b"hi")]));
        let invalid = readdir(&mut transport, VfsHandle::INVALID);
        assert_eq!(error(invalid.header), Some(VfsError::BadHandle));

        let file = open(&mut transport, b"hello.txt").handle;
        let not_dir = readdir(&mut transport, file);
        assert_eq!(error(not_dir.header), Some(VfsError::NotDirectory));
    }

    #[test]
    fn directory_open_rules_and_dir_guards_hold() {
        let mut transport = transport(image(&[(b"hello.txt", 1, b"hi")]));
        // Root without O_DIRECTORY is a directory, not a missing file.
        let path = b"/";
        let without_flag = transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 12, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        assert_eq!(error(without_flag.header), Some(VfsError::IsDirectory));

        // O_DIRECTORY on a regular file is refused.
        let file_path = b"hello.txt";
        let file_as_dir = transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 13, PID, OpenRequest::payload_size()),
            path: PathRef::new(file_path.as_ptr() as u64, file_path.len() as u32),
            flags: OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        assert_eq!(error(file_as_dir.header), Some(VfsError::NotDirectory));

        // Byte and stat operations on a directory handle are typed.
        let dir = open_dir(&mut transport, b"/").handle;
        let mut output = [0u8; 4];
        assert_eq!(
            error(read(&mut transport, dir, &mut output).header),
            Some(VfsError::IsDirectory)
        );
        // Seek(Set, 0) on a directory rewinds the enumeration cursor.
        let rewind = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 14, PID, SeekRequest::payload_size()),
            handle: dir,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(rewind.header.result.is_ok());
        assert_eq!(rewind.offset, 0);
        // Any other positioning on a directory stays IsDirectory.
        for (whence, offset) in [
            (SeekWhence::Set, 1),
            (SeekWhence::Cur, 0),
            (SeekWhence::End, 0),
        ] {
            let seek = transport.send_seek(&SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    15,
                    PID,
                    SeekRequest::payload_size(),
                ),
                handle: dir,
                offset,
                whence,
                _pad: [0; 7],
            });
            assert_eq!(error(seek.header), Some(VfsError::IsDirectory));
        }
        let stat = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 15, PID, StatRequest::payload_size()),
            handle: dir,
        });
        assert!(stat.header.result.is_ok());
        assert_eq!(stat.stat.file_type, FileType::Dir);

        // The directory handle closes like any other handle.
        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, 16, PID, CloseRequest::payload_size()),
            handle: dir,
        });
        assert!(close.header.result.is_ok());
        assert_eq!(
            error(readdir(&mut transport, dir).header),
            Some(VfsError::BadHandle)
        );
    }

    #[test]
    fn seek_set_zero_rewinds_dir_cursor() {
        let mut transport = transport(image(&[
            (b"hello.txt", 1, b"hi"),
            (b"second", 2, b"xy"),
        ]));
        let dir = open_dir(&mut transport, b"/").handle;
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"hello.txt");
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"second");
        let eof = readdir(&mut transport, dir);
        assert_eq!((eof.has_entry, eof.end_of_dir), (0, 1));

        // Rewind from EOF back to the first entry.
        let rewind = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 20, PID, SeekRequest::payload_size()),
            handle: dir,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(rewind.header.result.is_ok());
        assert_eq!(rewind.offset, 0);
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"hello.txt");

        // Rewind is idempotent mid-enumeration.
        let again = transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 21, PID, SeekRequest::payload_size()),
            handle: dir,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(again.header.result.is_ok());
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"hello.txt");
    }

    #[test]
    fn driver_enumerate_then_open_reads_hello_txt() {
        // Host mirror of `virtio-blk-driver` run() with `storage-d1`:
        // enumerate the root through VfsClient, then open the listed
        // hello.txt and verify its content. hello.txt is deliberately not
        // the first entry so the walk must advance past other names.
        use crate::client::VfsClient;

        let expected = b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n";
        let sectors = image(&[(b"other", 1, b"zz"), (b"hello.txt", 2, expected)]);
        let mut client = VfsClient::new(PID, transport(sectors));

        let root = b"/";
        let root_fd = client
            .open(
                PathRef::new(root.as_ptr() as u64, root.len() as u32),
                OpenFlags::READ | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let mut listed = false;
        while let Some(entry) = client.readdir(root_fd).unwrap() {
            let len = entry.name_len as usize;
            if len == expected_name().len() && &entry.name[..len] == &expected_name()[..] {
                listed = true;
                break;
            }
        }
        assert!(listed);
        client.close(root_fd).unwrap();

        let path = expected_name();
        let fd = client
            .open(
                PathRef::new(path.as_ptr() as u64, path.len() as u32),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .unwrap();
        let mut content = [0u8; 128];
        let bytes = client
            .read(
                fd,
                BufferRef::new(content.as_mut_ptr() as u64, content.len() as u32),
            )
            .unwrap() as usize;
        client.close(fd).unwrap();
        assert_eq!(&content[..bytes], &expected[..]);
    }

    fn expected_name() -> &'static [u8] {
        b"hello.txt"
    }

    #[test]
    fn enumerate_without_hello_txt_lists_nothing_matching() {
        // The driver parks with `hello-not-listed` here; on host the same
        // walk ends at EOF with no match.
        use crate::client::VfsClient;

        let sectors = image(&[(b"other", 1, b"zz")]);
        let mut client = VfsClient::new(PID, transport(sectors));

        let root = b"/";
        let root_fd = client
            .open(
                PathRef::new(root.as_ptr() as u64, root.len() as u32),
                OpenFlags::READ | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let mut listed = false;
        while let Some(entry) = client.readdir(root_fd).unwrap() {
            let len = entry.name_len as usize;
            if len == expected_name().len() && &entry.name[..len] == &expected_name()[..] {
                listed = true;
                break;
            }
        }
        assert!(!listed);
        client.close(root_fd).unwrap();
    }

    #[test]
    fn multi_file_stat_walk_matches_dirent_sizes() {
        let big: Vec<u8> = (0..700).map(|index| (index % 251) as u8).collect();
        let expectations: &[(&[u8], &[u8])] = &[
            (b"empty", b""),
            (b"hello.txt", b"D1 filesystem"),
            (b"large", &big),
        ];
        let mut transport = transport(image(&[
            (b"empty", 1, b""),
            (b"hello.txt", 2, b"D1 filesystem"),
            (b"large", 3, &big),
        ]));

        // Enumerate the root directory exactly as the D1 driver does.
        let dir = open_dir(&mut transport, b"/");
        assert!(dir.header.result.is_ok());

        let mut seen = 0usize;
        let mut at_eof = false;
        for _ in 0..D1_MAX_ENTRIES + 1 {
            let response = readdir(&mut transport, dir.handle);
            assert!(response.header.result.is_ok());
            if response.has_entry == 0 {
                assert_eq!(response.end_of_dir, 1);
                at_eof = true;
                break;
            }
            let (want_name, want_data) = expectations[seen];
            assert_eq!(&dir_name(&response), want_name);
            assert_eq!(response.entry.file_type, FileType::File);
            assert_eq!(response.entry.size, want_data.len() as u64);
            response.entry.validate().unwrap();

            // Open each listed entry and verify stat length, then content.
            let opened = open(&mut transport, want_name);
            assert!(opened.header.result.is_ok());
            let stat = transport.send_stat(&StatRequest {
                header: VfsMessageHeader::new(VfsOpcode::Stat, 20, PID, StatRequest::payload_size()),
                handle: opened.handle,
            });
            assert!(stat.header.result.is_ok());
            assert_eq!(stat.stat.file_type, FileType::File);
            assert_eq!(stat.stat.size, want_data.len() as u64);
            assert_eq!(stat.stat.size, response.entry.size);

            let mut output = vec![0u8; want_data.len()];
            let bytes = read(&mut transport, opened.handle, &mut output).bytes as usize;
            assert_eq!(bytes, want_data.len());
            assert_eq!(&output, want_data);

            let close = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    21,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle: opened.handle,
            });
            assert!(close.header.result.is_ok());
            seen += 1;
        }
        assert!(at_eof);
        assert_eq!(seen, expectations.len());

        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, 22, PID, CloseRequest::payload_size()),
            handle: dir.handle,
        });
        assert!(close.header.result.is_ok());
    }

    #[test]
    fn write_path_refusal_matrix_is_read_only() {
        use crate::client::VfsClient;

        let mut transport = transport(image(&[(b"file", 1, b"data")]));

        // Transport level: every mutating op on the D1 path refuses ReadOnly.
        let write = transport.send_write(&WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 30, PID, WriteRequest::payload_size()),
            handle: VfsHandle::INVALID,
            buf: BufferRef::EMPTY,
        });
        assert_eq!(error(write.header), Some(VfsError::ReadOnly));

        let path = b"/newfile";
        let create = transport.send_create(&CreateRequest {
            header: VfsMessageHeader::new(VfsOpcode::Create, 31, PID, CreateRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            reserved: 0,
        });
        assert_eq!(error(create.header), Some(VfsError::ReadOnly));

        let mkdir = transport.send_mkdir(&MkdirRequest {
            header: VfsMessageHeader::new(VfsOpcode::Mkdir, 32, PID, MkdirRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            mode: FileMode::empty(),
            reserved: 0,
            _pad: [0; 4],
        });
        assert_eq!(error(mkdir.header), Some(VfsError::ReadOnly));

        let unlink = transport.send_unlink(&UnlinkRequest {
            header: VfsMessageHeader::new(VfsOpcode::Unlink, 33, PID, UnlinkRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: 0,
            _pad: [0; 4],
        });
        assert_eq!(error(unlink.header), Some(VfsError::ReadOnly));

        let rmdir = transport.send_rmdir(&RmdirRequest {
            header: VfsMessageHeader::new(VfsOpcode::Rmdir, 34, PID, RmdirRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags: 0,
            _pad: [0; 4],
        });
        assert_eq!(error(rmdir.header), Some(VfsError::ReadOnly));

        let new_path = b"/other";
        let rename = transport.send_rename(&RenameRequest {
            header: VfsMessageHeader::new(VfsOpcode::Rename, 35, PID, RenameRequest::payload_size()),
            old_path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            new_path: PathRef::new(new_path.as_ptr() as u64, new_path.len() as u32),
            flags: 0,
            _pad: [0; 4],
        });
        assert_eq!(error(rename.header), Some(VfsError::ReadOnly));

        // Open variants that imply mutation refuse with ReadOnly as well.
        for flags in [
            OpenFlags::WRITE,
            OpenFlags::RDWR,
            OpenFlags::CREATE,
            OpenFlags::TRUNC,
            OpenFlags::APPEND,
        ] {
            let existing = b"file";
            let response = transport.send_open(&OpenRequest {
                header: VfsMessageHeader::new(VfsOpcode::Open, 36, PID, OpenRequest::payload_size()),
                path: PathRef::new(existing.as_ptr() as u64, existing.len() as u32),
                flags,
                mode: FileMode::empty(),
                _pad: [0; 2],
            });
            assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        }

        // Client level over the D1 transport: mutating calls surface ReadOnly
        // and allocate no FD. Client `write` on a read-only FD is refused
        // locally with PermissionDenied before reaching the transport.
        let mut client = VfsClient::new(PID, transport);
        assert!(matches!(
            client.create(
                PathRef::new(path.as_ptr() as u64, path.len() as u32),
                OpenFlags::RDONLY,
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        ));
        assert_eq!(client.open_fd_count(), 0);
        assert!(matches!(
            client.mkdir(
                PathRef::new(path.as_ptr() as u64, path.len() as u32),
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            client.unlink(PathRef::new(path.as_ptr() as u64, path.len() as u32)),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            client.rmdir(PathRef::new(path.as_ptr() as u64, path.len() as u32)),
            Err(VfsError::ReadOnly)
        ));
        assert!(matches!(
            client.rename(
                PathRef::new(path.as_ptr() as u64, path.len() as u32),
                PathRef::new(new_path.as_ptr() as u64, new_path.len() as u32),
            ),
            Err(VfsError::ReadOnly)
        ));
        assert_eq!(client.open_fd_count(), 0);

        let existing = b"file";
        let fd = client
            .open(
                PathRef::new(existing.as_ptr() as u64, existing.len() as u32),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        let mut scratch = [0u8; 4];
        assert!(matches!(
            client.write(
                fd,
                BufferRef::new(scratch.as_mut_ptr() as u64, scratch.len() as u32),
            ),
            Err(VfsError::PermissionDenied)
        ));
        // The refused matrix changed nothing: the file still reads intact.
        let stat = client.stat(fd).unwrap();
        assert_eq!(stat.size, 4);
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn open_bytes_passes_resolved_path_to_block_transport() {
        use crate::client::VfsClient;

        let expected = b"D1 filesystem";
        let mut client = VfsClient::new(PID, transport(image(&[(b"hello.txt", 1, expected)])));
        // Messy-but-valid spellings resolve to the canonical flat name
        // before the exact-match block transport sees them.
        let cases: &[&[u8]] = &[
            b"/x/../hello.txt",
            b"//./hello.txt",
            b"/../hello.txt",
            b"hello.txt",
            b"./hello.txt",
            b"/hello.txt/",
            b"/hello.txt",
        ];
        for messy in cases {
            let fd = client
                .open_bytes(messy, OpenFlags::READ, FileMode::empty())
                .unwrap();
            let mut content = [0u8; 13];
            let bytes = client
                .read(fd, BufferRef::new(content.as_mut_ptr() as u64, content.len() as u32))
                .unwrap() as usize;
            assert_eq!(&content[..bytes], &expected[..], "path {messy:?}");
            client.close(fd).unwrap();
        }
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn rewind_after_messy_open_bytes_rereads_same_content() {
        use crate::client::VfsClient;

        let expected = b"D1 filesystem";
        let mut client = VfsClient::new(PID, transport(image(&[(b"hello.txt", 1, expected)])));
        let fd = client
            .open_bytes(b"//x/../hello.txt", OpenFlags::READ, FileMode::empty())
            .unwrap();
        let mut head = [0u8; 4];
        let n = client
            .read(fd, BufferRef::new(head.as_mut_ptr() as u64, head.len() as u32))
            .unwrap() as usize;
        assert_eq!(&head[..n], b"D1 f");
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let mut content = [0u8; 13];
        let bytes = client
            .read(fd, BufferRef::new(content.as_mut_ptr() as u64, content.len() as u32))
            .unwrap() as usize;
        assert_eq!(&content[..bytes], &expected[..]);
        // Rewinding again replays the same bytes: position state is
        // independent of the spelling used to open the file.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let mut again = [0u8; 13];
        let bytes = client
            .read(fd, BufferRef::new(again.as_mut_ptr() as u64, again.len() as u32))
            .unwrap() as usize;
        assert_eq!(&again[..bytes], &expected[..]);
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn dir_rewind_interplay_with_resolve_on_block_transport() {
        use crate::client::VfsClient;

        let mut client = VfsClient::new(
            PID,
            transport(image(&[(b"hello.txt", 1, b"hi"), (b"second", 2, b"xy")])),
        );
        // "//" resolves to "/" and opens the root for enumeration.
        let dir = client
            .open_bytes(b"//", OpenFlags::READ | OpenFlags::DIRECTORY, FileMode::empty())
            .unwrap();
        let first = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&first.name[..first.name_len as usize], b"hello.txt");

        // Rejected resolves send no IPC and allocate no FD: the
        // directory cursor must be undisturbed.
        assert_eq!(
            client.open_bytes(b"../escape", OpenFlags::READ, FileMode::empty()),
            Err(VfsError::PathEscapesRoot)
        );
        assert_eq!(
            client.open_bytes(b"/a/\x01/b", OpenFlags::READ, FileMode::empty()),
            Err(VfsError::ControlInPath)
        );
        assert_eq!(
            client.open_bytes(b"", OpenFlags::READ, FileMode::empty()),
            Err(VfsError::EmptyPath)
        );
        assert_eq!(client.open_fd_count(), 1);

        let second = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&second.name[..second.name_len as usize], b"second");
        assert!(client.readdir(dir).unwrap().is_none());

        // Rewinddir via Seek(Set, 0) restarts enumeration, idempotently.
        assert_eq!(client.seek(dir, 0, SeekWhence::Set).unwrap(), 0);
        let rewound = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&rewound.name[..rewound.name_len as usize], b"hello.txt");
        assert_eq!(client.seek(dir, 0, SeekWhence::Set).unwrap(), 0);
        let rewound_again = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&rewound_again.name[..rewound_again.name_len as usize], b"hello.txt");
        client.close(dir).unwrap();

        // Re-opening the root through a root-clamp spelling enumerates
        // the same first entry as the canonical "/".
        let reopened = client
            .open_bytes(b"/x/..", OpenFlags::READ | OpenFlags::DIRECTORY, FileMode::empty())
            .unwrap();
        let head = client.readdir(reopened).unwrap().unwrap();
        assert_eq!(&head.name[..head.name_len as usize], b"hello.txt");
        client.close(reopened).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    // -- Write-path refusal completeness (Wave-7 Lane 2) -------------------
    //
    // Every mutating operation reachable via `VfsClient` on the D1 block
    // transport must refuse with a typed error and leave zero observable
    // partial state: FD table, handle table (slots and handle ids), file
    // and directory cursors, namespace, and block bytes byte-identical.
    // (`truncate` has no standalone opcode; it is reachable only as
    // `OpenFlags::TRUNC` on open, covered below.)

    fn path_ref(path: &[u8]) -> PathRef {
        PathRef::new(path.as_ptr() as u64, path.len() as u32)
    }

    fn shared_transport(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> (
        BlockVfsTransport<impl FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>>,
        std::rc::Rc<std::cell::RefCell<Vec<[u8; D1_SECTOR_SIZE]>>>,
        std::rc::Rc<std::cell::Cell<u64>>,
    ) {
        let shared = std::rc::Rc::new(std::cell::RefCell::new(sectors));
        let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let sectors_in = shared.clone();
        let reads_in = reads.clone();
        let transport = BlockVfsTransport::new(move |lba, output| {
            reads_in.set(reads_in.get() + 1);
            let borrowed = sectors_in.borrow();
            let source = borrowed.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        })
        .unwrap();
        (transport, shared, reads)
    }

    fn open_flags<F>(
        transport: &mut BlockVfsTransport<F>,
        path: &[u8],
        flags: OpenFlags,
    ) -> OpenResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 40, PID, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags,
            mode: FileMode::empty(),
            _pad: [0; 2],
        })
    }

    fn seek<F>(
        transport: &mut BlockVfsTransport<F>,
        handle: VfsHandle,
        offset: i64,
        whence: SeekWhence,
    ) -> SeekResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 41, PID, SeekRequest::payload_size()),
            handle,
            offset,
            whence,
            _pad: [0; 7],
        })
    }

    fn write_attempt<F>(
        transport: &mut BlockVfsTransport<F>,
        handle: VfsHandle,
        buf: &[u8],
    ) -> WriteResponse
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        transport.send_write(&WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 42, PID, WriteRequest::payload_size()),
            handle,
            buf: BufferRef::new(buf.as_ptr() as u64, buf.len() as u32),
        })
    }

    #[test]
    fn refused_write_preserves_cursor_buffer_and_block_bytes() {
        let data = b"0123456789ABCDEF";
        let (mut transport, sectors, reads) =
            shared_transport(image(&[(b"file", 1, data), (b"second", 2, b"xy")]));
        let snapshot = sectors.borrow().clone();
        let handle = open(&mut transport, b"file").handle;

        // A refused write at a positioned cursor moves nothing, reads no
        // sector, writes no sector, and leaves the caller buffer intact.
        assert_eq!(seek(&mut transport, handle, 10, SeekWhence::Set).offset, 10);
        let reads_before = reads.get();
        let payload = *b"EVIL";
        let response = write_attempt(&mut transport, handle, &payload);
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.bytes, 0);
        assert_eq!(&payload, b"EVIL");
        assert_eq!(reads.get(), reads_before);
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 10);
        let mut out = [0u8; 6];
        assert_eq!(read(&mut transport, handle, &mut out).bytes, 6);
        assert_eq!(&out, b"ABCDEF");
        assert_eq!(*sectors.borrow(), snapshot);

        // Seek-then-write combo: the seek lands, the write refuses, and
        // the cursor stays exactly where the seek put it.
        assert_eq!(seek(&mut transport, handle, -2, SeekWhence::End).offset, 14);
        let response = write_attempt(&mut transport, handle, b"EVIL");
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.bytes, 0);
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 14);
        let mut tail = [0u8; 2];
        assert_eq!(read(&mut transport, handle, &mut tail).bytes, 2);
        assert_eq!(&tail, b"EF");

        // A write positioned past EOF refuses the same way: no extension,
        // no cursor movement, read still returns EOF.
        assert_eq!(seek(&mut transport, handle, 100, SeekWhence::Set).offset, 100);
        let response = write_attempt(&mut transport, handle, b"EVIL");
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 100);
        let mut eof = [0u8; 1];
        let eof_read = read(&mut transport, handle, &mut eof);
        assert!(eof_read.header.result.is_ok());
        assert_eq!(eof_read.bytes, 0);

        // A write on a directory handle refuses ReadOnly and leaves both
        // the enumeration cursor and the file cursor undisturbed.
        let dir = open_dir(&mut transport, b"/").handle;
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"file");
        let response = write_attempt(&mut transport, dir, b"EVIL");
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.bytes, 0);
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"second");
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 100);
        assert_eq!(*sectors.borrow(), snapshot);
    }

    #[test]
    fn refused_mutating_opens_consume_no_handle_slot_id_or_fd() {
        use crate::client::VfsClient;

        let (mut transport, sectors, reads) =
            shared_transport(image(&[(b"file", 1, b"data")]));
        let snapshot = sectors.borrow().clone();
        let first = open(&mut transport, b"file");
        assert!(first.header.result.is_ok());
        assert_eq!(first.handle.raw(), 1);

        // Every mutating flag combination (write/create/truncate/append,
        // alone and combined, on existing, missing, and root paths)
        // refuses ReadOnly before any slot or handle id is consumed.
        let reads_before = reads.get();
        let combos: &[(OpenFlags, &[u8])] = &[
            (OpenFlags::WRITE, b"file"),
            (OpenFlags::WRONLY, b"file"),
            (OpenFlags::RDWR, b"file"),
            (OpenFlags::READ | OpenFlags::WRITE, b"file"),
            (OpenFlags::CREATE, b"file"),
            (OpenFlags::READ | OpenFlags::CREATE, b"file"),
            (OpenFlags::READ | OpenFlags::CREATE | OpenFlags::EXCL, b"file"),
            (OpenFlags::TRUNC, b"file"),
            (OpenFlags::READ | OpenFlags::TRUNC, b"file"),
            (OpenFlags::APPEND, b"file"),
            (OpenFlags::READ | OpenFlags::APPEND, b"file"),
            (
                OpenFlags::RDWR
                    | OpenFlags::CREATE
                    | OpenFlags::EXCL
                    | OpenFlags::TRUNC
                    | OpenFlags::APPEND,
                b"file",
            ),
            (OpenFlags::WRITE | OpenFlags::DIRECTORY, b"/"),
            (OpenFlags::CREATE, b"/"),
            (OpenFlags::RDWR | OpenFlags::CREATE, b"newfile"),
            (OpenFlags::TRUNC, b"newfile"),
            (OpenFlags::READ | OpenFlags::TRUNC, b"newfile"),
        ];
        for (flags, path) in combos {
            let response = open_flags(&mut transport, path, *flags);
            assert_eq!(
                error(response.header),
                Some(VfsError::ReadOnly),
                "flags={flags:?} path={path:?}"
            );
            assert_eq!(response.handle, VfsHandle::INVALID);
        }
        assert_eq!(reads.get(), reads_before);

        // The next successful open takes the very next handle id, and the
        // full handle table is still available: no refusal leaked a slot.
        let second = open(&mut transport, b"file");
        assert_eq!(second.handle.raw(), 2);
        let mut handles = vec![first.handle, second.handle];
        for expected_raw in 3..=(D1_MAX_OPEN_HANDLES as u64) {
            let response = open(&mut transport, b"file");
            assert!(response.header.result.is_ok());
            assert_eq!(response.handle.raw(), expected_raw);
            handles.push(response.handle);
        }
        let overflow = open(&mut transport, b"file");
        assert_eq!(error(overflow.header), Some(VfsError::TooManyOpenFiles));
        for handle in handles {
            let close = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    43,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle,
            });
            assert!(close.header.result.is_ok());
        }
        assert_eq!(*sectors.borrow(), snapshot);

        // Through VfsClient the same refusals allocate no FD.
        let (client_transport, client_sectors, client_reads) =
            shared_transport(image(&[(b"file", 1, b"data")]));
        let client_snapshot = client_sectors.borrow().clone();
        let mut client = VfsClient::new(PID, client_transport);
        let client_reads_before = client_reads.get();
        for flags in [
            OpenFlags::WRITE,
            OpenFlags::WRONLY,
            OpenFlags::RDWR,
            OpenFlags::READ | OpenFlags::CREATE,
            OpenFlags::READ | OpenFlags::CREATE | OpenFlags::EXCL,
            OpenFlags::READ | OpenFlags::TRUNC,
            OpenFlags::READ | OpenFlags::APPEND,
            OpenFlags::RDWR
                | OpenFlags::CREATE
                | OpenFlags::EXCL
                | OpenFlags::TRUNC
                | OpenFlags::APPEND,
        ] {
            assert_eq!(
                client.open(path_ref(b"file"), flags, FileMode::empty()),
                Err(VfsError::ReadOnly),
                "flags={flags:?}"
            );
            assert_eq!(client.open_fd_count(), 0);
        }
        assert_eq!(
            client.open(
                path_ref(b"newfile"),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            client.open(
                path_ref(b"/"),
                OpenFlags::READ | OpenFlags::DIRECTORY | OpenFlags::WRITE,
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            client.open_bytes(b"file", OpenFlags::RDWR, FileMode::empty()),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(client.open_fd_count(), 0);
        assert_eq!(client_reads.get(), client_reads_before);
        // Nothing was created: the missing name stays missing, the
        // existing file still opens read-only.
        assert_eq!(
            client.open(path_ref(b"newfile"), OpenFlags::RDONLY, FileMode::empty()),
            Err(VfsError::NotFound)
        );
        let fd = client
            .open(path_ref(b"file"), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
        assert_eq!(*client_sectors.borrow(), client_snapshot);
    }

    #[test]
    fn create_excl_on_d1_refuses_readonly_before_exists() {
        // Precedence pin (wave-12): the D1 transport is read-only by
        // construction, and its ReadOnly refusal precedes every
        // existence answer. CREATE|EXCL therefore refuses ReadOnly —
        // never AlreadyExists on an existing name and never NotFound
        // (or a creation) on a missing one. The in-memory server's
        // AlreadyExists semantics cannot be observed through D1.
        let (mut transport, sectors, _reads) =
            shared_transport(image(&[(b"file", 1, b"data")]));
        let snapshot = sectors.borrow().clone();

        let response = open_flags(
            &mut transport,
            b"file",
            OpenFlags::READ | OpenFlags::CREATE | OpenFlags::EXCL,
        );
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.handle, VfsHandle::INVALID);

        let response = open_flags(
            &mut transport,
            b"newfile",
            OpenFlags::READ | OpenFlags::CREATE | OpenFlags::EXCL,
        );
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.handle, VfsHandle::INVALID);

        // EXCL without CREATE is ignored here too (pinned crate-wide):
        // the existing file opens read-only, a missing name is NotFound.
        let response = open_flags(
            &mut transport,
            b"file",
            OpenFlags::READ | OpenFlags::EXCL,
        );
        assert!(response.header.result.is_ok());
        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                43,
                PID,
                CloseRequest::payload_size(),
            ),
            handle: response.handle,
        });
        assert!(close.header.result.is_ok());

        let response = open_flags(
            &mut transport,
            b"newfile",
            OpenFlags::READ | OpenFlags::EXCL,
        );
        assert_eq!(error(response.header), Some(VfsError::NotFound));
        assert_eq!(response.handle, VfsHandle::INVALID);

        assert_eq!(*sectors.borrow(), snapshot);
    }

    #[test]
    fn refused_namespace_ops_leave_names_dir_cursor_and_blocks_intact() {
        use crate::client::VfsClient;

        let (mut transport, sectors, reads) = shared_transport(image(&[
            (b"hello.txt", 1, b"hi"),
            (b"second", 2, b"xy"),
        ]));
        let snapshot = sectors.borrow().clone();

        // Transport level: create/write refusals hand back no handle and
        // no byte count, even with no live handle involved.
        let create = transport.send_create(&CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                31,
                PID,
                CreateRequest::payload_size(),
            ),
            path: path_ref(b"/created"),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            reserved: 0,
        });
        assert_eq!(error(create.header), Some(VfsError::ReadOnly));
        assert_eq!(create.handle, VfsHandle::INVALID);
        let write = write_attempt(&mut transport, VfsHandle::INVALID, b"x");
        assert_eq!(error(write.header), Some(VfsError::ReadOnly));
        assert_eq!(write.bytes, 0);

        let mut client = VfsClient::new(PID, transport);
        let dir = client
            .open(
                path_ref(b"/"),
                OpenFlags::READ | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let first = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&first.name[..first.name_len as usize], b"hello.txt");

        // create / mkdir / unlink / rmdir / rename all refuse ReadOnly,
        // read no sector, and allocate no FD.
        let reads_before = reads.get();
        assert_eq!(
            client.mkdir(path_ref(b"/newdir"), FileMode::empty()),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            client.unlink(path_ref(b"/hello.txt")),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(client.rmdir(path_ref(b"/")), Err(VfsError::ReadOnly));
        assert_eq!(
            client.rename(path_ref(b"/hello.txt"), path_ref(b"/moved")),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            client.create(
                path_ref(b"/created"),
                OpenFlags::RDONLY,
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            client.create(
                path_ref(b"/hello.txt"),
                OpenFlags::RDWR,
                FileMode::empty(),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(reads.get(), reads_before);
        assert_eq!(client.open_fd_count(), 1);

        // The enumeration cursor did not move: the next entry is still
        // `second`, followed by EOF.
        let second = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&second.name[..second.name_len as usize], b"second");
        assert!(client.readdir(dir).unwrap().is_none());

        // The namespace is unchanged: the original name still reads its
        // original bytes; every refused target name stays absent.
        let fd = client
            .open(path_ref(b"/hello.txt"), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(client.stat(fd).unwrap().size, 2);
        let mut content = [0u8; 2];
        let bytes = client
            .read(
                fd,
                BufferRef::new(content.as_mut_ptr() as u64, content.len() as u32),
            )
            .unwrap() as usize;
        assert_eq!(&content[..bytes], b"hi");
        client.close(fd).unwrap();
        for absent in [&b"/moved"[..], b"/created", b"/newdir"] {
            assert_eq!(
                client.open(path_ref(absent), OpenFlags::RDONLY, FileMode::empty()),
                Err(VfsError::NotFound),
                "path={absent:?}"
            );
        }
        assert_eq!(client.open_fd_count(), 1);
        client.close(dir).unwrap();
        assert_eq!(client.open_fd_count(), 0);
        assert_eq!(*sectors.borrow(), snapshot);
    }

    #[test]
    fn failed_seeks_and_seek_write_combos_preserve_cursor() {
        use crate::client::VfsClient;

        let data = b"0123456789ABCDEF";

        // Transport level: every failed seek reports the unchanged
        // offset and leaves the cursor where it was.
        let (mut transport, sectors, _reads) =
            shared_transport(image(&[(b"file", 1, data), (b"second", 2, b"xy")]));
        let snapshot = sectors.borrow().clone();
        let handle = open(&mut transport, b"file").handle;
        assert_eq!(seek(&mut transport, handle, 5, SeekWhence::Set).offset, 5);
        for (whence, offset) in [
            (SeekWhence::Set, -1),
            (SeekWhence::Cur, -100),
            (SeekWhence::End, -100),
        ] {
            let response = seek(&mut transport, handle, offset, whence);
            assert_eq!(
                error(response.header),
                Some(VfsError::InvalidInput),
                "whence={whence:?} offset={offset}"
            );
            assert_eq!(response.offset, 5);
            assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 5);
        }
        // Failed seeks on a directory handle (anything but the
        // rewinddir Set,0) refuse IsDirectory and keep the enumeration
        // cursor mid-stream.
        let dir = open_dir(&mut transport, b"/").handle;
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"file");
        for (whence, offset) in [
            (SeekWhence::Set, 5),
            (SeekWhence::Set, -1),
            (SeekWhence::Cur, 0),
            (SeekWhence::End, 0),
        ] {
            let response = seek(&mut transport, dir, offset, whence);
            assert_eq!(
                error(response.header),
                Some(VfsError::IsDirectory),
                "whence={whence:?} offset={offset}"
            );
            assert_eq!(response.offset, 0);
        }
        assert_eq!(dir_name(&readdir(&mut transport, dir)), b"second");
        assert_eq!(*sectors.borrow(), snapshot);

        // Client level: local and transport failed seeks alike preserve
        // the cursor; a seek followed by a refused write leaves the
        // cursor at the seek target with the original bytes ahead.
        let (client_transport, client_sectors, _client_reads) =
            shared_transport(image(&[(b"file", 1, data)]));
        let client_snapshot = client_sectors.borrow().clone();
        let mut client = VfsClient::new(PID, client_transport);
        let fd = client
            .open(path_ref(b"file"), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(client.seek(fd, 5, SeekWhence::Set).unwrap(), 5);
        assert_eq!(client.seek(fd, -1, SeekWhence::Set), Err(VfsError::InvalidInput));
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 5);
        assert_eq!(
            client.seek(fd, -100, SeekWhence::Cur),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            client.seek(fd, -100, SeekWhence::End),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 5);

        // Seek-write on a read-only FD: the local write refusal
        // (PermissionDenied) does not move the cursor the seek set.
        assert_eq!(client.seek(fd, 8, SeekWhence::Set).unwrap(), 8);
        let mut payload = *b"EVIL";
        assert_eq!(
            client.write(
                fd,
                BufferRef::new(payload.as_mut_ptr() as u64, payload.len() as u32),
            ),
            Err(VfsError::PermissionDenied)
        );
        assert_eq!(&payload, b"EVIL");
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 8);
        let mut window = [0u8; 4];
        let bytes = client
            .read(
                fd,
                BufferRef::new(window.as_mut_ptr() as u64, window.len() as u32),
            )
            .unwrap() as usize;
        assert_eq!(&window[..bytes], b"89AB");
        client.close(fd).unwrap();
        assert_eq!(*client_sectors.borrow(), client_snapshot);

        // Seek-write through a writable-registered FD reaches the D1
        // transport: ReadOnly propagates typed, cursor and blocks intact.
        let (writable_transport, writable_sectors, _writable_reads) =
            shared_transport(image(&[(b"file", 1, data)]));
        let writable_snapshot = writable_sectors.borrow().clone();
        let mut writable_transport = writable_transport;
        let raw_handle = open(&mut writable_transport, b"file").handle;
        let mut wclient = VfsClient::new(PID, writable_transport);
        let wfd = wclient
            .register_handle_as_fd(raw_handle, OpenFlags::RDWR, FileMode::empty())
            .unwrap();
        assert_eq!(wclient.seek(wfd, 8, SeekWhence::Set).unwrap(), 8);
        let mut wpayload = *b"EVIL";
        assert_eq!(
            wclient.write(
                wfd,
                BufferRef::new(wpayload.as_mut_ptr() as u64, wpayload.len() as u32),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(&wpayload, b"EVIL");
        assert_eq!(wclient.seek(wfd, 0, SeekWhence::Cur).unwrap(), 8);
        let mut wwindow = [0u8; 4];
        let wbytes = wclient
            .read(
                wfd,
                BufferRef::new(wwindow.as_mut_ptr() as u64, wwindow.len() as u32),
            )
            .unwrap() as usize;
        assert_eq!(&wwindow[..wbytes], b"89AB");
        assert_eq!(wclient.stat(wfd).unwrap().size, 16);
        wclient.close(wfd).unwrap();
        assert_eq!(wclient.open_fd_count(), 0);
        assert_eq!(*writable_sectors.borrow(), writable_snapshot);
    }

    // -- Persistence equivalence across simulated reboots (Wave-7 Lane 2) --
    //
    // The D1 transport is read-only and stateless beyond the bytes it
    // parses at construction, so a snapshot of the sector bytes taken
    // after one instance has been driven (enumerated, read, rewound)
    // must replay identically on a fresh transport/client built over a
    // copy of those bytes. `reboot_probe` captures everything a reboot
    // could observe: the root listing (names, sizes, types), the
    // listing again after a directory rewind, each file's stat size
    // and full contents read in small chunks plus a re-read after a
    // file rewind, and the typed refusal for an absent name.

    #[derive(Debug, PartialEq, Eq)]
    struct RebootProbe {
        listing: Vec<(Vec<u8>, u64, FileType)>,
        rewound_listing: Vec<Vec<u8>>,
        files: Vec<(Vec<u8>, u64, Vec<u8>)>,
        missing_is_not_found: bool,
    }

    fn read_all_chunked<F>(
        client: &mut crate::client::VfsClient<BlockVfsTransport<F>>,
        fd: crate::types::FileDescriptor,
    ) -> Vec<u8>
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        let mut out = Vec::new();
        loop {
            let mut buf = [0u8; 7];
            let n = client
                .read(
                    fd,
                    BufferRef::new(buf.as_mut_ptr() as u64, buf.len() as u32),
                )
                .unwrap() as usize;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            assert!(out.len() < 1_000_000, "read loop never reached EOF");
        }
        out
    }

    fn reboot_probe<F>(client: &mut crate::client::VfsClient<BlockVfsTransport<F>>) -> RebootProbe
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        let dir = client
            .open_bytes(
                b"/",
                OpenFlags::READ | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let mut listing = Vec::new();
        while let Some(entry) = client.readdir(dir).unwrap() {
            entry.validate().unwrap();
            listing.push((
                entry.name[..entry.name_len as usize].to_vec(),
                entry.size,
                entry.file_type,
            ));
            assert!(listing.len() <= D1_MAX_ENTRIES);
        }
        // Directory rewind (Seek(Set, 0)) restarts enumeration.
        assert_eq!(client.seek(dir, 0, SeekWhence::Set).unwrap(), 0);
        let mut rewound_listing = Vec::new();
        while let Some(entry) = client.readdir(dir).unwrap() {
            rewound_listing.push(entry.name[..entry.name_len as usize].to_vec());
            assert!(rewound_listing.len() <= D1_MAX_ENTRIES);
        }
        client.close(dir).unwrap();

        let mut files = Vec::new();
        for (name, size, file_type) in &listing {
            assert_eq!(*file_type, FileType::File);
            let fd = client
                .open_bytes(name, OpenFlags::READ, FileMode::empty())
                .unwrap();
            let stat = client.stat(fd).unwrap();
            assert_eq!(stat.file_type, FileType::File);
            assert_eq!(stat.size, *size);
            let content = read_all_chunked(client, fd);
            assert_eq!(content.len() as u64, *size);
            // File rewind replays the same bytes from offset 0.
            assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
            assert_eq!(read_all_chunked(client, fd), content);
            client.close(fd).unwrap();
            files.push((name.clone(), stat.size, content));
        }

        let missing_is_not_found =
            client.open_bytes(b"__absent__", OpenFlags::READ, FileMode::empty())
                == Err(VfsError::NotFound);
        assert!(missing_is_not_found);
        assert_eq!(client.open_fd_count(), 0);
        RebootProbe {
            listing,
            rewound_listing,
            files,
            missing_is_not_found,
        }
    }

    fn expected_probe(files: &[(&[u8], &[u8])]) -> RebootProbe {
        RebootProbe {
            listing: files
                .iter()
                .map(|(name, data)| (name.to_vec(), data.len() as u64, FileType::File))
                .collect(),
            rewound_listing: files.iter().map(|(name, _)| name.to_vec()).collect(),
            files: files
                .iter()
                .map(|(name, data)| (name.to_vec(), data.len() as u64, data.to_vec()))
                .collect(),
            missing_is_not_found: true,
        }
    }

    fn probe_fresh_instance(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> (RebootProbe, Vec<[u8; D1_SECTOR_SIZE]>) {
        let (transport, media, _reads) = shared_transport(sectors);
        let mut client = crate::client::VfsClient::new(PID, transport);
        let probe = reboot_probe(&mut client);
        assert_eq!(client.open_fd_count(), 0);
        drop(client);
        let after = media.borrow().clone();
        (probe, after)
    }

    #[test]
    fn reboot_over_snapshot_bytes_replays_enumeration_and_reads_identically() {
        let big: Vec<u8> = (0..700).map(|index| (index % 251) as u8).collect();
        let tail: Vec<u8> = (0..600).map(|index| ((index * 7) % 256) as u8).collect();
        let want: &[(&[u8], &[u8])] = &[
            (b"empty", b""),
            (b"hello.txt", b"D1 filesystem"),
            (b"large", &big),
            (b"tail", &tail),
            (b"last", b"end"),
        ];
        let sectors = image(&[
            (b"empty", 1, b""),
            (b"hello.txt", 2, b"D1 filesystem"),
            (b"large", 3, &big),
            (b"tail", 5, &tail),
            (b"last", 7, b"end"),
        ]);

        // Instance A: driven through enumeration, chunked reads, and
        // both rewinds. Its sector bytes must be untouched afterwards.
        let (probe_a, after_a) = probe_fresh_instance(sectors.clone());
        assert_eq!(after_a, sectors);

        // Simulated reboot: snapshot A's bytes, then build fresh
        // transport/client pairs over independent copies of the
        // snapshot. B and C must replay A exactly.
        let snapshot = after_a;
        let (probe_b, after_b) = probe_fresh_instance(snapshot.clone());
        let (probe_c, after_c) = probe_fresh_instance(snapshot.clone());
        assert_eq!(probe_a, expected_probe(want));
        assert_eq!(probe_b, probe_a);
        assert_eq!(probe_c, probe_a);
        assert_eq!(after_b, snapshot);
        assert_eq!(after_c, snapshot);
    }

    #[test]
    fn reboot_over_empty_image_snapshot_enumerates_nothing_on_every_instance() {
        let sectors = image(&[]);
        let (probe_a, after_a) = probe_fresh_instance(sectors.clone());
        assert_eq!(after_a, sectors);
        assert_eq!(probe_a, expected_probe(&[]));
        assert!(probe_a.listing.is_empty());
        assert!(probe_a.rewound_listing.is_empty());
        assert!(probe_a.files.is_empty());

        let snapshot = after_a;
        let (probe_b, after_b) = probe_fresh_instance(snapshot.clone());
        assert_eq!(probe_b, probe_a);
        assert_eq!(after_b, snapshot);
    }

    #[test]
    fn reboot_at_max_entries_boundary_replays_all_six_and_refuses_seven() {
        let big: Vec<u8> = (0..700).map(|index| (index % 251) as u8).collect();
        let tail: Vec<u8> = (0..600).map(|index| ((index * 7) % 256) as u8).collect();
        let want: &[(&[u8], &[u8])] = &[
            (b"file0", b""),
            (b"file1", b"a"),
            (b"file2", &big),
            (b"file3", b"gamma"),
            (b"file4", b"delta-delta"),
            (b"file5", &tail),
        ];
        assert_eq!(want.len(), D1_MAX_ENTRIES);
        let sectors = image(&[
            (b"file0", 1, b""),
            (b"file1", 2, b"a"),
            (b"file2", 3, &big),
            (b"file3", 5, b"gamma"),
            (b"file4", 6, b"delta-delta"),
            (b"file5", 7, &tail),
        ]);

        // Exactly D1_MAX_ENTRIES entries persist and replay identically.
        let (probe_a, after_a) = probe_fresh_instance(sectors.clone());
        assert_eq!(after_a, sectors);
        assert_eq!(probe_a.listing.len(), D1_MAX_ENTRIES);
        let (probe_b, after_b) = probe_fresh_instance(after_a.clone());
        assert_eq!(probe_a, expected_probe(want));
        assert_eq!(probe_b, probe_a);
        assert_eq!(after_b, after_a);

        // One entry past the boundary is a typed refusal at
        // construction: sector 0 is read once, the count check fires
        // before any entry is parsed, and no transport exists to
        // enumerate a partial listing from. Six 80-byte entries
        // already fill sector 0, so the over-boundary image is the
        // valid six-entry image with its count field bumped to seven.
        let mut seven = sectors.clone();
        seven[0][8..12].copy_from_slice(&7u32.to_le_bytes());
        let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let reads_in = reads.clone();
        let result = BlockVfsTransport::new(move |lba, output| {
            reads_in.set(reads_in.get() + 1);
            let source = seven.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        });
        assert!(matches!(result, Err(VfsError::InvalidInput)));
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn corrupted_magic_snapshot_is_typed_refusal_with_no_enumeration() {
        let base = image(&[(b"hello.txt", 1, b"hi"), (b"second", 2, b"xy")]);
        let (control_probe, control_after) = probe_fresh_instance(base.clone());
        assert_eq!(control_after, base);
        assert_eq!(
            control_probe,
            expected_probe(&[(b"hello.txt", b"hi"), (b"second", b"xy")])
        );

        // Corrupting any one magic byte must refuse construction with
        // InvalidInput after exactly one sector read: the superblock
        // check fires before a transport (and therefore any
        // enumeration) can exist. No panic, no partial listing, and
        // the corrupted bytes themselves are unchanged.
        let mut successes = 0usize;
        for magic_index in 0..D1_MAGIC.len() {
            let mut corrupted = base.clone();
            corrupted[0][magic_index] ^= 0xFF;
            let media = std::rc::Rc::new(std::cell::RefCell::new(corrupted.clone()));
            let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
            let media_in = media.clone();
            let reads_in = reads.clone();
            let result = BlockVfsTransport::new(move |lba, output| {
                reads_in.set(reads_in.get() + 1);
                let borrowed = media_in.borrow();
                let source = borrowed.get(lba as usize).ok_or(VfsError::IoError)?;
                output.copy_from_slice(source);
                Ok(())
            });
            match result {
                Err(VfsError::InvalidInput) => {}
                Err(other) => panic!("magic byte {magic_index}: wrong error {other:?}"),
                Ok(_) => successes += 1,
            }
            assert_eq!(reads.get(), 1, "magic byte {magic_index}");
            assert_eq!(*media.borrow(), corrupted, "magic byte {magic_index}");
        }
        assert_eq!(successes, 0);

        // A fully zeroed sector 0 (blanked snapshot) refuses the same way.
        let mut zeroed = base.clone();
        zeroed[0] = [0u8; D1_SECTOR_SIZE];
        let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let reads_in = reads.clone();
        let result = BlockVfsTransport::new(move |lba, output| {
            reads_in.set(reads_in.get() + 1);
            let source = zeroed.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        });
        assert!(matches!(result, Err(VfsError::InvalidInput)));
        assert_eq!(reads.get(), 1);

        // The uncorrupted snapshot still boots on a fresh instance
        // after every corruption attempt, replaying the control probe.
        let (after_probe, after_bytes) = probe_fresh_instance(base.clone());
        assert_eq!(after_probe, control_probe);
        assert_eq!(after_bytes, base);
    }

    // -- D1 constructor mutation robustness (Wave-7 Lane 2) ---------------
    //
    // Sector 0 has no checksum field: magic (0..8), entry count
    // (8..12), reserved (12..16), six 80-byte entries at offset 16
    // (64-byte name, `lba_start`, `byte_len`), and a must-be-zero
    // tail are the whole layout. There is also no on-disk name-length
    // field; the length is derived from the first NUL in the name.
    // The sweeps below therefore mutate every byte class, plus the
    // count/lba/length fields at their boundary values, and require
    // of `BlockVfsTransport::new` only that it never panics, reads
    // exactly sector 0 (the declared construction maximum), either
    // refuses with `InvalidInput` or constructs a transport whose
    // enumeration/stat/capped reads stay inside the declared entry
    // extents, and never mutates the underlying bytes.

    struct MutationLcg(u64);

    impl MutationLcg {
        fn next_u64(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 11
        }

        fn below(&mut self, bound: u64) -> u64 {
            self.next_u64() % bound
        }
    }

    fn mutation_base() -> Vec<[u8; D1_SECTOR_SIZE]> {
        image(&[
            (b"hello.txt", 1, b"hi"),
            (b"second", 2, b"xy"),
            (b"third", 3, b"xyz-123"),
        ])
    }

    fn try_mutated_transport(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
    ) -> (
        VfsResult<BlockVfsTransport<impl FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>>>,
        std::rc::Rc<std::cell::RefCell<Vec<[u8; D1_SECTOR_SIZE]>>>,
        std::rc::Rc<std::cell::RefCell<Vec<u64>>>,
    ) {
        let media = std::rc::Rc::new(std::cell::RefCell::new(sectors));
        let lbas = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let media_in = media.clone();
        let lbas_in = lbas.clone();
        let result = BlockVfsTransport::new(move |lba, output| {
            lbas_in.borrow_mut().push(lba);
            let borrowed = media_in.borrow();
            let source = borrowed.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        });
        (result, media, lbas)
    }

    fn parsed_entries(sector: &[u8; D1_SECTOR_SIZE]) -> Vec<(Vec<u8>, u64, u64)> {
        let count = u32::from_le_bytes(sector[8..12].try_into().unwrap()) as usize;
        assert!(count <= D1_MAX_ENTRIES);
        let mut entries = Vec::new();
        for index in 0..count {
            let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
            let raw_name = &sector[base..base + D1_NAME_LEN];
            let name_len = raw_name
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(D1_NAME_LEN);
            let lba_start = u64::from_le_bytes(sector[base + 64..base + 72].try_into().unwrap());
            let byte_len = u64::from_le_bytes(sector[base + 72..base + 80].try_into().unwrap());
            entries.push((raw_name[..name_len].to_vec(), lba_start, byte_len));
        }
        entries
    }

    fn exercise_constructed<F>(
        transport: &mut BlockVfsTransport<F>,
        snapshot: &Vec<[u8; D1_SECTOR_SIZE]>,
        lbas: &std::rc::Rc<std::cell::RefCell<Vec<u64>>>,
    ) where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        let entries = parsed_entries(&snapshot[0]);
        let dir = open_dir(transport, b"/");
        assert!(dir.header.result.is_ok());
        for (name, _lba_start, byte_len) in &entries {
            let response = readdir(transport, dir.handle);
            assert!(response.header.result.is_ok());
            assert_eq!(response.has_entry, 1);
            assert_eq!(response.end_of_dir, 0);
            assert_eq!(&dir_name(&response), name);
            assert_eq!(response.entry.size, *byte_len);
            response.entry.validate().unwrap();
        }
        let eof = readdir(transport, dir.handle);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.has_entry, 0);
        assert_eq!(eof.end_of_dir, 1);

        for (name, lba_start, byte_len) in &entries {
            let opened = open(transport, name);
            assert!(opened.header.result.is_ok(), "name={name:?}");
            let stat = transport.send_stat(&StatRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Stat,
                    50,
                    PID,
                    StatRequest::payload_size(),
                ),
                handle: opened.handle,
            });
            assert!(stat.header.result.is_ok());
            assert_eq!(stat.stat.size, *byte_len);

            // Cap the request so a mutated huge `byte_len` cannot turn
            // this into an unbounded read: at most two sectors, and
            // every sector touched must lie at the head of the
            // declared extent `[lba_start, lba_start + sectors)`.
            let request = (*byte_len).min(1024);
            let mut buffer = vec![0u8; request.max(1) as usize];
            let before = lbas.borrow().len();
            let response = read(transport, opened.handle, &mut buffer);
            let attempted: Vec<u64> = lbas.borrow()[before..].to_vec();
            let sector_bound = request.div_ceil(D1_SECTOR_SIZE as u64);
            assert!(
                (attempted.len() as u64) <= sector_bound,
                "name={name:?} attempted={attempted:?}"
            );
            for (slot, read_lba) in attempted.iter().enumerate() {
                assert_eq!(
                    Some(*read_lba),
                    lba_start.checked_add(slot as u64),
                    "name={name:?}"
                );
            }
            if response.header.result.is_ok() {
                assert_eq!(response.bytes, request, "name={name:?}");
                assert_eq!(attempted.len() as u64, sector_bound, "name={name:?}");
                if *byte_len <= 1024 {
                    let before_eof = lbas.borrow().len();
                    let mut probe = [0u8; 1];
                    let eof_read = read(transport, opened.handle, &mut probe);
                    assert!(eof_read.header.result.is_ok());
                    assert_eq!(eof_read.bytes, 0);
                    assert_eq!(lbas.borrow().len(), before_eof);
                }
            } else {
                assert_eq!(error(response.header), Some(VfsError::IoError));
                assert_eq!(response.bytes, 0);
            }
            let close = transport.send_close(&CloseRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Close,
                    51,
                    PID,
                    CloseRequest::payload_size(),
                ),
                handle: opened.handle,
            });
            assert!(close.header.result.is_ok());
        }
        let close = transport.send_close(&CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                52,
                PID,
                CloseRequest::payload_size(),
            ),
            handle: dir.handle,
        });
        assert!(close.header.result.is_ok());
    }

    fn assert_constructor_mutation(mutated: Vec<[u8; D1_SECTOR_SIZE]>, context: &str) -> bool {
        let snapshot = mutated.clone();
        let (result, media, lbas) = try_mutated_transport(mutated);
        assert_eq!(*lbas.borrow(), vec![0u64], "{context}");
        let constructed = match result {
            Err(VfsError::InvalidInput) => false,
            Err(other) => panic!("{context}: wrong error {other:?}"),
            Ok(mut transport) => {
                exercise_constructed(&mut transport, &snapshot, &lbas);
                true
            }
        };
        assert_eq!(*media.borrow(), snapshot, "{context}");
        constructed
    }

    fn assert_constructor_refuses(mutated: Vec<[u8; D1_SECTOR_SIZE]>, context: &str) {
        let snapshot = mutated.clone();
        let (result, media, lbas) = try_mutated_transport(mutated);
        assert!(matches!(&result, Err(VfsError::InvalidInput)), "{context}");
        assert_eq!(*lbas.borrow(), vec![0u64], "{context}");
        assert_eq!(*media.borrow(), snapshot, "{context}");
    }

    #[test]
    fn constructor_lcg_mutation_sweep_never_panics_and_bounds_reads() {
        let base = mutation_base();
        assert!(assert_constructor_mutation(base.clone(), "control"));

        let mut lcg = MutationLcg(0x1ACE_5EED_2026_1223);
        let mut constructed = 0usize;
        let mut refused = 0usize;
        for iteration in 0..384u64 {
            let mut mutated = base.clone();
            let mutations = 1 + lcg.below(4);
            for _ in 0..mutations {
                let position = if lcg.below(4) == 0 {
                    lcg.below(D1_SECTOR_SIZE as u64)
                } else {
                    // Weight the sweep toward magic/count/reserved,
                    // the three entry records, and their tail edge.
                    lcg.below(256)
                } as usize;
                match lcg.below(3) {
                    0 => mutated[0][position] ^= 0xFF,
                    1 => mutated[0][position] = 0,
                    _ => mutated[0][position] = (lcg.next_u64() & 0xFF) as u8,
                }
            }
            let ok =
                assert_constructor_mutation(mutated, &std::format!("lcg iteration {iteration}"));
            if ok {
                constructed += 1;
            } else {
                refused += 1;
            }
        }
        assert!(constructed > 0, "sweep never constructed");
        assert!(refused > 0, "sweep never refused");
    }

    #[test]
    fn constructor_single_byte_sweep_of_every_sector0_offset() {
        let base = mutation_base();
        let mut constructed = 0usize;
        let mut refused = 0usize;
        for position in 0..D1_SECTOR_SIZE {
            for replacement in [0x00u8, 0xFF, b'/'] {
                let mut mutated = base.clone();
                mutated[0][position] = replacement;
                let ok = assert_constructor_mutation(
                    mutated,
                    &std::format!("offset {position} byte {replacement:#04x}"),
                );
                if ok {
                    constructed += 1;
                } else {
                    refused += 1;
                }
            }
        }
        assert!(constructed > 0, "sweep never constructed");
        assert!(refused > 0, "sweep never refused");
    }

    #[test]
    fn constructor_header_field_boundary_matrix() {
        let base = image(&[(b"alpha", 1, b"aa"), (b"beta", 2, b"bbb")]);
        assert!(assert_constructor_mutation(base.clone(), "control"));

        let entry_base = |index: usize| D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
        let set_count = |mutated: &mut Vec<[u8; D1_SECTOR_SIZE]>, count: u32| {
            mutated[0][8..12].copy_from_slice(&count.to_le_bytes());
        };
        let set_lba = |mutated: &mut Vec<[u8; D1_SECTOR_SIZE]>, index: usize, lba: u64| {
            let base = entry_base(index);
            mutated[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
        };
        let set_byte_len =
            |mutated: &mut Vec<[u8; D1_SECTOR_SIZE]>, index: usize, byte_len: u64| {
                let base = entry_base(index);
                mutated[0][base + 72..base + 80].copy_from_slice(&byte_len.to_le_bytes());
            };

        // Count field: below the live count the entry bytes become a
        // nonzero tail, above it the zero padding parses as empty
        // names, and past six the count check itself fires. All are
        // the same typed refusal after exactly one sector read.
        for count in [0u32, 1, 3, 6, 7, 8, 100, u32::MAX] {
            let mut mutated = base.clone();
            set_count(&mut mutated, count);
            assert_constructor_refuses(mutated, &std::format!("count={count}"));
        }

        // Reserved bytes must stay zero.
        for offset in 12..16 {
            let mut mutated = base.clone();
            mutated[0][offset] = 0xFF;
            assert_constructor_refuses(mutated, &std::format!("reserved offset {offset}"));
        }

        // Per-entry sector fields, name terminator semantics, and
        // nonzero bytes after the NUL.
        for index in 0..2usize {
            let base_at = entry_base(index);
            let name_len = if index == 0 { 5 } else { 4 };

            let mut mutated = base.clone();
            set_lba(&mut mutated, index, 0);
            assert_constructor_refuses(mutated, &std::format!("entry {index} lba=0"));

            // `lba_start == u64::MAX` with a nonzero length overflows
            // the extent end; `byte_len == u64::MAX` overflows the
            // sector-count rounding. Both refuse in checked math.
            let mut mutated = base.clone();
            set_lba(&mut mutated, index, u64::MAX);
            assert_constructor_refuses(mutated, &std::format!("entry {index} lba=MAX len>0"));

            let mut mutated = base.clone();
            set_byte_len(&mut mutated, index, u64::MAX);
            assert_constructor_refuses(mutated, &std::format!("entry {index} byte_len=MAX"));

            for (what, byte) in [("empty", 0u8), ("slash", b'/'), ("non-ascii", 0x80)] {
                let mut mutated = base.clone();
                mutated[0][base_at] = byte;
                assert_constructor_refuses(mutated, &std::format!("entry {index} name {what}"));
            }

            for relative in [name_len + 1, D1_NAME_LEN - 1] {
                let mut mutated = base.clone();
                mutated[0][base_at + relative] = b'x';
                assert_constructor_refuses(
                    mutated,
                    &std::format!("entry {index} byte after NUL at {relative}"),
                );
            }
        }

        // Duplicate names and overlapping nonzero extents refuse.
        let mut mutated = base.clone();
        let first_name: Vec<u8> = base[0][entry_base(0)..entry_base(0) + 64].to_vec();
        mutated[0][entry_base(1)..entry_base(1) + 64].copy_from_slice(&first_name);
        assert_constructor_refuses(mutated, "duplicate name");

        let mut mutated = base.clone();
        set_lba(&mut mutated, 1, 1);
        assert_constructor_refuses(mutated, "overlapping extents");

        // Any nonzero byte in the unused tail (here offset 176 onward)
        // refuses, at its head and at the last sector byte alike.
        for offset in [D1_ENTRIES_OFFSET + 2 * D1_ENTRY_SIZE, D1_SECTOR_SIZE - 1] {
            let mut mutated_z = base.clone();
            mutated_z[0][offset] = 0xFF;
            assert_constructor_refuses(mutated_z, &std::format!("tail offset {offset}"));
        }

        // Boundary values that do construct must do so with reads
        // bounded to the declared extents (checked by the helper).
        let mut mutated = base.clone();
        set_lba(&mut mutated, 1, u64::MAX);
        set_byte_len(&mut mutated, 1, 0);
        assert!(assert_constructor_mutation(mutated, "lba=MAX len=0"));

        // Largest length whose rounding-to-sectors does not overflow
        // (single entry, so the huge extent overlaps nothing).
        let mut mutated = image(&[(b"alpha", 1, b"aa")]);
        set_byte_len(&mut mutated, 0, u64::MAX - 511);
        assert!(assert_constructor_mutation(mutated, "byte_len=MAX-511"));

        // An extent ending exactly where the next begins is not overlap.
        let mut mutated = base.clone();
        set_byte_len(&mut mutated, 0, 512);
        assert!(assert_constructor_mutation(mutated, "adjacent extents"));

        // A zero-sector entry may share an LBA with a live entry.
        let mut mutated = base.clone();
        set_lba(&mut mutated, 1, 1);
        set_byte_len(&mut mutated, 1, 0);
        assert!(assert_constructor_mutation(mutated, "zero-len shared lba"));

        // Extending the name through its old terminator is a new,
        // valid name, and a 64-byte unterminated name is valid too.
        let mut mutated = base.clone();
        mutated[0][entry_base(0) + 5] = b'x';
        assert!(assert_constructor_mutation(mutated, "name extended"));

        let mut mutated = base.clone();
        for byte in &mut mutated[0][entry_base(0)..entry_base(0) + 64] {
            *byte = b'a';
        }
        assert!(assert_constructor_mutation(mutated, "64-byte name"));

        // Count zero over a zeroed entry area constructs an empty fs.
        let mut mutated = base.clone();
        for byte in &mut mutated[0][D1_ENTRIES_OFFSET..] {
            *byte = 0;
        }
        set_count(&mut mutated, 0);
        assert!(assert_constructor_mutation(mutated, "empty fs"));
    }

    // -- D1BlockDriver (Lane 1 Wave-12) -------------------------------------
    //
    // The writable driver behind `VfsServer::register_block_driver`:
    // seeding reads the shared sectors, flushing writes them back.

    fn npb(path: &str) -> crate::path::NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    fn fs_read(fs: &InMemoryMockFs, path: &str) -> Vec<u8> {
        let id = fs.lookup(&npb(path)).unwrap();
        let mut buf = vec![0u8; fs.file_size(id).unwrap() as usize];
        let got = fs.read_data(id, 0, &mut buf).unwrap();
        buf.truncate(got as usize);
        buf
    }

    #[test]
    fn block_driver_seed_flush_roundtrip_through_shared_sectors() {
        let mut driver = D1BlockDriver::new(image(&[(b"hello", 1, b"hello-bytes")])).unwrap();

        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        assert_eq!(fs_read(&fs, "/hello"), b"hello-bytes");

        fs.create_file(
            &npb("/created"),
            FileMode::new_regular(0o644),
            b"created-bytes",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        driver.flush(&fs).unwrap();

        // The flushed sectors validate under the read-only transport
        // and carry both files byte-exactly.
        let mut transport = transport(driver.sectors().clone());
        let mut buf = [0u8; 32];
        let created = open(&mut transport, b"/created");
        assert!(created.header.result.is_ok());
        let rsp = read(&mut transport, created.handle, &mut buf);
        assert_eq!(&buf[..rsp.bytes as usize], b"created-bytes");
        let hello = open(&mut transport, b"/hello");
        let rsp = read(&mut transport, hello.handle, &mut buf);
        assert_eq!(&buf[..rsp.bytes as usize], b"hello-bytes");

        // Reseeding a fresh filesystem from the same sectors (the
        // reopen path) recovers the created file.
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/created"), b"created-bytes");
        assert_eq!(fs_read(&reopened, "/hello"), b"hello-bytes");
    }

    #[test]
    fn block_driver_new_rejects_bad_magic_and_empty_image() {
        let mut bad = image(&[(b"a", 1, b"x")]);
        bad[0][0] = b'X';
        assert_eq!(
            D1BlockDriver::new(bad).err(),
            Some(VfsError::InvalidInput)
        );
        assert_eq!(
            D1BlockDriver::new(vec![]).err(),
            Some(VfsError::InvalidInput)
        );
    }

    #[test]
    fn block_driver_seed_rejects_entry_over_mock_file_limit() {
        // The image itself is a valid D1 image (the read-only
        // transport accepts it), but the server filesystem seam caps
        // file contents at VFS_MOCK_MAX_FILE_SIZE, so seeding must
        // refuse rather than truncate.
        let big = vec![b'x'; VFS_MOCK_MAX_FILE_SIZE + 1];
        let driver = D1BlockDriver::new(image(&[(b"big", 1, &big)])).unwrap();
        let mut fs = InMemoryMockFs::new();
        assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::FileTooLarge));
    }

    #[test]
    fn block_driver_seed_accepts_entries_up_to_mock_file_limit() {
        // Entries at and past the old 256-byte cap, up to the lifted
        // 4096-byte bound, seed byte-identically (300 B spans 1 data
        // sector, 1000 B spans 2, 4096 B spans 8).
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        let pattern = |size: usize, seed: u8| -> Vec<u8> {
            (0..size).map(|i| ((i * 17 + seed as usize) % 251) as u8).collect()
        };
        let d300 = pattern(300, 3);
        let d1000 = pattern(1000, 5);
        let d4096 = pattern(4096, 7);
        let mut driver = D1BlockDriver::new(image(&[
            (b"f300", 1, &d300),
            (b"f1000", 2, &d1000),
            (b"f4096", 4, &d4096),
        ]))
        .unwrap();

        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        assert_eq!(fs_read(&fs, "/f300"), d300);
        assert_eq!(fs_read(&fs, "/f1000"), d1000);
        assert_eq!(fs_read(&fs, "/f4096"), d4096);

        // Flush + reseed (the reopen path) is byte-identical too.
        driver.flush(&fs).unwrap();
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/f300"), d300);
        assert_eq!(fs_read(&reopened, "/f1000"), d1000);
        assert_eq!(fs_read(&reopened, "/f4096"), d4096);
    }

    #[test]
    fn block_driver_flush_rejects_unrepresentable_state_without_touching_sectors() {
        let mut driver = D1BlockDriver::new(image(&[(b"hello", 1, b"hi")])).unwrap();
        let before = driver.sectors().clone();

        // A subdirectory has no D1 representation.
        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        fs.create_dir(
            &npb("/sub"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(driver.flush(&fs).err(), Some(VfsError::Unsupported));
        assert_eq!(driver.sectors().as_slice(), before.as_slice());

        // Seven files exceed the six-entry superblock.
        let mut fs7 = InMemoryMockFs::new();
        for index in 0..7 {
            let path = npb(&std::format!("/f{index}"));
            fs7.create_file(
                &path,
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        assert_eq!(driver.flush(&fs7).err(), Some(VfsError::Unsupported));
        assert_eq!(driver.sectors().as_slice(), before.as_slice());
    }

    // -- cap boundary: direct block transport pins (cap sweep) ----------
    //
    // Direct-transport counterparts of the wave-17
    // `*_cap_boundary_direct_*` pins in inprocess_transport.rs and
    // wire_transport.rs: typed `send_write`/`send_read` calls with no
    // client layer. Audit of every staging `min`/copy in the
    // production paths above against the 4096 production cap
    // (`VFS_MOCK_MAX_FILE_SIZE`) found no silent truncation:
    //
    // * `BlockVfsTransport::send_read` clamps with
    //   `min(available, buf.len)` and returns the honest count,
    //   advancing the cursor by exactly that count; the per-sector
    //   chunk copy is exact. There is no fixed staging buffer and
    //   no blind 4096 clamp (larger D1 files stay readable through
    //   the standalone read-only transport, per the
    //   `D1BlockDriver` docs), so the 4096 leg below pins the
    //   file-remainder bound and the small-file leg distinguishes
    //   it from a blind cap clamp.
    // * `BlockVfsTransport::send_write` refuses unconditionally
    //   `ReadOnly` with zero bytes and no copy at all. That typed
    //   refusal precedes any cap check, so an oversize contained
    //   write here refuses `ReadOnly` (stronger than the writable
    //   transports' staging `FileTooLarge`), never a truncated
    //   success. The `FileTooLarge` leg of the matrix lives at the
    //   writable-driver seam: `D1BlockDriver::seed` refuses an
    //   entry over the cap pre-copy (pinned below; the pre-existing
    //   `block_driver_seed_rejects_entry_over_mock_file_limit`
    //   covers the same site).
    // * `D1BlockDriver::seed`'s sector copy is
    //   `min(512, remaining)` exact per sector after the pre-copy
    //   cap refusal; `flush` reads into an `entry.size` buffer,
    //   truncates to the returned count and records the actual
    //   length in the superblock (entries are capped at 4096 by
    //   the filesystem upstream), with exact `chunks(512)` copies;
    //   the readdir name copy is exact at `<= 64` bytes.

    fn cap_boundary_pattern(n: usize) -> Vec<u8> {
        (0..n)
            .map(|i| {
                if i % 64 == 0 {
                    b'/'
                } else {
                    b'a' + ((i / 64 + i % 64) % 26) as u8
                }
            })
            .collect()
    }

    fn cap_stat_size<F>(transport: &mut BlockVfsTransport<F>, handle: VfsHandle) -> u64
    where
        F: FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>,
    {
        let stat = transport.send_stat(&StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 960, PID, StatRequest::payload_size()),
            handle,
        });
        assert!(stat.header.result.is_ok());
        stat.stat.size
    }

    #[test]
    fn block_cap_boundary_direct_oversize_write_refuses_typed_zero_bytes() {
        // Contained oversize write (4097 B in a real caller slice):
        // the read-only D1 transport refuses typed `ReadOnly` before
        // any cap staging, with zero bytes written and file size,
        // cursor, caller buffer, and sector bytes unchanged. No
        // truncation-to-cap success is possible at this seam.
        let data = cap_boundary_pattern(4096);
        let (mut transport, sectors, _reads) = shared_transport(image(&[(b"cap", 1, &data)]));
        let snapshot = sectors.borrow().clone();
        let handle = open(&mut transport, b"cap").handle;
        assert_eq!(seek(&mut transport, handle, 10, SeekWhence::Set).offset, 10);

        let payload = cap_boundary_pattern(4097);
        let payload_before = payload.clone();
        let response = write_attempt(&mut transport, handle, &payload);
        assert_eq!(error(response.header), Some(VfsError::ReadOnly));
        assert_eq!(response.bytes, 0);
        assert_eq!(payload, payload_before);
        assert_eq!(cap_stat_size(&mut transport, handle), 4096);
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 10);
        assert_eq!(*sectors.borrow(), snapshot);
    }

    #[test]
    fn block_cap_boundary_seed_oversize_entry_refuses_file_too_large() {
        // The writable driver seam carries the literal cap leg: a
        // 4097-byte D1 entry parses as an image but `seed` refuses
        // `FileTooLarge` pre-copy, and no file lands in the fs.
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        let big = cap_boundary_pattern(4097);
        let driver = D1BlockDriver::new(image(&[(b"big", 1, &big)])).unwrap();
        let mut fs = InMemoryMockFs::new();
        assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::FileTooLarge));
        assert!(fs.lookup(&npb("/big")).is_err());
    }

    #[test]
    fn block_cap_boundary_direct_oversize_read_short_reads_4096() {
        // Exact-cap file, oversize read buffer: honest short read
        // at the file remainder (4096), prefix-identical, no byte
        // past the count touched, cursor advanced by the count,
        // and an EOF re-read returns zero (not a refusal).
        let data = cap_boundary_pattern(4096);
        let mut transport = transport(image(&[(b"cap", 1, &data)]));
        let handle = open(&mut transport, b"cap").handle;

        let mut out = vec![0xEEu8; 4097];
        let response = read(&mut transport, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 4096);
        assert_eq!(&out[..4096], data.as_slice());
        assert_eq!(out[4096], 0xEE, "byte past the count must be untouched");
        assert_eq!(
            seek(&mut transport, handle, 0, SeekWhence::Cur).offset,
            4096
        );

        let mut again = vec![0xEEu8; 4097];
        let eof = read(&mut transport, handle, &mut again);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
        assert!(again.iter().all(|&byte| byte == 0xEE));
    }

    #[test]
    fn block_cap_boundary_direct_oversize_read_small_file_returns_remainder() {
        // Oversize buffer over a small (300 B) file: the honest
        // count is the file remainder (300), never a blind cap
        // clamp (4096).
        let data = cap_boundary_pattern(4096);
        let mut transport = transport(image(&[(b"cap", 1, &data[..300])]));
        let handle = open(&mut transport, b"cap").handle;

        let mut out = vec![0xEEu8; 4097];
        let response = read(&mut transport, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 300);
        assert_eq!(&out[..300], &data[..300]);
        assert!(out[300..].iter().all(|&byte| byte == 0xEE));
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Cur).offset, 300);

        let mut again = vec![0xEEu8; 4097];
        let eof = read(&mut transport, handle, &mut again);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
    }

    // -- Long-file read path: standalone reads past the 4096 cap ---------
    //
    // Wave-18 adjudicated exception (see the `D1BlockDriver` docs):
    // larger D1 files remain available through the standalone
    // read-only `BlockVfsTransport`; only the writable `VfsServer`
    // seam caps file contents at `VFS_MOCK_MAX_FILE_SIZE` (4096).
    // `send_read` clamps `min(available, buf.len)` per sector with
    // exact copies, so a >4096 image entry must read back in full
    // through the standalone transport even though `seed` refuses
    // it. The pins below construct >4096 entries directly in the
    // sector image (the `image` helper), pin the `seed` refusal at
    // the writable seam, and assert full-count, content-identical
    // standalone reads with honest cursor and EOF behavior.

    fn long_file_pattern(n: usize) -> Vec<u8> {
        // Position-sensitive bytes: the sector term makes any
        // one-sector skip or repeat visible to a full comparison.
        (0..n)
            .map(|i| {
                ((i.wrapping_mul(37) ^ (i >> 4) ^ ((i / D1_SECTOR_SIZE).wrapping_mul(101))) & 0xFF)
                    as u8
            })
            .collect()
    }

    #[test]
    fn block_longfile_seed_refuses_5000b_and_8192b_entries() {
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        for size in [5000usize, 8192] {
            let data = long_file_pattern(size);
            // The image parses (the standalone transport accepts
            // it); only the writable seeding seam refuses.
            let driver = D1BlockDriver::new(image(&[(b"big", 1, &data)])).unwrap();
            let mut fs = InMemoryMockFs::new();
            assert_eq!(
                driver.seed(&mut fs).err(),
                Some(VfsError::FileTooLarge),
                "size {size}"
            );
            assert!(fs.lookup(&npb("/big")).is_err(), "size {size}");
        }

        // Seeding stops at the oversize entry: an earlier entry in
        // the same image has already landed byte-identically.
        let small = long_file_pattern(300);
        let big = long_file_pattern(5000);
        let driver =
            D1BlockDriver::new(image(&[(b"small", 1, &small), (b"big", 2, &big)])).unwrap();
        let mut fs = InMemoryMockFs::new();
        assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::FileTooLarge));
        assert_eq!(fs_read(&fs, "/small"), small);
        assert!(fs.lookup(&npb("/big")).is_err());
    }

    #[test]
    fn block_longfile_standalone_read_5000b_full_count_across_sectors() {
        let data = long_file_pattern(5000);
        let mut transport = transport(image(&[(b"long", 1, &data)]));
        let handle = open(&mut transport, b"long").handle;
        assert_eq!(cap_stat_size(&mut transport, handle), 5000);

        // Incremental reads cross the 4096 cap and nine sector
        // boundaries with the cursor advancing by each count.
        let mut gathered: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 1000];
        for expected_cursor in [1000i64, 2000, 3000, 4000, 5000] {
            let response = read(&mut transport, handle, &mut chunk);
            assert!(response.header.result.is_ok());
            assert_eq!(response.bytes, 1000);
            gathered.extend_from_slice(&chunk);
            assert_eq!(
                seek(&mut transport, handle, 0, SeekWhence::Cur).offset,
                expected_cursor
            );
        }
        assert_eq!(gathered, data);

        // EOF re-read: honest zero, buffer untouched.
        let mut eof_buf = [0xEEu8; 16];
        let eof = read(&mut transport, handle, &mut eof_buf);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
        assert!(eof_buf.iter().all(|&byte| byte == 0xEE));

        // Single-shot exact-size read returns the full 5000 bytes:
        // the standalone path is not clamped to the 4096 server cap.
        assert_eq!(seek(&mut transport, handle, 0, SeekWhence::Set).offset, 0);
        let mut out = vec![0xEEu8; 5000];
        let response = read(&mut transport, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 5000);
        assert_eq!(out, data);
        assert_eq!(
            seek(&mut transport, handle, 0, SeekWhence::Cur).offset,
            5000
        );
        let mut again = [0xEEu8; 16];
        let eof = read(&mut transport, handle, &mut again);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
        assert!(again.iter().all(|&byte| byte == 0xEE));

        // A seek straddling the cap boundary reads across it exactly.
        assert_eq!(
            seek(&mut transport, handle, 4090, SeekWhence::Set).offset,
            4090
        );
        let mut window = [0u8; 20];
        let response = read(&mut transport, handle, &mut window);
        assert_eq!(response.bytes, 20);
        assert_eq!(&window, &data[4090..4110]);
    }

    #[test]
    fn block_longfile_standalone_read_8192b_exact_full_count() {
        // Exactly two cap lengths (16 data sectors): the oversize
        // read buffer returns the full 8192 bytes, no byte past the
        // count is touched, and the EOF re-read is an honest zero.
        let data = long_file_pattern(8192);
        let mut transport = transport(image(&[(b"exact8k", 1, &data)]));
        let handle = open(&mut transport, b"exact8k").handle;
        assert_eq!(cap_stat_size(&mut transport, handle), 8192);

        let mut out = vec![0xEEu8; 8193];
        let response = read(&mut transport, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 8192);
        assert_eq!(&out[..8192], data.as_slice());
        assert_eq!(out[8192], 0xEE, "byte past the count must be untouched");
        assert_eq!(
            seek(&mut transport, handle, 0, SeekWhence::Cur).offset,
            8192
        );

        let mut again = [0xEEu8; 32];
        let eof = read(&mut transport, handle, &mut again);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
        assert!(again.iter().all(|&byte| byte == 0xEE));
    }

    #[test]
    fn block_longfile_4096_exact_read_identity_and_flush_roundtrip() {
        // Exact-cap identity through the standalone transport with
        // an exact-size buffer (the oversize-buffer leg is pinned
        // by `block_cap_boundary_direct_oversize_read_short_reads_4096`).
        let data = long_file_pattern(4096);
        let mut standalone = transport(image(&[(b"cap", 1, &data)]));
        let handle = open(&mut standalone, b"cap").handle;
        let mut out = vec![0u8; 4096];
        let response = read(&mut standalone, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 4096);
        assert_eq!(out, data);
        assert_eq!(
            seek(&mut standalone, handle, 0, SeekWhence::Cur).offset,
            4096
        );
        let mut eof_buf = [0xEEu8; 8];
        let eof = read(&mut standalone, handle, &mut eof_buf);
        assert!(eof.header.result.is_ok());
        assert_eq!(eof.bytes, 0);
        assert!(eof_buf.iter().all(|&byte| byte == 0xEE));

        // The writable seam accepts the exact-cap file: seed/flush
        // round-trips it byte-identically and the flushed sectors
        // read back identically through the standalone transport.
        let mut driver = D1BlockDriver::new(image(&[(b"cap", 1, &data)])).unwrap();
        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        assert_eq!(fs_read(&fs, "/cap"), data);
        driver.flush(&fs).unwrap();
        let mut reopened = transport(driver.sectors().clone());
        let handle = open(&mut reopened, b"cap").handle;
        let mut out2 = vec![0u8; 4096];
        let response = read(&mut reopened, handle, &mut out2);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 4096);
        assert_eq!(out2, data);
    }

    // -- Flush actual-length and readdir name boundary pins ----------
    //
    // `flush` derives each superblock length from the filesystem
    // read count (`data.truncate(got)`, then `data.len()` recorded),
    // never from a declared image length, and copies with exact
    // `chunks(512)`. The readdir name copy is bounded by the D1
    // field: `parse_d1_superblock` yields `name_len <= 64`, so the
    // `copy_from_slice` at `<= 64` bytes is exact.

    #[test]
    fn block_flush_partial_seed_records_actual_length_no_phantom() {
        // Image shorter than declared: "full" declares 1000 B (2
        // data sectors) but the image ends after its first sector,
        // so `seed` lands "first" and refuses "full" with `IoError`.
        let mut sectors = image(&[
            (b"first", 1, b"data"),
            (b"full", 2, &vec![b'y'; D1_SECTOR_SIZE]),
        ]);
        assert_eq!(sectors.len(), 3);
        let base = D1_ENTRIES_OFFSET + D1_ENTRY_SIZE;
        sectors[0][base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE]
            .copy_from_slice(&1000u64.to_le_bytes());
        let mut driver = D1BlockDriver::new(sectors).unwrap();
        let mut fs = InMemoryMockFs::new();
        assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::IoError));
        assert_eq!(fs_read(&fs, "/first"), b"data");
        assert!(fs.lookup(&npb("/full")).is_err());

        // Flush records the actual length (4), not the declared
        // 1000, and the image shrinks to superblock + one sector.
        driver.flush(&fs).unwrap();
        assert_eq!(driver.sectors().len(), 2);
        let recorded = u64::from_le_bytes(
            driver.sectors()[0][D1_ENTRIES_OFFSET + D1_NAME_LEN + 8
                ..D1_ENTRIES_OFFSET + D1_ENTRY_SIZE]
                .try_into()
                .unwrap(),
        );
        assert_eq!(recorded, 4);

        // The standalone read returns exactly the actual bytes: no
        // phantom zeros past the count, honest EOF, and the
        // unseeded entry does not exist.
        let mut standalone = transport(driver.sectors().clone());
        let handle = open(&mut standalone, b"/first").handle;
        assert_eq!(cap_stat_size(&mut standalone, handle), 4);
        let mut out = [0xEEu8; 16];
        let response = read(&mut standalone, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 4);
        assert_eq!(&out[..4], b"data");
        assert!(out[4..].iter().all(|&byte| byte == 0xEE));
        assert_eq!(read(&mut standalone, handle, &mut out).bytes, 0);
        assert_eq!(
            error(open(&mut standalone, b"/full").header),
            Some(VfsError::NotFound)
        );
        let dir = open_dir(&mut standalone, b"/");
        assert!(dir.header.result.is_ok());
        assert_eq!(dir_name(&readdir(&mut standalone, dir.handle)), b"first");
        let eof = readdir(&mut standalone, dir.handle);
        assert_eq!(eof.has_entry, 0);
        assert_eq!(eof.end_of_dir, 1);

        // The flushed image reseeds cleanly (no phantom extent).
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/first"), b"data");
        assert!(reopened.lookup(&npb("/full")).is_err());
    }

    #[test]
    fn block_flush_exact_4096_created_file_roundtrips_identity() {
        // Complement to the wave-19 seed-first identity pin: a
        // file created directly in the filesystem at the exact
        // 4096 cap flushes to a 9-sector image (superblock + 8
        // data sectors) recording length 4096 at LBA 1, reads back
        // byte-identically through the standalone transport, and
        // reseeds/flushes idempotently.
        let data = long_file_pattern(4096);
        let mut driver = D1BlockDriver::new(image(&[])).unwrap();
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &npb("/cap"),
            FileMode::new_regular(0o644),
            &data,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        driver.flush(&fs).unwrap();
        assert_eq!(driver.sectors().len(), 9);
        let base = D1_ENTRIES_OFFSET;
        let sector0 = &driver.sectors()[0];
        assert_eq!(
            u64::from_le_bytes(sector0[base + D1_NAME_LEN..base + D1_NAME_LEN + 8].try_into().unwrap()),
            1
        );
        assert_eq!(
            u64::from_le_bytes(
                sector0[base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE].try_into().unwrap()
            ),
            4096
        );

        let mut standalone = transport(driver.sectors().clone());
        let handle = open(&mut standalone, b"/cap").handle;
        assert_eq!(cap_stat_size(&mut standalone, handle), 4096);
        let mut out = vec![0xEEu8; 4096];
        let response = read(&mut standalone, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 4096);
        assert_eq!(out, data);
        let mut tail = [0xEEu8; 8];
        assert_eq!(read(&mut standalone, handle, &mut tail).bytes, 0);
        assert!(tail.iter().all(|&byte| byte == 0xEE));

        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/cap"), data);
        let before = driver.sectors().clone();
        driver.flush(&reopened).unwrap();
        assert_eq!(driver.sectors().as_slice(), before.as_slice());
    }

    #[test]
    fn block_readdir_64char_name_whole_and_65char_boundary_honest() {
        // Exactly 64 chars fill the D1 name field (no NUL): readdir
        // returns the whole name with honest `name_len`, and the
        // full 65-byte "/"+name path opens and reads the file.
        let name64: Vec<u8> = (0..64).map(|i| b'a' + (i % 26) as u8).collect();
        assert_eq!(name64.len(), D1_NAME_LEN);
        let mut transport64 = transport(image(&[(&name64, 1, b"payload")]));
        let dir = open_dir(&mut transport64, b"/");
        assert!(dir.header.result.is_ok());
        let first = readdir(&mut transport64, dir.handle);
        assert!(first.header.result.is_ok());
        assert!(first.validate().is_ok());
        assert_eq!(first.has_entry, 1);
        assert_eq!(first.end_of_dir, 0);
        assert_eq!(first.entry.name_len, 64);
        assert_eq!(dir_name(&first), name64);
        assert_eq!(first.entry.size, 7);
        first.entry.validate().unwrap();

        let mut path = vec![b'/'];
        path.extend_from_slice(&name64);
        let handle = open(&mut transport64, &path).handle;
        let mut out = [0u8; 16];
        let response = read(&mut transport64, handle, &mut out);
        assert!(response.header.result.is_ok());
        assert_eq!(response.bytes, 7);
        assert_eq!(&out[..7], b"payload");
        let eof = readdir(&mut transport64, dir.handle);
        assert_eq!(eof.has_entry, 0);
        assert_eq!(eof.end_of_dir, 1);

        // 65 chars have no D1 encoding (the field is 64 bytes).
        // As-found semantics: the image carries the first 64 bytes
        // and readdir returns exactly those with `name_len == 64`
        // (truncation at the format boundary WITH an honest count,
        // typed-valid), never a success claiming 65 copied bytes.
        // The full 65-char path refuses `NotFound`; the 64-char
        // prefix is the openable identity.
        let intended65: Vec<u8> = (0..65).map(|i| b'a' + (i % 26) as u8).collect();
        let mut transport2 = transport(image(&[(&intended65[..64], 1, b"payload")]));
        let dir = open_dir(&mut transport2, b"/");
        assert!(dir.header.result.is_ok());
        let response = readdir(&mut transport2, dir.handle);
        assert!(response.header.result.is_ok());
        assert!(response.validate().is_ok());
        assert_eq!(response.has_entry, 1);
        assert_eq!(response.entry.name_len, 64);
        assert_eq!(dir_name(&response), intended65[..64]);
        assert_eq!(response.entry.size, 7);
        response.entry.validate().unwrap();

        let mut path65 = vec![b'/'];
        path65.extend_from_slice(&intended65);
        assert_eq!(
            error(open(&mut transport2, &path65).header),
            Some(VfsError::NotFound)
        );
        let mut path64 = vec![b'/'];
        path64.extend_from_slice(&intended65[..64]);
        assert!(open(&mut transport2, &path64).header.result.is_ok());
    }

    // -- Driver limit audit pins (wave-26): entry count, sector/cap
    // boundaries, name field edge, flush recorded lengths. --------
    //
    // Every limit below resolves to a typed refusal or an honest
    // actual-length record: no site reports success with fewer
    // bytes or a shorter name stored than the filesystem holds.
    // The mock filesystem is the authority flush reads: its
    // writers keep stored size coherent, and its create/write
    // guards refuse over-cap data pre-copy, so flush needs no cap
    // check of its own.  Stored-field corruption through the
    // public node holder stays in the trusted-holder model (see
    // the wave-25 name_len census in fs_mock.rs): the pins below
    // only fix the observable driver outcome for such holders.

    fn recorded_count(sectors: &D1SectorImage) -> u32 {
        u32::from_le_bytes(sectors[0][8..12].try_into().unwrap())
    }

    fn recorded_len(sectors: &D1SectorImage, index: usize) -> u64 {
        let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
        u64::from_le_bytes(
            sectors[0][base + D1_NAME_LEN + 8..base + D1_ENTRY_SIZE]
                .try_into()
                .unwrap(),
        )
    }

    #[test]
    fn block_driver_six_files_flush_ok_seventh_refuses_untouched() {
        // At the limit: six flat files flush and reseed exactly.
        let mut driver = D1BlockDriver::new(image(&[])).unwrap();
        let mut fs = InMemoryMockFs::new();
        for index in 0..6 {
            let content = std::format!("body-{index}");
            fs.create_file(
                &npb(&std::format!("/f{index}")),
                FileMode::new_regular(0o644),
                content.as_bytes(),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        driver.flush(&fs).unwrap();
        assert_eq!(recorded_count(driver.sectors()), 6);
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        for index in 0..6 {
            assert_eq!(
                fs_read(&reopened, &std::format!("/f{index}")),
                std::format!("body-{index}").as_bytes()
            );
        }

        // Beyond the limit: the seventh create succeeds in the
        // filesystem (it has no count cap of its own), so the
        // typed gate is flush, refusing Unsupported before any
        // sector is touched; the six-file image stays intact.
        let before = driver.sectors().clone();
        fs.create_file(
            &npb("/f6"),
            FileMode::new_regular(0o644),
            b"body-6",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(fs_read(&fs, "/f6"), b"body-6");
        assert_eq!(driver.flush(&fs).err(), Some(VfsError::Unsupported));
        assert_eq!(driver.sectors().as_slice(), before.as_slice());
        assert_eq!(recorded_count(driver.sectors()), 6);
    }

    #[test]
    fn block_driver_new_refuses_seven_entry_count_image() {
        // A superblock claiming seven entries refuses construction
        // typed InvalidInput at the shared parser, driver included;
        // the same image at count six constructs and seeds.
        let one = [b'x'];
        let files: Vec<(&[u8], u64, &[u8])> = (0..6u64)
            .map(|i| {
                let name: &[u8] = match i {
                    0 => b"f0",
                    1 => b"f1",
                    2 => b"f2",
                    3 => b"f3",
                    4 => b"f4",
                    _ => b"f5",
                };
                (name, i + 1, &one[..])
            })
            .collect();
        let sectors = image(&files);
        let driver = D1BlockDriver::new(sectors.clone()).unwrap();
        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        assert_eq!(fs_read(&fs, "/f5"), b"x");

        let mut patched = sectors;
        patched[0][8..12].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(
            D1BlockDriver::new(patched).err(),
            Some(VfsError::InvalidInput)
        );
    }

    #[test]
    fn block_driver_flush_4095_4096_sector_boundary_identity() {
        // Sector-boundary legs of the cap: 4095 bytes spans seven
        // full data sectors plus 511; 4096 spans eight exactly.
        // Flush records the true length in both cases, the image
        // has no phantom sector, reads are byte-identical across
        // the last sector boundary, and reseeding is identity.
        for size in [4095usize, 4096] {
            let data = long_file_pattern(size);
            let mut driver = D1BlockDriver::new(image(&[])).unwrap();
            let mut fs = InMemoryMockFs::new();
            fs.create_file(
                &npb("/cap"),
                FileMode::new_regular(0o644),
                &data,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            driver.flush(&fs).unwrap();
            let expected_sectors = 1 + size.div_ceil(D1_SECTOR_SIZE);
            assert_eq!(driver.sectors().len(), expected_sectors, "size {size}");
            assert_eq!(recorded_len(driver.sectors(), 0), size as u64, "size {size}");

            let mut reopened = InMemoryMockFs::new();
            driver.seed(&mut reopened).unwrap();
            assert_eq!(fs_read(&reopened, "/cap"), data, "size {size}");

            let mut standalone = transport(driver.sectors().clone());
            let handle = open(&mut standalone, b"/cap").handle;
            assert_eq!(cap_stat_size(&mut standalone, handle), size as u64);
            let mut out = vec![0xEEu8; size];
            let response = read(&mut standalone, handle, &mut out);
            assert_eq!(response.bytes, size as u64, "size {size}");
            assert_eq!(out, data, "size {size}");

            // Straddling window at the tail: 4090 to EOF is exact.
            assert_eq!(seek(&mut standalone, handle, 4090, SeekWhence::Set).offset, 4090);
            let tail_len = size - 4090;
            let mut window = vec![0xEEu8; tail_len + 4];
            let response = read(&mut standalone, handle, &mut window);
            assert_eq!(response.bytes, tail_len as u64, "size {size}");
            assert_eq!(&window[..tail_len], &data[4090..], "size {size}");
            assert!(window[tail_len..].iter().all(|&byte| byte == 0xEE));
        }
    }

    #[test]
    fn block_driver_write_at_cap_boundary_refuses_typed_preserves() {
        // Driver-seam write leg at 4095/4096/4097: seed accepts
        // 4095 byte-identically; a one-byte write at 4095 lands
        // (exact cap); every write ending past 4096 refuses
        // FileTooLarge pre-copy with content and sectors intact,
        // and a 4097-byte create refuses the same way upstream.
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        let data = long_file_pattern(4095);
        let mut driver = D1BlockDriver::new(image(&[(b"cap", 1, &data)])).unwrap();
        let mut fs = InMemoryMockFs::new();
        driver.seed(&mut fs).unwrap();
        assert_eq!(fs_read(&fs, "/cap"), data);
        let id = fs.lookup(&npb("/cap")).unwrap();

        assert_eq!(fs.write_data(id, 4095, b"Z"), Ok(1));
        let mut expected = data.clone();
        expected.push(b'Z');
        assert_eq!(expected.len(), 4096);
        assert_eq!(fs_read(&fs, "/cap"), expected);

        assert_eq!(fs.write_data(id, 4095, b"XY"), Err(VfsError::FileTooLarge));
        assert_eq!(fs.write_data(id, 4096, b"X"), Err(VfsError::FileTooLarge));
        let oversize = vec![0x5Au8; 4097];
        assert_eq!(fs.write_data(id, 0, &oversize), Err(VfsError::FileTooLarge));
        assert_eq!(fs_read(&fs, "/cap"), expected);
        assert!(matches!(
            fs.create_file(
                &npb("/big"),
                FileMode::new_regular(0o644),
                &oversize,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::FileTooLarge)
        ));
        assert!(fs.lookup(&npb("/big")).is_err());

        // The exact-cap content flushes with recorded length 4096.
        driver.flush(&fs).unwrap();
        assert_eq!(recorded_len(driver.sectors(), 0), 4096);
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/cap"), expected);
    }

    #[test]
    fn block_driver_flush_64char_name_roundtrip_and_65char_refusals() {
        // Name-field edge at the driver seam: exactly 64 chars
        // fill the superblock field and round-trip seed/flush/
        // standalone with the whole name.  A 65-char create
        // refuses typed PathTooLong in the filesystem, and a
        // stored length corrupted to 65 refuses flush typed
        // InvalidInput (via the dirent guard) with sectors
        // untouched: never a truncated 64-byte success.
        let name64: std::string::String =
            (0..64).map(|i| (b'a' + (i % 26) as u8) as char).collect();
        assert_eq!(name64.len(), D1_NAME_LEN);
        let path64 = std::format!("/{name64}");
        let mut driver = D1BlockDriver::new(image(&[])).unwrap();
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &npb(&path64),
            FileMode::new_regular(0o644),
            b"payload64",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        driver.flush(&fs).unwrap();
        assert_eq!(recorded_count(driver.sectors()), 1);
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, &path64), b"payload64");

        let mut standalone = transport(driver.sectors().clone());
        let dir = open_dir(&mut standalone, b"/");
        assert!(dir.header.result.is_ok());
        let entry = readdir(&mut standalone, dir.handle);
        assert!(entry.header.result.is_ok());
        assert_eq!(entry.entry.name_len, 64);
        assert_eq!(dir_name(&entry), name64.as_bytes());
        let handle = open(&mut standalone, path64.as_bytes()).handle;
        let mut buf = [0u8; 16];
        let response = read(&mut standalone, handle, &mut buf);
        assert_eq!(response.bytes, 9);
        assert_eq!(&buf[..9], b"payload64");

        let name65: std::string::String =
            (0..65).map(|i| (b'a' + (i % 26) as u8) as char).collect();
        let path65 = std::format!("/{name65}");
        assert!(matches!(
            fs.create_file(
                &npb(&path65),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::PathTooLong)
        ));

        let mut corrupt_fs = InMemoryMockFs::new();
        corrupt_fs
            .create_file(
                &npb("/short"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let corrupt_id = corrupt_fs.lookup(&npb("/short")).unwrap();
        corrupt_fs.get_node_mut(corrupt_id).unwrap().name_len = 65;
        let mut corrupt_driver = D1BlockDriver::new(image(&[(b"keep", 1, b"keep-bytes")])).unwrap();
        let before = corrupt_driver.sectors().clone();
        assert_eq!(
            corrupt_driver.flush(&corrupt_fs).err(),
            Some(VfsError::InvalidInput)
        );
        assert_eq!(corrupt_driver.sectors().as_slice(), before.as_slice());
    }

    #[test]
    fn block_driver_flush_zero_length_and_shrunk_size_record_actual() {
        // Zero-length file: flush records length zero, reseeding
        // yields an empty file, and the standalone transport
        // reports size zero with an honest EOF read.
        let mut driver = D1BlockDriver::new(image(&[])).unwrap();
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &npb("/empty"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &npb("/full"),
            FileMode::new_regular(0o644),
            b"xy",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        driver.flush(&fs).unwrap();
        assert_eq!(recorded_count(driver.sectors()), 2);
        let mut reopened = InMemoryMockFs::new();
        driver.seed(&mut reopened).unwrap();
        assert_eq!(fs_read(&reopened, "/empty"), b"");
        assert_eq!(fs_read(&reopened, "/full"), b"xy");
        let mut standalone = transport(driver.sectors().clone());
        let handle = open(&mut standalone, b"/empty").handle;
        assert_eq!(cap_stat_size(&mut standalone, handle), 0);
        let mut buf = [0xEEu8; 4];
        assert_eq!(read(&mut standalone, handle, &mut buf).bytes, 0);
        assert!(buf.iter().all(|&byte| byte == 0xEE));

        // Stored size shrunk by a trusted node holder: the
        // filesystem reports the shrunk length everywhere (dirent
        // size and read count agree), so flush records exactly
        // that actual length with no phantom tail.  Production
        // writers never desync stored size from readable bytes.
        let mut shrunk_fs = InMemoryMockFs::new();
        shrunk_fs
            .create_file(
                &npb("/victim"),
                FileMode::new_regular(0o644),
                b"12345",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let victim_id = shrunk_fs.lookup(&npb("/victim")).unwrap();
        shrunk_fs.get_node_mut(victim_id).unwrap().size = 2;
        let mut shrunk_driver = D1BlockDriver::new(image(&[])).unwrap();
        shrunk_driver.flush(&shrunk_fs).unwrap();
        assert_eq!(recorded_len(shrunk_driver.sectors(), 0), 2);
        let mut shrunk_reopened = InMemoryMockFs::new();
        shrunk_driver.seed(&mut shrunk_reopened).unwrap();
        assert_eq!(fs_read(&shrunk_reopened, "/victim"), b"12");
    }

    // -- Transport-vs-driver divergence pins (wave-27): ------------
    //
    // End-to-end through VfsClient -> InProcessVfsTransport ->
    // VfsServer -> block-backed MockFsDriver -> D1BlockDriver,
    // compared against the raw driver sectors served through the
    // standalone read-only BlockVfsTransport.  Question: when the
    // filesystem state is unrepresentable (a seventh file) or a
    // write crosses the 4096 cap, does any op ack at the transport
    // while driver flush refuses?
    //
    // Observed: no mutating op ever acks.  Create/write/mkdir/open
    // all surface the typed flush or cap error to the client and
    // allocate no client handle.  The residual divergence is the
    // documented server rule (server.rs flush_block_backing: the
    // in-memory mutation stays applied after a typed refusal):
    // handles opened BEFORE the refusal keep serving the
    // filesystem view on read/readdir, and a later successful
    // flush (after the unrepresentable state is removed) persists
    // the earlier refused bytes collaterally.  Rollback of the
    // in-memory mutation lives in the server driver ops, outside
    // this file, so these pins fix the observable contract and
    // change no production code.  An atomic-seed variant was
    // tried and reverted: the wave-20 partial-seed pins
    // (block_flush_partial_seed_records_actual_length_no_phantom,
    // block_longfile_seed_refuses_5000b_and_8192b_entries) depend
    // on seeding stopping at the refused entry with the prefix
    // already populated, and register_block_driver rolls a
    // failed seed back at registration in any case.

    fn wave27_block_client(
        files: &[(&[u8], u64, &[u8])],
    ) -> crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport> {
        use crate::mount::{FsDriverId, MountFlags};
        use crate::namespace::NamespaceFlags;
        use crate::security::{VfsCredentials, VfsRights};
        use crate::server::VfsServer;
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv
            .create_namespace(npb("/"), NamespaceFlags::NONE)
            .unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_block_driver(FsDriverId(10), image(files))
            .unwrap();
        srv.mount_in_namespace(ns_id, npb("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/f0").unwrap();
        mem.register_readonly(0x1010, b"/f6").unwrap();
        mem.register_readonly(0x1020, b"/").unwrap();
        mem.register_readonly(0x1030, b"/sub").unwrap();
        mem.register_writable(0x2000, 512).unwrap();
        mem.register_readonly(0x3000, b"XXYYYYYY").unwrap();
        crate::client::VfsClient::new(
            pid,
            crate::inprocess_transport::InProcessVfsTransport::new(srv, mem),
        )
    }

    fn wave27_readback(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
        n: u32,
    ) -> Vec<u8> {
        client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec()
    }

    fn wave27_six_files() -> Vec<(&'static [u8], u64, &'static [u8])> {
        vec![
            (b"f0", 1, b"body-0"),
            (b"f1", 2, b"body-1"),
            (b"f2", 3, b"body-2"),
            (b"f3", 4, b"body-3"),
            (b"f4", 5, b"body-4"),
            (b"f5", 6, b"body-5"),
        ]
    }

    fn wave27_sector_image(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
    ) -> D1SectorImage {
        use crate::mount::FsDriverId;
        client
            .transport_mut()
            .server()
            .block_driver_image(FsDriverId(10))
            .unwrap()
            .clone()
    }

    #[test]
    fn block_transport_seventh_create_refuses_typed_new_opens_refuse_sectors_driver_view() {
        use crate::types::{OpenFlags, PathRef};
        let six = wave27_six_files();
        let mut client = wave27_block_client(&six);

        // The seventh create is never acked: typed Unsupported
        // from the driver flush, and no client handle allocated.
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::Unsupported)
        );
        assert_eq!(client.open_fd_count(), 0);

        // The unrepresentable filesystem state poisons every NEW
        // open too (driver open flushes unconditionally), so the
        // client cannot observe the seventh file through a fresh
        // handle: dir open, seeded-file open, and seventh-file
        // open all refuse typed Unsupported.
        assert_eq!(
            client.open(
                PathRef::new(0x1020, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::empty(),
            ),
            Err(VfsError::Unsupported)
        );
        assert_eq!(
            client.open(PathRef::new(0x1000, 3), OpenFlags::RDONLY, FileMode::empty()),
            Err(VfsError::Unsupported)
        );
        assert_eq!(
            client.open(PathRef::new(0x1010, 3), OpenFlags::RDONLY, FileMode::empty()),
            Err(VfsError::Unsupported)
        );

        // Raw driver sectors are byte-identical to the seeded
        // image: the refused flush touched nothing.
        let sectors = wave27_sector_image(&mut client);
        assert_eq!(sectors.as_slice(), image(&six).as_slice());
        assert_eq!(recorded_count(&sectors), 6);

        // The standalone transport over those sectors reports the
        // driver-state view: six readdir entries, seventh file
        // NotFound, seeded content exact, write ReadOnly.
        let mut standalone = transport(sectors);
        let dir = open_dir(&mut standalone, b"/");
        assert!(dir.header.result.is_ok());
        let mut names: Vec<Vec<u8>> = Vec::new();
        loop {
            let rsp = readdir(&mut standalone, dir.handle);
            assert!(rsp.header.result.is_ok());
            if rsp.has_entry == 0 {
                assert_eq!(rsp.end_of_dir, 1);
                break;
            }
            names.push(dir_name(&rsp));
        }
        assert_eq!(
            names,
            vec![
                b"f0".to_vec(),
                b"f1".to_vec(),
                b"f2".to_vec(),
                b"f3".to_vec(),
                b"f4".to_vec(),
                b"f5".to_vec()
            ]
        );
        assert_eq!(
            error(open(&mut standalone, b"/f6").header),
            Some(VfsError::NotFound)
        );
        let handle = open(&mut standalone, b"/f0").handle;
        let mut buf = [0u8; 16];
        let rsp = read(&mut standalone, handle, &mut buf);
        assert_eq!(&buf[..rsp.bytes as usize], b"body-0");
        let wrsp = standalone.send_write(&WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 99, PID, WriteRequest::payload_size()),
            handle,
            buf: BufferRef::new(0x3000, 2),
        });
        assert_eq!(error(wrsp.header), Some(VfsError::ReadOnly));
        assert_eq!(wrsp.bytes, 0);
    }

    #[test]
    fn block_transport_preopened_handles_expose_fs_view_after_typed_flush_refusals() {
        use crate::types::{BufferRef, OpenFlags, PathRef, SeekWhence};
        let six = wave27_six_files();
        // Image bytes are the independently constructed fixture;
        // the live sector image must stay byte-identical to it
        // until the successful unlink flush below.
        let seeded_image = image(&six);
        let mut client = wave27_block_client(&six);
        let fd = client
            .open(PathRef::new(0x1000, 3), OpenFlags::RDWR, FileMode::empty())
            .unwrap();
        let dirfd = client
            .open(
                PathRef::new(0x1020, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();

        // Typed refusal, no ack, no new client handle.
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::Unsupported)
        );
        assert_eq!(client.open_fd_count(), 2);

        // Residual divergence, filesystem view: the dir handle
        // opened before the refusal enumerates all seven files,
        // including the never-acked seventh.
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(
            names,
            vec![
                b"f0".to_vec(),
                b"f1".to_vec(),
                b"f2".to_vec(),
                b"f3".to_vec(),
                b"f4".to_vec(),
                b"f5".to_vec(),
                b"f6".to_vec()
            ]
        );

        // Write to the seeded file refuses typed Unsupported at
        // flush, yet the in-memory bytes changed: readback
        // through the pre-opened handle shows the refused write
        // (XX replaces bo).  The driver-state view (sectors)
        // still holds the original body-0.
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 2)),
            Err(VfsError::Unsupported)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(wave27_readback(&mut client, n), b"XXdy-0");
        let sectors = wave27_sector_image(&mut client);
        assert_eq!(sectors.as_slice(), seeded_image.as_slice());
        assert_eq!(recorded_count(&sectors), 6);
        assert_eq!(recorded_len(&sectors, 0), 6);

        // Collateral flush: unlinking the seventh file succeeds
        // and persists the whole filesystem, so the previously
        // refused XX write becomes durable in the sectors
        // without any retry.  Standalone view now agrees with
        // the filesystem view (six files, XXdy-0, no f6).
        assert_eq!(client.unlink(PathRef::new(0x1010, 3)), Ok(()));
        let sectors = wave27_sector_image(&mut client);
        assert_eq!(recorded_count(&sectors), 6);
        let mut standalone = transport(sectors);
        let handle = open(&mut standalone, b"/f0").handle;
        let mut buf = [0u8; 16];
        let rsp = read(&mut standalone, handle, &mut buf);
        assert_eq!(&buf[..rsp.bytes as usize], b"XXdy-0");
        assert_eq!(
            error(open(&mut standalone, b"/f6").header),
            Some(VfsError::NotFound)
        );
        // mkdir on the recovered stack refuses the same typed way
        // (subdirectory unrepresentable) and touches no sector.
        assert_eq!(
            client.mkdir(
                PathRef::new(0x1030, 4),
                FileMode::new_directory(0o755)
            ),
            Err(VfsError::Unsupported)
        );
        assert_eq!(recorded_count(&wave27_sector_image(&mut client)), 6);
        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    #[test]
    fn block_transport_cap_crossing_write_refuses_typed_sector_len_honest() {
        use crate::types::{BufferRef, OpenFlags, PathRef, SeekWhence};
        let mut client = wave27_block_client(&[(b"f0", 1, b"body-0")]);
        let fd = client
            .open(PathRef::new(0x1000, 3), OpenFlags::RDWR, FileMode::empty())
            .unwrap();

        // Write ending at 4097 refuses FileTooLarge at the
        // filesystem pre-copy: content and stat size unchanged,
        // and the sectors still record the seeded length.
        assert_eq!(client.seek(fd, 4090, SeekWhence::Set).unwrap(), 4090);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 7)),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(wave27_readback(&mut client, n), b"body-0");
        assert_eq!(client.stat(fd).unwrap().size, 6);
        let sectors = wave27_sector_image(&mut client);
        assert_eq!(recorded_len(&sectors, 0), 6);

        // Exact-cap write lands and flushes honestly: stat 4096,
        // recorded length 4096, nine-sector image (superblock
        // plus eight data sectors), zero gap preserved.
        assert_eq!(client.seek(fd, 4095, SeekWhence::Set).unwrap(), 4095);
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 1)), Ok(1));
        assert_eq!(client.stat(fd).unwrap().size, 4096);
        let sectors = wave27_sector_image(&mut client);
        assert_eq!(recorded_len(&sectors, 0), 4096);
        assert_eq!(sectors.len(), 9);
        assert_eq!(sectors[8][511], b'X');
        assert_eq!(sectors[1][6], 0);

        // One byte past the cap refuses typed again, sectors
        // unchanged at the honest exact-cap length.
        assert_eq!(client.seek(fd, 4096, SeekWhence::Set).unwrap(), 4096);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 1)),
            Err(VfsError::FileTooLarge)
        );
        let sectors_after = wave27_sector_image(&mut client);
        assert_eq!(sectors_after.as_slice(), sectors.as_slice());

        // Standalone transport over the flushed sectors reads
        // the exact-cap file whole (the 4096 seam is shared).
        let mut standalone = transport(sectors);
        let handle = open(&mut standalone, b"/f0").handle;
        assert_eq!(cap_stat_size(&mut standalone, handle), 4096);
        client.close(fd).unwrap();
    }

    #[test]
    fn block_driver_seed_partial_prefix_typed_standalone_reads_oversize_entry() {
        // Partial-seed contract (documented on seed, pinned since
        // wave-20): a middle entry over the cap (4097) refuses
        // seed typed FileTooLarge and seeding stops there, so
        // the prefix entry before it is populated and entries
        // from the refused one onward are absent.  The refusal
        // is typed either way; register_block_driver rolls a
        // failed seed back at registration.  The same sectors
        // serve the full 4097-byte entry through the standalone
        // transport: the cap is a driver-seam limit, never a
        // silent truncation at either seam.
        let big = vec![0x61u8; 4097];
        let sectors = image(&[(b"aaa", 1, b"small"), (b"big", 2, &big), (b"ccc", 11, b"tail")]);
        let driver = D1BlockDriver::new(sectors.clone()).unwrap();
        let mut fs = InMemoryMockFs::new();
        assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::FileTooLarge));
        assert_eq!(fs_read(&fs, "/aaa"), b"small");
        assert!(fs.lookup(&npb("/big")).is_err());
        assert!(fs.lookup(&npb("/ccc")).is_err());

        // An out-of-image extent likewise stops seeding typed
        // IoError with only the valid prefix populated: second
        // entry claims sectors past the truncated image end.
        let mut far = image(&[(b"aaa", 1, b"small"), (b"far", 40, b"tail")]);
        far.truncate(3);
        let far_driver = D1BlockDriver::new(far).unwrap();
        let mut far_fs = InMemoryMockFs::new();
        assert_eq!(far_driver.seed(&mut far_fs).err(), Some(VfsError::IoError));
        assert_eq!(fs_read(&far_fs, "/aaa"), b"small");
        assert!(far_fs.lookup(&npb("/far")).is_err());

        // Standalone view of the first image remains whole:
        // 4097-byte entry stat and tail entry both readable.
        let mut standalone = transport(sectors);
        let big_handle = open(&mut standalone, b"/big").handle;
        assert_eq!(cap_stat_size(&mut standalone, big_handle), 4097);
        let tail_handle = open(&mut standalone, b"/ccc").handle;
        let mut buf = [0u8; 8];
        let rsp = read(&mut standalone, tail_handle, &mut buf);
        assert_eq!(&buf[..rsp.bytes as usize], b"tail");

        // Clean image still seeds and reads identically after
        // the fix (pre-validation refuses nothing representable).
        let clean_driver = D1BlockDriver::new(image(&[(b"aaa", 1, b"small")])).unwrap();
        let mut clean_fs = InMemoryMockFs::new();
        clean_driver.seed(&mut clean_fs).unwrap();
        assert_eq!(fs_read(&clean_fs, "/aaa"), b"small");
    }
}
