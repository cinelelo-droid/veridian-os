//! Abstract transport trait and a mock implementation for testing.
//!
//! The `VfsTransport` trait defines the boundary between the VFS client
//! library and the underlying IPC mechanism.  A real implementation would
//! serialise each request into a channel and deserialise the response;
//! the `MockVfsTransport` provided here simulates a well-behaved server
//! without any actual filesystem, storage, or kernel involvement.

use crate::ipc::{
    AcknowledgeHandleClaimRequest, AcknowledgeHandleClaimResponse, AcknowledgeHandleMoveRequest,
    AcknowledgeHandleMoveResponse, CancelHandleRequest, CancelHandleResponse, ClaimHandleRequest,
    ClaimHandleResponse, ObserveHandleMoveRequest, ObserveHandleMoveResponse, OfferHandleRequest,
    OfferHandleResponse,
};

use crate::ipc::{
    CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest, MkdirResponse,
    OpenRequest, OpenResponse, ReadDirRequest, ReadDirResponse, ReadRequest, ReadResponse,
    RenameRequest, RenameResponse, RmdirRequest, RmdirResponse, SeekRequest, SeekResponse,
    StatRequest, StatResponse, UnlinkRequest, UnlinkResponse, VfsDirEntry, VfsOpcode,
    VfsReplyHeader, WriteRequest, WriteResponse,
};

// ---------------------------------------------------------------------------
// VfsTransport trait
// ---------------------------------------------------------------------------

/// Abstract IPC transport between a VFS client and the VFS server.
pub trait VfsTransport {
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse;
    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse;
    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse;
    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse;
    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse;
    fn send_stat(&mut self, req: &StatRequest) -> StatResponse;
    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse;
    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse;
    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse;
    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse;
    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse;
    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse;

    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse;
    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse;
    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse;
    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse;
    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse;
    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse;
}

// ---------------------------------------------------------------------------
// InvalidResponseKind
// ---------------------------------------------------------------------------

/// Describes how the next response from `MockVfsTransport` should be
/// invalid — used to test client-side validation logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidResponseKind {
    WrongRequestId,
    WrongOpcode,
    WrongAbiVersion,
    WrongPayloadSize,
    InvalidResultCode,
}

// ---------------------------------------------------------------------------
// MockVfsTransport
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MockMoveStatus {
    Pending,
    Claimed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MockMoveDelivery {
    delivery_id: u64,
    delivery_mode: u16,
    source_pid: crate::types::ProcessId,
    source_handle: crate::types::VfsHandle,
    target_pid: crate::types::ProcessId,
    target_handle: crate::types::VfsHandle,
    requested_rights: u32,
    offer_request_id: u64,
    status: MockMoveStatus,
    source_terminal_acknowledged: bool,
    target_claim_acknowledged: bool,
}

const MAX_MOCK_MOVE_DELIVERIES: usize = crate::security::VFS_MAX_HANDLE_DELIVERIES;

/// Maximum number of simultaneously open handles on the mock transport.
/// Matches the client fd table so a client-side table-full exhaustion
/// is always reached before the mock's own limit fires.
const MAX_MOCK_OPEN_HANDLES: usize = crate::fd_table::MAX_FD_COUNT;

/// File size reported by `send_stat` — also the `SeekWhence::End` base.
const MOCK_STAT_SIZE: u64 = 65535;

/// Per-handle mock state: `(handle, cursor)` pairs where a `0` handle
/// marks a free slot.  The cursor is the seek offset for files and the
/// one-shot readdir position for directories (the mock serves exactly
/// one entry then reports `end_of_dir`, so a single cursor suffices).
/// The previous implementation kept one shared `current_offset: i64`
/// for every handle and never tracked opens at all — seeks/readdirs on
/// any handle (open or not) silently mutated or read the same global
/// position.
type MockOpenHandle = (u64, i64);

/// Free-slot sentinel: minted handles are always nonzero.
const MOCK_HANDLE_FREE: u64 = 0;

/// Marker written into a directory handle's cursor once its single
/// readdir entry has been served.
const MOCK_READDIR_DONE: i64 = -1;

/// A simulated VFS server for testing client logic.
#[derive(Debug, Clone)]
pub struct MockVfsTransport {
    next_handle: u64,
    fail_next_open: bool,
    fail_next_close: bool,
    fail_next_read: bool,
    fail_next_write: bool,
    fail_next_seek: bool,
    fail_next_stat: bool,
    fail_next_readdir: bool,
    fail_next_create: bool,
    fail_next_mkdir: bool,
    fail_next_unlink: bool,
    fail_next_rmdir: bool,
    fail_next_rename: bool,
    next_invalid_kind: Option<InvalidResponseKind>,
    open_handles: [MockOpenHandle; MAX_MOCK_OPEN_HANDLES],

    next_delivery_id: u64,
    fail_next_offer_handle: bool,
    fail_next_claim_handle: bool,
    fail_next_cancel_handle: bool,
    move_deliveries: [Option<MockMoveDelivery>; MAX_MOCK_MOVE_DELIVERIES],
    #[cfg(test)]
    last_offer_delivery_mode: Option<u16>,
}

impl MockVfsTransport {
    pub const fn new() -> Self {
        Self {
            next_handle: 1,
            fail_next_open: false,
            fail_next_close: false,
            fail_next_read: false,
            fail_next_write: false,
            fail_next_seek: false,
            fail_next_stat: false,
            fail_next_readdir: false,
            fail_next_create: false,
            fail_next_mkdir: false,
            fail_next_unlink: false,
            fail_next_rmdir: false,
            fail_next_rename: false,

            next_delivery_id: 1,
            fail_next_offer_handle: false,
            fail_next_claim_handle: false,
            fail_next_cancel_handle: false,
            move_deliveries: [None; MAX_MOCK_MOVE_DELIVERIES],
            #[cfg(test)]
            last_offer_delivery_mode: None,

            next_invalid_kind: None,
            open_handles: [(MOCK_HANDLE_FREE, 0); MAX_MOCK_OPEN_HANDLES],
        }
    }

    /// Schedule the next `open` to return an error.
    pub fn inject_open_failure(&mut self) {
        self.fail_next_open = true;
    }

    /// Schedule the next `close` to return an error.
    pub fn inject_close_failure(&mut self) {
        self.fail_next_close = true;
    }

    /// Schedule the next `read` to return an error.
    pub fn inject_read_failure(&mut self) {
        self.fail_next_read = true;
    }

    /// Schedule the next `write` to return an error.
    pub fn inject_write_failure(&mut self) {
        self.fail_next_write = true;
    }

    /// Schedule the next `seek` to return an error.
    pub fn inject_seek_failure(&mut self) {
        self.fail_next_seek = true;
    }

    /// Schedule the next `stat` to return an error.
    pub fn inject_stat_failure(&mut self) {
        self.fail_next_stat = true;
    }

    /// Schedule the next `readdir` to return an error.
    pub fn inject_readdir_failure(&mut self) {
        self.fail_next_readdir = true;
    }

    pub fn inject_create_failure(&mut self) {
        self.fail_next_create = true;
    }

    pub fn inject_mkdir_failure(&mut self) {
        self.fail_next_mkdir = true;
    }

    pub fn inject_unlink_failure(&mut self) {
        self.fail_next_unlink = true;
    }

    pub fn inject_rmdir_failure(&mut self) {
        self.fail_next_rmdir = true;
    }

    pub fn inject_rename_failure(&mut self) {
        self.fail_next_rename = true;
    }

    /// Schedule the next response (any operation) to be invalid in a
    /// specific way.
    pub fn inject_invalid_response(&mut self, kind: InvalidResponseKind) {
        self.next_invalid_kind = Some(kind);
    }

    pub fn inject_offer_handle_failure(&mut self) {
        self.fail_next_offer_handle = true;
    }

    pub fn inject_claim_handle_failure(&mut self) {
        self.fail_next_claim_handle = true;
    }

    /// Test helper: insert a `Pending` move-delivery record for
    /// `delivery_id` as if a real offer had been recorded, so claim /
    /// cancel / observe paths can be exercised against honest state.
    ///
    /// Does nothing when the delivery table is full.
    #[cfg(test)]
    pub fn seed_move_delivery(
        &mut self,
        delivery_id: u64,
        source_pid: crate::types::ProcessId,
        target_pid: crate::types::ProcessId,
        requested_rights: u32,
        delivery_mode: u16,
    ) {
        // Seed from the tail so records minted by real offers keep the
        // low slots and are matched first when ids collide.
        let slot = match self.move_deliveries.iter().rposition(|s| s.is_none()) {
            Some(slot) => slot,
            None => return,
        };
        self.move_deliveries[slot] = Some(MockMoveDelivery {
            delivery_id,
            delivery_mode,
            source_pid,
            source_handle: crate::types::VfsHandle::new(u64::MAX - delivery_id),
            target_pid,
            target_handle: crate::types::VfsHandle::INVALID,
            requested_rights,
            offer_request_id: 0,
            status: MockMoveStatus::Pending,
            source_terminal_acknowledged: false,
            target_claim_acknowledged: false,
        });
    }

    /// Test helper: register `handle` as open so io paths that now
    /// require a known handle (seek, readdir) can drive it.
    #[cfg(test)]
    pub fn seed_open_handle(&mut self, handle: crate::types::VfsHandle) {
        if let Some(slot) = self
            .open_handles
            .iter()
            .position(|(handle, _)| *handle == MOCK_HANDLE_FREE)
        {
            self.open_handles[slot] = (handle.raw(), 0);
        }
    }

    pub fn inject_cancel_handle_failure(&mut self) {
        self.fail_next_cancel_handle = true;
    }

    fn mk_err_offer_handle(
        &mut self,
        req: &OfferHandleRequest,
        err: crate::error::VfsError,
    ) -> OfferHandleResponse {
        let mut r = OfferHandleResponse {
            header: crate::ipc::VfsReplyHeader::err(
                crate::ipc::VfsOpcode::OfferHandle,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            delivery_id: 0,
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn mk_err_claim_handle(
        &mut self,
        req: &ClaimHandleRequest,
        err: crate::error::VfsError,
    ) -> ClaimHandleResponse {
        let mut r = ClaimHandleResponse {
            header: crate::ipc::VfsReplyHeader::err(
                crate::ipc::VfsOpcode::ClaimHandle,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            handle: crate::types::VfsHandle::INVALID,
            flags: 0,
            granted_rights: 0,
            mode: 0,
            reserved: [0; 6],
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn mk_err_cancel_handle(
        &mut self,
        req: &CancelHandleRequest,
        err: crate::error::VfsError,
    ) -> CancelHandleResponse {
        let mut r = CancelHandleResponse {
            header: crate::ipc::VfsReplyHeader::err(
                crate::ipc::VfsOpcode::CancelHandle,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn mk_err_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
        err: crate::error::VfsError,
    ) -> AcknowledgeHandleClaimResponse {
        let mut r = AcknowledgeHandleClaimResponse {
            header: crate::ipc::VfsReplyHeader::err(
                crate::ipc::VfsOpcode::AcknowledgeHandleClaim,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }
}

impl Default for MockVfsTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl VfsTransport for MockVfsTransport {
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
        if self.fail_next_open {
            self.fail_next_open = false;
            return mk_err_open(req, crate::error::VfsError::NotFound);
        }
        let slot = match self
            .open_handles
            .iter()
            .position(|(h, _)| *h == MOCK_HANDLE_FREE)
        {
            Some(slot) => slot,
            None => return mk_err_open(req, crate::error::VfsError::TooManyOpenFiles),
        };
        let handle = crate::types::VfsHandle::new(self.next_handle);
        self.next_handle = match self.next_handle.checked_add(1) {
            Some(next) => next,
            None => return mk_err_open(req, crate::error::VfsError::InternalError),
        };
        self.open_handles[slot] = (handle.raw(), 0);
        let mut rsp = OpenResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                OpenResponse::payload_size(),
            ),
            handle,
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
        if self.fail_next_close {
            self.fail_next_close = false;
            return mk_err_close(req);
        }
        // Free the handle's per-handle state if it was opened here; an
        // unknown handle is a no-op success, matching prior behaviour.
        if let Some(slot) = self
            .open_handles
            .iter()
            .position(|(h, _)| *h == req.handle.raw())
        {
            self.open_handles[slot] = (MOCK_HANDLE_FREE, 0);
        }
        let mut rsp = CloseResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                CloseResponse::payload_size(),
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
        if self.fail_next_read {
            self.fail_next_read = false;
            return mk_err_read(req);
        }
        let n = u64::from(req.buf.len.min(512));
        let mut rsp = ReadResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                ReadResponse::payload_size(),
            ),
            bytes: n,
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        if self.fail_next_write {
            self.fail_next_write = false;
            return mk_err_write(req);
        }
        let mut rsp = WriteResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                WriteResponse::payload_size(),
            ),
            bytes: u64::from(req.buf.len),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        if self.fail_next_seek {
            self.fail_next_seek = false;
            return mk_err_seek(req, crate::error::VfsError::InternalError);
        }
        let slot = match self
            .open_handles
            .iter()
            .position(|(h, _)| *h == req.handle.raw())
        {
            Some(slot) => slot,
            None => return mk_err_seek(req, crate::error::VfsError::BadHandle),
        };
        let current = self.open_handles[slot].1;
        let computed: i128 = match req.whence {
            crate::types::SeekWhence::Set => req.offset as i128,
            crate::types::SeekWhence::Cur => current as i128 + req.offset as i128,
            crate::types::SeekWhence::End => MOCK_STAT_SIZE as i128 + req.offset as i128,
        };
        if computed < 0 || computed > i64::MAX as i128 {
            return SeekResponse {
                header: VfsReplyHeader::err(
                    VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                    req.header.request_id,
                    req.header.pid,
                    crate::error::VfsError::InvalidInput,
                ),
                offset: current,
            };
        }
        self.open_handles[slot].1 = computed as i64;
        let mut rsp = SeekResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                SeekResponse::payload_size(),
            ),
            offset: computed as i64,
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
        if self.fail_next_stat {
            self.fail_next_stat = false;
            return mk_err_stat(req);
        }
        let mut rsp = StatResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Open),
                req.header.request_id,
                req.header.pid,
                StatResponse::payload_size(),
            ),
            stat: crate::types::FileStat::new(
                crate::types::FileType::File,
                MOCK_STAT_SIZE,
                crate::types::FileMode::new_regular(0o644),
                1,
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        if self.fail_next_readdir {
            self.fail_next_readdir = false;
            return mk_err_readdir(req, crate::error::VfsError::InternalError);
        }
        let slot = match self
            .open_handles
            .iter()
            .position(|(h, _)| *h == req.handle.raw())
        {
            Some(slot) => slot,
            None => return mk_err_readdir(req, crate::error::VfsError::BadHandle),
        };
        if self.open_handles[slot].1 == MOCK_READDIR_DONE {
            // Honest one-shot directory: exactly one entry, then EOF.
            let mut eof = ReadDirResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::ReadDir),
                    req.header.request_id,
                    req.header.pid,
                    ReadDirResponse::payload_size(),
                ),
                entry: VfsDirEntry {
                    file_type: crate::types::FileType::Unknown,
                    name_len: 0,
                    reserved: 0,
                    size: 0,
                    name: [0u8; crate::ipc::VFS_DIRENT_NAME_MAX],
                },
                has_entry: 0,
                end_of_dir: 1,
                reserved: 0,
            };
            apply_invalid(&mut eof.header, self.next_invalid_kind.take());
            return eof;
        }
        self.open_handles[slot].1 = MOCK_READDIR_DONE;
        // Return a fake directory entry for tests.
        let mut name = [0u8; crate::ipc::VFS_DIRENT_NAME_MAX];
        name[..5].copy_from_slice(b"entry");
        let entry = VfsDirEntry {
            file_type: crate::types::FileType::File,
            name_len: 5,
            reserved: 0,
            size: 128,
            name,
        };
        let mut rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::ReadDir),
                req.header.request_id,
                req.header.pid,
                ReadDirResponse::payload_size(),
            ),
            entry,
            has_entry: 1,
            end_of_dir: 0,
            reserved: 0,
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
        if self.fail_next_create {
            self.fail_next_create = false;
            return mk_err_create(req, crate::error::VfsError::NotFound);
        }
        let slot = match self
            .open_handles
            .iter()
            .position(|(h, _)| *h == MOCK_HANDLE_FREE)
        {
            Some(slot) => slot,
            None => return mk_err_create(req, crate::error::VfsError::TooManyOpenFiles),
        };
        let handle = crate::types::VfsHandle::new(self.next_handle);
        self.next_handle = match self.next_handle.checked_add(1) {
            Some(next) => next,
            None => return mk_err_create(req, crate::error::VfsError::InternalError),
        };
        self.open_handles[slot] = (handle.raw(), 0);
        let mut rsp = CreateResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Create),
                req.header.request_id,
                req.header.pid,
                CreateResponse::payload_size(),
            ),
            handle,
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
        if self.fail_next_mkdir {
            self.fail_next_mkdir = false;
            return mk_err_mkdir(req);
        }
        let mut rsp = MkdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Mkdir),
                req.header.request_id,
                req.header.pid,
                MkdirResponse::payload_size(),
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
        if self.fail_next_unlink {
            self.fail_next_unlink = false;
            return mk_err_unlink(req);
        }
        let mut rsp = UnlinkResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Unlink),
                req.header.request_id,
                req.header.pid,
                UnlinkResponse::payload_size(),
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
        if self.fail_next_rmdir {
            self.fail_next_rmdir = false;
            return mk_err_rmdir(req);
        }
        let mut rsp = RmdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Rmdir),
                req.header.request_id,
                req.header.pid,
                RmdirResponse::payload_size(),
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
        if self.fail_next_rename {
            self.fail_next_rename = false;
            return mk_err_rename(req);
        }
        let mut rsp = RenameResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::from_raw(req.header.opcode).unwrap_or(VfsOpcode::Rename),
                req.header.request_id,
                req.header.pid,
                RenameResponse::payload_size(),
            ),
        };
        apply_invalid(&mut rsp.header, self.next_invalid_kind.take());
        rsp
    }

    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
        if req.delivery_mode != crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY
            && req.delivery_mode != crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE
        {
            return self.mk_err_offer_handle(req, crate::error::VfsError::Unsupported);
        }
        #[cfg(test)]
        {
            self.last_offer_delivery_mode = Some(req.delivery_mode);
        }
        if let Some(existing) = self.move_deliveries.iter().flatten().find(|record| {
            record.source_pid == req.header.pid && record.offer_request_id == req.header.request_id
        }) {
            if existing.delivery_mode == req.delivery_mode
                && existing.source_handle == req.source_handle
                && existing.target_pid == req.target_pid
                && existing.requested_rights == req.requested_rights
            {
                let mut response = OfferHandleResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::OfferHandle,
                        req.header.request_id,
                        req.header.pid,
                        OfferHandleResponse::payload_size(),
                    ),
                    delivery_id: existing.delivery_id,
                };
                apply_invalid(&mut response.header, self.next_invalid_kind.take());
                return response;
            }
            return self.mk_err_offer_handle(req, crate::error::VfsError::InternalError);
        }
        if self.fail_next_offer_handle {
            self.fail_next_offer_handle = false;
            return self.mk_err_offer_handle(req, crate::error::VfsError::InternalError);
        }
        let delivery_slot = match self.move_deliveries.iter().position(|slot| slot.is_none()) {
            Some(idx) => idx,
            None => return self.mk_err_offer_handle(req, crate::error::VfsError::TooManyOpenFiles),
        };
        let delivery_id = self.next_delivery_id;
        let next_delivery_after = match self.next_delivery_id.checked_add(1) {
            Some(next) => next,
            None => return self.mk_err_offer_handle(req, crate::error::VfsError::InternalError),
        };
        let mut r = OfferHandleResponse {
            header: crate::ipc::VfsReplyHeader::ok(
                crate::ipc::VfsOpcode::OfferHandle,
                req.header.request_id,
                req.header.pid,
                OfferHandleResponse::payload_size(),
            ),
            delivery_id,
        };
        self.next_delivery_id = next_delivery_after;
        self.move_deliveries[delivery_slot] = Some(MockMoveDelivery {
            delivery_id,
            delivery_mode: req.delivery_mode,
            source_pid: req.header.pid,
            source_handle: req.source_handle,
            target_pid: req.target_pid,
            target_handle: crate::types::VfsHandle::INVALID,
            requested_rights: req.requested_rights,
            offer_request_id: req.header.request_id,
            status: MockMoveStatus::Pending,
            source_terminal_acknowledged: req.delivery_mode
                == crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            target_claim_acknowledged: false,
        });
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
        if self.fail_next_claim_handle {
            self.fail_next_claim_handle = false;
            return self.mk_err_claim_handle(req, crate::error::VfsError::InternalError);
        }
        let mut response_handle = crate::types::VfsHandle::new(self.next_handle);
        let mut response_rights = (crate::security::VfsRights::READ_DATA
            | crate::security::VfsRights::WRITE_DATA)
            .to_raw();
        let response_flags = crate::types::OpenFlags::RDWR.raw();
        let response_mode = crate::types::FileMode::new_regular(0o600).raw();
        let mut has_record = false;
        let mut allocated_for_claim = false;
        for record in self.move_deliveries.iter_mut().flatten() {
            if record.delivery_id != req.delivery_id {
                continue;
            }
            has_record = true;
            if record.target_pid != req.header.pid {
                return self.mk_err_claim_handle(req, crate::error::VfsError::NotFound);
            }
            match record.status {
                MockMoveStatus::Pending => {
                    record.target_handle = response_handle;
                    record.status = MockMoveStatus::Claimed;
                    record.source_terminal_acknowledged =
                        record.delivery_mode == crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY;
                    response_rights = record.requested_rights;
                    allocated_for_claim = true;
                }
                MockMoveStatus::Claimed => {
                    response_handle = record.target_handle;
                    response_rights = record.requested_rights;
                }
                MockMoveStatus::Cancelled => {
                    return self.mk_err_claim_handle(req, crate::error::VfsError::NotFound);
                }
            }
            break;
        }
        if !has_record {
            // A claim for a delivery id the transport never issued fails
            // closed — minting a fresh handle would lie about state the
            // server never had.
            return self.mk_err_claim_handle(req, crate::error::VfsError::NotFound);
        }
        if allocated_for_claim {
            // A minted claim handle is a real handle: track it so
            // io on the claimed fd behaves like io on an opened one.
            if let Some(slot) = self
                .open_handles
                .iter()
                .position(|(h, _)| *h == MOCK_HANDLE_FREE)
            {
                self.open_handles[slot] = (response_handle.raw(), 0);
            }
            self.next_handle = match self.next_handle.checked_add(1) {
                Some(next) => next,
                None => {
                    return self.mk_err_claim_handle(req, crate::error::VfsError::InternalError)
                }
            };
        }
        let mut r = ClaimHandleResponse {
            header: crate::ipc::VfsReplyHeader::ok(
                crate::ipc::VfsOpcode::ClaimHandle,
                req.header.request_id,
                req.header.pid,
                ClaimHandleResponse::payload_size(),
            ),
            handle: response_handle,
            flags: response_flags,
            granted_rights: response_rights,
            mode: response_mode,
            reserved: [0; 6],
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
        if self.fail_next_cancel_handle {
            self.fail_next_cancel_handle = false;
            return self.mk_err_cancel_handle(req, crate::error::VfsError::InternalError);
        }
        let idx = match self
            .move_deliveries
            .iter()
            .position(|slot| matches!(slot, Some(record) if record.delivery_id == req.delivery_id))
        {
            Some(idx) => idx,
            None => {
                // No such delivery: an unknown id is not a no-op success.
                return self.mk_err_cancel_handle(req, crate::error::VfsError::NotFound);
            }
        };
        let record = self.move_deliveries[idx].expect("matched delivery slot");
        // Only the offer's source may cancel it.
        if record.source_pid != req.header.pid {
            return self.mk_err_cancel_handle(req, crate::error::VfsError::NotFound);
        }
        if record.status == MockMoveStatus::Pending {
            if record.delivery_mode == crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY {
                self.move_deliveries[idx] = None;
            } else if let Some(record) = self.move_deliveries[idx].as_mut() {
                record.status = MockMoveStatus::Cancelled;
                record.target_claim_acknowledged = true;
            }
        } else {
            return self.mk_err_cancel_handle(req, crate::error::VfsError::NotFound);
        }
        let mut r = CancelHandleResponse {
            header: crate::ipc::VfsReplyHeader::ok(
                crate::ipc::VfsOpcode::CancelHandle,
                req.header.request_id,
                req.header.pid,
                CancelHandleResponse::payload_size(),
            ),
        };
        apply_invalid(&mut r.header, self.next_invalid_kind.take());
        r
    }

    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse {
        let record = self.move_deliveries.iter().flatten().find(|record| {
            record.delivery_mode == crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE
                && record.delivery_id == req.delivery_id
                && record.source_pid == req.header.pid
                && record.source_handle.raw() == req.source_handle
        });
        match record {
            Some(record) => {
                let status = match record.status {
                    MockMoveStatus::Pending => crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING,
                    MockMoveStatus::Claimed => crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
                    MockMoveStatus::Cancelled => crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED,
                };
                ObserveHandleMoveResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::ObserveHandleMove,
                        req.header.request_id,
                        req.header.pid,
                        ObserveHandleMoveResponse::payload_size(),
                    ),
                    delivery_id: record.delivery_id,
                    source_handle: record.source_handle.raw(),
                    status,
                    reserved0: 0,
                    reserved1: 0,
                }
            }
            None => ObserveHandleMoveResponse {
                header: crate::ipc::VfsReplyHeader::err(
                    crate::ipc::VfsOpcode::ObserveHandleMove,
                    req.header.request_id,
                    req.header.pid,
                    crate::error::VfsError::NotFound,
                ),
                delivery_id: 0,
                source_handle: 0,
                status: 0,
                reserved0: 0,
                reserved1: 0,
            },
        }
    }

    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse {
        let mut result = Ok(());
        // A terminal ack names the full receipt identity; a receipt for
        // the same delivery id under a different source handle is a
        // different delivery.  An ack for an already-retired or unknown
        // receipt is idempotent (Ok), matching retry semantics.
        if let Some(idx) = self.move_deliveries.iter().position(|slot| {
            matches!(slot, Some(record)
                if record.delivery_id == req.delivery_id
                    && record.source_pid == req.header.pid
                    && record.source_handle.raw() == req.source_handle)
        }) {
            let record = self.move_deliveries[idx].expect("matched delivery slot");
            let expected = match record.status {
                MockMoveStatus::Claimed => crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
                MockMoveStatus::Cancelled => crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED,
                MockMoveStatus::Pending => 0,
            };
            if expected == 0 {
                result = Err(crate::error::VfsError::Busy);
            } else if expected != req.status {
                result = Err(crate::error::VfsError::NotFound);
            } else if let Some(record) = self.move_deliveries[idx].as_mut() {
                record.source_terminal_acknowledged = true;
                if record.target_claim_acknowledged {
                    self.move_deliveries[idx] = None;
                }
            }
        }
        match result {
            Ok(()) => {
                let mut response = AcknowledgeHandleMoveResponse {
                    header: VfsReplyHeader::ok(
                        VfsOpcode::AcknowledgeHandleMove,
                        req.header.request_id,
                        req.header.pid,
                        AcknowledgeHandleMoveResponse::payload_size(),
                    ),
                };
                apply_invalid(&mut response.header, self.next_invalid_kind.take());
                response
            }
            Err(error) => AcknowledgeHandleMoveResponse {
                header: VfsReplyHeader::err(
                    VfsOpcode::AcknowledgeHandleMove,
                    req.header.request_id,
                    req.header.pid,
                    error,
                ),
            },
        }
    }

    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse {
        let mut result = Ok(());
        if let Some(idx) = self
            .move_deliveries
            .iter()
            .position(|slot| matches!(slot, Some(record) if record.delivery_id == req.delivery_id))
        {
            let record = self.move_deliveries[idx].expect("matched delivery slot");
            if record.status == MockMoveStatus::Pending {
                result = Err(crate::error::VfsError::Busy);
            } else if record.status == MockMoveStatus::Cancelled
                || record.target_pid != req.header.pid
                || record.target_handle.raw() != req.target_handle
            {
                result = Err(crate::error::VfsError::NotFound);
            } else if let Some(record) = self.move_deliveries[idx].as_mut() {
                record.target_claim_acknowledged = true;
                if record.delivery_mode == crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY
                    || record.source_terminal_acknowledged
                {
                    self.move_deliveries[idx] = None;
                }
            }
        }

        match result {
            Ok(()) => {
                let mut response = AcknowledgeHandleClaimResponse {
                    header: VfsReplyHeader::ok(
                        VfsOpcode::AcknowledgeHandleClaim,
                        req.header.request_id,
                        req.header.pid,
                        AcknowledgeHandleClaimResponse::payload_size(),
                    ),
                };
                apply_invalid(&mut response.header, self.next_invalid_kind.take());
                response
            }
            Err(error) => self.mk_err_acknowledge_handle_claim(req, error),
        }
    }
}

// -- helpers for error responses -------------------------------------------

fn op(req: &crate::ipc::VfsMessageHeader) -> VfsOpcode {
    VfsOpcode::from_raw(req.opcode).unwrap_or(VfsOpcode::Open)
}

fn mk_err_open(req: &OpenRequest, err: crate::error::VfsError) -> OpenResponse {
    OpenResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        handle: crate::types::VfsHandle::INVALID,
    }
}

fn mk_err_close(req: &CloseRequest) -> CloseResponse {
    CloseResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::InternalError,
        ),
    }
}

fn mk_err_read(req: &ReadRequest) -> ReadResponse {
    ReadResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::InternalError,
        ),
        bytes: 0,
    }
}

fn mk_err_write(req: &WriteRequest) -> WriteResponse {
    WriteResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::InternalError,
        ),
        bytes: 0,
    }
}

fn mk_err_seek(req: &SeekRequest, err: crate::error::VfsError) -> SeekResponse {
    SeekResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        offset: 0,
    }
}

fn mk_err_stat(req: &StatRequest) -> StatResponse {
    StatResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::InternalError,
        ),
        stat: crate::types::FileStat::new(
            crate::types::FileType::Unknown,
            0,
            crate::types::FileMode::empty(),
            0,
        ),
    }
}

fn mk_err_create(req: &CreateRequest, err: crate::error::VfsError) -> CreateResponse {
    CreateResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        handle: crate::types::VfsHandle::INVALID,
    }
}

fn mk_err_mkdir(req: &MkdirRequest) -> MkdirResponse {
    MkdirResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::NotFound,
        ),
    }
}

fn mk_err_unlink(req: &UnlinkRequest) -> UnlinkResponse {
    UnlinkResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::NotFound,
        ),
    }
}

fn mk_err_rmdir(req: &RmdirRequest) -> RmdirResponse {
    RmdirResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::NotFound,
        ),
    }
}

fn mk_err_rename(req: &RenameRequest) -> RenameResponse {
    RenameResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            crate::error::VfsError::NotFound,
        ),
    }
}

fn mk_err_readdir(req: &ReadDirRequest, err: crate::error::VfsError) -> ReadDirResponse {
    ReadDirResponse {
        header: VfsReplyHeader::err(
            op(&req.header),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        entry: crate::ipc::VfsDirEntry {
            file_type: crate::types::FileType::Unknown,
            name_len: 0,
            reserved: 0,
            size: 0,
            name: [0u8; crate::ipc::VFS_DIRENT_NAME_MAX],
        },
        has_entry: 0,
        end_of_dir: 0,
        reserved: 0,
    }
}

fn apply_invalid(hdr: &mut VfsReplyHeader, kind: Option<InvalidResponseKind>) {
    let Some(k) = kind else { return };
    match k {
        InvalidResponseKind::WrongRequestId => hdr.request_id = hdr.request_id.wrapping_add(1),
        InvalidResponseKind::WrongOpcode => hdr.opcode = 0,
        InvalidResponseKind::WrongAbiVersion => hdr.abi_version = 0,
        InvalidResponseKind::WrongPayloadSize => {
            hdr.payload_size = hdr.payload_size.wrapping_add(1)
        }
        InvalidResponseKind::InvalidResultCode => {
            hdr.result = crate::error::VfsResultCode::new(-999)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn test_phase4ib2_mock_delivery_success_shapes_are_deterministic() {
    let mut mock = MockVfsTransport::new();
    let pid = crate::types::ProcessId::new(10);
    let next_handle_before_offer = mock.next_handle;

    let offer1 = OfferHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::OfferHandle,
            1,
            pid,
            OfferHandleRequest::payload_size(),
        ),
        source_handle: crate::types::VfsHandle::new(1),
        target_pid: crate::types::ProcessId::new(20),
        requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
        delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
        reserved: 0,
    };
    let mut offer2 = offer1;
    offer2.header.request_id = 2;

    let r1 = mock.send_offer_handle(&offer1);
    let r2 = mock.send_offer_handle(&offer2);

    assert_eq!(r1.delivery_id, 1);
    assert_eq!(r2.delivery_id, 2);
    assert_eq!(r1.header.opcode, crate::ipc::VfsOpcode::OfferHandle.raw());
    assert_eq!(r1.header.payload_size, 8);
    assert_eq!(r1.header.request_id, 1);
    assert_eq!(r1.header.pid, pid);
    assert_eq!(r2.header.request_id, 2);
    assert_eq!(mock.next_handle, next_handle_before_offer);

    let claim1 = ClaimHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::ClaimHandle,
            3,
            crate::types::ProcessId::new(20),
            ClaimHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    };
    let mut claim2 = claim1;
    claim2.header.request_id = 4;

    let c1 = mock.send_claim_handle(&claim1);
    let c2 = mock.send_claim_handle(&claim2);

    assert_eq!(c1.handle, crate::types::VfsHandle::new(1));
    assert_eq!(c2.handle, c1.handle);
    assert_eq!(c1.header.opcode, crate::ipc::VfsOpcode::ClaimHandle.raw());
    assert_eq!(c1.header.payload_size, 24);
    assert_eq!(c1.flags, crate::types::OpenFlags::RDWR.raw());
    assert_eq!(
        c1.granted_rights,
        crate::security::VfsRights::READ_DATA.to_raw(),
    );
    assert_eq!(c1.mode, crate::types::FileMode::new_regular(0o600).raw());
    assert_eq!(c1.reserved, [0; 6]);
    assert_eq!(c2.flags, c1.flags);
    assert_eq!(c2.granted_rights, c1.granted_rights);
    assert_eq!(c2.mode, c1.mode);
    assert_eq!(c2.reserved, c1.reserved);

    let next_handle_before_cancel = mock.next_handle;
    let next_delivery_id_before_cancel = mock.next_delivery_id;
    let cancel = CancelHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::CancelHandle,
            5,
            pid,
            CancelHandleRequest::payload_size(),
        ),
        delivery_id: 2,
    };
    let cx = mock.send_cancel_handle(&cancel);
    assert_eq!(cx.header.opcode, crate::ipc::VfsOpcode::CancelHandle.raw());
    assert_eq!(cx.header.payload_size, 0);
    assert!(cx.header.result.is_ok());
    assert_eq!(mock.next_handle, next_handle_before_cancel);
    assert_eq!(mock.next_delivery_id, next_delivery_id_before_cancel);
}

#[test]
fn test_phase4ib2_mock_delivery_ids_and_handles_are_monotonic() {
    let mut mock = MockVfsTransport::new();
    let pid = crate::types::ProcessId::new(1);

    let req = OfferHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::OfferHandle,
            1,
            pid,
            OfferHandleRequest::payload_size(),
        ),
        source_handle: crate::types::VfsHandle::new(1),
        target_pid: pid,
        requested_rights: 0,
        delivery_mode: 1,
        reserved: 0,
    };

    let r1 = mock.send_offer_handle(&req);
    let mut retry = req;
    retry.header.request_id = 2;
    let r2 = mock.send_offer_handle(&retry);
    assert_eq!(r1.delivery_id + 1, r2.delivery_id);

    let claim1 = ClaimHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::ClaimHandle,
            2,
            pid,
            ClaimHandleRequest::payload_size(),
        ),
        delivery_id: r1.delivery_id,
    };
    let mut claim2 = claim1;
    claim2.header.request_id = 3;
    claim2.delivery_id = r2.delivery_id;
    let c1 = mock.send_claim_handle(&claim1);
    let c2 = mock.send_claim_handle(&claim2);
    assert_eq!(c1.handle, crate::types::VfsHandle::new(1));
    assert_eq!(c2.handle, crate::types::VfsHandle::new(c1.handle.raw() + 1));
}

#[test]
fn test_phase4ib2_mock_delivery_failures_are_one_shot() {
    let mut mock = MockVfsTransport::new();
    let pid = crate::types::ProcessId::new(1);

    // Offer
    mock.inject_offer_handle_failure();
    let req1 = OfferHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::OfferHandle,
            1,
            pid,
            OfferHandleRequest::payload_size(),
        ),
        source_handle: crate::types::VfsHandle::new(1),
        target_pid: pid,
        requested_rights: 0,
        delivery_mode: 1,
        reserved: 0,
    };
    let e1 = mock.send_offer_handle(&req1);
    assert_eq!(
        e1.header.result,
        crate::error::VfsError::InternalError.to_result_code()
    );
    assert_eq!(mock.next_delivery_id, 1);

    let e2 = mock.send_offer_handle(&req1);
    assert!(e2.header.result.is_ok());
    assert_eq!(mock.next_delivery_id, 2);

    // Claim
    mock.inject_claim_handle_failure();
    let req2 = ClaimHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::ClaimHandle,
            2,
            pid,
            ClaimHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    };
    let c1 = mock.send_claim_handle(&req2);
    assert_eq!(
        c1.header.result,
        crate::error::VfsError::InternalError.to_result_code()
    );
    assert_eq!(mock.next_handle, 1);

    let c2 = mock.send_claim_handle(&req2);
    assert!(c2.header.result.is_ok());
    assert_eq!(mock.next_handle, 2);

    // Cancel
    mock.inject_cancel_handle_failure();
    let handle_before = mock.next_handle;
    let delivery_before = mock.next_delivery_id;
    let req3 = CancelHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::CancelHandle,
            3,
            pid,
            CancelHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    };
    let cx1 = mock.send_cancel_handle(&req3);
    assert_eq!(
        cx1.header.result,
        crate::error::VfsError::InternalError.to_result_code()
    );

    let cx2 = mock.send_cancel_handle(&req3);
    assert_eq!(
        cx2.header.result,
        crate::error::VfsError::NotFound.to_result_code()
    );
    assert_eq!(mock.next_handle, handle_before);
    assert_eq!(mock.next_delivery_id, delivery_before);
}

#[test]
fn test_phase4ib2_mock_invalid_response_injection_covers_delivery_ops() {
    let mut mock = MockVfsTransport::new();
    let pid = crate::types::ProcessId::new(1);

    mock.inject_invalid_response(InvalidResponseKind::WrongRequestId);
    let r1 = mock.send_offer_handle(&OfferHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::OfferHandle,
            1,
            pid,
            OfferHandleRequest::payload_size(),
        ),
        source_handle: crate::types::VfsHandle::new(1),
        target_pid: pid,
        requested_rights: 0,
        delivery_mode: 1,
        reserved: 0,
    });
    assert_ne!(r1.header.request_id, 1);

    mock.inject_invalid_response(InvalidResponseKind::WrongOpcode);
    let r2 = mock.send_claim_handle(&ClaimHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::ClaimHandle,
            2,
            pid,
            ClaimHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    });
    assert_ne!(r2.header.opcode, crate::ipc::VfsOpcode::ClaimHandle.raw());

    mock.inject_invalid_response(InvalidResponseKind::WrongPayloadSize);
    let r3 = mock.send_cancel_handle(&CancelHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::CancelHandle,
            3,
            pid,
            CancelHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    });
    assert_ne!(r3.header.payload_size, CancelHandleResponse::payload_size());

    let r4 = mock.send_cancel_handle(&CancelHandleRequest {
        header: crate::ipc::VfsMessageHeader::new(
            crate::ipc::VfsOpcode::CancelHandle,
            4,
            pid,
            CancelHandleRequest::payload_size(),
        ),
        delivery_id: 1,
    });
    assert_eq!(r4.header.payload_size, CancelHandleResponse::payload_size());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::*;
    use crate::types::*;

    fn dummy_header(opcode: VfsOpcode) -> VfsMessageHeader {
        VfsMessageHeader::new(opcode, 1, ProcessId::new(1), 0)
    }

    // -- basic success tests -----------------------------------------------

    #[test]
    fn test_mock_open_success() {
        let mut mock = MockVfsTransport::new();
        let req = OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        let rsp = mock.send_open(&req);
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.handle, VfsHandle::new(1));
    }

    #[test]
    fn test_mock_open_increments() {
        let mut mock = MockVfsTransport::new();
        let req = OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        let r1 = mock.send_open(&req);
        let r2 = mock.send_open(&req);
        assert_eq!(r1.handle, VfsHandle::new(1));
        assert_eq!(r2.handle, VfsHandle::new(2));
    }

    #[test]
    fn test_mock_open_failure() {
        let mut mock = MockVfsTransport::new();
        mock.inject_open_failure();
        let req = OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        let rsp = mock.send_open(&req);
        assert!(rsp.header.result.is_err());
        let rsp2 = mock.send_open(&req);
        assert!(rsp2.header.result.is_ok());
    }

    // -- payload size correctness ------------------------------------------

    #[test]
    fn test_mock_open_payload_size() {
        let mut mock = MockVfsTransport::new();
        let req = OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        let rsp = mock.send_open(&req);
        assert_eq!(rsp.header.payload_size, OpenResponse::payload_size());
    }

    #[test]
    fn test_mock_close_payload_size() {
        let mut mock = MockVfsTransport::new();
        let req = CloseRequest {
            header: dummy_header(VfsOpcode::Close),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_close(&req);
        assert_eq!(rsp.header.payload_size, CloseResponse::payload_size());
    }

    #[test]
    fn test_mock_read_payload_size() {
        let mut mock = MockVfsTransport::new();
        let req = ReadRequest {
            header: dummy_header(VfsOpcode::Read),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0x2000, 128),
        };
        let rsp = mock.send_read(&req);
        assert_eq!(rsp.header.payload_size, ReadResponse::payload_size());
    }

    #[test]
    fn test_mock_write_payload_size() {
        let mut mock = MockVfsTransport::new();
        let req = WriteRequest {
            header: dummy_header(VfsOpcode::Write),
            handle: VfsHandle::new(4),
            buf: BufferRef::new(0x3000, 256),
        };
        let rsp = mock.send_write(&req);
        assert_eq!(rsp.header.payload_size, WriteResponse::payload_size());
    }

    #[test]
    fn test_mock_seek_payload_size() {
        let mut mock = MockVfsTransport::new();
        let open_rsp = mock.send_open(&OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        let req = SeekRequest {
            header: dummy_header(VfsOpcode::Seek),
            handle: open_rsp.handle,
            offset: 42,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        };
        let rsp = mock.send_seek(&req);
        assert_eq!(rsp.header.payload_size, SeekResponse::payload_size());
    }

    #[test]
    fn test_mock_stat_payload_size() {
        let mut mock = MockVfsTransport::new();
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert_eq!(rsp.header.payload_size, StatResponse::payload_size());
    }

    // -- identity echoing --------------------------------------------------

    #[test]
    fn test_mock_open_echoes_request_id() {
        let mut mock = MockVfsTransport::new();
        let req = OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 42, ProcessId::new(7), 0),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        let rsp = mock.send_open(&req);
        assert_eq!(rsp.header.request_id, 42);
        assert_eq!(rsp.header.pid, ProcessId::new(7));
        assert_eq!(rsp.header.opcode, VfsOpcode::Open.raw());
        assert_eq!(rsp.header.abi_version, VFS_ABI_VERSION);
    }

    // -- read/write --------------------------------------------------------

    #[test]
    fn test_mock_read_returns_min_of_buffer() {
        let mut mock = MockVfsTransport::new();
        let req = ReadRequest {
            header: dummy_header(VfsOpcode::Read),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0x2000, 128),
        };
        let rsp = mock.send_read(&req);
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.bytes, 128);
    }

    #[test]
    fn test_mock_read_caps_at_512() {
        let mut mock = MockVfsTransport::new();
        let req = ReadRequest {
            header: dummy_header(VfsOpcode::Read),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0x2000, 4096),
        };
        let rsp = mock.send_read(&req);
        assert_eq!(rsp.bytes, 512);
    }

    #[test]
    fn test_mock_write_returns_buffer_len() {
        let mut mock = MockVfsTransport::new();
        let req = WriteRequest {
            header: dummy_header(VfsOpcode::Write),
            handle: VfsHandle::new(4),
            buf: BufferRef::new(0x3000, 256),
        };
        let rsp = mock.send_write(&req);
        assert_eq!(rsp.bytes, 256);
    }

    // -- seek --------------------------------------------------------------

    #[test]
    fn test_mock_seek_set() {
        let mut mock = MockVfsTransport::new();
        let open_rsp = mock.send_open(&OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        let req = SeekRequest {
            header: dummy_header(VfsOpcode::Seek),
            handle: open_rsp.handle,
            offset: 42,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        };
        let rsp = mock.send_seek(&req);
        assert_eq!(rsp.offset, 42);
    }

    #[test]
    fn test_mock_seek_cur() {
        let mut mock = MockVfsTransport::new();
        let open_rsp = mock.send_open(&OpenRequest {
            header: dummy_header(VfsOpcode::Open),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        let req1 = SeekRequest {
            header: dummy_header(VfsOpcode::Seek),
            handle: open_rsp.handle,
            offset: 100,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        };
        let req2 = SeekRequest {
            header: dummy_header(VfsOpcode::Seek),
            handle: open_rsp.handle,
            offset: 50,
            whence: SeekWhence::Cur,
            _pad: [0; 7],
        };
        mock.send_seek(&req1);
        let rsp = mock.send_seek(&req2);
        assert_eq!(rsp.offset, 150);
    }

    // -- stat --------------------------------------------------------------

    #[test]
    fn test_mock_stat() {
        let mut mock = MockVfsTransport::new();
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.stat.file_type, FileType::File);
        assert_eq!(rsp.stat.size, 65535);
    }

    #[test]
    fn test_mock_stat_failure() {
        let mut mock = MockVfsTransport::new();
        mock.inject_stat_failure();
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_mock_default() {
        let mock: MockVfsTransport = Default::default();
        assert_eq!(mock.next_handle, 1);
    }

    #[test]
    fn test_mock_echoes_request_id_and_pid() {
        let mut mock = MockVfsTransport::new();
        let req = StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 99, ProcessId::new(1234), 0),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert_eq!(rsp.header.request_id, 99);
        assert_eq!(rsp.header.pid, ProcessId::new(1234));
    }

    // -- invalid response injection ----------------------------------------

    #[test]
    fn test_mock_invalid_wrong_request_id() {
        let mut mock = MockVfsTransport::new();
        mock.inject_invalid_response(InvalidResponseKind::WrongRequestId);
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert!(rsp.header.result.is_ok());
        assert_ne!(rsp.header.request_id, 1);
    }

    #[test]
    fn test_mock_invalid_wrong_opcode() {
        let mut mock = MockVfsTransport::new();
        mock.inject_invalid_response(InvalidResponseKind::WrongOpcode);
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert_eq!(rsp.header.opcode, 0);
    }

    #[test]
    fn test_mock_invalid_wrong_abi() {
        let mut mock = MockVfsTransport::new();
        mock.inject_invalid_response(InvalidResponseKind::WrongAbiVersion);
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert_eq!(rsp.header.abi_version, 0);
    }

    #[test]
    fn test_mock_invalid_wrong_payload_size() {
        let mut mock = MockVfsTransport::new();
        mock.inject_invalid_response(InvalidResponseKind::WrongPayloadSize);
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert_ne!(rsp.header.payload_size, StatResponse::payload_size());
    }

    #[test]
    fn test_mock_invalid_result_code() {
        let mut mock = MockVfsTransport::new();
        mock.inject_invalid_response(InvalidResponseKind::InvalidResultCode);
        let req = StatRequest {
            header: dummy_header(VfsOpcode::Stat),
            handle: VfsHandle::new(3),
        };
        let rsp = mock.send_stat(&req);
        assert!(rsp.header.result.is_err());
        assert_eq!(rsp.header.result, crate::error::VfsResultCode::new(-999));
    }

    #[test]
    fn test_phase4ic1_mock_observes_exact_move_mode() {
        let mut mock = MockVfsTransport::new();
        let request = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(1),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(1),
            target_pid: ProcessId::new(2),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let response = mock.send_offer_handle(&request);
        assert!(response.header.result.is_ok());
        assert_eq!(
            mock.last_offer_delivery_mode,
            Some(crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE)
        );
    }

    #[test]
    fn test_phase4ic1_mock_move_ids_are_monotonic() {
        let mut mock = MockVfsTransport::new();
        let request = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(1),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(1),
            target_pid: ProcessId::new(2),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let first = mock.send_offer_handle(&request);
        let mut retry = request;
        retry.header.request_id = 2;
        let second = mock.send_offer_handle(&retry);
        assert!(first.header.result.is_ok());
        assert!(second.header.result.is_ok());
        assert_eq!(second.delivery_id, first.delivery_id + 1);
    }

    #[test]
    fn test_phase4ic2_mock_observe_pending_move_is_read_only() {
        let mut mock = MockVfsTransport::new();
        let offer = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(1),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(7),
            target_pid: ProcessId::new(2),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let offered = mock.send_offer_handle(&offer);
        let observe = ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                2,
                ProcessId::new(1),
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
            source_handle: 7,
        };
        let first = mock.send_observe_handle_move(&observe);
        let second = mock.send_observe_handle_move(&observe);
        assert_eq!(first.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING);
        assert_eq!(second.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING);
    }

    #[test]
    fn test_phase4ic2_mock_observe_tracks_claimed_and_cancelled_terminals() {
        let mut mock = MockVfsTransport::new();
        let offer = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(1),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(7),
            target_pid: ProcessId::new(2),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let claimed = mock.send_offer_handle(&offer);
        let mut second_offer = offer;
        second_offer.header.request_id = 2;
        let cancelled = mock.send_offer_handle(&second_offer);
        mock.send_claim_handle(&ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: claimed.delivery_id,
        });
        mock.send_cancel_handle(&CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                3,
                ProcessId::new(1),
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: cancelled.delivery_id,
        });
        let observe = |id| ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                4,
                ProcessId::new(1),
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: id,
            source_handle: 7,
        };
        assert_eq!(
            mock.send_observe_handle_move(&observe(claimed.delivery_id))
                .status,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED
        );
        assert_eq!(
            mock.send_observe_handle_move(&observe(cancelled.delivery_id))
                .status,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
        );
    }

    #[test]
    fn test_phase4ic2_mock_observe_rejects_unknown_or_wrong_identity() {
        let mut mock = MockVfsTransport::new();
        let request = ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                1,
                ProcessId::new(1),
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 77,
            source_handle: 7,
        };
        let response = mock.send_observe_handle_move(&request);
        assert_eq!(
            response.header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );
        assert_eq!(response.delivery_id, 0);
        assert_eq!(response.source_handle, 0);
    }

    fn phase4ic3_mock_offer(mode: u16, request_id: u64) -> OfferHandleRequest {
        OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                request_id,
                crate::types::ProcessId::new(1),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: crate::types::VfsHandle::new(7),
            target_pid: crate::types::ProcessId::new(2),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: mode,
            reserved: 0,
        }
    }

    #[test]
    fn test_phase4ic3_mock_copy_offer_replay_is_exact_and_nonallocating() {
        let mut mock = MockVfsTransport::new();
        let request = phase4ic3_mock_offer(crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY, 1);
        let first = mock.send_offer_handle(&request);
        let next_before = mock.next_delivery_id;
        let replay = mock.send_offer_handle(&request);
        assert_eq!(replay.delivery_id, first.delivery_id);
        assert_eq!(mock.next_delivery_id, next_before);
        assert_eq!(mock.move_deliveries.iter().flatten().count(), 1);
    }

    #[test]
    fn test_phase4ic3_mock_copy_offer_replay_payload_mismatch_is_internal() {
        let mut mock = MockVfsTransport::new();
        let request = phase4ic3_mock_offer(crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY, 1);
        let _ = mock.send_offer_handle(&request);
        let mut mismatch = request;
        mismatch.target_pid = crate::types::ProcessId::new(3);
        let response = mock.send_offer_handle(&mismatch);
        assert_eq!(
            response.header.result,
            crate::error::VfsError::InternalError.to_result_code()
        );
        assert_eq!(mock.move_deliveries.iter().flatten().count(), 1);
    }

    #[test]
    fn test_phase4ic3_mock_claim_replay_returns_same_handle_without_allocation() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            1,
        ));
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                crate::types::ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let first = mock.send_claim_handle(&claim);
        let next_before = mock.next_handle;
        let replay = mock.send_claim_handle(&claim);
        assert_eq!(replay.handle, first.handle);
        assert_eq!(replay.granted_rights, first.granted_rights);
        assert_eq!(mock.next_handle, next_before);
    }

    #[test]
    fn test_phase4ic3_mock_copy_target_ack_removes_receipt() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            1,
        ));
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                crate::types::ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let claimed = mock.send_claim_handle(&claim);
        let ack = AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                3,
                crate::types::ProcessId::new(2),
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            target_handle: claimed.handle.raw(),
        };
        assert!(mock
            .send_acknowledge_handle_claim(&ack)
            .header
            .result
            .is_ok());
        assert!(mock.move_deliveries.iter().all(Option::is_none));
    }

    #[test]
    fn test_phase4ic3_mock_move_target_ack_then_source_ack_closes_receipt() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            1,
        ));
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                crate::types::ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let claimed = mock.send_claim_handle(&claim);
        let target_ack = AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                3,
                crate::types::ProcessId::new(2),
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            target_handle: claimed.handle.raw(),
        };
        assert!(mock
            .send_acknowledge_handle_claim(&target_ack)
            .header
            .result
            .is_ok());
        assert!(mock
            .move_deliveries
            .iter()
            .flatten()
            .any(|r| r.delivery_id == offer.delivery_id));
        let source_ack = AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                4,
                crate::types::ProcessId::new(1),
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            source_handle: 7,
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        };
        assert!(mock
            .send_acknowledge_handle_move(&source_ack)
            .header
            .result
            .is_ok());
        assert!(mock.move_deliveries.iter().all(Option::is_none));
    }

    #[test]
    fn test_phase4ic3_mock_move_source_ack_then_target_ack_closes_receipt() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            1,
        ));
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                crate::types::ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let claimed = mock.send_claim_handle(&claim);
        let source_ack = AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                3,
                crate::types::ProcessId::new(1),
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            source_handle: 7,
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        };
        assert!(mock
            .send_acknowledge_handle_move(&source_ack)
            .header
            .result
            .is_ok());
        let target_ack = AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                4,
                crate::types::ProcessId::new(2),
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            target_handle: claimed.handle.raw(),
        };
        assert!(mock
            .send_acknowledge_handle_claim(&target_ack)
            .header
            .result
            .is_ok());
        assert!(mock.move_deliveries.iter().all(Option::is_none));
    }

    #[test]
    fn test_phase4ic3_mock_pending_target_ack_is_busy() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            1,
        ));
        let ack = AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                2,
                crate::types::ProcessId::new(2),
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            target_handle: 1,
        };
        assert_eq!(
            mock.send_acknowledge_handle_claim(&ack).header.result,
            crate::error::VfsError::Busy.to_result_code()
        );
    }

    #[test]
    fn test_phase4ic3_mock_malformed_claim_commits_replay_receipt() {
        let mut mock = MockVfsTransport::new();
        let offer = mock.send_offer_handle(&phase4ic3_mock_offer(
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            1,
        ));
        mock.inject_invalid_response(InvalidResponseKind::WrongPayloadSize);
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                2,
                crate::types::ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let malformed = mock.send_claim_handle(&claim);
        assert_ne!(
            malformed.header.payload_size,
            ClaimHandleResponse::payload_size()
        );
        let next_before = mock.next_handle;
        let replay = mock.send_claim_handle(&claim);
        assert_eq!(replay.handle, crate::types::VfsHandle::new(1));
        assert_eq!(mock.next_handle, next_before);
    }
}
