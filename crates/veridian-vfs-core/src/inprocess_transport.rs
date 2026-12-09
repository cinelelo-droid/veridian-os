//! In-process VFS transport — links [`VfsClient`] to [`VfsServer`] through
//! [`MockUserMemory`] without real IPC.
//!
//! [`InProcessVfsTransport`] implements [`VfsTransport`] and delegates every
//! request to the corresponding [`VfsServer`] handler.  For [`OpenRequest`]
//! it reads path bytes from the mock memory and passes them to the server;
//! for read/write it validates buffer permissions through the mock memory
//! before dispatching.
//!
//! This transport does **not** perform any real IPC, syscalls, shared
//! memory, or pointer dereferencing.
//!
//! [`VfsClient`]: crate::client::VfsClient
//! [`VfsServer`]: crate::server::VfsServer
//! [`MockUserMemory`]: crate::memory::MockUserMemory
//! [`VfsTransport`]: crate::mock_transport::VfsTransport

use crate::error::VfsError;
use crate::fs_mock::VFS_MOCK_MAX_FILE_SIZE;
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
    StatRequest, StatResponse, UnlinkRequest, UnlinkResponse, VfsOpcode, VfsReplyHeader,
    WriteRequest, WriteResponse,
};
use crate::memory::MockUserMemory;
use crate::mock_transport::VfsTransport;
use crate::path::VFS_MAX_PATH_LEN;
use crate::security::VfsRights;
use crate::server::VfsServer;
use crate::types::VfsHandle;

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// InProcessVfsTransport
// ---------------------------------------------------------------------------

/// Transport that connects a [`VfsClient`] to a [`VfsServer`] in the same
/// process, using [`MockUserMemory`] to simulate safe memory access.
#[derive(Debug, Clone)]
pub struct InProcessVfsTransport {
    server: VfsServer,
    memory: MockUserMemory,
}

impl InProcessVfsTransport {
    /// Create a new in-process transport.
    ///
    /// The transport takes ownership of the server and the memory mock.
    pub fn new(server: VfsServer, memory: MockUserMemory) -> Self {
        Self { server, memory }
    }

    /// Return a reference to the underlying server.
    pub fn server(&self) -> &VfsServer {
        &self.server
    }

    /// Return a mutable reference to the underlying server.
    pub fn server_mut(&mut self) -> &mut VfsServer {
        &mut self.server
    }

    /// Return a reference to the mock memory.
    pub fn memory(&self) -> &MockUserMemory {
        &self.memory
    }

    /// Return a mutable reference to the mock memory.
    pub fn memory_mut(&mut self) -> &mut MockUserMemory {
        &mut self.memory
    }
}

// -- error response helpers -------------------------------------------------

fn opcode_from_header(opcode: u16) -> VfsOpcode {
    VfsOpcode::from_raw(opcode).unwrap_or(VfsOpcode::Open)
}

fn mk_err_create(req: &CreateRequest, err: VfsError) -> CreateResponse {
    CreateResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        handle: VfsHandle::INVALID,
    }
}

fn mk_err_mkdir(req: &MkdirRequest, err: VfsError) -> MkdirResponse {
    MkdirResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

fn mk_err_unlink(req: &UnlinkRequest, err: VfsError) -> UnlinkResponse {
    UnlinkResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

fn mk_err_rmdir(req: &RmdirRequest, err: VfsError) -> RmdirResponse {
    RmdirResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

fn mk_err_rename(req: &RenameRequest, err: VfsError) -> RenameResponse {
    RenameResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

fn mk_err_open(req: &OpenRequest, err: VfsError) -> OpenResponse {
    OpenResponse {
        header: VfsReplyHeader::err(
            opcode_from_header(req.header.opcode),
            req.header.request_id,
            req.header.pid,
            err,
        ),
        handle: VfsHandle::INVALID,
    }
}

fn mk_err_read(err: VfsError, rid: u64, pid: crate::types::ProcessId) -> ReadResponse {
    ReadResponse {
        header: VfsReplyHeader::err(VfsOpcode::Read, rid, pid, err),
        bytes: 0,
    }
}

fn mk_err_write(err: VfsError, rid: u64, pid: crate::types::ProcessId) -> WriteResponse {
    WriteResponse {
        header: VfsReplyHeader::err(VfsOpcode::Write, rid, pid, err),
        bytes: 0,
    }
}

// ---------------------------------------------------------------------------
// VfsTransport implementation
// ---------------------------------------------------------------------------

impl VfsTransport for InProcessVfsTransport {
    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
        self.server.handle_offer_handle(req)
    }

    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
        self.server.handle_claim_handle(req)
    }

    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
        self.server.handle_cancel_handle(req)
    }

    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse {
        self.server.handle_observe_handle_move(req)
    }

    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse {
        self.server.handle_acknowledge_handle_move(req)
    }

    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse {
        self.server.handle_acknowledge_handle_claim(req)
    }
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
        let mut path_buf = [0u8; VFS_MAX_PATH_LEN];
        let n = match self.memory.read_path(req.path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                path_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_open(req, e),
        };
        self.server.handle_open(req, &path_buf[..n])
    }

    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
        self.server.handle_close(req)
    }

    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
        // Validate buffer (must be writable — server writes into it).
        if let Err(e) = self.memory.validate_buffer_access(req.buf, true) {
            return mk_err_read(e, req.header.request_id, req.header.pid);
        }

        // Look up open file entry with full security checks
        // (PID, epoch, delegation state).
        let entry = match self.server.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return mk_err_read(e, req.header.request_id, req.header.pid),
        };

        // Check that the handle was granted read rights.
        if !entry.granted_rights.contains(VfsRights::READ_DATA) {
            return mk_err_read(
                VfsError::PermissionDenied,
                req.header.request_id,
                req.header.pid,
            );
        }

        // Also check the open flags (local sanity check).
        if !entry.flags.can_read() {
            return mk_err_read(
                VfsError::PermissionDenied,
                req.header.request_id,
                req.header.pid,
            );
        }

        // Read from driver into a temporary buffer.
        let max_len = core::cmp::min(req.buf.len as usize, VFS_MOCK_MAX_FILE_SIZE);
        let mut temp = [0u8; VFS_MOCK_MAX_FILE_SIZE];

        let n = {
            let driver_and_fs = match self.server.get_driver_and_fs_mut(entry.driver_id) {
                Ok(pair) => pair,
                Err(e) => {
                    return mk_err_read(e, req.header.request_id, req.header.pid);
                }
            };
            match driver_and_fs
                .0
                .read(entry.driver_handle, &mut temp[..max_len], driver_and_fs.1)
            {
                Ok(c) => c as usize,
                Err(e) => {
                    return mk_err_read(e, req.header.request_id, req.header.pid);
                }
            }
        };

        // Copy data to mock user memory.
        if n > 0 {
            if let Err(e) = self
                .memory
                .write_bytes(req.buf.ptr, req.buf.len, &temp[..n])
            {
                return mk_err_read(e, req.header.request_id, req.header.pid);
            }
        }

        ReadResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Read,
                req.header.request_id,
                req.header.pid,
                ReadResponse::payload_size(),
            ),
            bytes: n as u64,
        }
    }

    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        // Validate buffer (must be readonly — server reads from it).
        if let Err(e) = self.memory.validate_buffer_access(req.buf, false) {
            return mk_err_write(e, req.header.request_id, req.header.pid);
        }

        // Refuse a well-formed oversize write buffer at staging with
        // FileTooLarge (mirroring wire staging): the cap-sized copy
        // below must never silently truncate the tail. Uncontained
        // buffers already refused InvalidBuffer above; writes within
        // the cap whose end offset crosses it still refuse
        // FileTooLarge at the filesystem.
        if req.buf.len as usize > VFS_MOCK_MAX_FILE_SIZE {
            return mk_err_write(
                VfsError::FileTooLarge,
                req.header.request_id,
                req.header.pid,
            );
        }

        // Copy data from mock user memory into a temporary buffer.
        let max_len = core::cmp::min(req.buf.len as usize, VFS_MOCK_MAX_FILE_SIZE);
        let mut temp = [0u8; VFS_MOCK_MAX_FILE_SIZE];
        if max_len > 0 {
            if let Err(e) = self
                .memory
                .read_bytes(req.buf.ptr, req.buf.len, &mut temp[..max_len])
            {
                return mk_err_write(e, req.header.request_id, req.header.pid);
            }
        }

        // Look up open file entry with full security checks
        // (PID, epoch, delegation state).
        let entry = match self.server.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return mk_err_write(e, req.header.request_id, req.header.pid),
        };

        // Check that the handle was granted write rights.
        if !entry.granted_rights.contains(VfsRights::WRITE_DATA) {
            return mk_err_write(
                VfsError::PermissionDenied,
                req.header.request_id,
                req.header.pid,
            );
        }

        // Also check the open flags (local sanity check).
        if !entry.flags.can_write() {
            return mk_err_write(
                VfsError::PermissionDenied,
                req.header.request_id,
                req.header.pid,
            );
        }

        // Write data to driver.
        let n = {
            let driver_and_fs = match self.server.get_driver_and_fs_mut(entry.driver_id) {
                Ok(pair) => pair,
                Err(e) => {
                    return mk_err_write(e, req.header.request_id, req.header.pid);
                }
            };
            match driver_and_fs
                .0
                .write(entry.driver_handle, &temp[..max_len], driver_and_fs.1)
            {
                Ok(c) => c,
                Err(e) => {
                    return mk_err_write(e, req.header.request_id, req.header.pid);
                }
            }
        };

        WriteResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
                WriteResponse::payload_size(),
            ),
            bytes: n,
        }
    }

    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        self.server.handle_seek(req)
    }

    fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
        self.server.handle_stat(req)
    }

    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        self.server.handle_readdir(req)
    }

    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
        let mut path_buf = [0u8; VFS_MAX_PATH_LEN];
        let n = match self.memory.read_path(req.path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                path_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_create(req, e),
        };
        self.server.handle_create(req, &path_buf[..n])
    }

    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
        let mut path_buf = [0u8; VFS_MAX_PATH_LEN];
        let n = match self.memory.read_path(req.path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                path_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_mkdir(req, e),
        };
        self.server.handle_mkdir(req, &path_buf[..n])
    }

    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
        let mut path_buf = [0u8; VFS_MAX_PATH_LEN];
        let n = match self.memory.read_path(req.path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                path_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_unlink(req, e),
        };
        self.server.handle_unlink(req, &path_buf[..n])
    }

    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
        let mut path_buf = [0u8; VFS_MAX_PATH_LEN];
        let n = match self.memory.read_path(req.path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                path_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_rmdir(req, e),
        };
        self.server.handle_rmdir(req, &path_buf[..n])
    }

    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
        let mut old_buf = [0u8; VFS_MAX_PATH_LEN];
        let old_n = match self.memory.read_path(req.old_path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                old_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_rename(req, e),
        };

        let mut new_buf = [0u8; VFS_MAX_PATH_LEN];
        let new_n = match self.memory.read_path(req.new_path) {
            Ok(normalized) => {
                let bytes = normalized.as_bytes();
                let len = bytes.len().min(VFS_MAX_PATH_LEN);
                new_buf[..len].copy_from_slice(bytes);
                len
            }
            Err(e) => return mk_err_rename(req, e),
        };

        self.server
            .handle_rename(req, &old_buf[..old_n], &new_buf[..new_n])
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    #[test]
    fn test_inprocess_transport_footprint() {
        // The transport moves by value together with its server
        // (InProcessVfsTransport::new + VfsClient::new, plus Clone in
        // delegation tests).  It once measured ~596 KB, overflowing
        // default test-thread stacks; with the server heap-boxed it is
        // ~1.6 KB.  The 8 KiB cap fails if the server bloats again.
        let s = core::mem::size_of::<InProcessVfsTransport>();
        assert!(
            s <= 8 * 1024,
            "InProcessVfsTransport size = {} bytes; exceeds 8 KiB",
            s
        );
    }

    #[test]
    fn test_phase4ib2_inprocess_offer_then_claim_returns_exact_metadata() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);
        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let req = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: (crate::security::VfsRights::READ_DATA
                | crate::security::VfsRights::READ_METADATA)
                .to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp = transport.send_offer_handle(&req);
        assert!(resp.header.result.is_ok());
        assert_ne!(resp.delivery_id, 0);
        let delivery_id = resp.delivery_id;

        let claim_req = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                2,
                tgt_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let claim_resp = transport.send_claim_handle(&claim_req);
        assert!(claim_resp.header.result.is_ok());
        assert_ne!(claim_resp.handle, crate::types::VfsHandle::INVALID);
        assert_eq!(
            claim_resp.flags,
            (crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE).raw(),
        );
        assert_eq!(
            claim_resp.granted_rights,
            (crate::security::VfsRights::READ_DATA | crate::security::VfsRights::READ_METADATA)
                .to_raw()
        );
        assert_eq!(
            claim_resp.mode,
            crate::types::FileMode::new_regular(0o644).raw(),
        );
        assert_eq!(claim_resp.reserved, [0; 6]);

        let stat_req = crate::ipc::StatRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Stat,
                3,
                tgt_pid,
                crate::ipc::StatRequest::payload_size(),
            ),
            handle: claim_resp.handle,
        };
        let stat_resp = transport.send_stat(&stat_req);
        assert!(stat_resp.header.result.is_ok());

        let claim_resp2 = transport.send_claim_handle(&claim_req);
        assert!(claim_resp2.header.result.is_ok());
        assert_eq!(claim_resp2.handle, claim_resp.handle);
    }

    #[test]
    fn test_phase4ib2_inprocess_offer_then_cancel_removes_pending_delivery() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);
        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let req = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: (crate::security::VfsRights::READ_DATA
                | crate::security::VfsRights::READ_METADATA)
                .to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp = transport.send_offer_handle(&req);
        assert!(resp.header.result.is_ok());
        let delivery_id = resp.delivery_id;

        let cancel_req = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                2,
                src_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let cancel_resp = transport.send_cancel_handle(&cancel_req);
        assert!(cancel_resp.header.result.is_ok());

        let claim_req = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                3,
                tgt_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let claim_resp = transport.send_claim_handle(&claim_req);
        assert_eq!(
            claim_resp.header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );

        let stat_req = crate::ipc::StatRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Stat,
                4,
                src_pid,
                crate::ipc::StatRequest::payload_size(),
            ),
            handle: req.source_handle,
        };
        let stat_resp = transport.send_stat(&stat_req);
        assert!(stat_resp.header.result.is_ok());
    }

    #[test]
    fn test_phase4ib2_inprocess_malformed_offer_is_non_consuming() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);
        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let mut req = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: 99,
            reserved: 0,
        };
        let resp = transport.send_offer_handle(&req);
        assert_eq!(
            resp.header.result,
            crate::error::VfsError::Unsupported.to_result_code()
        );

        req.delivery_mode = crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY;
        req.requested_rights = crate::security::VfsRights::NONE.to_raw();
        let resp = transport.send_offer_handle(&req);
        assert_eq!(
            resp.header.result,
            crate::error::VfsError::PermissionDenied.to_result_code()
        );

        req.requested_rights = crate::security::VfsRights::BYPASS_DAC.to_raw();
        let resp = transport.send_offer_handle(&req);
        assert_eq!(
            resp.header.result,
            crate::error::VfsError::PermissionDenied.to_result_code()
        );

        req.requested_rights = crate::security::VfsRights::READ_DATA.to_raw();
        let resp = transport.send_offer_handle(&req);
        assert!(resp.header.result.is_ok());
        assert_eq!(resp.delivery_id, 1);
    }

    #[test]
    fn test_phase4ib2_inprocess_wrong_claim_target_is_non_consuming() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);
        let third_pid = crate::types::ProcessId::new(42);

        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let req = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp = transport.send_offer_handle(&req);
        let delivery_id = resp.delivery_id;

        let bad_claim = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                2,
                third_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let bad_resp = transport.send_claim_handle(&bad_claim);
        assert_eq!(
            bad_resp.header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );

        let good_claim = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                3,
                tgt_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let good_resp = transport.send_claim_handle(&good_claim);
        assert!(good_resp.header.result.is_ok());
    }

    #[test]
    fn test_phase4ib2_inprocess_wrong_cancel_caller_is_non_consuming() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);
        let third_pid = crate::types::ProcessId::new(42);

        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let req = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp = transport.send_offer_handle(&req);
        let delivery_id = resp.delivery_id;

        let bad_cancel1 = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                2,
                tgt_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let bad_resp1 = transport.send_cancel_handle(&bad_cancel1);
        assert_eq!(
            bad_resp1.header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );

        let bad_cancel2 = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                3,
                third_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let bad_resp2 = transport.send_cancel_handle(&bad_cancel2);
        assert_eq!(
            bad_resp2.header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );

        let good_cancel = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                4,
                src_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let good_resp = transport.send_cancel_handle(&good_cancel);
        assert!(good_resp.header.result.is_ok());
    }

    #[test]
    fn test_phase4ib2_inprocess_terminal_claim_cancel_interleavings_are_not_found() {
        let (srv, src_pid, tgt_pid) = setup_delegation_server();
        let mut mem = crate::memory::MockUserMemory::new();
        mem.register_readonly(0x1000, b"/foo").unwrap();
        let mut transport = InProcessVfsTransport::new(srv, mem);

        let open_req = crate::ipc::OpenRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Open,
                100,
                src_pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 4),
            flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
            mode: crate::types::FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let h = transport.send_open(&open_req).handle;

        let req1 = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                1,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp1 = transport.send_offer_handle(&req1);
        let d1 = resp1.delivery_id;

        let claim1 = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                2,
                tgt_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: d1,
        };
        assert!(transport.send_claim_handle(&claim1).header.result.is_ok());

        let cancel1 = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                3,
                src_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: d1,
        };
        assert_eq!(
            transport.send_cancel_handle(&cancel1).header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );

        let req2 = OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                4,
                src_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt_pid,
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let resp2 = transport.send_offer_handle(&req2);
        let d2 = resp2.delivery_id;

        let cancel2 = CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                5,
                src_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: d2,
        };
        assert!(transport.send_cancel_handle(&cancel2).header.result.is_ok());

        let claim2 = ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                6,
                tgt_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: d2,
        };
        assert_eq!(
            transport.send_claim_handle(&claim2).header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );
    }

    use super::*;
    use crate::client::VfsClient;
    use crate::ipc::VfsMessageHeader;
    use crate::mount::FsDriverId;
    use crate::mount::MountFlags;
    use crate::namespace::NamespaceFlags;
    use crate::path::normalize_path_bytes;
    use crate::security::{VfsCredentials, VfsRights, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use crate::server::MockFsDriver;
    use crate::types::{
        BufferRef, FileDescriptor, FileMode, FileType, OpenFlags, PathRef, ProcessId, SeekWhence,
    };

    fn np(path: &str) -> crate::path::NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    // -----------------------------------------------------------------------
    // Helpers: create a fully-configured server
    // -----------------------------------------------------------------------

    fn make_server() -> (VfsServer, ProcessId) {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        let _ = ns_id;
        (srv, pid)
    }

    fn make_memory() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        // Path region at 0x1000 (5 bytes: "/file").
        mem.register_readonly(0x1000, b"/file").unwrap();
        // Writable buffer for read destination at 0x2000.
        mem.register_writable(0x2000, 128).unwrap();
        // Readonly buffer for write source at 0x3000 (64 bytes).
        mem.register_readonly(0x3000, &[0u8; 64]).unwrap();
        mem
    }

    // -----------------------------------------------------------------------
    // E2E: full client → transport → server flow
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_open_read_write_seek_stat_close() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Open with CREATE — file doesn't exist yet.
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd, FileDescriptor(0));

        // Write 64 bytes from the read-only source buffer.
        let m = client.write(fd, BufferRef::new(0x3000, 64)).unwrap();
        assert_eq!(m, 64);

        // Seek to start.
        let off = client.seek(fd, 0, SeekWhence::Set).unwrap();
        assert_eq!(off, 0);

        // Read back.
        let n = client.read(fd, BufferRef::new(0x2000, 128)).unwrap();
        assert_eq!(n, 64);

        // Stat — size should be 64 (the amount written).
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 64);

        // Close
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_e2e_read_after_close_fails() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
        let result = client.read(fd, BufferRef::new(0x2000, 128));
        assert_eq!(result, Err(crate::error::VfsError::InvalidFd));
    }

    #[test]
    fn test_client_create_excl_refuses_existing_and_creates_missing() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/file").unwrap();
        memory.register_readonly(0x1100, b"/newfile").unwrap();
        memory.register_readonly(0x1200, b"/missing").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // CREATE creates /file; close it so the path exists with no FD.
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);

        // CREATE|EXCL on the existing path refuses typed AlreadyExists
        // at the client and allocates no FD.
        let result = client.open(
            PathRef::new(0x1000, 5),
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
            FileMode::new_regular(0o644),
        );
        assert_eq!(result, Err(crate::error::VfsError::AlreadyExists));
        assert_eq!(client.open_fd_count(), 0);

        // Plain CREATE on the existing path still opens (unchanged).
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // EXCL without CREATE is ignored on an existing path (pinned).
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::EXCL,
                FileMode::empty(),
            )
            .unwrap();
        client.close(fd).unwrap();

        // EXCL without CREATE on a missing path stays NotFound.
        let result = client.open(
            PathRef::new(0x1200, 8),
            OpenFlags::RDONLY | OpenFlags::EXCL,
            FileMode::empty(),
        );
        assert_eq!(result, Err(crate::error::VfsError::NotFound));
        assert_eq!(client.open_fd_count(), 0);

        // CREATE|EXCL on a missing path creates it; repeating the same
        // open now refuses AlreadyExists.
        let fd = client
            .open(
                PathRef::new(0x1100, 8),
                OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
        let result = client.open(
            PathRef::new(0x1100, 8),
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
            FileMode::new_regular(0o644),
        );
        assert_eq!(result, Err(crate::error::VfsError::AlreadyExists));
        assert_eq!(client.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Memory validation via transport
    // -----------------------------------------------------------------------

    #[test]
    fn test_open_with_nonexistent_path_fails() {
        let (server, pid) = make_server();
        let memory = MockUserMemory::new(); // no regions
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.open(
            PathRef::new(0x9999, 5),
            OpenFlags::RDONLY,
            FileMode::empty(),
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_open_with_invalid_path_ref_fails() {
        let (server, pid) = make_server();
        let memory = MockUserMemory::new();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.open(PathRef::INVALID, OpenFlags::RDONLY, FileMode::empty());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_with_nonexistent_buffer_fails() {
        let (server, pid) = make_server();
        let mut memory = make_memory();
        // Only register the path, not the buffer.
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        // Read into a non-existent buffer region.
        let result = client.read(fd, BufferRef::new(0x9999, 128));
        assert_eq!(result, Err(crate::error::VfsError::InvalidBuffer));
    }

    #[test]
    fn test_read_with_readonly_buffer_fails() {
        let (server, pid) = make_server();
        // Create memory with ONLY a readonly region at 0x2000 (no writable).
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/file").unwrap();
        memory
            .register_readonly(0x2000, b"cant write here")
            .unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        let result = client.read(fd, BufferRef::new(0x2000, 14));
        assert_eq!(result, Err(crate::error::VfsError::InvalidBuffer));
    }

    #[test]
    fn test_write_with_nonexistent_buffer_fails() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        // Write from a non-existent buffer region.
        let result = client.write(fd, BufferRef::new(0x9999, 64));
        assert_eq!(result, Err(crate::error::VfsError::InvalidBuffer));
    }

    #[test]
    fn test_zero_length_read_buffer_ok() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        // Zero-length buffer doesn't need a region.
        let n = client.read(fd, BufferRef::new(0, 0)).unwrap();
        assert_eq!(n, 0);
    }

    // -----------------------------------------------------------------------
    // Isolation: two processes in different namespaces with different drivers
    // -----------------------------------------------------------------------

    #[test]
    fn test_isolation_across_namespaces() {
        // Build a single server with two namespaces and two drivers.
        let mut server = VfsServer::new();

        // Driver 1 in namespace A.
        let ns_a = server
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        server
            .register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        server
            .mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(100), ns_a)
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(100),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();

        // Driver 2 in namespace B.
        let ns_b = server
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        server
            .register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        server
            .mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(200), ns_b)
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(200),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();

        // Common mock memory: both processes use the same path ptr.
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        // Clone the server so each transport has independent open state,
        // but both start from the same namespace/mount/driver configuration.
        let server_b = server.clone();
        let mem_b = mem.clone();

        // Process A (PID 100 → namespace A → driver 1).
        let transport_a = InProcessVfsTransport::new(server, mem);
        let mut client_a = VfsClient::new(ProcessId::new(100), transport_a);
        // Use CREATE to create the file in driver 1's fs.
        let fd_a = client_a
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd_a, FileDescriptor(0));

        // Process B (PID 200 → namespace B → driver 2).
        let transport_b = InProcessVfsTransport::new(server_b, mem_b);
        let mut client_b = VfsClient::new(ProcessId::new(200), transport_b);
        // CREATE creates the file in driver 2's isolated fs.
        let fd_b = client_b
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd_b, FileDescriptor(0));

        // Both can stat their file.
        let st_a = client_a.stat(fd_a).unwrap();
        let st_b = client_b.stat(fd_b).unwrap();
        assert_eq!(st_a, st_b); // both are empty files.

        // Each client can close independently.
        client_a.close(fd_a).unwrap();
        client_b.close(fd_b).unwrap();
        assert_eq!(client_a.open_fd_count(), 0);
        assert_eq!(client_b.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Shared server: same VfsServer via two transports using clone
    // -----------------------------------------------------------------------

    #[test]
    fn test_two_clients_same_server_state() {
        let mut server = VfsServer::new();
        let ns_id = server
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        server
            .register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        server
            .mount_in_namespace(ns_id, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(1), ns_id)
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(2), ns_id)
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(1),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(2),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();

        // Pre-create /file in the driver's fs.
        {
            let (driver, fs) = server.get_driver_and_fs_mut(FsDriverId(1)).unwrap();
            fs.create_file(
                &np("/file"),
                FileMode::new_regular(0o644),
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            let _ = driver;
        }

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        // Both transports use clones of the base server config.
        let srv_a = server.clone();
        let srv_b = server;
        let mem_a = mem.clone();
        let mem_b = mem;

        let mut client_a =
            VfsClient::new(ProcessId::new(1), InProcessVfsTransport::new(srv_a, mem_a));
        let mut client_b =
            VfsClient::new(ProcessId::new(2), InProcessVfsTransport::new(srv_b, mem_b));

        // Both clients open the pre-existing /file without CREATE.
        let fd_a = client_a
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        let fd_b = client_b
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(fd_a, FileDescriptor(0));
        assert_eq!(fd_b, FileDescriptor(0));

        // Each client can read — gets the pre-populated data.
        let n_a = client_a.read(fd_a, BufferRef::new(0x2000, 128)).unwrap();
        assert_eq!(n_a, 26); // file has 26 bytes
    }

    // -----------------------------------------------------------------------
    // Transport accessors
    // -----------------------------------------------------------------------

    #[test]
    fn test_transport_accessors() {
        let server = VfsServer::new();
        let memory = MockUserMemory::new();
        let transport = InProcessVfsTransport::new(server, memory);

        // server() returns a reference.
        let _srv: &VfsServer = transport.server();
        let _mem: &MockUserMemory = transport.memory();
        // Verify both are accessible (compilation test).
        assert!(transport.memory().is_empty());
        assert!(transport.server().process_namespaces().is_empty());
    }

    #[test]
    fn test_transport_mut_accessors() {
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/x").unwrap();
        let server = VfsServer::new();
        let mut transport = InProcessVfsTransport::new(server, memory);

        // server_mut allows mutation.
        let ns_id = transport
            .server_mut()
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        transport
            .server_mut()
            .bind_process_to_namespace(ProcessId::new(1), ns_id)
            .unwrap();

        // memory_mut allows mutation.
        transport
            .memory_mut()
            .register_writable(0x2000, 64)
            .unwrap();
        assert_eq!(transport.memory().len(), 2);
    }

    // -----------------------------------------------------------------------
    // Directory / readdir integration tests
    // -----------------------------------------------------------------------

    fn make_dir_clients() -> (VfsServer, ProcessId) {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        (srv, pid)
    }

    fn make_dir_memory() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/").unwrap();
        mem.register_readonly(0x1100, b"/a").unwrap();
        mem.register_readonly(0x1200, b"/b").unwrap();
        mem.register_readonly(0x1300, b"/f").unwrap();
        mem.register_writable(0x2000, 128).unwrap();
        mem.register_readonly(0x3000, b"0123456789").unwrap();
        mem
    }

    #[test]
    fn test_e2e_open_directory_readdir() {
        let (server, pid) = make_dir_clients();
        let memory = make_dir_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        // Empty root — immediate EOF
        assert!(client.readdir(fd).unwrap().is_none());
        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_open_directory_stat() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let dir = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let st = client.stat(dir).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
    }

    #[test]
    fn test_e2e_open_directory_readdir_empty_root() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let dir = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        assert!(client.readdir(dir).unwrap().is_none());
    }

    #[test]
    fn test_e2e_open_directory_readdir_with_file() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        memory.register_readonly(0x1100, b"/a").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create one file and close it
        let fd = client
            .open(
                PathRef::new(0x1100, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Open root dir and read entry
        let dir = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let e1 = client.readdir(dir).unwrap().unwrap();
        assert_eq!(&e1.name[..1], b"a");
        assert!(client.readdir(dir).unwrap().is_none());
        client.close(dir).unwrap();
    }

    #[test]
    fn test_e2e_open_file_readdir_fails() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/f").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        let err = client.readdir(fd).unwrap_err();
        assert_eq!(err, VfsError::NotDirectory);
    }

    #[test]
    fn test_e2e_open_directory_read_write_fails() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"data").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        // read() passes client permission check (RDONLY has READ flag)
        // and returns IsDirectory from the server.
        let err = client.read(fd, BufferRef::new(0x2000, 10)).unwrap_err();
        assert_eq!(err, VfsError::IsDirectory);
        // write() fails client permission check (no WRITE flag) before
        // reaching the server, so it returns PermissionDenied.
        let err = client.write(fd, BufferRef::new(0x3000, 4)).unwrap_err();
        assert_eq!(err, VfsError::PermissionDenied);
    }

    #[test]
    fn test_e2e_directory_stat() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
    }

    // -----------------------------------------------------------------------
    // Directory namespace isolation
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_directory_readdir_isolation() {
        // Two namespaces, each with an isolated driver/fs.  Client A
        // creates a file "alpha" in its root; client B creates "beta".
        // readdir on each namespace must list only its own entries.
        let mut server = VfsServer::new();

        let ns_a = server
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        server
            .register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        server
            .mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(10), ns_a)
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(10),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();

        let ns_b = server
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        server
            .register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        server
            .mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        server
            .bind_process_to_namespace(ProcessId::new(20), ns_b)
            .unwrap();
        server
            .bind_process_credentials(
                ProcessId::new(20),
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/").unwrap();
        mem.register_readonly(0x1100, b"/alpha").unwrap();
        mem.register_readonly(0x1200, b"/beta").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        let server_b = server.clone();
        let mem_b = mem.clone();

        // Client A: create /alpha, then readdir / → should see only "alpha".
        let transport_a = InProcessVfsTransport::new(server, mem);
        let mut client_a = VfsClient::new(ProcessId::new(10), transport_a);
        let fda = client_a
            .open(
                PathRef::new(0x1100, 6),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_a.close(fda).unwrap();

        let dir_a = client_a
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let entry = client_a.readdir(dir_a).unwrap().unwrap();
        assert_eq!(&entry.name[..5], b"alpha");
        assert!(client_a.readdir(dir_a).unwrap().is_none());
        client_a.close(dir_a).unwrap();

        // Client B: create /beta, then readdir / → should see only "beta".
        let transport_b = InProcessVfsTransport::new(server_b, mem_b);
        let mut client_b = VfsClient::new(ProcessId::new(20), transport_b);
        let fdb = client_b
            .open(
                PathRef::new(0x1200, 5),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_b.close(fdb).unwrap();

        let dir_b = client_b
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let entry = client_b.readdir(dir_b).unwrap().unwrap();
        assert_eq!(&entry.name[..4], b"beta");
        assert!(client_b.readdir(dir_b).unwrap().is_none());
        client_b.close(dir_b).unwrap();
    }

    // -----------------------------------------------------------------------
    // Directory double close
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_directory_double_close_fails() {
        let (server, pid) = make_dir_clients();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .open(
                PathRef::new(0x1000, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        client.close(fd).unwrap();
        // Second close on the same FD must fail — the FD is no longer
        // in the client table.
        assert_eq!(client.close(fd), Err(VfsError::InvalidFd));
    }

    // =======================================================================
    //  Fase 4C — Mutable directory operations (E2E)
    // =======================================================================

    // -----------------------------------------------------------------------
    //  create() E2E
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_client_create() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/new-file").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory
            .register_readonly(0x3000, b"Hello, Veridian VFS!")
            .unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // create() returns a FileDescriptor.
        let fd = client
            .create(
                PathRef::new(0x1000, 9),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd, FileDescriptor(0));

        // Write data.
        let content = b"Hello, Veridian VFS!";
        let n = client
            .write(fd, BufferRef::new(0x3000, content.len() as u32))
            .unwrap();
        assert_eq!(n, content.len() as u32);

        // Seek to start.
        let off = client.seek(fd, 0, SeekWhence::Set).unwrap();
        assert_eq!(off, 0);

        // Read back.
        // We read into the writable buffer at 0x2000, then copy to local.
        let n_read = client.read(fd, BufferRef::new(0x2000, 128)).unwrap();
        assert_eq!(n_read, content.len() as u32);

        // Stat — size must match what was written.
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, content.len() as u64);

        // Close.
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);

        // Reopen the file by the same path to confirm it exists.
        let fd2 = client
            .open(
                PathRef::new(0x1000, 9),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(fd2, FileDescriptor(0));
        let st2 = client.stat(fd2).unwrap();
        assert_eq!(st2.file_type, FileType::File);
        assert_eq!(st2.size, content.len() as u64);
        client.close(fd2).unwrap();
    }

    #[test]
    fn test_e2e_client_create_duplicate_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/unique").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // First create succeeds.
        let fd = client
            .create(
                PathRef::new(0x1000, 7),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd, FileDescriptor(0));
        client.close(fd).unwrap();

        // Second create at the same path must fail.
        let result = client.create(
            PathRef::new(0x1000, 7),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        );
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_e2e_client_create_failure_does_not_allocate_fd() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        // Register a path that doesn't exist in the fs.
        memory
            .register_readonly(0x1000, b"/a/b/c/nonexistent")
            .unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // The path's parent /a/b/c doesn't exist, so create will fail.
        let result = client.create(
            PathRef::new(0x1000, 20),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        );
        assert!(result.is_err());
        // No FD should have been allocated.
        assert_eq!(client.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    //  mkdir() E2E
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_client_mkdir() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        memory.register_readonly(0x1100, b"/dir/file").unwrap();
        memory.register_readonly(0x1200, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"data").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /dir.
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Open /dir as directory.
        let dir = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let st = client.stat(dir).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
        client.close(dir).unwrap();

        // Create a file inside /dir.
        let fd = client
            .open(
                PathRef::new(0x1100, 9),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd, BufferRef::new(0x3000, 4)).unwrap();
        client.close(fd).unwrap();

        // Open root and readdir — must show "dir".
        let root = client
            .open(
                PathRef::new(0x1200, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let entry = client.readdir(root).unwrap().unwrap();
        assert_eq!(&entry.name[..3], b"dir");
        assert!(client.readdir(root).unwrap().is_none());
        client.close(root).unwrap();
    }

    #[test]
    fn test_e2e_client_mkdir_already_exists() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();
        // Second mkdir on the same path must fail.
        let result = client.mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755));
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    // -----------------------------------------------------------------------
    //  unlink() E2E
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_client_unlink() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/delete-me").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create the file.
        let fd = client
            .open(
                PathRef::new(0x1000, 10),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Unlink.
        client.unlink(PathRef::new(0x1000, 10)).unwrap();

        // Open again must fail with NotFound.
        let result = client.open(
            PathRef::new(0x1000, 10),
            OpenFlags::RDONLY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));
    }

    #[test]
    fn test_e2e_client_unlink_nonexistent_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/nonexistent").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.unlink(PathRef::new(0x1000, 12));
        assert_eq!(result, Err(VfsError::NotFound));
    }

    #[test]
    fn test_e2e_client_unlink_directory_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/adir").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create a directory first.
        client
            .mkdir(PathRef::new(0x1000, 5), FileMode::new_directory(0o755))
            .unwrap();

        // Unlink on a directory must fail.
        let result = client.unlink(PathRef::new(0x1000, 5));
        assert_eq!(result, Err(VfsError::IsDirectory));
    }

    #[test]
    fn test_e2e_client_unlink_root_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.unlink(PathRef::new(0x1000, 1));
        assert_eq!(result, Err(VfsError::IsDirectory));
    }

    #[test]
    fn test_e2e_client_unlink_does_not_affect_fd_table() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/other").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Open a file.
        let fd = client
            .open(
                PathRef::new(0x1000, 6),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.open_fd_count(), 1);

        // Unlink the same file — fd table remains unchanged.
        client.unlink(PathRef::new(0x1000, 6)).unwrap();
        assert_eq!(client.open_fd_count(), 1);
        // The FD is still valid for operations (file data still accessible).
        assert!(client.contains_fd(fd));

        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    //  rename() E2E
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_client_rename() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/old-name").unwrap();
        memory.register_readonly(0x1100, b"/new-name").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"Saved content!").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create /old-name with content.
        let fd = client
            .open(
                PathRef::new(0x1000, 9),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        let content = b"Saved content!";
        client
            .write(fd, BufferRef::new(0x3000, content.len() as u32))
            .unwrap();
        client.close(fd).unwrap();

        // Rename.
        client
            .rename(PathRef::new(0x1000, 9), PathRef::new(0x1100, 9))
            .unwrap();

        // Old path must not exist anymore.
        let result = client.open(
            PathRef::new(0x1000, 9),
            OpenFlags::RDONLY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));

        // New path must exist and have the preserved content.
        let fd2 = client
            .open(
                PathRef::new(0x1100, 9),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        let st = client.stat(fd2).unwrap();
        assert_eq!(st.size, content.len() as u64);
        client.close(fd2).unwrap();
    }

    #[test]
    fn test_e2e_client_rename_to_existing_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/a").unwrap();
        memory.register_readonly(0x1100, b"/b").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create two files.
        let fa = client
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fa).unwrap();
        let fb = client
            .open(
                PathRef::new(0x1100, 2),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fb).unwrap();

        // Rename /a → /b where /b exists must fail.
        let result = client.rename(PathRef::new(0x1000, 2), PathRef::new(0x1100, 2));
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_e2e_client_rename_root_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        memory.register_readonly(0x1100, b"/new-root").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.rename(PathRef::new(0x1000, 1), PathRef::new(0x1100, 9));
        assert_eq!(result, Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_e2e_client_rename_into_self_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        memory.register_readonly(0x1100, b"/dir/sub").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create a directory.
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Rename /dir → /dir/sub — directory into itself.
        let result = client.rename(PathRef::new(0x1000, 4), PathRef::new(0x1100, 8));
        assert_eq!(result, Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_e2e_client_rename_directory_preserves_children() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/olddir").unwrap();
        memory.register_readonly(0x1100, b"/olddir/child").unwrap();
        memory.register_readonly(0x1200, b"/newdir").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"x").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create dir and a child file.
        client
            .mkdir(PathRef::new(0x1000, 7), FileMode::new_directory(0o755))
            .unwrap();
        let fd = client
            .open(
                PathRef::new(0x1100, 13),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd, BufferRef::new(0x3000, 1)).unwrap();
        client.close(fd).unwrap();

        // Rename the directory.
        client
            .rename(PathRef::new(0x1000, 7), PathRef::new(0x1200, 7))
            .unwrap();

        // Old dir doesn't exist.
        assert_eq!(
            client.open(
                PathRef::new(0x1000, 7),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        // Child is accessible under new dir.
        let fd2 = client
            .open(
                PathRef::new(0x1200, 7),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let entry = client.readdir(fd2).unwrap().unwrap();
        assert_eq!(&entry.name[..5], b"child");
        client.close(fd2).unwrap();
    }

    #[test]
    fn test_e2e_client_rename_nonexistent_old_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/ghost").unwrap();
        memory.register_readonly(0x1100, b"/alive").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.rename(PathRef::new(0x1000, 6), PathRef::new(0x1100, 6));
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // -----------------------------------------------------------------------
    //  Cross-device rename
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_cross_device_rename_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        // Driver A (mounted at /).
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();

        // Driver B (mounted at /mnt).
        srv.register_driver(FsDriverId(20), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/mnt"), FsDriverId(20), MountFlags::empty())
            .unwrap();

        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/file").unwrap();
        memory.register_readonly(0x1100, b"/mnt/file").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(srv, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create /file in driver A.
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Attempt cross-device rename: /file → /mnt/file
        let result = client.rename(PathRef::new(0x1000, 5), PathRef::new(0x1100, 9));
        assert_eq!(result, Err(VfsError::CrossDevice));

        // /file must still exist (no partial change).
        let fd2 = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        client.close(fd2).unwrap();

        // /mnt/file must NOT exist.
        let result = client.open(
            PathRef::new(0x1100, 9),
            OpenFlags::RDONLY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // -----------------------------------------------------------------------
    //  Namespace isolation for mutable operations
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_mkdir_isolation_across_namespaces() {
        let mut srv = VfsServer::new();

        let ns_a = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(10), ns_a)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(10),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let ns_b = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(20), ns_b)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(20),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/adir").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        let srv_b = srv.clone();
        let mem_b = mem.clone();

        // Process A: mkdir /adir.
        let mut client_a = VfsClient::new(ProcessId::new(10), InProcessVfsTransport::new(srv, mem));
        client_a
            .mkdir(PathRef::new(0x1000, 5), FileMode::new_directory(0o755))
            .unwrap();
        let root_a = client_a
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let entry_a = client_a.readdir(root_a).unwrap().unwrap();
        assert_eq!(&entry_a.name[..4], b"adir");
        client_a.close(root_a).unwrap();

        // Process B: /adir should NOT exist.
        let mut client_b =
            VfsClient::new(ProcessId::new(20), InProcessVfsTransport::new(srv_b, mem_b));
        let root_b = client_b
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        assert!(client_b.readdir(root_b).unwrap().is_none());
        client_b.close(root_b).unwrap();
    }

    #[test]
    fn test_e2e_unlink_isolation_across_namespaces() {
        let mut srv = VfsServer::new();

        let ns_a = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(10), ns_a)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(10),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let ns_b = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(20), ns_b)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(20),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/f").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        let srv_b = srv.clone();
        let mem_b = mem.clone();

        // Process A: create /f, then unlink it.
        let mut client_a = VfsClient::new(ProcessId::new(10), InProcessVfsTransport::new(srv, mem));
        let fd = client_a
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_a.close(fd).unwrap();
        client_a.unlink(PathRef::new(0x1000, 2)).unwrap();

        // Process B: /f should still exist (different namespace, different fs).
        let mut client_b =
            VfsClient::new(ProcessId::new(20), InProcessVfsTransport::new(srv_b, mem_b));
        let fd_b = client_b
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_b.close(fd_b).unwrap();
    }

    #[test]
    fn test_e2e_rename_isolation_across_namespaces() {
        let mut srv = VfsServer::new();

        let ns_a = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(10), ns_a)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(10),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let ns_b = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(20), ns_b)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(20),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/a").unwrap();
        mem.register_readonly(0x1100, b"/b").unwrap();
        mem.register_readonly(0x1200, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        let srv_b = srv.clone();
        let mem_b = mem.clone();

        // Process A: create /a, rename /a → /b.
        let mut client_a = VfsClient::new(ProcessId::new(10), InProcessVfsTransport::new(srv, mem));
        let fd = client_a
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_a.close(fd).unwrap();
        client_a
            .rename(PathRef::new(0x1000, 2), PathRef::new(0x1100, 2))
            .unwrap();

        // Process B: /a should still exist (isolated fs).
        let mut client_b =
            VfsClient::new(ProcessId::new(20), InProcessVfsTransport::new(srv_b, mem_b));
        let fd_b = client_b
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client_b.close(fd_b).unwrap();
    }

    // -----------------------------------------------------------------------
    //  Invariant: create/mkdir/unlink/rename do not affect open FD table
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_create_mkdir_unlink_rename_no_fd_leak() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/f").unwrap();
        memory.register_readonly(0x1100, b"/d").unwrap();
        memory.register_readonly(0x1200, b"/g").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Initial FD count is 0.
        assert_eq!(client.open_fd_count(), 0);

        // mkdir does not allocate an FD.
        client
            .mkdir(PathRef::new(0x1100, 2), FileMode::new_directory(0o755))
            .unwrap();
        assert_eq!(client.open_fd_count(), 0);

        // unlink does not allocate an FD (and doesn't affect FD count).
        let fd = client
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.open_fd_count(), 1);
        client.close(fd).unwrap();
        client.unlink(PathRef::new(0x1000, 2)).unwrap();
        // FD was closed before unlink, so count should be 0.
        // But even if it weren't, unlink doesn't touch FD table.
        assert_eq!(client.open_fd_count(), 0);

        // rename does not allocate an FD.
        let fd2 = client
            .open(
                PathRef::new(0x1200, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd2).unwrap();
        // After close, count is 0.
        assert_eq!(client.open_fd_count(), 0);
        // Rename a non-existent path fails, but still doesn't affect FD count.
        let _ = client.rename(PathRef::new(0x1200, 2), PathRef::new(0x1000, 2));
        assert_eq!(client.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    //  Invariant: payload_size validation in create/mkdir/unlink/rename
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_create_response_payload_size() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/invariant").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let fd = client
            .create(
                PathRef::new(0x1000, 10),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        // The create succeeded — payload_size was correct.
        assert!(fd.is_valid());
        client.close(fd).unwrap();
    }

    // -----------------------------------------------------------------------
    //  Invariant: failed create does not leave partial state
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_create_invalid_path_does_not_allocate() {
        let (server, pid) = make_server();
        let memory = MockUserMemory::new();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // PathRef pointing to non-existent memory.
        let result = client.create(
            PathRef::new(0x9999, 5),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        );
        assert!(result.is_err());
        assert_eq!(client.open_fd_count(), 0);
    }

    // -----------------------------------------------------------------------
    //  Fase 4D: lifecycle — unlink with open handle, recriação, same-path rename
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_stat_after_unlink_open_shows_zero_links() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create file
        let fd = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::WRONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Open it
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();

        // Unlink while open
        client.unlink(PathRef::new(0x1000, 5)).unwrap();

        // Stat should show link_count = 0
        let stat = client.stat(fd).unwrap();
        assert_eq!(stat.link_count, 0);
        assert_eq!(stat.file_type, FileType::File);

        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_recreate_same_path_while_old_open() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create initial file with data
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x4000, b"old data").unwrap();
        }
        let fd1 = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::WRONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd1, BufferRef::new(0x4000, 8)).unwrap();
        client.close(fd1).unwrap();

        // Open the file (keep it open)
        let fd1 = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();

        // Unlink
        client.unlink(PathRef::new(0x1000, 5)).unwrap();

        // Recreate same path with new data
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x5000, b"new data").unwrap();
        }
        let fd2 = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::WRONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd2, BufferRef::new(0x5000, 8)).unwrap();
        client.close(fd2).unwrap();

        // fd1 should still read old data
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_writable(0x6000, 16).unwrap();
        }
        let n = client.read(fd1, BufferRef::new(0x6000, 16)).unwrap();
        assert_eq!(n, 8);

        // Close old handle
        client.close(fd1).unwrap();

        // New file should still exist and be readable
        let fd3 = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd3).unwrap();
    }

    #[test]
    fn test_e2e_rename_open_file_preserves_handle() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create and write file
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x4000, b"original").unwrap();
        }
        let fd = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd, BufferRef::new(0x4000, 8)).unwrap();

        // Rename while open
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x1100, b"/newfile").unwrap();
        }
        client
            .rename(PathRef::new(0x1000, 5), PathRef::new(0x1100, 8))
            .unwrap();

        // Old path should not exist
        assert_eq!(
            client.open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::NotFound)
        );

        // New path should exist
        let fd2 = client
            .open(
                PathRef::new(0x1100, 8),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd2).unwrap();

        // Original fd should still work
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_writable(0x5000, 16).unwrap();
        }
        client.seek(fd, 0, SeekWhence::Set).unwrap();
        let n = client.read(fd, BufferRef::new(0x5000, 16)).unwrap();
        assert_eq!(n, 8);

        // Stat via handle should work
        let stat = client.stat(fd).unwrap();
        assert_eq!(stat.size, 8);

        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_rename_open_directory_preserves_handle() {
        let (server, pid) = make_server();
        let mut memory = make_memory();
        // Register path for /dir at a different address than make_memory's buffers
        memory.register_readonly(0x5000, b"/dir").unwrap();
        memory.register_readonly(0x5100, b"/renamed").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create directory and child file
        client
            .mkdir(PathRef::new(0x5000, 4), FileMode::new_directory(0o755))
            .unwrap();

        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x6000, b"/dir/child").unwrap();
        }
        let fd = client
            .create(
                PathRef::new(0x6000, 10),
                OpenFlags::WRONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Open directory for readdir
        let fd = client
            .open(
                PathRef::new(0x5000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();

        // Rename directory
        client
            .rename(PathRef::new(0x5000, 4), PathRef::new(0x5100, 8))
            .unwrap();

        // readdir should still work via open handle
        let entry = client.readdir(fd).unwrap().unwrap();
        assert_eq!(entry.name_len, 5); // "child"
        assert_eq!(&entry.name[..5], b"child");

        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_failed_rename_does_not_change_tree() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create two files
        let fd1 = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd1).unwrap();

        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x1100, b"/file2").unwrap();
        }
        let fd2 = client
            .create(
                PathRef::new(0x1100, 6),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd2).unwrap();

        // Try rename to existing target
        assert_eq!(
            client.rename(PathRef::new(0x1000, 5), PathRef::new(0x1100, 6)),
            Err(VfsError::AlreadyExists)
        );

        // Both should still exist
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        let fd = client
            .open(
                PathRef::new(0x1100, 6),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_rename_preserves_node_count() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create file
        let fd = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Rename
        {
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(0x1100, b"/renamed").unwrap();
        }
        client
            .rename(PathRef::new(0x1000, 5), PathRef::new(0x1100, 8))
            .unwrap();

        // New path exists
        let fd = client
            .open(
                PathRef::new(0x1100, 8),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // Old path gone
        assert_eq!(
            client.open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_e2e_exhaustion_recovery_nodes() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create files until we hit the limit
        // VFS_MOCK_MAX_NODES = 16, root uses 1, alloc_node scans 2..16 = 14 slots
        // But root dir only has VFS_MOCK_MAX_DIR_ENTRIES = 8 entries
        let names: [(&[u8], u32); 8] = [
            (b"/f0", 3),
            (b"/f1", 3),
            (b"/f2", 3),
            (b"/f3", 3),
            (b"/f4", 3),
            (b"/f5", 3),
            (b"/f6", 3),
            (b"/f7", 3),
        ];
        let mut created = 0;
        for (i, (name, len)) in names.iter().enumerate() {
            let addr = (0x4000 + i * 16) as u64;
            let mem = client.transport_mut().memory_mut();
            mem.register_readonly(addr, name).unwrap();

            let result = client.create(
                PathRef::new(addr, *len),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            );

            if result.is_ok() {
                created += 1;
            } else {
                break;
            }
        }

        // Should have created up to 8 files (root dir limit)
        assert!(created > 0);
        assert!(created <= 8); // VFS_MOCK_MAX_DIR_ENTRIES

        // Next create should fail
        let mem = client.transport_mut().memory_mut();
        mem.register_readonly(0x5000, b"/fail").unwrap();
        assert_eq!(
            client.create(
                PathRef::new(0x5000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::NoSpace)
        );

        // Unlink one
        let mem = client.transport_mut().memory_mut();
        let addr = 0x4000_u64;
        mem.register_readonly(addr, b"/f0").unwrap();
        client.unlink(PathRef::new(addr, 3)).unwrap();

        // Now create should succeed
        let mem = client.transport_mut().memory_mut();
        mem.register_readonly(0x5000, b"/new").unwrap();
        let fd = client
            .create(
                PathRef::new(0x5000, 4),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_unlink_open_then_close_recovers_capacity() {
        let (server, pid) = make_server();
        let memory = make_memory();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create file
        let fd = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();

        // Unlink while open
        client.unlink(PathRef::new(0x1000, 5)).unwrap();

        // Close - should recover capacity
        client.close(fd).unwrap();

        // After close, path should be reusable
        let fd2 = client
            .create(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd2).unwrap();
    }

    // =======================================================================
    //  Fase 4E — rmdir E2E tests
    // =======================================================================

    // -----------------------------------------------------------------------
    //  rmdir básico
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_basic() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/empty").unwrap();
        memory.register_readonly(0x1100, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /empty
        client
            .mkdir(PathRef::new(0x1000, 6), FileMode::new_directory(0o755))
            .unwrap();

        // rmdir /empty
        client.rmdir(PathRef::new(0x1000, 6)).unwrap();

        // Open /empty should fail with NotFound
        let result = client.open(
            PathRef::new(0x1000, 6),
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // -----------------------------------------------------------------------
    //  rmdir de diretório não vazio
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_not_empty_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        memory.register_readonly(0x1100, b"/dir/file").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"data").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /dir
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Create a file inside /dir
        let fd = client
            .open(
                PathRef::new(0x1100, 9),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd, BufferRef::new(0x3000, 4)).unwrap();
        client.close(fd).unwrap();

        // rmdir /dir should fail
        let result = client.rmdir(PathRef::new(0x1000, 4));
        assert_eq!(result, Err(VfsError::DirectoryNotEmpty));

        // /dir/file should still be accessible
        let fd = client
            .open(
                PathRef::new(0x1100, 9),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        client.close(fd).unwrap();
    }

    // -----------------------------------------------------------------------
    //  rmdir de diretório aberto (handles permanecem válidos)
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_open_dir_handle_stays_valid() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        memory.register_readonly(0x1100, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /dir
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Open /dir
        let fd = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();

        // rmdir /dir
        client.rmdir(PathRef::new(0x1000, 4)).unwrap();

        // Lookup /dir path should fail
        let result = client.open(
            PathRef::new(0x1000, 4),
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));

        // Stat via handle should work (link_count = 0)
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
        assert_eq!(st.link_count, 0);

        // readdir via handle should return EOF
        assert!(client.readdir(fd).unwrap().is_none());

        // Close handle
        client.close(fd).unwrap();
    }

    // -----------------------------------------------------------------------
    //  Recriação do mesmo path enquanto handle antigo está aberto
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_recreate_same_path_while_old_open() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/dir").unwrap();
        memory.register_readonly(0x1100, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /dir and open it
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();
        let fd1 = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();

        // rmdir /dir (handle stays open)
        client.rmdir(PathRef::new(0x1000, 4)).unwrap();

        // Recreate /dir
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Open the new directory
        let fd2 = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();

        // Close old handle
        client.close(fd1).unwrap();

        // New directory still accessible
        let st = client.stat(fd2).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
        client.close(fd2).unwrap();
    }

    // -----------------------------------------------------------------------
    //  Rename + rmdir
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rename_then_rmdir() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/old").unwrap();
        memory.register_readonly(0x1100, b"/new").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /old
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Rename /old -> /new
        client
            .rename(PathRef::new(0x1000, 4), PathRef::new(0x1100, 4))
            .unwrap();

        // rmdir /new
        client.rmdir(PathRef::new(0x1100, 4)).unwrap();

        // /new should be gone
        let result = client.open(
            PathRef::new(0x1100, 4),
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));

        // /old should also be gone
        let result = client.open(
            PathRef::new(0x1000, 4),
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::empty(),
        );
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // -----------------------------------------------------------------------
    //  rmdir de root falha
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_root_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.rmdir(PathRef::new(0x1000, 1));
        assert_eq!(result, Err(VfsError::Busy));
    }

    // -----------------------------------------------------------------------
    //  rmdir de ficheiro falha
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_file_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/f").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // Create a file
        let fd = client
            .open(
                PathRef::new(0x1000, 2),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();

        // rmdir on a file should fail
        let result = client.rmdir(PathRef::new(0x1000, 2));
        assert_eq!(result, Err(VfsError::NotDirectory));
    }

    // -----------------------------------------------------------------------
    //  rmdir de path inexistente
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_nonexistent_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/ghost").unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        let result = client.rmdir(PathRef::new(0x1000, 6));
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // -----------------------------------------------------------------------
    //  Namespace isolation: rmdir num namespace não afeta outro
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_isolation_across_namespaces() {
        let mut srv = VfsServer::new();

        let ns_a = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(1), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_a, np("/"), FsDriverId(1), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(10), ns_a)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(10),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let ns_b = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(2), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_b, np("/"), FsDriverId(2), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(ProcessId::new(20), ns_b)
            .unwrap();
        srv.bind_process_credentials(
            ProcessId::new(20),
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/dir").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();

        let srv_b = srv.clone();
        let mem_b = mem.clone();

        // Process A: mkdir /dir, rmdir /dir
        let mut client_a = VfsClient::new(ProcessId::new(10), InProcessVfsTransport::new(srv, mem));
        client_a
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();
        client_a.rmdir(PathRef::new(0x1000, 4)).unwrap();

        // Process B: /dir should still exist (different namespace, no rmdir happened here)
        let mut client_b =
            VfsClient::new(ProcessId::new(20), InProcessVfsTransport::new(srv_b, mem_b));
        // mkdir still works in namespace B
        client_b
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();
    }

    // -----------------------------------------------------------------------
    //  Mount point: rmdir no mount point devolve Busy
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rmdir_mount_point_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();

        // Second mount at /mnt
        srv.register_driver(FsDriverId(20), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/mnt"), FsDriverId(20), MountFlags::empty())
            .unwrap();

        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/mnt").unwrap();
        memory.register_readonly(0x1100, b"/mnt/file").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(srv, memory);
        let mut client = VfsClient::new(pid, transport);

        // rmdir on mount point should fail with Busy
        let result = client.rmdir(PathRef::new(0x1000, 4));
        assert_eq!(result, Err(VfsError::Busy));

        // Filesystem under mount is still accessible
        let fd = client
            .open(
                PathRef::new(0x1100, 9),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.close(fd).unwrap();
    }

    // -----------------------------------------------------------------------
    //  Rename + rmdir: combinações
    // -----------------------------------------------------------------------

    #[test]
    fn test_e2e_rename_nonempty_dir_then_rmdir_fails() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/old").unwrap();
        memory.register_readonly(0x1100, b"/new").unwrap();
        memory.register_readonly(0x1200, b"/old/file").unwrap();
        memory.register_readonly(0x1300, b"/new/file").unwrap();
        memory.register_readonly(0x3000, b"data").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /old
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Create /old/file
        let fd = client
            .open(
                PathRef::new(0x1200, 9),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        client.write(fd, BufferRef::new(0x3000, 4)).unwrap();
        client.close(fd).unwrap();

        // Rename /old -> /new
        client
            .rename(PathRef::new(0x1000, 4), PathRef::new(0x1100, 4))
            .unwrap();

        // rmdir /new should fail (directory not empty)
        let result = client.rmdir(PathRef::new(0x1100, 4));
        assert_eq!(result, Err(VfsError::DirectoryNotEmpty));

        // /new/file still accessible at the new path
        let fd = client
            .open(
                PathRef::new(0x1300, 9),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        client.close(fd).unwrap();
    }

    #[test]
    fn test_e2e_rmdir_on_old_path_after_rename_not_found() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/old").unwrap();
        memory.register_readonly(0x1100, b"/new").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /old
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();

        // Rename /old -> /new
        client
            .rename(PathRef::new(0x1000, 4), PathRef::new(0x1100, 4))
            .unwrap();

        // rmdir on old path should fail with NotFound
        let result = client.rmdir(PathRef::new(0x1000, 4));
        assert_eq!(result, Err(VfsError::NotFound));
    }

    #[test]
    fn test_e2e_rename_open_dir_then_rmdir_new_path() {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/old").unwrap();
        memory.register_readonly(0x1100, b"/new").unwrap();
        memory.register_readonly(0x1200, b"/").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = InProcessVfsTransport::new(server, memory);
        let mut client = VfsClient::new(pid, transport);

        // mkdir /old and open it
        client
            .mkdir(PathRef::new(0x1000, 4), FileMode::new_directory(0o755))
            .unwrap();
        let fd = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();

        // Rename /old -> /new
        client
            .rename(PathRef::new(0x1000, 4), PathRef::new(0x1100, 4))
            .unwrap();

        // rmdir /new should succeed (empty directory)
        client.rmdir(PathRef::new(0x1100, 4)).unwrap();

        // Old handle still valid (orphaned directory)
        let st = client.stat(fd).unwrap();
        assert_eq!(st.link_count, 0);
        assert_eq!(st.file_type, FileType::Dir);

        // Close old handle
        client.close(fd).unwrap();
    }
    // -----------------------------------------------------------------------
    // E2E: Delegation via server API + transport for target operations
    // -----------------------------------------------------------------------

    fn setup_delegation_server() -> (VfsServer, crate::types::ProcessId, crate::types::ProcessId) {
        let mut srv = VfsServer::new();
        let src_pid = crate::types::ProcessId::new(1);
        let tgt_pid = crate::types::ProcessId::new(2);
        let ns_id = srv
            .create_namespace(
                crate::path::normalize_path_bytes(b"/").unwrap(),
                crate::namespace::NamespaceFlags::NONE,
            )
            .unwrap();
        for &pid in &[src_pid, tgt_pid] {
            srv.bind_process_to_namespace(pid, ns_id).unwrap();
            srv.bind_process_credentials(
                pid,
                crate::security::VfsCredentials::new(
                    crate::security::SYSTEM_PRINCIPAL_ID,
                    crate::security::SYSTEM_GROUP_ID,
                    crate::security::VfsRights::ALL,
                ),
            )
            .unwrap();
        }
        srv.register_driver(
            crate::mount::FsDriverId(10),
            crate::server::MockFsDriver::new(),
        )
        .unwrap();
        srv.mount_in_namespace(
            ns_id,
            crate::path::normalize_path_bytes(b"/").unwrap(),
            crate::mount::FsDriverId(10),
            crate::mount::MountFlags::empty(),
        )
        .unwrap();
        (srv, src_pid, tgt_pid)
    }

    #[test]
    fn test_e2e_delegation_delegated_read_and_offsets() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        // Source opens file and writes data
        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/data");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let write_req = crate::ipc::WriteRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Write,
                2,
                src_pid,
                crate::ipc::WriteRequest::payload_size(),
            ),
            handle,
            buf: crate::types::BufferRef::new(0x3000, 64),
        };
        let write_rsp = srv.handle_write(&write_req, b"Hello Delegated World!");
        assert!(write_rsp.header.result.is_ok());
        assert_eq!(write_rsp.bytes, 22);

        // Delegate READ_DATA to target
        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();
        assert_ne!(info.handle, handle);

        // Target reads via transport
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/data").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, &[0u8; 64]).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        // Target seeks to 0
        let seek_off = client.seek(fd, 0, crate::types::SeekWhence::Set).unwrap();
        assert_eq!(seek_off, 0);

        // Target reads
        let n = client
            .read(fd, crate::types::BufferRef::new(0x2000, 128))
            .unwrap();
        assert_eq!(n, 22);
    }

    #[test]
    fn test_e2e_delegation_explicit_revoke() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/revoke");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Target reads before revoke (via cloned server)
        let srv_clone = srv.clone();
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/revoke").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv_clone, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();
        let _ = client.read(fd, crate::types::BufferRef::new(0x2000, 128));

        // Source explicitly revokes
        srv.revoke_delegation(src_pid, info.delegation_id).unwrap();

        // Target now gets Revoked via fresh transport on original server
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/revoke").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd2 = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();
        let res = client.read(fd2, crate::types::BufferRef::new(0x2000, 128));
        assert_eq!(res, Err(crate::error::VfsError::Revoked));

        // Target can close (using same client/server)
        client.close(fd2).unwrap();
    }

    #[test]
    fn test_e2e_delegation_source_context_revoke() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/srcrevoke");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Revoke source context
        let _ = srv.revoke_process_context(src_pid);

        // Target sees Revoked
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/srcrevoke").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        let res = client.read(fd, crate::types::BufferRef::new(0x2000, 128));
        assert_eq!(res, Err(crate::error::VfsError::Revoked));
    }

    #[test]
    fn test_e2e_delegation_target_context_revoke() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/tgtrevoke");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Revoke target context
        let _ = srv.revoke_process_context(tgt_pid);

        // Source handle still works (using srv before moving)
        let _ = srv.handle_write(
            &crate::ipc::WriteRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Write,
                    10,
                    src_pid,
                    crate::ipc::WriteRequest::payload_size(),
                ),
                handle,
                buf: crate::types::BufferRef::new(0x3000, 4),
            },
            b"test",
        );

        // Target sees Revoked via transport
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/tgtrevoke").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        let res = client.read(fd, crate::types::BufferRef::new(0x2000, 128));
        assert_eq!(res, Err(crate::error::VfsError::Revoked));
    }

    #[test]
    fn test_e2e_delegation_different_namespaces() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        // Move target to different namespace
        let ns2 = srv
            .create_namespace(
                crate::path::normalize_path_bytes(b"/other").unwrap(),
                crate::namespace::NamespaceFlags::NONE,
            )
            .unwrap();
        srv.bind_process_to_namespace(tgt_pid, ns2).unwrap();
        srv.mount_in_namespace(
            ns2,
            crate::path::normalize_path_bytes(b"/").unwrap(),
            crate::mount::FsDriverId(10),
            crate::mount::MountFlags::empty(),
        )
        .unwrap();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/ns");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Target can use handle even in different namespace
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/ns").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        let n = client
            .read(fd, crate::types::BufferRef::new(0x2000, 128))
            .unwrap();
        assert_eq!(n, 0); // empty file
    }

    #[test]
    fn test_e2e_delegation_source_cleanup() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/srcup");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Cleanup source
        let report = srv.cleanup_process(src_pid).unwrap();
        assert!(report.revoked_delegations > 0);

        // Target sees Revoked
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/srcup").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        let res = client.read(fd, crate::types::BufferRef::new(0x2000, 128));
        assert_eq!(res, Err(crate::error::VfsError::Revoked));
    }

    #[test]
    fn test_e2e_delegation_target_cleanup() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/tgtup");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let _info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Cleanup target
        let report = srv.cleanup_process(tgt_pid).unwrap();
        assert!(report.removed_delegations > 0);

        // Source handle still works
        let w = srv.handle_write(
            &crate::ipc::WriteRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Write,
                    10,
                    src_pid,
                    crate::ipc::WriteRequest::payload_size(),
                ),
                handle,
                buf: crate::types::BufferRef::new(0x3000, 4),
            },
            b"data",
        );
        assert!(w.header.result.is_ok());
    }

    #[test]
    fn test_e2e_delegation_unlink_lifecycle() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 4),
                flags: crate::types::OpenFlags::RDWR | crate::types::OpenFlags::CREATE,
                mode: crate::types::FileMode::new_regular(0o644),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/unlink");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::READ_DATA,
            )
            .unwrap();

        // Write data
        let w = srv.handle_write(
            &crate::ipc::WriteRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Write,
                    2,
                    src_pid,
                    crate::ipc::WriteRequest::payload_size(),
                ),
                handle,
                buf: crate::types::BufferRef::new(0x3000, 4),
            },
            b"data",
        );
        assert!(w.header.result.is_ok());

        // Unlink
        let unlink_req = crate::ipc::UnlinkRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Unlink,
                3,
                src_pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 6),
            flags: 0,
            _pad: [0; 4],
        };
        let ul = srv.handle_unlink(&unlink_req, b"/unlink");
        assert!(ul.header.result.is_ok());

        // Target can still read
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/unlink").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY,
                crate::types::FileMode::new_regular(0),
            )
            .unwrap();

        let _ = client.seek(fd, 0, crate::types::SeekWhence::Set).unwrap();
        let n = client
            .read(fd, crate::types::BufferRef::new(0x2000, 4))
            .unwrap();
        assert_eq!(n, 4);
    }

    #[test]
    fn test_e2e_delegation_rmdir_lifecycle() {
        let (mut srv, src_pid, tgt_pid) = setup_delegation_server();

        // Create directory
        {
            let (driver, fs) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            driver
                .mkdir(
                    &crate::path::normalize_path_bytes(b"/d").unwrap(),
                    crate::types::FileMode::new_directory(0o755),
                    fs,
                    crate::security::SYSTEM_PRINCIPAL_ID,
                    crate::security::SYSTEM_GROUP_ID,
                )
                .unwrap();
        }

        // Open and delegate directory with LIST_DIRECTORY
        let handle = {
            let req = crate::ipc::OpenRequest {
                header: crate::ipc::VfsMessageHeader::new(
                    crate::ipc::VfsOpcode::Open,
                    1,
                    src_pid,
                    crate::ipc::OpenRequest::payload_size(),
                ),
                path: crate::types::PathRef::new(0x1000, 2),
                flags: crate::types::OpenFlags::RDONLY | crate::types::OpenFlags::DIRECTORY,
                mode: crate::types::FileMode::new_directory(0o755),
                _pad: [0; 2],
            };
            let rsp = srv.handle_open(&req, b"/d");
            assert!(rsp.header.result.is_ok());
            rsp.handle
        };

        let info = srv
            .delegate_handle(
                src_pid,
                handle,
                tgt_pid,
                crate::security::VfsRights::LIST_DIRECTORY
                    | crate::security::VfsRights::READ_METADATA,
            )
            .unwrap();

        // Rmdir
        let rmdir_req = crate::ipc::RmdirRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::Rmdir,
                2,
                src_pid,
                crate::ipc::RmdirRequest::payload_size(),
            ),
            path: crate::types::PathRef::new(0x1000, 2),
            flags: 0,
            _pad: [0; 4],
        };
        let rm = srv.handle_rmdir(&rmdir_req, b"/d");
        assert!(rm.header.result.is_ok());

        // Target readdir returns EOF
        let srv2 = srv;
        let mut memory = crate::inprocess_transport::MockUserMemory::new();
        memory.register_readonly(0x1000, b"/d").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        let transport = crate::inprocess_transport::InProcessVfsTransport::new(srv2, memory);
        let mut client = crate::client::VfsClient::new(tgt_pid, transport);
        let fd = client
            .register_handle_as_fd(
                info.handle,
                crate::types::OpenFlags::RDONLY | crate::types::OpenFlags::DIRECTORY,
                crate::types::FileMode::new_directory(0o755),
            )
            .unwrap();

        // After rmdir, readdir should return None (EOF).
        assert!(matches!(client.readdir(fd), Ok(None)));

        // Target stat shows link_count == 0.
        let st = client.stat(fd).unwrap();
        assert_eq!(st.link_count, 0);

        // Target close.
        client.close(fd).unwrap();
    }

    #[test]
    fn test_phase4ic1_inprocess_move_offer_claim_end_to_end() {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/move").unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let open_req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                1,
                source_pid,
                OpenRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let source = transport.send_open(&open_req).handle;
        let offer = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                2,
                source_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let offered = transport.send_offer_handle(&offer);
        assert!(offered.header.result.is_ok());
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                3,
                target_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
        };
        let claimed = transport.send_claim_handle(&claim);
        assert!(claimed.header.result.is_ok());
        assert!(transport.server().open_files().get(source).is_none());
        assert!(transport
            .server()
            .open_files()
            .get(claimed.handle)
            .is_some());
    }

    #[test]
    fn test_phase4ic1_inprocess_move_offer_cancel_end_to_end() {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/move").unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let open_req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                1,
                source_pid,
                OpenRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        let source = transport.send_open(&open_req).handle;
        let offer = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                2,
                source_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let offered = transport.send_offer_handle(&offer);
        assert!(offered.header.result.is_ok());
        let cancel = CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                3,
                source_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
        };
        assert!(transport.send_cancel_handle(&cancel).header.result.is_ok());
        assert!(transport.server().open_files().get(source).is_some());
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                4,
                target_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
        };
        assert_eq!(
            transport.send_claim_handle(&claim).header.result,
            crate::error::VfsError::NotFound.to_result_code()
        );
    }

    #[test]
    fn test_phase4ic2_inprocess_observe_pending_move_end_to_end() {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/move").unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let source = transport
            .send_open(&OpenRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Open,
                    1,
                    source_pid,
                    OpenRequest::payload_size(),
                ),
                path: PathRef::new(0x1000, 5),
                flags: OpenFlags::RDWR | OpenFlags::CREATE,
                mode: FileMode::new_regular(0o644),
                _pad: [0; 2],
            })
            .handle;
        let offered = transport.send_offer_handle(&OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                2,
                source_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        let response = transport.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                3,
                source_pid,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
            source_handle: source.raw(),
        });
        assert_eq!(response.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING);
    }

    #[test]
    fn test_phase4ic2_inprocess_observe_claimed_move_end_to_end() {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/move").unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let source = transport
            .send_open(&OpenRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Open,
                    1,
                    source_pid,
                    OpenRequest::payload_size(),
                ),
                path: PathRef::new(0x1000, 5),
                flags: OpenFlags::RDWR | OpenFlags::CREATE,
                mode: FileMode::new_regular(0o644),
                _pad: [0; 2],
            })
            .handle;
        let offered = transport.send_offer_handle(&OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                2,
                source_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        transport.send_claim_handle(&ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                3,
                target_pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
        });
        let response = transport.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                4,
                source_pid,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
            source_handle: source.raw(),
        });
        assert_eq!(response.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED);
    }

    #[test]
    fn test_phase4ic2_inprocess_observe_cancelled_move_end_to_end() {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/move").unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let source = transport
            .send_open(&OpenRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Open,
                    1,
                    source_pid,
                    OpenRequest::payload_size(),
                ),
                path: PathRef::new(0x1000, 5),
                flags: OpenFlags::RDWR | OpenFlags::CREATE,
                mode: FileMode::new_regular(0o644),
                _pad: [0; 2],
            })
            .handle;
        let offered = transport.send_offer_handle(&OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                2,
                source_pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        transport.send_cancel_handle(&CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                3,
                source_pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
        });
        let response = transport.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                4,
                source_pid,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offered.delivery_id,
            source_handle: source.raw(),
        });
        assert_eq!(
            response.status,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
        );
    }

    fn phase4ic3r1_inprocess_clients() -> (
        std::boxed::Box<VfsClient<InProcessVfsTransport>>,
        VfsClient<InProcessVfsTransport>,
        ProcessId,
        ProcessId,
        crate::security::HandleDeliveryId,
    ) {
        let (server, source_pid, target_pid) = setup_delegation_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/data").unwrap();
        memory.register_writable(0x2000, 128).unwrap();
        memory.register_readonly(0x3000, b"data").unwrap();

        let mut source_client = std::boxed::Box::new(VfsClient::new(
            source_pid,
            InProcessVfsTransport::new(server, memory),
        ));
        let source_fd = source_client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        let delivery_id = source_client
            .offer_handle(
                source_fd,
                target_pid,
                VfsRights::READ_DATA | VfsRights::WRITE_DATA,
            )
            .unwrap();

        let target_transport = std::mem::replace(
            source_client.transport_mut(),
            InProcessVfsTransport::new(VfsServer::new(), MockUserMemory::new()),
        );
        let target_client = VfsClient::new(target_pid, target_transport);
        (
            source_client,
            target_client,
            source_pid,
            target_pid,
            delivery_id,
        )
    }

    #[test]
    fn test_phase4ic3r1_inprocess_source_cleanup_target_retry_ack_revoked_close() {
        let (_source_client, mut target_client, source_pid, target_pid, delivery_id) =
            phase4ic3r1_inprocess_clients();

        let lost_claim = target_client
            .transport_mut()
            .server_mut()
            .claim_handle_delivery(target_pid, delivery_id)
            .unwrap();
        let target_handle = lost_claim.handle;
        target_client
            .transport_mut()
            .server_mut()
            .cleanup_process(source_pid)
            .unwrap();

        let recovered = target_client.claim_handle(delivery_id).unwrap();
        assert_eq!(recovered.fd, FileDescriptor(0));
        assert_eq!(recovered.fd.raw(), 0);

        assert_eq!(
            target_client.read(recovered.fd, BufferRef::new(0x2000, 8)),
            Err(VfsError::Revoked)
        );
        assert_eq!(
            target_client.write(recovered.fd, BufferRef::new(0x3000, 4)),
            Err(VfsError::Revoked)
        );
        assert_eq!(target_client.stat(recovered.fd), Err(VfsError::Revoked));

        target_client.close(recovered.fd).unwrap();
        assert_eq!(target_client.open_fd_count(), 0);
        assert_eq!(
            target_client.claim_handle(delivery_id),
            Err(VfsError::NotFound)
        );
        assert!(target_client
            .transport_mut()
            .server()
            .open_files()
            .get(target_handle)
            .is_none());
    }

    #[test]
    fn test_phase4ic3r1_inprocess_explicit_revoke_target_retry_ack_revoked_close() {
        let (_source_client, mut target_client, source_pid, target_pid, delivery_id) =
            phase4ic3r1_inprocess_clients();

        let lost_claim = target_client
            .transport_mut()
            .server_mut()
            .claim_handle_delivery(target_pid, delivery_id)
            .unwrap();
        let delegation_id = target_client
            .transport_mut()
            .server()
            .open_files()
            .get(lost_claim.handle)
            .unwrap()
            .delegation_id
            .unwrap();
        target_client
            .transport_mut()
            .server_mut()
            .revoke_delegation(source_pid, delegation_id)
            .unwrap();

        let recovered = target_client.claim_handle(delivery_id).unwrap();
        assert_eq!(recovered.fd, FileDescriptor(0));
        assert_eq!(target_client.stat(recovered.fd), Err(VfsError::Revoked));
        assert_eq!(
            target_client.read(recovered.fd, BufferRef::new(0x2000, 8)),
            Err(VfsError::Revoked)
        );
        assert_eq!(
            target_client.write(recovered.fd, BufferRef::new(0x3000, 4)),
            Err(VfsError::Revoked)
        );

        target_client.close(recovered.fd).unwrap();
        assert_eq!(target_client.open_fd_count(), 0);
        assert_eq!(
            target_client.claim_handle(delivery_id),
            Err(VfsError::NotFound)
        );
    }

    // -- cap boundary: direct inprocess transport (wave 16) ---------------
    //
    // Direct-transport counterpart of `wire_client_cap_boundary_matrix`
    // (wire_transport.rs). Layering at the 4096 production cap: region
    // validation refuses uncontained buffers (`InvalidBuffer`); a
    // well-formed oversize write buffer refuses `FileTooLarge` at
    // transport staging (never truncated); the filesystem refuses
    // offset-crossing writes with `FileTooLarge`; reads that validate
    // short-read at the cap. Oversize staging is possible only because
    // `cfg(test)` region storage (8192) exceeds the cap (see
    // memory.rs); production registration still refuses both.

    fn cap_boundary_pattern<const N: usize>() -> [u8; N] {
        let mut out = [0u8; N];
        for (i, b) in out.iter_mut().enumerate() {
            *b = if i % 64 == 0 {
                b'/'
            } else {
                b'a' + ((i / 64 + i % 64) % 26) as u8
            };
        }
        out
    }

    fn cap_boundary_client() -> (VfsClient<InProcessVfsTransport>, FileDescriptor) {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/cap").unwrap();
        memory.register_writable(0x2000, 4096).unwrap();
        memory
            .register_readonly(0x3000, &cap_boundary_pattern::<4096>())
            .unwrap();
        memory.register_readonly(0x3100, b"XY").unwrap();
        memory
            .register_readonly(0x8000, &cap_boundary_pattern::<4097>())
            .unwrap();
        memory.register_writable(0x9000, 8192).unwrap();
        let mut client = VfsClient::new(pid, InProcessVfsTransport::new(server, memory));
        let fd = client
            .open(
                PathRef::new(0x1000, 4),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        (client, fd)
    }

    #[test]
    fn inprocess_cap_boundary_contained_4097_write_refuses_file_too_large() {
        let (mut client, fd) = cap_boundary_client();
        // Well-formed oversize write (4097 B inside the oversize test
        // region): refused typed at transport staging; nothing is
        // written or truncated, file and offset untouched.
        assert_eq!(
            client.write(fd, BufferRef::new(0x8000, 4097)),
            Err(crate::error::VfsError::FileTooLarge)
        );
        assert_eq!(client.stat(fd).unwrap().size, 0);
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 0);
        client.close(fd).unwrap();
    }

    #[test]
    fn inprocess_cap_boundary_uncontained_4097_write_refuses_invalid_buffer() {
        let (mut client, fd) = cap_boundary_client();
        // Genuinely uncontained 4097-byte buffer (no region covers
        // 0x3000..0x3000+4097): region validation refuses
        // InvalidBuffer before any cap check.
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4097)),
            Err(crate::error::VfsError::InvalidBuffer)
        );
        assert_eq!(client.stat(fd).unwrap().size, 0);
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 0);
        client.close(fd).unwrap();
    }

    #[test]
    fn inprocess_cap_boundary_exactly_4096_write_identity() {
        let (mut client, fd) = cap_boundary_client();
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(),
            4096
        );
        assert_eq!(client.stat(fd).unwrap().size, 4096);
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        assert_eq!(client.read(fd, BufferRef::new(0x2000, 4096)).unwrap(), 4096);
        let np = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, 4096))
            .unwrap();
        assert_eq!(np.as_bytes(), &cap_boundary_pattern::<4096>()[..]);
        client.close(fd).unwrap();
    }

    #[test]
    fn inprocess_cap_boundary_oversize_read_short_reads_4096() {
        let (mut client, fd) = cap_boundary_client();
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(),
            4096
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        // Oversize read buffer (4097 B inside the oversize writable
        // test region): short read at the 4096 cap, never a refusal.
        assert_eq!(client.read(fd, BufferRef::new(0x9000, 4097)).unwrap(), 4096);
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 4096);
        let np = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x9000, 4096))
            .unwrap();
        assert_eq!(np.as_bytes(), &cap_boundary_pattern::<4096>()[..]);
        client.close(fd).unwrap();
    }

    #[test]
    fn inprocess_cap_boundary_crossing_write_refuses_file_too_large() {
        let (mut client, fd) = cap_boundary_client();
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(),
            4096
        );
        // Crossing by one (seek 4095, len 2): each side is within
        // the cap, the end offset is not — the filesystem refuses
        // FileTooLarge and the offset does not advance.
        assert_eq!(client.seek(fd, 4095, SeekWhence::Set).unwrap(), 4095);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3100, 2)),
            Err(crate::error::VfsError::FileTooLarge)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 4095);
        assert_eq!(client.stat(fd).unwrap().size, 4096);
        client.close(fd).unwrap();
    }

    // -- cap boundary: direct transport pins (wave 17 sweep) ---------------
    //
    // Transport-level counterparts of the client-level pins above:
    // typed `send_write`/`send_read` calls with no client layer, so the
    // staging refusal (result code + zero bytes, file and offset
    // unchanged) and the honest short-read counts are pinned at the
    // staging site itself.  The wave-17 sweep of every remaining
    // `min(buf.len, CAP)` / temp copy in this file found `send_read`'s
    // clamp honest (count returned) and `send_write` already guarded
    // (wave 16); these pins lock both in, plus the small-file
    // remainder leg the cap-sized-file pins cannot distinguish from
    // a blind cap clamp.

    fn cap_hdr(
        opcode: crate::ipc::VfsOpcode,
        rid: u64,
        pid: ProcessId,
        payload_size: u32,
    ) -> crate::ipc::VfsMessageHeader {
        crate::ipc::VfsMessageHeader::new(opcode, rid, pid, payload_size)
    }

    fn cap_boundary_direct_transport() -> (InProcessVfsTransport, ProcessId, VfsHandle) {
        let (server, pid) = make_server();
        let mut memory = MockUserMemory::new();
        memory.register_readonly(0x1000, b"/cap").unwrap();
        memory.register_writable(0x2000, 4096).unwrap();
        memory
            .register_readonly(0x3000, &cap_boundary_pattern::<4096>())
            .unwrap();
        memory
            .register_readonly(0x8000, &cap_boundary_pattern::<4097>())
            .unwrap();
        memory.register_writable(0x9000, 8192).unwrap();
        let mut transport = InProcessVfsTransport::new(server, memory);
        let opened = transport.send_open(&crate::ipc::OpenRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Open,
                100,
                pid,
                crate::ipc::OpenRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        });
        assert!(opened.header.result.is_ok());
        (transport, pid, opened.handle)
    }

    fn cap_seek(
        t: &mut InProcessVfsTransport,
        pid: ProcessId,
        h: VfsHandle,
        rid: u64,
        offset: i64,
        whence: SeekWhence,
    ) -> i64 {
        let rsp = t.send_seek(&crate::ipc::SeekRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Seek,
                rid,
                pid,
                crate::ipc::SeekRequest::payload_size(),
            ),
            handle: h,
            offset,
            whence,
            _pad: [0; 7],
        });
        assert!(rsp.header.result.is_ok());
        rsp.offset
    }

    #[test]
    fn inprocess_cap_boundary_direct_oversize_write_refuses_typed_zero_bytes() {
        let (mut t, pid, h) = cap_boundary_direct_transport();
        // Well-formed contained oversize write (4097 B inside the
        // oversize test region): refused typed at staging, zero
        // bytes, nothing dispatched or truncated.
        let rsp = t.send_write(&crate::ipc::WriteRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Write,
                200,
                pid,
                crate::ipc::WriteRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x8000, 4097),
        });
        assert_eq!(
            rsp.header.result,
            crate::error::VfsError::FileTooLarge.to_result_code()
        );
        assert_eq!(rsp.bytes, 0);
        let stat = t.send_stat(&crate::ipc::StatRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Stat,
                201,
                pid,
                crate::ipc::StatRequest::payload_size(),
            ),
            handle: h,
        });
        assert!(stat.header.result.is_ok());
        assert_eq!(stat.stat.size, 0);
        assert_eq!(cap_seek(&mut t, pid, h, 202, 0, SeekWhence::Cur), 0);
    }

    #[test]
    fn inprocess_cap_boundary_direct_oversize_read_short_reads_4096() {
        let (mut t, pid, h) = cap_boundary_direct_transport();
        // Exact-cap write is accepted byte-identical.
        let w = t.send_write(&crate::ipc::WriteRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Write,
                210,
                pid,
                crate::ipc::WriteRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x3000, 4096),
        });
        assert!(w.header.result.is_ok());
        assert_eq!(w.bytes, 4096);
        assert_eq!(cap_seek(&mut t, pid, h, 211, 0, SeekWhence::Set), 0);
        // Oversize read buffer short-reads at the cap with the count
        // returned; the offset advances by exactly the count.
        let r = t.send_read(&crate::ipc::ReadRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Read,
                212,
                pid,
                crate::ipc::ReadRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r.header.result.is_ok());
        assert_eq!(r.bytes, 4096);
        let np = t.memory().read_path(PathRef::new(0x9000, 4096)).unwrap();
        assert_eq!(np.as_bytes(), &cap_boundary_pattern::<4096>()[..]);
        assert_eq!(cap_seek(&mut t, pid, h, 213, 0, SeekWhence::Cur), 4096);
        // At EOF the next oversize read returns zero, not a refusal.
        let r2 = t.send_read(&crate::ipc::ReadRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Read,
                214,
                pid,
                crate::ipc::ReadRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r2.header.result.is_ok());
        assert_eq!(r2.bytes, 0);
    }

    #[test]
    fn inprocess_cap_boundary_direct_oversize_read_small_file_returns_remainder() {
        let (mut t, pid, h) = cap_boundary_direct_transport();
        let w = t.send_write(&crate::ipc::WriteRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Write,
                220,
                pid,
                crate::ipc::WriteRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x3000, 300),
        });
        assert!(w.header.result.is_ok());
        assert_eq!(w.bytes, 300);
        assert_eq!(cap_seek(&mut t, pid, h, 221, 0, SeekWhence::Set), 0);
        // Oversize buffer over a small file: the honest count is the
        // file remainder (300), never a blind cap clamp (4096).
        let r = t.send_read(&crate::ipc::ReadRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Read,
                222,
                pid,
                crate::ipc::ReadRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r.header.result.is_ok());
        assert_eq!(r.bytes, 300);
        let np = t.memory().read_path(PathRef::new(0x9000, 300)).unwrap();
        assert_eq!(np.as_bytes(), &cap_boundary_pattern::<4096>()[..300]);
        assert_eq!(cap_seek(&mut t, pid, h, 223, 0, SeekWhence::Cur), 300);
        let r2 = t.send_read(&crate::ipc::ReadRequest {
            header: cap_hdr(
                crate::ipc::VfsOpcode::Read,
                224,
                pid,
                crate::ipc::ReadRequest::payload_size(),
            ),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r2.header.result.is_ok());
        assert_eq!(r2.bytes, 0);
    }
}
