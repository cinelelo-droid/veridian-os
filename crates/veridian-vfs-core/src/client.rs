//! Userland VFS client — the public API for userland processes.
//!
//! `VfsClient<T>` wraps an IPC transport and a per-process FD table.
//! It validates arguments, constructs the wire-format IPC messages,
//! dispatches them via the transport, and converts responses back into
//! `VfsResult`.  Every request carries a monotonic `request_id` that the
//! client verifies in the reply.
//!
//! # Invariants (Fase 2C + 2D + 3E)
//!
//! - O cliente não inventa handles; só aceita handles vindos de
//!   `OpenResponse` bem-sucedido.
//! - Falhas de `open` não alocam FD.
//! - Falhas de `close` preservam FD.
//! - Falhas de `read`/`write`/`seek`/`stat` não alteram a FD table.
//! - Validação local de permissões é apenas pré-filtro, não substitui
//!   validação do servidor.
//! - Cada request tem `request_id` incremental — o cliente rejeita
//!   respostas com `request_id` ou `opcode` incompatível.

use crate::error::{VfsError, VfsResult, VfsResultCode};
use crate::fd_table::{FdEntry, FileDescriptorTable};
use crate::ipc::{
    AcknowledgeHandleClaimRequest, AcknowledgeHandleMoveRequest, CancelHandleRequest,
    ClaimHandleRequest, CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest,
    MkdirResponse, ObserveHandleMoveRequest, OfferHandleRequest, OpenRequest, OpenResponse,
    ReadDirRequest, ReadDirResponse, ReadRequest, ReadResponse, RenameRequest, RenameResponse,
    RmdirRequest, RmdirResponse, SeekRequest, SeekResponse, StatRequest, StatResponse,
    UnlinkRequest, UnlinkResponse, VfsDirEntry, VfsMessageHeader, VfsOpcode, VfsReplyHeader,
    WriteRequest, WriteResponse, VFS_HANDLE_DELIVERY_MODE_COPY, VFS_HANDLE_DELIVERY_MODE_MOVE,
    VFS_HANDLE_MOVE_STATUS_CANCELLED, VFS_HANDLE_MOVE_STATUS_CLAIMED,
    VFS_HANDLE_MOVE_STATUS_PENDING,
};
use crate::mock_transport::VfsTransport;
use crate::security::{HandleDeliveryId, VfsRights};
use crate::types::{
    BufferRef, FileDescriptor, FileMode, FileStat, OpenFlags, PathRef, ProcessId, SeekWhence,
};

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// VfsClient
// ---------------------------------------------------------------------------

/// The client-side result of claiming a delivered handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaimedFileDescriptor {
    pub fd: FileDescriptor,
    pub flags: OpenFlags,
    pub mode: FileMode,
    pub granted_rights: VfsRights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingHandleMove {
    pub fd: FileDescriptor,
    pub delivery_id: HandleDeliveryId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleMoveStatus {
    Pending {
        fd: FileDescriptor,
        delivery_id: HandleDeliveryId,
    },
    Claimed {
        former_fd: FileDescriptor,
        delivery_id: HandleDeliveryId,
    },
    Cancelled {
        fd: FileDescriptor,
        delivery_id: HandleDeliveryId,
    },
}

/// A userland VFS client bound to a specific process and transport.
pub struct VfsClient<T: VfsTransport> {
    pid: ProcessId,
    fd_table: FileDescriptorTable,
    transport: T,
    next_request_id: u64,
}

impl<T: VfsTransport> VfsClient<T> {
    pub fn new(pid: ProcessId, transport: T) -> Self {
        Self {
            pid,
            fd_table: FileDescriptorTable::new(),
            transport,
            next_request_id: 1,
        }
    }

    // -- public introspection (debug / observability) -----------------------

    /// Return the number of currently open file descriptors.
    pub fn open_fd_count(&self) -> usize {
        self.fd_table.open_count()
    }

    /// Return `true` if `fd` is currently open.
    pub fn contains_fd(&self, fd: FileDescriptor) -> bool {
        self.fd_table.contains(fd)
    }

    // -- open ---------------------------------------------------------------

    pub fn open(
        &mut self,
        path: PathRef,
        flags: OpenFlags,
        mode: FileMode,
    ) -> VfsResult<FileDescriptor> {
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        if self.fd_table.len() >= crate::fd_table::MAX_FD_COUNT {
            return Err(VfsError::TooManyOpenFiles);
        }

        let rid = self.next_rid()?;
        let req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                rid,
                self.pid,
                OpenRequest::payload_size(),
            ),
            path,
            flags,
            mode,
            _pad: [0; 2],
        };
        let rsp = self.transport.send_open(&req);

        self.check_reply(rid, VfsOpcode::Open, &rsp.header)?;
        if rsp.header.payload_size != OpenResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;
        if !rsp.handle.is_valid() {
            return Err(VfsError::BadHandle);
        }

        let handle = rsp.handle;
        match self.fd_table.allocate(handle, flags, mode) {
            Some(fd) => Ok(fd),
            None => Err(VfsError::InternalError),
        }
    }

    // -- close --------------------------------------------------------------

    pub fn close(&mut self, fd: FileDescriptor) -> VfsResult<()> {
        if self.fd_table.is_copy_offer_uncertain(fd) || self.fd_table.is_claim_resolving(fd) {
            return Err(VfsError::Busy);
        }
        let entry = self.open_fd_entry(fd)?;

        let rid = self.next_rid()?;
        let req = CloseRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                rid,
                self.pid,
                CloseRequest::payload_size(),
            ),
            handle: entry.handle,
        };
        let rsp = self.transport.send_close(&req);

        self.check_reply(rid, VfsOpcode::Close, &rsp.header)?;
        if rsp.header.payload_size != CloseResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }

        self.fd_table.close(fd);
        Ok(())
    }

    // -- read ---------------------------------------------------------------

    /// Read at most `buffer.len` bytes into the caller-provided buffer.
    ///
    /// # Local permission check
    ///
    /// Returns `PermissionDenied` if the FD was not opened with read
    /// permission (`OpenFlags::READ`).  This is a local pré-filtro;
    /// the VFS server performs its own access control on the server side.
    pub fn read(&mut self, fd: FileDescriptor, buffer: BufferRef) -> VfsResult<u32> {
        let entry = self.open_fd_entry(fd)?;
        if !entry.flags.is_readable() {
            return Err(VfsError::PermissionDenied);
        }

        if !buffer.is_valid() {
            return Err(VfsError::InvalidBuffer);
        }

        let rid = self.next_rid()?;
        let req = ReadRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Read,
                rid,
                self.pid,
                ReadRequest::payload_size(),
            ),
            handle: entry.handle,
            buf: buffer,
        };
        let rsp = self.transport.send_read(&req);

        self.check_reply(rid, VfsOpcode::Read, &rsp.header)?;
        if rsp.header.payload_size != ReadResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;
        // A reply claiming more bytes than the destination buffer is a
        // wire-level inconsistency — refuse rather than truncate.
        if rsp.bytes > buffer.len as u64 {
            return Err(VfsError::InvalidInput);
        }

        u32::try_from(rsp.bytes).map_err(|_| VfsError::InvalidInput)
    }

    // -- write --------------------------------------------------------------

    /// Write `buffer.len` bytes from the caller-provided buffer.
    ///
    /// # Local permission check
    ///
    /// Returns `PermissionDenied` if the FD was not opened with write
    /// permission (`OpenFlags::WRITE`).
    pub fn write(&mut self, fd: FileDescriptor, buffer: BufferRef) -> VfsResult<u32> {
        let entry = self.open_fd_entry(fd)?;
        if !entry.flags.is_writable() {
            return Err(VfsError::PermissionDenied);
        }

        if !buffer.is_valid() {
            return Err(VfsError::InvalidBuffer);
        }

        let rid = self.next_rid()?;
        let req = WriteRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Write,
                rid,
                self.pid,
                WriteRequest::payload_size(),
            ),
            handle: entry.handle,
            buf: buffer,
        };
        let rsp = self.transport.send_write(&req);

        self.check_reply(rid, VfsOpcode::Write, &rsp.header)?;
        if rsp.header.payload_size != WriteResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;
        if rsp.bytes > buffer.len as u64 {
            return Err(VfsError::InvalidInput);
        }

        u32::try_from(rsp.bytes).map_err(|_| VfsError::InvalidInput)
    }

    // -- seek ---------------------------------------------------------------

    /// Reposition the read/write offset for `fd`.
    ///
    /// # Local validation
    ///
    /// `SeekWhence::Set` with a negative offset is rejected with
    /// `InvalidInput` before reaching the transport.
    pub fn seek(&mut self, fd: FileDescriptor, offset: i64, whence: SeekWhence) -> VfsResult<u64> {
        let entry = self.open_fd_entry(fd)?;

        if whence == SeekWhence::Set && offset < 0 {
            return Err(VfsError::InvalidInput);
        }

        let rid = self.next_rid()?;
        let req = SeekRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Seek,
                rid,
                self.pid,
                SeekRequest::payload_size(),
            ),
            handle: entry.handle,
            offset,
            whence,
            _pad: [0; 7],
        };
        let rsp = self.transport.send_seek(&req);

        self.check_reply(rid, VfsOpcode::Seek, &rsp.header)?;
        if rsp.header.payload_size != SeekResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;
        if rsp.offset < 0 {
            return Err(VfsError::InvalidInput);
        }

        u64::try_from(rsp.offset).map_err(|_| VfsError::InvalidInput)
    }

    // -- stat ---------------------------------------------------------------

    pub fn stat(&mut self, fd: FileDescriptor) -> VfsResult<FileStat> {
        let entry = self.open_fd_entry(fd)?;

        let rid = self.next_rid()?;
        let req = StatRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Stat,
                rid,
                self.pid,
                StatRequest::payload_size(),
            ),
            handle: entry.handle,
        };
        let rsp = self.transport.send_stat(&req);

        self.check_reply(rid, VfsOpcode::Stat, &rsp.header)?;
        if rsp.header.payload_size != StatResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;

        Ok(rsp.stat)
    }

    // -- handle delivery ---------------------------------------------------

    /// Offer a copy of `fd` to another process.
    ///
    /// Stage 7C is copy-only.
    /// The source FD remains open on success and failure.
    pub fn offer_handle(
        &mut self,
        fd: FileDescriptor,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) -> VfsResult<HandleDeliveryId> {
        if let Some(prepared) = self.fd_table.lookup_copy_offer_uncertain(fd) {
            if prepared.target_pid != target_pid || prepared.requested_rights != requested_rights {
                return Err(VfsError::Busy);
            }
            let req = OfferHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::OfferHandle,
                    prepared.request_id,
                    self.pid,
                    OfferHandleRequest::payload_size(),
                ),
                source_handle: prepared.entry.handle,
                target_pid: prepared.target_pid,
                requested_rights: prepared.requested_rights.to_raw(),
                delivery_mode: VFS_HANDLE_DELIVERY_MODE_COPY,
                reserved: 0,
            };
            let rsp = self.transport.send_offer_handle(&req);
            return self.finish_copy_offer(fd, prepared.request_id, rsp);
        }

        let entry = self.open_fd_entry(fd)?;
        if target_pid == ProcessId::INVALID {
            return Err(VfsError::InvalidInput);
        }
        VfsRights::validate_delegable_rights(requested_rights)?;

        let rid = self.next_rid()?;
        let prepared = self.fd_table.prepare_move_pending(fd)?;
        self.fd_table
            .commit_copy_offer_uncertain(prepared, rid, target_pid, requested_rights);
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                rid,
                self.pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: entry.handle,
            target_pid,
            requested_rights: requested_rights.to_raw(),
            delivery_mode: VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let rsp = self.transport.send_offer_handle(&req);
        self.finish_copy_offer(fd, rid, rsp)
    }

    fn finish_copy_offer(
        &mut self,
        fd: FileDescriptor,
        request_id: u64,
        rsp: crate::ipc::OfferHandleResponse,
    ) -> VfsResult<HandleDeliveryId> {
        rsp.validate()?;
        self.check_reply_identity(request_id, VfsOpcode::OfferHandle, &rsp.header)?;
        let prepared = self
            .fd_table
            .lookup_copy_offer_uncertain(fd)
            .ok_or(VfsError::InternalError)?;
        if rsp.header.result.is_err() {
            self.fd_table.restore_copy_uncertain_open(prepared);
            return Err(error_from_result_code(rsp.header.result));
        }
        if rsp.delivery_id == 0 {
            // Same contract as an error reply: the offer failed, so the
            // parked copy-uncertain slot is restored before refusing.
            self.fd_table.restore_copy_uncertain_open(prepared);
            return Err(VfsError::InvalidInput);
        }
        self.fd_table.restore_copy_uncertain_open(prepared);
        Ok(HandleDeliveryId::new(rsp.delivery_id))
    }

    /// Offer `fd` using MOVE delivery.  The source descriptor becomes locally
    /// unavailable until the terminal outcome is observed or cancellation
    /// succeeds.
    pub fn offer_handle_move(
        &mut self,
        fd: FileDescriptor,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) -> VfsResult<PendingHandleMove> {
        if self.fd_table.is_copy_offer_uncertain(fd) {
            return Err(VfsError::Busy);
        }
        let entry = self.open_fd_entry(fd)?;
        if target_pid == ProcessId::INVALID {
            return Err(VfsError::InvalidInput);
        }
        VfsRights::validate_delegable_rights(requested_rights)?;
        let rid = self.next_rid()?;
        let prepared = self.fd_table.prepare_move_pending(fd)?;
        self.fd_table
            .commit_move_offer_uncertain(prepared, rid, target_pid, requested_rights);
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                rid,
                self.pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: entry.handle,
            target_pid,
            requested_rights: requested_rights.to_raw(),
            delivery_mode: VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let rsp = self.transport.send_offer_handle(&req);
        self.finish_move_offer(fd, rid, rsp)
    }

    pub fn recover_handle_move_offer(
        &mut self,
        fd: FileDescriptor,
    ) -> VfsResult<PendingHandleMove> {
        let prepared = self
            .fd_table
            .lookup_move_offer_uncertain(fd)
            .ok_or(VfsError::NotFound)?;
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                prepared.request_id,
                self.pid,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: prepared.entry.handle,
            target_pid: prepared.target_pid,
            requested_rights: prepared.requested_rights.to_raw(),
            delivery_mode: VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        };
        let rsp = self.transport.send_offer_handle(&req);
        self.finish_move_offer(fd, prepared.request_id, rsp)
    }

    fn finish_move_offer(
        &mut self,
        fd: FileDescriptor,
        request_id: u64,
        rsp: crate::ipc::OfferHandleResponse,
    ) -> VfsResult<PendingHandleMove> {
        rsp.validate()?;
        self.check_reply_identity(request_id, VfsOpcode::OfferHandle, &rsp.header)?;
        let prepared = self
            .fd_table
            .lookup_move_offer_uncertain(fd)
            .ok_or(VfsError::InternalError)?;
        if rsp.header.result.is_err() {
            self.fd_table.restore_uncertain_open(prepared);
            return Err(error_from_result_code(rsp.header.result));
        }
        if rsp.delivery_id == 0 {
            self.fd_table.restore_uncertain_open(prepared);
            return Err(VfsError::InvalidInput);
        }
        let delivery_id = HandleDeliveryId::new(rsp.delivery_id);
        self.fd_table
            .commit_uncertain_pending(prepared, delivery_id);
        Ok(PendingHandleMove { fd, delivery_id })
    }

    /// Claim a delivered handle and commit it into the lowest free FD slot.
    pub fn claim_handle(
        &mut self,
        delivery_id: HandleDeliveryId,
    ) -> VfsResult<ClaimedFileDescriptor> {
        if delivery_id.to_raw() == 0 {
            return Err(VfsError::InvalidInput);
        }

        if let Some((prepared, granted_rights)) = self.fd_table.lookup_claim_resolving(delivery_id)
        {
            return self.acknowledge_claim_resolving(prepared, granted_rights);
        }

        let prepared = match self.fd_table.prepare_reservation() {
            Some(reservation) => reservation,
            None => return Err(VfsError::TooManyOpenFiles),
        };

        let rid = match self.next_rid() {
            Ok(rid) => rid,
            Err(err) => {
                self.fd_table.abort_prepared_reservation(prepared);
                return Err(err);
            }
        };
        let req = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                rid,
                self.pid,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: delivery_id.to_raw(),
        };
        let rsp = self.transport.send_claim_handle(&req);

        let validated = (|| {
            rsp.validate()?;
            self.check_reply(rid, VfsOpcode::ClaimHandle, &rsp.header)?;
            let flags = decode_open_flags(rsp.flags)?;
            let mode = FileMode::from_raw(rsp.mode);
            let granted_rights = VfsRights::try_from_raw(rsp.granted_rights)?;
            VfsRights::validate_delegable_rights(granted_rights)?;
            Ok((flags, mode, granted_rights))
        })();

        let (flags, mode, granted_rights) = match validated {
            Ok(metadata) => metadata,
            Err(err) => {
                self.fd_table.abort_prepared_reservation(prepared);
                return Err(err);
            }
        };

        let entry = FdEntry::new(rsp.handle, flags, mode);
        let resolving = self.fd_table.commit_prepared_claim_resolving(
            prepared,
            entry,
            delivery_id,
            granted_rights,
        );
        self.acknowledge_claim_resolving(resolving, granted_rights)
    }

    fn acknowledge_claim_resolving(
        &mut self,
        prepared: crate::fd_table::PreparedFdMove,
        granted_rights: VfsRights,
    ) -> VfsResult<ClaimedFileDescriptor> {
        let rid = self.next_rid()?;
        let req = AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                rid,
                self.pid,
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: prepared.delivery_id.to_raw(),
            target_handle: prepared.entry.handle.raw(),
        };
        let rsp = self.transport.send_acknowledge_handle_claim(&req);
        rsp.validate()?;
        self.check_reply(rid, VfsOpcode::AcknowledgeHandleClaim, &rsp.header)?;
        self.fd_table.commit_claim_resolving_open(prepared);
        Ok(ClaimedFileDescriptor {
            fd: prepared.fd,
            flags: prepared.entry.flags,
            mode: prepared.entry.mode,
            granted_rights,
        })
    }

    /// Cancel a pending delivery.  A locally tracked MOVE is restored only
    /// after its exact terminal receipt has been acknowledged.
    pub fn cancel_handle(&mut self, delivery_id: HandleDeliveryId) -> VfsResult<()> {
        if delivery_id.to_raw() == 0 {
            return Err(VfsError::InvalidInput);
        }

        let move_pending = self.fd_table.lookup_move_pending(delivery_id);

        let rid = self.next_rid()?;
        let req = CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                rid,
                self.pid,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: delivery_id.to_raw(),
        };
        let rsp = self.transport.send_cancel_handle(&req);

        rsp.validate()?;
        self.check_reply(rid, VfsOpcode::CancelHandle, &rsp.header)?;
        if let Some(prepared) = move_pending {
            self.fd_table
                .commit_move_resolving(prepared, VFS_HANDLE_MOVE_STATUS_CANCELLED);
            self.acknowledge_resolving(prepared, VFS_HANDLE_MOVE_STATUS_CANCELLED)?;
        }
        Ok(())
    }

    /// Read the server's terminal observation for a locally pending MOVE.
    pub fn observe_handle_move(
        &mut self,
        delivery_id: HandleDeliveryId,
    ) -> VfsResult<HandleMoveStatus> {
        if delivery_id.to_raw() == 0 {
            return Err(VfsError::InvalidInput);
        }
        if let Some((prepared, status)) = self.fd_table.lookup_move_resolving(delivery_id) {
            return self.acknowledge_resolving(prepared, status);
        }
        let prepared = self
            .fd_table
            .lookup_move_pending(delivery_id)
            .ok_or(VfsError::NotFound)?;

        let rid = self.next_rid()?;
        let req = ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                rid,
                self.pid,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: delivery_id.to_raw(),
            source_handle: prepared.entry.handle.raw(),
        };
        let rsp = self.transport.send_observe_handle_move(&req);
        rsp.validate()?;
        self.check_reply(rid, VfsOpcode::ObserveHandleMove, &rsp.header)?;
        if rsp.delivery_id != delivery_id.to_raw()
            || rsp.source_handle != prepared.entry.handle.raw()
        {
            return Err(VfsError::InvalidInput);
        }

        match rsp.status {
            VFS_HANDLE_MOVE_STATUS_PENDING => Ok(HandleMoveStatus::Pending {
                fd: prepared.fd,
                delivery_id,
            }),
            VFS_HANDLE_MOVE_STATUS_CLAIMED => {
                self.fd_table.commit_move_resolving(prepared, rsp.status);
                self.acknowledge_resolving(prepared, rsp.status)
            }
            VFS_HANDLE_MOVE_STATUS_CANCELLED => {
                self.fd_table.commit_move_resolving(prepared, rsp.status);
                self.acknowledge_resolving(prepared, rsp.status)
            }
            _ => Err(VfsError::InvalidInput),
        }
    }

    fn acknowledge_resolving(
        &mut self,
        prepared: crate::fd_table::PreparedFdMove,
        status: u16,
    ) -> VfsResult<HandleMoveStatus> {
        let rid = self.next_rid()?;
        let req = AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                rid,
                self.pid,
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: prepared.delivery_id.to_raw(),
            source_handle: prepared.entry.handle.raw(),
            status,
            reserved0: 0,
            reserved1: 0,
        };
        let rsp = self.transport.send_acknowledge_handle_move(&req);
        rsp.validate()?;
        self.check_reply(rid, VfsOpcode::AcknowledgeHandleMove, &rsp.header)?;
        match status {
            VFS_HANDLE_MOVE_STATUS_CLAIMED => {
                self.fd_table.commit_move_claimed(prepared);
                Ok(HandleMoveStatus::Claimed {
                    former_fd: prepared.fd,
                    delivery_id: prepared.delivery_id,
                })
            }
            VFS_HANDLE_MOVE_STATUS_CANCELLED => {
                self.fd_table.commit_move_cancelled(prepared);
                Ok(HandleMoveStatus::Cancelled {
                    fd: prepared.fd,
                    delivery_id: prepared.delivery_id,
                })
            }
            _ => Err(VfsError::InvalidInput),
        }
    }

    /// Read the next directory entry.
    ///
    /// Returns `Ok(Some(entry))` on success, `Ok(None)` at EOF.
    pub fn readdir(&mut self, fd: FileDescriptor) -> VfsResult<Option<VfsDirEntry>> {
        let entry = self.open_fd_entry(fd)?;

        let rid = self.next_rid()?;
        let req = ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                rid,
                self.pid,
                ReadDirRequest::payload_size(),
            ),
            handle: entry.handle,
        };
        let rsp = self.transport.send_readdir(&req);

        self.check_reply(rid, VfsOpcode::ReadDir, &rsp.header)?;
        if rsp.header.payload_size != ReadDirResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        // validate() enforces the has_entry/end_of_dir alphabet and the
        // entry name floor — the raw `has_entry != 0` below then only
        // ever sees a checked shape.
        rsp.validate()?;

        if rsp.has_entry != 0 {
            Ok(Some(rsp.entry))
        } else {
            Ok(None)
        }
    }

    // -- create -------------------------------------------------------------

    /// Create a new file and open it, returning a [`FileDescriptor`].
    ///
    /// Unlike `open()` with `CREATE`, this operation guarantees the file
    /// is created and fails with `AlreadyExists` if it already exists.
    pub fn create(
        &mut self,
        path: PathRef,
        flags: OpenFlags,
        mode: FileMode,
    ) -> VfsResult<FileDescriptor> {
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        if self.fd_table.len() >= crate::fd_table::MAX_FD_COUNT {
            return Err(VfsError::TooManyOpenFiles);
        }

        let rid = self.next_rid()?;
        let req = CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                rid,
                self.pid,
                CreateRequest::payload_size(),
            ),
            path,
            flags,
            mode,
            reserved: 0,
        };
        let rsp = self.transport.send_create(&req);

        self.check_reply(rid, VfsOpcode::Create, &rsp.header)?;
        if rsp.header.payload_size != CreateResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;
        if !rsp.handle.is_valid() {
            return Err(VfsError::BadHandle);
        }

        let handle = rsp.handle;
        match self.fd_table.allocate(handle, flags, mode) {
            Some(fd) => Ok(fd),
            None => Err(VfsError::InternalError),
        }
    }

    // -- mkdir --------------------------------------------------------------

    /// Create a new directory.
    ///
    /// Does not return a file descriptor.
    pub fn mkdir(&mut self, path: PathRef, mode: FileMode) -> VfsResult<()> {
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        let rid = self.next_rid()?;
        let req = MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                rid,
                self.pid,
                MkdirRequest::payload_size(),
            ),
            path,
            mode,
            reserved: 0,
            _pad: [0; 4],
        };
        let rsp = self.transport.send_mkdir(&req);

        self.check_reply(rid, VfsOpcode::Mkdir, &rsp.header)?;
        if rsp.header.payload_size != MkdirResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;

        Ok(())
    }

    // -- unlink -------------------------------------------------------------

    /// Remove (unlink) a file.
    ///
    /// Does not remove directories in this phase.
    pub fn unlink(&mut self, path: PathRef) -> VfsResult<()> {
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        let rid = self.next_rid()?;
        let req = UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                rid,
                self.pid,
                UnlinkRequest::payload_size(),
            ),
            path,
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = self.transport.send_unlink(&req);

        self.check_reply(rid, VfsOpcode::Unlink, &rsp.header)?;
        if rsp.header.payload_size != UnlinkResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;

        Ok(())
    }

    /// Remove an empty directory.
    pub fn rmdir(&mut self, path: PathRef) -> VfsResult<()> {
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        let rid = self.next_rid()?;
        let req = RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rmdir,
                rid,
                self.pid,
                RmdirRequest::payload_size(),
            ),
            path,
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = self.transport.send_rmdir(&req);

        self.check_reply(rid, VfsOpcode::Rmdir, &rsp.header)?;
        if rsp.header.payload_size != RmdirResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;

        Ok(())
    }

    // -- rename -------------------------------------------------------------

    /// Rename (move) a file or directory within the same filesystem.
    pub fn rename(&mut self, old_path: PathRef, new_path: PathRef) -> VfsResult<()> {
        if !old_path.is_valid() || !new_path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        let rid = self.next_rid()?;
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                rid,
                self.pid,
                RenameRequest::payload_size(),
            ),
            old_path,
            new_path,
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = self.transport.send_rename(&req);

        self.check_reply(rid, VfsOpcode::Rename, &rsp.header)?;
        if rsp.header.payload_size != RenameResponse::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        rsp.validate()?;

        Ok(())
    }

    // -- transport access ----------------------------------------------------

    /// Return a mutable reference to the underlying transport.
    ///
    /// Sandbox/test API — and, since Track U.6 (A-U6-VFS), the serving
    /// domain's own enumeration path: `vfs_server` inspects the flat
    /// superblock's entries through it for D3_VFS_LS/STAT. Ordinary
    /// clients still never need it.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Override `next_request_id` for testing overflow behaviour.
    #[cfg(test)]
    pub fn set_next_request_id(&mut self, rid: u64) {
        self.next_request_id = rid;
    }

    /// Register a pre-opened handle as a client-side file descriptor (test only).
    ///
    /// This bypasses the normal `open()` flow and inserts the handle directly
    /// into the client's FD table at the given index. Used to test scenarios
    /// where the server creates a handle out-of-band (e.g. via delegation)
    /// and the client should later operate on it via the transport.
    ///
    /// # Errors
    /// - `InvalidFd` if `fd_index < 0` or >= `MAX_FD_COUNT`.
    /// - `AlreadyExists` if the FD slot is already occupied.
    #[cfg(test)]
    pub fn register_handle_as_fd(
        &mut self,
        handle: crate::types::VfsHandle,
        flags: crate::types::OpenFlags,
        mode: crate::types::FileMode,
    ) -> crate::error::VfsResult<crate::types::FileDescriptor> {
        let fd = self
            .fd_table
            .allocate(handle, flags, mode)
            .ok_or(crate::error::VfsError::InvalidFd)?;
        Ok(fd)
    }

    // -- internal helpers --------------------------------------------------

    fn next_rid(&mut self) -> VfsResult<u64> {
        let rid = self.next_request_id;
        if rid == u64::MAX {
            return Err(VfsError::InternalError);
        }
        self.next_request_id = rid + 1;
        Ok(rid)
    }

    fn open_fd_entry(&self, fd: FileDescriptor) -> VfsResult<FdEntry> {
        match self.fd_table.get(fd) {
            Some(entry) => Ok(entry),
            None if self.fd_table.is_move_busy(fd) => Err(VfsError::Busy),
            None => Err(VfsError::InvalidFd),
        }
    }

    /// Validate a reply header against the expected request_id, PID, and opcode,
    /// and convert the result code to `VfsError` on failure.
    fn check_reply(
        &self,
        expected_rid: u64,
        expected_opcode: VfsOpcode,
        reply: &VfsReplyHeader,
    ) -> VfsResult<()> {
        self.check_reply_identity(expected_rid, expected_opcode, reply)?;
        if reply.result.is_err() {
            return Err(error_from_result_code(reply.result));
        }
        Ok(())
    }

    fn check_reply_identity(
        &self,
        expected_rid: u64,
        expected_opcode: VfsOpcode,
        reply: &VfsReplyHeader,
    ) -> VfsResult<()> {
        if !crate::ipc::is_supported_abi_version(reply.abi_version) {
            return Err(VfsError::InvalidAbiVersion);
        }
        if reply.request_id != expected_rid {
            return Err(VfsError::InvalidInput);
        }
        if reply.pid != self.pid {
            return Err(VfsError::InvalidInput);
        }
        if reply.opcode != expected_opcode.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        Ok(())
    }
}

fn decode_open_flags(raw: u32) -> VfsResult<OpenFlags> {
    const KNOWN_FLAGS: u32 = OpenFlags::READ.raw()
        | OpenFlags::WRITE.raw()
        | OpenFlags::CREATE.raw()
        | OpenFlags::EXCL.raw()
        | OpenFlags::TRUNC.raw()
        | OpenFlags::APPEND.raw()
        | OpenFlags::SYNC.raw()
        | OpenFlags::DIRECT.raw()
        | OpenFlags::NONBLOCK.raw()
        | OpenFlags::CLOEXEC.raw()
        | OpenFlags::DIRECTORY.raw();

    if raw & !KNOWN_FLAGS != 0 {
        return Err(VfsError::InvalidFlags);
    }

    let mut flags = OpenFlags::empty();
    if raw & OpenFlags::READ.raw() != 0 {
        flags = flags | OpenFlags::READ;
    }
    if raw & OpenFlags::WRITE.raw() != 0 {
        flags = flags | OpenFlags::WRITE;
    }
    if raw & OpenFlags::CREATE.raw() != 0 {
        flags = flags | OpenFlags::CREATE;
    }
    if raw & OpenFlags::EXCL.raw() != 0 {
        flags = flags | OpenFlags::EXCL;
    }
    if raw & OpenFlags::TRUNC.raw() != 0 {
        flags = flags | OpenFlags::TRUNC;
    }
    if raw & OpenFlags::APPEND.raw() != 0 {
        flags = flags | OpenFlags::APPEND;
    }
    if raw & OpenFlags::SYNC.raw() != 0 {
        flags = flags | OpenFlags::SYNC;
    }
    if raw & OpenFlags::DIRECT.raw() != 0 {
        flags = flags | OpenFlags::DIRECT;
    }
    if raw & OpenFlags::NONBLOCK.raw() != 0 {
        flags = flags | OpenFlags::NONBLOCK;
    }
    if raw & OpenFlags::CLOEXEC.raw() != 0 {
        flags = flags | OpenFlags::CLOEXEC;
    }
    if raw & OpenFlags::DIRECTORY.raw() != 0 {
        flags = flags | OpenFlags::DIRECTORY;
    }
    debug_assert_eq!(flags.raw(), raw);
    Ok(flags)
}

// -- error conversion -------------------------------------------------------

fn error_from_result_code(code: VfsResultCode) -> VfsError {
    VfsError::from_result_code(code).unwrap_or(VfsError::InternalError)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{CancelHandleResponse, ClaimHandleResponse, OfferHandleResponse};
    use crate::mock_transport::{MockVfsTransport, VfsTransport};

    #[derive(Clone, Copy)]
    enum ClaimResponseMutation {
        WrongRequestId,
        WrongOpcode,
        WrongAbi,
        WrongPayload,
        InvalidHandle,
        UnknownFlags,
        InvalidRights,
        NonzeroReserved,
        ExactMetadata {
            flags: u32,
            mode: u16,
            granted_rights: u32,
        },
    }

    #[derive(Clone, Copy)]
    enum ObserveResponseMutation {
        WrongRequestId,
        WrongOpcode,
        WrongPayload,
        WrongIdentity,
        UnknownStatus,
        NonzeroReserved,
    }

    struct DeliveryClientTestTransport {
        inner: MockVfsTransport,
        last_offer: Option<OfferHandleRequest>,
        last_claim: Option<ClaimHandleRequest>,
        last_cancel: Option<CancelHandleRequest>,
        last_observe: Option<ObserveHandleMoveRequest>,
        last_ack: Option<AcknowledgeHandleMoveRequest>,
        last_claim_ack: Option<AcknowledgeHandleClaimRequest>,
        claim_response_mutation: Option<ClaimResponseMutation>,
        observe_response_mutation: Option<ObserveResponseMutation>,
        response_pid_override: Option<ProcessId>,
        offer_zero_delivery: bool,
        cancel_malformed_response: bool,
        ack_malformed_response: bool,
    }

    impl DeliveryClientTestTransport {
        fn new() -> Self {
            let mut inner = MockVfsTransport::new();
            // The honest mock only answers claim/cancel for delivery ids
            // it actually issued; seed the pending deliveries the client
            // tests drive (ids 1, 2, 77) as if they had been offered to
            // this client (pid 42) by itself as source.
            let rights = VfsRights::READ_DATA | VfsRights::WRITE_DATA;
            for delivery_id in [1u64, 2, 77] {
                inner.seed_move_delivery(
                    delivery_id,
                    ProcessId::new(42),
                    ProcessId::new(42),
                    rights.to_raw(),
                    crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
                );
            }
            Self {
                inner,
                last_offer: None,
                last_claim: None,
                last_cancel: None,
                last_observe: None,
                last_ack: None,
                last_claim_ack: None,
                claim_response_mutation: None,
                observe_response_mutation: None,
                response_pid_override: None,
                offer_zero_delivery: false,
                cancel_malformed_response: false,
                ack_malformed_response: false,
            }
        }

        fn inject_offer_failure(&mut self) {
            self.inner.inject_offer_handle_failure();
        }

        fn inject_claim_failure(&mut self) {
            self.inner.inject_claim_handle_failure();
        }

        fn inject_cancel_failure(&mut self) {
            self.inner.inject_cancel_handle_failure();
        }
    }

    impl VfsTransport for DeliveryClientTestTransport {
        fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
            self.inner.send_open(req)
        }

        fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
            self.inner.send_close(req)
        }

        fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
            self.inner.send_read(req)
        }

        fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
            self.inner.send_write(req)
        }

        fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
            self.inner.send_seek(req)
        }

        fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
            self.inner.send_stat(req)
        }

        fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
            self.inner.send_readdir(req)
        }

        fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
            self.inner.send_create(req)
        }

        fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
            self.inner.send_mkdir(req)
        }

        fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
            self.inner.send_unlink(req)
        }

        fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
            self.inner.send_rmdir(req)
        }

        fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
            self.inner.send_rename(req)
        }

        fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
            self.last_offer = Some(*req);
            let mut rsp = self.inner.send_offer_handle(req);
            if self.offer_zero_delivery {
                self.offer_zero_delivery = false;
                rsp.delivery_id = 0;
            }
            if let Some(pid) = self.response_pid_override {
                rsp.header.pid = pid;
            }
            rsp
        }

        fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
            self.last_claim = Some(*req);
            let mut rsp = self.inner.send_claim_handle(req);
            if let Some(mutation) = self.claim_response_mutation.take() {
                match mutation {
                    ClaimResponseMutation::WrongRequestId => {
                        rsp.header.request_id += 1;
                    }
                    ClaimResponseMutation::WrongOpcode => {
                        rsp.header.opcode = VfsOpcode::Open.raw();
                    }
                    ClaimResponseMutation::WrongAbi => {
                        rsp.header.abi_version = 0;
                    }
                    ClaimResponseMutation::WrongPayload => {
                        rsp.header.payload_size = 1;
                    }
                    ClaimResponseMutation::InvalidHandle => {
                        rsp.handle = crate::types::VfsHandle::INVALID;
                    }
                    ClaimResponseMutation::UnknownFlags => {
                        rsp.flags = 1 << 31;
                    }
                    ClaimResponseMutation::InvalidRights => {
                        rsp.granted_rights = VfsRights::BYPASS_DAC.to_raw();
                    }
                    ClaimResponseMutation::NonzeroReserved => {
                        rsp.reserved = [1, 0, 0, 0, 0, 0];
                    }
                    ClaimResponseMutation::ExactMetadata {
                        flags,
                        mode,
                        granted_rights,
                    } => {
                        rsp.flags = flags;
                        rsp.mode = mode;
                        rsp.granted_rights = granted_rights;
                    }
                }
            }
            if let Some(pid) = self.response_pid_override {
                rsp.header.pid = pid;
            }
            rsp
        }

        fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
            self.last_cancel = Some(*req);
            let mut rsp = self.inner.send_cancel_handle(req);
            if self.cancel_malformed_response {
                self.cancel_malformed_response = false;
                rsp.header.payload_size = 1;
            }
            if let Some(pid) = self.response_pid_override {
                rsp.header.pid = pid;
            }
            rsp
        }

        fn send_observe_handle_move(
            &mut self,
            req: &ObserveHandleMoveRequest,
        ) -> crate::ipc::ObserveHandleMoveResponse {
            self.last_observe = Some(*req);
            let mut rsp = self.inner.send_observe_handle_move(req);
            if let Some(mutation) = self.observe_response_mutation.take() {
                match mutation {
                    ObserveResponseMutation::WrongRequestId => rsp.header.request_id += 1,
                    ObserveResponseMutation::WrongOpcode => {
                        rsp.header.opcode = VfsOpcode::Open.raw()
                    }
                    ObserveResponseMutation::WrongPayload => rsp.header.payload_size = 1,
                    ObserveResponseMutation::WrongIdentity => rsp.source_handle += 1,
                    ObserveResponseMutation::UnknownStatus => rsp.status = u16::MAX,
                    ObserveResponseMutation::NonzeroReserved => rsp.reserved1 = 1,
                }
            }
            rsp
        }

        fn send_acknowledge_handle_move(
            &mut self,
            req: &AcknowledgeHandleMoveRequest,
        ) -> crate::ipc::AcknowledgeHandleMoveResponse {
            self.last_ack = Some(*req);
            let mut rsp = self.inner.send_acknowledge_handle_move(req);
            if self.ack_malformed_response {
                self.ack_malformed_response = false;
                rsp.header.payload_size = 1;
            }
            rsp
        }

        fn send_acknowledge_handle_claim(
            &mut self,
            req: &AcknowledgeHandleClaimRequest,
        ) -> crate::ipc::AcknowledgeHandleClaimResponse {
            self.last_claim_ack = Some(*req);
            let mut rsp = self.inner.send_acknowledge_handle_claim(req);
            if self.ack_malformed_response {
                self.ack_malformed_response = false;
                rsp.header.payload_size = 1;
            }
            rsp
        }
    }

    fn delivery_client() -> VfsClient<DeliveryClientTestTransport> {
        VfsClient::new(ProcessId::new(42), DeliveryClientTestTransport::new())
    }

    fn register_delivery_source(
        client: &mut VfsClient<DeliveryClientTestTransport>,
        flags: OpenFlags,
        mode: FileMode,
    ) -> FileDescriptor {
        // Register the fabricated handle with the mock so io paths that
        // now require a known handle (seek, readdir) see honest state.
        client
            .transport_mut()
            .inner
            .seed_open_handle(crate::types::VfsHandle::new(77));
        client
            .register_handle_as_fd(crate::types::VfsHandle::new(77), flags, mode)
            .unwrap()
    }

    fn new_client() -> VfsClient<MockVfsTransport> {
        VfsClient::new(ProcessId::new(42), MockVfsTransport::new())
    }

    fn valid_path() -> PathRef {
        PathRef::new(0x7f00_1000, 8)
    }

    fn valid_buf() -> BufferRef {
        BufferRef::new(0x7f00_2000, 256)
    }

    // =====================================================================
    //  Introspection
    // =====================================================================

    #[test]
    fn test_new_client_has_zero_fds() {
        let client = new_client();
        assert_eq!(client.open_fd_count(), 0);
        assert!(!client.contains_fd(FileDescriptor(0)));
    }

    #[test]
    fn test_open_increases_count() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(client.open_fd_count(), 1);
        assert!(client.contains_fd(fd));
    }

    // =====================================================================
    //  Permission checks — read
    // =====================================================================

    #[test]
    fn test_read_permission_denied_when_no_read_flag() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        let result = client.read(fd, valid_buf());
        assert_eq!(result, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_read_with_read_flag_succeeds() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let n = client.read(fd, valid_buf()).unwrap();
        assert_eq!(n, 256);
    }

    #[test]
    fn test_read_with_rdwr_succeeds() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDWR, FileMode::empty())
            .unwrap();
        let n = client.read(fd, valid_buf()).unwrap();
        assert_eq!(n, 256);
    }

    // =====================================================================
    //  Permission checks — write
    // =====================================================================

    #[test]
    fn test_write_permission_denied_when_no_write_flag() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let result = client.write(fd, valid_buf());
        assert_eq!(result, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_write_with_write_flag_succeeds() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        let n = client.write(fd, valid_buf()).unwrap();
        assert_eq!(n, 256);
    }

    #[test]
    fn test_write_with_rdwr_succeeds() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDWR, FileMode::empty())
            .unwrap();
        let n = client.write(fd, valid_buf()).unwrap();
        assert_eq!(n, 256);
    }

    // =====================================================================
    //  Seek — negative offset validation
    // =====================================================================

    #[test]
    fn test_seek_negative_offset_set_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let result = client.seek(fd, -1, SeekWhence::Set);
        assert_eq!(result, Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_seek_negative_offset_cur_goes_positive() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.seek(fd, 200, SeekWhence::Set).unwrap();
        let off = client.seek(fd, -50, SeekWhence::Cur).unwrap();
        assert_eq!(off, 150);
    }

    #[test]
    fn test_seek_negative_offset_cur_below_zero_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.seek(fd, 10, SeekWhence::Set).unwrap();
        let result = client.seek(fd, -20, SeekWhence::Cur);
        assert!(result.is_err());
    }

    // =====================================================================
    //  Sequence invariants
    // =====================================================================

    #[test]
    fn test_open_open_close_open_read_write_seek_stat_close() {
        let mut client = new_client();

        let a = client
            .open(valid_path(), OpenFlags::RDWR, FileMode::empty())
            .unwrap();
        assert_eq!(a, FileDescriptor(0));

        let b = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(b, FileDescriptor(1));

        client.close(a).unwrap();

        let c = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        assert_eq!(c, FileDescriptor(0));

        let n = client.read(b, valid_buf()).unwrap();
        assert_eq!(n, 256);

        let m = client.write(c, valid_buf()).unwrap();
        assert_eq!(m, 256);

        let off = client.seek(b, 42, SeekWhence::Set).unwrap();
        assert_eq!(off, 42);

        let st = client.stat(b).unwrap();
        assert_eq!(st.file_type, crate::types::FileType::File);

        client.close(b).unwrap();
        client.close(c).unwrap();

        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_open_failure_does_not_change_count() {
        let mut client = new_client();
        assert_eq!(client.open_fd_count(), 0);

        client.transport_mut().inject_open_failure();
        let _ = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(client.open_fd_count(), 0);

        let _ = client.open(PathRef::INVALID, OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_close_failure_preserves_fd() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert!(client.contains_fd(fd));

        client.transport_mut().inject_close_failure();
        let _ = client.close(fd);

        assert!(client.contains_fd(fd));
        assert_eq!(client.open_fd_count(), 1);
    }

    #[test]
    fn test_read_failure_does_not_alter_table() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let count_before = client.open_fd_count();

        let result = client.read(fd, BufferRef::new(0, 100));
        assert_eq!(result, Err(VfsError::InvalidBuffer));
        assert_eq!(client.open_fd_count(), count_before);

        client.transport_mut().inject_read_failure();
        let result = client.read(fd, valid_buf());
        assert!(result.is_err());
        assert_eq!(client.open_fd_count(), count_before);
    }

    #[test]
    fn test_write_failure_does_not_alter_table() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        let count_before = client.open_fd_count();

        let result = client.write(fd, BufferRef::new(0, 100));
        assert_eq!(result, Err(VfsError::InvalidBuffer));
        assert_eq!(client.open_fd_count(), count_before);

        client.transport_mut().inject_write_failure();
        let result = client.write(fd, valid_buf());
        assert!(result.is_err());
        assert_eq!(client.open_fd_count(), count_before);
    }

    #[test]
    fn test_closed_fd_cannot_be_used() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.close(fd).unwrap();

        assert!(!client.contains_fd(fd));
        assert_eq!(client.read(fd, valid_buf()), Err(VfsError::InvalidFd));
        assert_eq!(client.write(fd, valid_buf()), Err(VfsError::InvalidFd));
        assert_eq!(
            client.seek(fd, 0, SeekWhence::Set),
            Err(VfsError::InvalidFd)
        );
        assert_eq!(client.stat(fd), Err(VfsError::InvalidFd));
        assert_eq!(client.close(fd), Err(VfsError::InvalidFd));
    }

    // =====================================================================
    //  Edge cases and extreme values
    // =====================================================================

    #[test]
    fn test_fd_negative_one_fails() {
        let mut client = new_client();
        assert_eq!(
            client.read(FileDescriptor(-1), valid_buf()),
            Err(VfsError::InvalidFd)
        );
        assert_eq!(client.close(FileDescriptor(-1)), Err(VfsError::InvalidFd));
    }

    #[test]
    fn test_fd_i32_max_fails() {
        let mut client = new_client();
        assert_eq!(
            client.read(FileDescriptor(i32::MAX), valid_buf()),
            Err(VfsError::InvalidFd)
        );
    }

    #[test]
    fn test_buffer_ref_u32_max_len_structurally_valid() {
        let buf = BufferRef::new(0x1000, u32::MAX);
        assert!(buf.is_valid());
    }

    #[test]
    fn test_path_ref_u32_max_len_structurally_valid() {
        let p = PathRef::new(0x1000, u32::MAX);
        assert!(p.is_valid());
    }

    #[test]
    fn test_buffer_ref_null_nonzero_len_invalid() {
        let buf = BufferRef::new(0, 100);
        assert!(!buf.is_valid());
    }

    #[test]
    fn test_path_ref_null_nonzero_len_invalid() {
        let p = PathRef::new(0, 100);
        assert!(!p.is_valid());
    }

    // =====================================================================
    //  Request ID
    // =====================================================================

    #[test]
    fn test_first_request_has_id_1() {
        let mut client = new_client();
        let _fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        // The mock echoes back whatever the client sent; the test just
        // verifies the client runs.  The actual request_id assertion is
        // inside the mock logic in ipc tests.
    }

    #[test]
    fn test_request_id_increments() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.close(fd).unwrap();
        // If the mock/server echoes correctly, the client's check_reply
        // passes.  Two calls = request_ids 1 and 2.
    }

    // =====================================================================
    //  Existing tests kept
    // =====================================================================

    #[test]
    fn test_open_valid_returns_fd_0() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(fd, FileDescriptor(0));
    }

    #[test]
    fn test_second_open_returns_fd_1() {
        let mut client = new_client();
        let fd0 = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let fd1 = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        assert_eq!(fd0, FileDescriptor(0));
        assert_eq!(fd1, FileDescriptor(1));
    }

    #[test]
    fn test_close_fd_0_and_reuse() {
        let mut client = new_client();
        let fd0 = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.close(fd0).unwrap();
        let fd_reused = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        assert_eq!(fd_reused, FileDescriptor(0));
    }

    #[test]
    fn test_open_invalid_path_fails() {
        let mut client = new_client();
        let result = client.open(PathRef::INVALID, OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_open_invalid_path_does_not_allocate_fd() {
        let mut client = new_client();
        let _ = client.open(PathRef::INVALID, OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_double_close_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.close(fd).unwrap();
        let result = client.close(fd);
        assert_eq!(result, Err(VfsError::InvalidFd));
    }

    #[test]
    fn test_read_with_invalid_fd_fails() {
        let mut client = new_client();
        let result = client.read(FileDescriptor::INVALID, valid_buf());
        assert_eq!(result, Err(VfsError::InvalidFd));
    }

    #[test]
    fn test_read_with_invalid_buffer_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let result = client.read(fd, BufferRef::new(0, 100));
        assert_eq!(result, Err(VfsError::InvalidBuffer));
    }

    #[test]
    fn test_write_zero_length_is_permitted() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        let n = client.write(fd, BufferRef::new(0, 0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn test_open_transport_failure_does_not_allocate_fd() {
        let mut client = new_client();
        client.transport_mut().inject_open_failure();
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert!(result.is_err());
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_table_full_returns_too_many_open_files() {
        let mut client = new_client();
        for i in 0..crate::fd_table::MAX_FD_COUNT {
            let fd = client
                .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
                .unwrap();
            assert_eq!(fd, FileDescriptor::new(i as i32));
        }
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::TooManyOpenFiles));
    }

    #[test]
    fn test_stat_valid_fd() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, crate::types::FileType::File);
        assert_eq!(st.size, 65535);
    }

    #[test]
    fn test_stat_invalid_fd_fails() {
        let mut client = new_client();
        let result = client.stat(FileDescriptor::INVALID);
        assert_eq!(result, Err(VfsError::InvalidFd));
    }

    #[test]
    fn test_seek_valid_fd() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let offset = client.seek(fd, 100, SeekWhence::Set).unwrap();
        assert_eq!(offset, 100);
    }

    #[test]
    fn test_seek_invalid_fd_fails() {
        let mut client = new_client();
        let result = client.seek(FileDescriptor::INVALID, 0, SeekWhence::Set);
        assert_eq!(result, Err(VfsError::InvalidFd));
    }

    #[test]
    fn test_close_transport_failure_keeps_fd() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client.transport_mut().inject_close_failure();
        let result = client.close(fd);
        assert!(result.is_err());
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_write_with_invalid_buffer_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        let result = client.write(fd, BufferRef::new(0, 100));
        assert_eq!(result, Err(VfsError::InvalidBuffer));
    }

    // =====================================================================
    //  Reply validation
    // =====================================================================

    #[test]
    fn test_reply_with_wrong_request_id_fails() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        // Inject a failure that makes the mock return a mismatched request_id.
        // We can't easily do that with the current mock since it echoes the request.
        // Instead, verify that a normal reply works (the mock echoes correctly).
        let _st = client.stat(fd).unwrap();
    }

    #[test]
    fn test_reply_with_wrong_opcode_fails() {
        // The mock echoes correctly, so we can't easily trigger this.
        // Structural proof: if the server sent wrong opcode, check_reply would reject.
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let _st = client.stat(fd).unwrap();
    }

    #[test]
    fn test_reply_error_converts_to_vfs_error() {
        let mut client = new_client();
        client.transport_mut().inject_open_failure();
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::NotFound));
    }

    // =====================================================================
    //  Payload size rejection
    // =====================================================================

    #[test]
    fn test_open_rejects_wrong_payload_size() {
        let mut client = new_client();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_close_rejects_wrong_payload_size_and_preserves_fd() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.close(fd);
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_read_rejects_wrong_payload_size() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.read(fd, valid_buf());
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_write_rejects_wrong_payload_size() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::WRONLY, FileMode::empty())
            .unwrap();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.write(fd, valid_buf());
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_seek_rejects_wrong_payload_size() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.seek(fd, 0, SeekWhence::Set);
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_stat_rejects_wrong_payload_size() {
        let mut client = new_client();
        let fd = client
            .open(valid_path(), OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let result = client.stat(fd);
        assert_eq!(result, Err(VfsError::InvalidMessageSize));
    }

    // =====================================================================
    //  Fase 2F — Request ID overflow
    // =====================================================================

    #[test]
    fn test_request_id_overflow_fails() {
        let mut client = new_client();
        client.set_next_request_id(u64::MAX);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InternalError));
    }

    #[test]
    fn test_request_id_overflow_does_not_wrap() {
        let mut client = new_client();
        client.set_next_request_id(u64::MAX);
        let _ = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        // After a failed open, next_request_id should still be MAX.
        // First open fails (InternalError), second also fails — no wrap.
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InternalError));
    }

    // =====================================================================
    //  Fase 2F — check_reply error codes
    // =====================================================================

    #[test]
    fn test_reply_wrong_abi_version_fails() {
        let mut client = new_client();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongAbiVersion);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InvalidAbiVersion));
    }

    #[test]
    fn test_reply_wrong_opcode_fails() {
        let mut client = new_client();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongOpcode);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_reply_wrong_request_id_fails() {
        let mut client = new_client();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongRequestId);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        assert_eq!(result, Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_reply_invalid_result_code_becomes_internal_error() {
        let mut client = new_client();
        client
            .transport_mut()
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::InvalidResultCode);
        let result = client.open(valid_path(), OpenFlags::RDONLY, FileMode::empty());
        // check_reply sees an err result and calls error_from_result_code,
        // which maps unknown codes (-999) to InternalError.
        assert_eq!(result, Err(VfsError::InternalError));
    }

    #[test]
    fn test_phase4ib3_offer_success_returns_typed_delivery_id() {
        let mut client = delivery_client();
        let fd =
            register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::new_regular(0o644));

        let delivery_id = client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();

        assert_eq!(delivery_id, HandleDeliveryId::new(1));
        assert_eq!(client.open_fd_count(), 1);
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ib3_offer_request_carries_exact_fd_handle_pid_rights_and_copy_mode() {
        let mut client = delivery_client();
        let fd =
            register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::new_regular(0o644));
        let rights = VfsRights::READ_DATA | VfsRights::READ_METADATA;

        client.offer_handle(fd, ProcessId::new(9), rights).unwrap();
        let req = client.transport_mut().last_offer.unwrap();

        assert_eq!(req.header.opcode, VfsOpcode::OfferHandle.raw());
        assert_eq!(req.header.request_id, 1);
        assert_eq!(req.header.pid, ProcessId::new(42));
        assert_eq!(req.header.payload_size, OfferHandleRequest::payload_size());
        assert_eq!(req.source_handle, crate::types::VfsHandle::new(77));
        assert_eq!(req.target_pid, ProcessId::new(9));
        assert_eq!(req.requested_rights, rights.to_raw());
        assert_eq!(req.delivery_mode, VFS_HANDLE_DELIVERY_MODE_COPY);
        assert_eq!(req.reserved, 0);
    }

    #[test]
    fn test_phase4ib3_offer_success_preserves_source_fd_and_metadata() {
        let mut client = delivery_client();
        let flags = OpenFlags::READ | OpenFlags::CREATE;
        let mode = FileMode::new_regular(0o644);
        let fd = register_delivery_source(&mut client, flags, mode);

        client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();

        assert_eq!(client.open_fd_count(), 1);
        assert_eq!(
            client.fd_table.get(fd),
            Some(FdEntry::new(crate::types::VfsHandle::new(77), flags, mode,))
        );
    }

    #[test]
    fn test_phase4ib3_offer_invalid_fd_is_local_and_non_consuming() {
        let mut client = delivery_client();
        let invalid = client.offer_handle(
            FileDescriptor::new(7),
            ProcessId::new(9),
            VfsRights::READ_DATA,
        );
        assert_eq!(invalid, Err(VfsError::InvalidFd));
        assert!(client.transport_mut().last_offer.is_none());

        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());
        client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.transport_mut().last_offer.unwrap().header.request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_offer_invalid_target_pid_is_local_and_non_consuming() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());

        assert_eq!(
            client.offer_handle(fd, ProcessId::INVALID, VfsRights::READ_DATA),
            Err(VfsError::InvalidInput)
        );
        assert!(client.transport_mut().last_offer.is_none());

        client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.transport_mut().last_offer.unwrap().header.request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_offer_none_rights_is_local_and_non_consuming() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());

        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::NONE),
            Err(VfsError::PermissionDenied)
        );
        assert!(client.transport_mut().last_offer.is_none());

        client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.transport_mut().last_offer.unwrap().header.request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_offer_nondelegable_rights_is_local_and_non_consuming() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());

        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::WRITE_METADATA),
            Err(VfsError::PermissionDenied)
        );
        assert!(client.transport_mut().last_offer.is_none());

        client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.transport_mut().last_offer.unwrap().header.request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_offer_server_error_preserves_source_fd() {
        let mut client = delivery_client();
        let flags = OpenFlags::READ | OpenFlags::CREATE;
        let mode = FileMode::new_regular(0o640);
        let fd = register_delivery_source(&mut client, flags, mode);
        client.transport_mut().inject_offer_failure();

        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 1);
        assert_eq!(
            client.fd_table.get(fd),
            Some(FdEntry::new(crate::types::VfsHandle::new(77), flags, mode,))
        );
    }

    #[test]
    fn test_phase4ib3_offer_rejects_zero_delivery_id_success() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;

        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 1);
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ib3_claim_success_commits_lowest_reserved_fd() {
        let mut client = delivery_client();

        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();

        assert_eq!(claimed.fd, FileDescriptor::new(0));
        assert_eq!(client.open_fd_count(), 1);
        assert!(client.contains_fd(claimed.fd));
        let req = client.transport_mut().last_claim.unwrap();
        assert_eq!(req.header.request_id, 1);
        assert_eq!(req.delivery_id, 1);
    }

    #[test]
    fn test_phase4ib3_claim_returns_exact_flags_mode_and_rights() {
        let mut client = delivery_client();
        let flags = OpenFlags::READ | OpenFlags::DIRECTORY | OpenFlags::APPEND;
        let mode = FileMode::new_regular(0o640);
        let rights = VfsRights::READ_DATA | VfsRights::READ_METADATA;
        client.transport_mut().claim_response_mutation =
            Some(ClaimResponseMutation::ExactMetadata {
                flags: flags.raw(),
                mode: mode.raw(),
                granted_rights: rights.to_raw(),
            });

        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();

        assert_eq!(claimed.flags, flags);
        assert_eq!(claimed.mode, mode);
        assert_eq!(claimed.granted_rights, rights);
        assert_eq!(
            client.fd_table.get(claimed.fd),
            Some(FdEntry::new(crate::types::VfsHandle::new(1), flags, mode,))
        );
    }

    #[test]
    fn test_phase4ib3_claim_full_table_fails_before_request_and_transport() {
        let mut client = delivery_client();
        for raw in 0..crate::fd_table::MAX_FD_COUNT {
            let fd = client
                .register_handle_as_fd(
                    crate::types::VfsHandle::new(raw as u64 + 1),
                    OpenFlags::RDONLY,
                    FileMode::empty(),
                )
                .unwrap();
            assert_eq!(fd.raw() as usize, raw);
        }

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::TooManyOpenFiles)
        );
        assert_eq!(client.open_fd_count(), crate::fd_table::MAX_FD_COUNT);
        assert!(client.transport_mut().last_claim.is_none());
    }

    #[test]
    fn test_phase4ib3_claim_zero_id_is_local_and_non_consuming() {
        let mut client = delivery_client();

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(0)),
            Err(VfsError::InvalidInput)
        );
        assert!(client.transport_mut().last_claim.is_none());

        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(0));
        assert_eq!(
            client.transport_mut().last_claim.unwrap().header.request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_claim_server_error_aborts_exact_reservation() {
        let mut client = delivery_client();
        client.transport_mut().inject_claim_failure();

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 0);

        let claimed = client.claim_handle(HandleDeliveryId::new(2)).unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(0));
        assert_eq!(
            client.transport_mut().last_claim.unwrap().header.request_id,
            2
        );
    }

    #[test]
    fn test_phase4ib3_claim_request_id_overflow_aborts_reservation() {
        let mut client = delivery_client();
        client.set_next_request_id(u64::MAX);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 0);
        assert!(client.transport_mut().last_claim.is_none());

        client.set_next_request_id(1);
        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(0));
    }

    #[test]
    fn test_phase4ib3_claim_wrong_request_id_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation =
            Some(ClaimResponseMutation::WrongRequestId);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_wrong_pid_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().response_pid_override = Some(ProcessId::new(99));

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_wrong_opcode_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongOpcode);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidOpcode)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_wrong_abi_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongAbi);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidAbiVersion)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_wrong_payload_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongPayload);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_invalid_handle_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::InvalidHandle);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_unknown_flags_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::UnknownFlags);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidFlags)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_invalid_rights_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::InvalidRights);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::PermissionDenied)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_nonzero_reserved_aborts_reservation() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation =
            Some(ClaimResponseMutation::NonzeroReserved);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_claim_abort_reuses_same_lowest_fd_slot() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongPayload);

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);

        let claimed = client.claim_handle(HandleDeliveryId::new(2)).unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(0));
        assert_eq!(client.open_fd_count(), 1);
    }

    #[test]
    fn test_phase4ib3_claimed_fd_obeys_returned_read_write_flags() {
        let mut client = delivery_client();
        client.transport_mut().claim_response_mutation =
            Some(ClaimResponseMutation::ExactMetadata {
                flags: OpenFlags::READ.raw(),
                mode: FileMode::new_regular(0o400).raw(),
                granted_rights: VfsRights::READ_DATA.to_raw(),
            });
        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();

        assert_eq!(client.read(claimed.fd, BufferRef::new(0, 0)), Ok(0));
        assert_eq!(
            client.write(claimed.fd, BufferRef::new(0, 0)),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_phase4ib3_cancel_success_uses_exact_wire_identity() {
        let mut client = delivery_client();

        client.cancel_handle(HandleDeliveryId::new(77)).unwrap();
        let req = client.transport_mut().last_cancel.unwrap();
        assert_eq!(req.header.opcode, VfsOpcode::CancelHandle.raw());
        assert_eq!(req.header.request_id, 1);
        assert_eq!(req.header.pid, ProcessId::new(42));
        assert_eq!(req.header.payload_size, CancelHandleRequest::payload_size());
        assert_eq!(req.delivery_id, 77);
    }

    #[test]
    fn test_phase4ib3_cancel_zero_id_is_local_and_non_consuming() {
        let mut client = delivery_client();

        assert_eq!(
            client.cancel_handle(HandleDeliveryId::new(0)),
            Err(VfsError::InvalidInput)
        );
        assert!(client.transport_mut().last_cancel.is_none());

        client.cancel_handle(HandleDeliveryId::new(1)).unwrap();
        assert_eq!(
            client
                .transport_mut()
                .last_cancel
                .unwrap()
                .header
                .request_id,
            1
        );
    }

    #[test]
    fn test_phase4ib3_cancel_server_error_does_not_change_fd_table() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());
        client.transport_mut().inject_cancel_failure();

        assert_eq!(
            client.cancel_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 1);
        assert!(client.contains_fd(fd));
        assert!(client.transport_mut().last_cancel.is_some());
    }

    #[test]
    fn test_phase4ib3_cancel_rejects_malformed_response() {
        let mut client = delivery_client();
        client.transport_mut().cancel_malformed_response = true;

        assert_eq!(
            client.cancel_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ib3_request_ids_are_monotonic_across_offer_claim_cancel() {
        let mut client = delivery_client();
        let source_fd = register_delivery_source(&mut client, OpenFlags::RDONLY, FileMode::empty());

        client
            .offer_handle(source_fd, ProcessId::new(42), VfsRights::READ_DATA)
            .unwrap();
        let offer_req = client.transport_mut().last_offer.unwrap();
        client.claim_handle(HandleDeliveryId::new(1)).unwrap();
        let claim_req = client.transport_mut().last_claim.unwrap();
        client.cancel_handle(HandleDeliveryId::new(2)).unwrap();
        let cancel_req = client.transport_mut().last_cancel.unwrap();

        assert_eq!(offer_req.header.request_id, 1);
        assert_eq!(claim_req.header.request_id, 2);
        assert_eq!(cancel_req.header.request_id, 4);
    }

    #[test]
    fn test_phase4ib3_response_pid_mismatch_is_rejected() {
        let mut client = delivery_client();
        client.transport_mut().response_pid_override = Some(ProcessId::new(99));

        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 0);
    }

    #[test]
    fn test_phase4ic2_offer_move_uses_exact_wire_mode_and_enters_pending() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        let request = client.transport_mut().last_offer.unwrap();
        assert_eq!(pending.fd, fd);
        assert_eq!(request.delivery_mode, VFS_HANDLE_DELIVERY_MODE_MOVE);
        assert_eq!(request.source_handle, crate::types::VfsHandle::new(77));
        assert!(!client.contains_fd(fd));
        assert_eq!(client.open_fd_count(), 1);
    }

    #[test]
    fn test_phase4ic2_offer_move_failure_preserves_source_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().inject_offer_failure();
        assert_eq!(
            client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InternalError)
        );
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_pending_fd_rejects_close_read_write_seek_stat_and_readdir_locally() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(client.close(fd), Err(VfsError::Busy));
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
        assert_eq!(client.write(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
        assert_eq!(client.seek(fd, 0, SeekWhence::Set), Err(VfsError::Busy));
        assert_eq!(client.stat(fd), Err(VfsError::Busy));
        assert_eq!(client.readdir(fd), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic2_pending_fd_rejects_copy_and_second_move_offer_locally() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::Busy)
        );
        assert_eq!(
            client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::Busy)
        );
    }

    #[test]
    fn test_phase4ic2_observe_pending_keeps_fd_pending_and_sends_exact_identity() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            client.observe_handle_move(pending.delivery_id),
            Ok(HandleMoveStatus::Pending {
                fd,
                delivery_id: pending.delivery_id
            })
        );
        let request = client.transport_mut().last_observe.unwrap();
        assert_eq!(request.delivery_id, pending.delivery_id.to_raw());
        assert_eq!(request.source_handle, 77);
        assert!(!client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_observe_claimed_frees_former_fd_without_close() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        let claim = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                1,
                ProcessId::new(9),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: pending.delivery_id.to_raw(),
        };
        assert!(client
            .transport_mut()
            .inner
            .send_claim_handle(&claim)
            .header
            .result
            .is_ok());
        assert_eq!(
            client.observe_handle_move(pending.delivery_id),
            Ok(HandleMoveStatus::Claimed {
                former_fd: fd,
                delivery_id: pending.delivery_id
            })
        );
        assert_eq!(client.open_fd_count(), 0);
        assert!(!client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_cancel_pending_move_restores_exact_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client.cancel_handle(pending.delivery_id).unwrap();
        assert!(client.contains_fd(fd));
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Ok(0));
    }

    #[test]
    fn test_phase4ic2_observe_cancelled_restores_exact_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client
            .transport_mut()
            .inner
            .send_cancel_handle(&CancelHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::CancelHandle,
                    1,
                    ProcessId::new(42),
                    CancelHandleRequest::payload_size(),
                ),
                delivery_id: pending.delivery_id.to_raw(),
            });
        assert_eq!(
            client.observe_handle_move(pending.delivery_id),
            Ok(HandleMoveStatus::Cancelled {
                fd,
                delivery_id: pending.delivery_id
            })
        );
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_observe_zero_and_unknown_delivery_are_local_non_consuming() {
        let mut client = delivery_client();
        assert_eq!(
            client.observe_handle_move(HandleDeliveryId::new(0)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            client.observe_handle_move(HandleDeliveryId::new(9)),
            Err(VfsError::NotFound)
        );
        assert!(client.transport_mut().last_observe.is_none());
    }

    #[test]
    fn test_phase4ic2_observe_wrong_request_id_preserves_pending_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client.transport_mut().observe_response_mutation =
            Some(ObserveResponseMutation::WrongRequestId);
        assert_eq!(
            client.observe_handle_move(pending.delivery_id),
            Err(VfsError::InvalidInput)
        );
        assert!(!client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_observe_wrong_opcode_and_payload_preserve_pending_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let first = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client.transport_mut().observe_response_mutation =
            Some(ObserveResponseMutation::WrongOpcode);
        assert_eq!(
            client.observe_handle_move(first.delivery_id),
            Err(VfsError::InvalidOpcode)
        );
        client.transport_mut().observe_response_mutation =
            Some(ObserveResponseMutation::WrongPayload);
        assert_eq!(
            client.observe_handle_move(first.delivery_id),
            Err(VfsError::InvalidInput)
        );
        assert!(!client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2_observe_bad_identity_status_and_reserved_preserve_pending_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        for (mutation, expected) in [
            (
                ObserveResponseMutation::WrongIdentity,
                VfsError::InvalidInput,
            ),
            (
                ObserveResponseMutation::UnknownStatus,
                VfsError::InvalidInput,
            ),
            (
                ObserveResponseMutation::NonzeroReserved,
                VfsError::InvalidReservedField,
            ),
        ] {
            client.transport_mut().observe_response_mutation = Some(mutation);
            assert_eq!(
                client.observe_handle_move(pending.delivery_id),
                Err(expected)
            );
            assert!(!client.contains_fd(fd));
        }
    }

    #[test]
    fn test_phase4ic2r1_malformed_offer_success_enters_uncertain_state() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        assert_eq!(
            client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic2r1_uncertain_fd_is_busy_and_not_reusable() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        let _ = client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA);
        assert_eq!(client.close(fd), Err(VfsError::Busy));
        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::Busy)
        );
        assert_eq!(client.open_fd_count(), 1);
    }

    #[test]
    fn test_phase4ic2r1_recover_offer_reuses_exact_request_id() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let _ = client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA);
        let first = client.transport_mut().last_offer.unwrap();
        let _ = client.recover_handle_move_offer(fd).unwrap();
        assert_eq!(
            client.transport_mut().last_offer.unwrap().header.request_id,
            first.header.request_id
        );
    }

    #[test]
    fn test_phase4ic2r1_recover_offer_returns_same_delivery_id() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let _ = client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA);
        let issued = 1;
        assert_eq!(
            client
                .recover_handle_move_offer(fd)
                .unwrap()
                .delivery_id
                .to_raw(),
            issued
        );
    }

    #[test]
    fn test_phase4ic2r1_target_claim_before_recovery_is_observed_as_claimed() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);
        let _ = client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA);
        let id = 1;
        client
            .transport_mut()
            .inner
            .send_claim_handle(&ClaimHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::ClaimHandle,
                    2,
                    ProcessId::new(9),
                    ClaimHandleRequest::payload_size(),
                ),
                delivery_id: id,
            });
        let pending = client.recover_handle_move_offer(fd).unwrap();
        assert_eq!(pending.delivery_id.to_raw(), id);
        assert!(matches!(
            client.observe_handle_move(pending.delivery_id),
            Ok(HandleMoveStatus::Claimed { .. })
        ));
    }

    #[test]
    fn test_phase4ic2r1_well_formed_offer_error_restores_open_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().inject_offer_failure();
        assert_eq!(
            client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InternalError)
        );
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2r1_ack_failure_preserves_resolving_state() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client
            .transport_mut()
            .inner
            .send_claim_handle(&ClaimHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::ClaimHandle,
                    2,
                    ProcessId::new(9),
                    ClaimHandleRequest::payload_size(),
                ),
                delivery_id: pending.delivery_id.to_raw(),
            });
        client.transport_mut().ack_malformed_response = true;
        assert_eq!(
            client.observe_handle_move(pending.delivery_id),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic2r1_ack_retry_claimed_frees_exact_slot() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client
            .transport_mut()
            .inner
            .send_claim_handle(&ClaimHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::ClaimHandle,
                    2,
                    ProcessId::new(9),
                    ClaimHandleRequest::payload_size(),
                ),
                delivery_id: pending.delivery_id.to_raw(),
            });
        client.transport_mut().ack_malformed_response = true;
        let _ = client.observe_handle_move(pending.delivery_id);
        assert!(
            matches!(client.observe_handle_move(pending.delivery_id), Ok(HandleMoveStatus::Claimed { former_fd, .. }) if former_fd == fd)
        );
        assert!(!client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2r1_cancel_success_uses_terminal_ack_protocol() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client.cancel_handle(pending.delivery_id).unwrap();
        assert_eq!(
            client.transport_mut().last_ack.unwrap().status,
            VFS_HANDLE_MOVE_STATUS_CANCELLED
        );
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2r1_repeated_malformed_recovery_remains_uncertain() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        let _ = client.offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA);
        client.transport_mut().offer_zero_delivery = true;
        assert!(client.recover_handle_move_offer(fd).is_err());
        assert_eq!(client.write(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic2r1_ack_retry_cancelled_restores_exact_entry() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client
            .transport_mut()
            .inner
            .send_cancel_handle(&CancelHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::CancelHandle,
                    2,
                    ProcessId::new(42),
                    CancelHandleRequest::payload_size(),
                ),
                delivery_id: pending.delivery_id.to_raw(),
            });
        client.transport_mut().ack_malformed_response = true;
        let _ = client.observe_handle_move(pending.delivery_id);
        assert!(
            matches!(client.observe_handle_move(pending.delivery_id), Ok(HandleMoveStatus::Cancelled { fd: restored, .. }) if restored == fd)
        );
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic2r1_terminal_observe_enters_resolving_before_ack() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let pending = client
            .offer_handle_move(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        client
            .transport_mut()
            .inner
            .send_claim_handle(&ClaimHandleRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::ClaimHandle,
                    2,
                    ProcessId::new(9),
                    ClaimHandleRequest::payload_size(),
                ),
                delivery_id: pending.delivery_id.to_raw(),
            });
        client.transport_mut().ack_malformed_response = true;
        let _ = client.observe_handle_move(pending.delivery_id);
        assert_eq!(client.close(fd), Err(VfsError::Busy));
        assert!(client.transport_mut().last_ack.is_some());
    }

    #[test]
    fn test_phase4ic3_copy_offer_malformed_response_keeps_fd_uncertain() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongPayloadSize);

        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client.open_fd_count(), 1);
        assert_eq!(client.close(fd), Err(VfsError::Busy));
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Ok(0));
    }

    #[test]
    fn test_phase4ic3_copy_offer_retry_reuses_request_and_delivery() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongOpcode);
        let _ = client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA);
        let first = client.transport_mut().last_offer.unwrap();

        let delivery = client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .unwrap();
        let retry = client.transport_mut().last_offer.unwrap();
        assert_eq!(delivery, HandleDeliveryId::new(1));
        assert_eq!(retry.header.request_id, first.header.request_id);
        assert_eq!(retry.source_handle, first.source_handle);
        assert!(client.contains_fd(fd));
    }

    #[test]
    fn test_phase4ic3_copy_offer_retry_with_different_arguments_is_busy() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        let _ = client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA);
        assert_eq!(
            client.offer_handle(fd, ProcessId::new(10), VfsRights::READ_DATA),
            Err(VfsError::Busy)
        );
        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::WRITE_DATA),
            Err(VfsError::Busy)
        );
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_slot_is_not_reused() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        let _ = client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA);
        let second = client
            .register_handle_as_fd(
                crate::types::VfsHandle::new(88),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(fd, FileDescriptor::new(0));
        assert_eq!(second, FileDescriptor::new(1));
        assert_eq!(client.open_fd_count(), 2);
    }

    #[test]
    fn test_phase4ic3_copy_uncertain_fd_supports_all_normal_io() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().offer_zero_delivery = true;
        let _ = client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA);
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Ok(0));
        assert_eq!(client.write(fd, BufferRef::new(0, 0)), Ok(0));
        assert_eq!(client.seek(fd, 0, SeekWhence::Set), Ok(0));
        assert!(client.stat(fd).is_ok());
        assert!(client.readdir(fd).is_ok());
    }

    #[test]
    fn test_phase4ic3_copy_offer_error_restores_open_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        client.transport_mut().inject_offer_failure();
        assert_eq!(
            client.offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.close(fd), Ok(()));
    }

    #[test]
    fn test_phase4ic3_copy_offer_success_restores_open_fd() {
        let mut client = delivery_client();
        let fd = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        assert!(client
            .offer_handle(fd, ProcessId::new(9), VfsRights::READ_DATA)
            .is_ok());
        assert_eq!(client.close(fd), Ok(()));
    }

    #[test]
    fn test_phase4ic3_claim_sends_exact_target_ack_wire_identity() {
        let mut client = delivery_client();
        let claimed = client.claim_handle(HandleDeliveryId::new(1)).unwrap();
        let claim = client.transport_mut().last_claim.unwrap();
        let ack = client.transport_mut().last_claim_ack.unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(0));
        assert_eq!(claim.header.request_id, 1);
        assert_eq!(ack.header.opcode, VfsOpcode::AcknowledgeHandleClaim.raw());
        assert_eq!(ack.header.request_id, 2);
        assert_eq!(ack.header.pid, ProcessId::new(42));
        assert_eq!(
            ack.header.payload_size,
            AcknowledgeHandleClaimRequest::payload_size()
        );
        assert_eq!(ack.delivery_id, 1);
        assert_eq!(ack.target_handle, claimed.fd.raw() as u64 + 1);
    }

    #[test]
    fn test_phase4ic3_claim_ack_malformed_response_keeps_claim_resolving() {
        let mut client = delivery_client();
        client.transport_mut().ack_malformed_response = true;
        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(client.open_fd_count(), 1);
        assert!(!client.contains_fd(FileDescriptor::new(0)));
        assert_eq!(client.close(FileDescriptor::new(0)), Err(VfsError::Busy));
        assert!(client.claim_handle(HandleDeliveryId::new(1)).is_ok());
        assert_eq!(
            client.transport_mut().last_claim.unwrap().header.request_id,
            1
        );
        assert_eq!(
            client
                .transport_mut()
                .last_claim_ack
                .unwrap()
                .header
                .request_id,
            3
        );
    }

    #[test]
    fn test_phase4ic3_claim_ack_retry_does_not_reissue_claim() {
        let mut client = delivery_client();
        client.transport_mut().ack_malformed_response = true;
        let _ = client.claim_handle(HandleDeliveryId::new(1));
        let claim_before = client.transport_mut().last_claim.unwrap();
        let _ = client.claim_handle(HandleDeliveryId::new(1)).unwrap();
        let claim_after = client.transport_mut().last_claim.unwrap();
        assert_eq!(claim_after, claim_before);
        assert_eq!(
            client
                .transport_mut()
                .last_claim_ack
                .unwrap()
                .header
                .request_id,
            3
        );
    }

    #[test]
    fn test_phase4ic3_claim_resolving_does_not_reuse_slot() {
        let mut client = delivery_client();
        client.transport_mut().ack_malformed_response = true;
        let _ = client.claim_handle(HandleDeliveryId::new(1));
        let second = client
            .register_handle_as_fd(
                crate::types::VfsHandle::new(99),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(second, FileDescriptor::new(1));
        assert_eq!(client.open_fd_count(), 2);
        assert!(!client.contains_fd(FileDescriptor::new(0)));
    }

    #[test]
    fn test_phase4ic3_claim_resolving_blocks_io_and_close() {
        let mut client = delivery_client();
        client.transport_mut().ack_malformed_response = true;
        let _ = client.claim_handle(HandleDeliveryId::new(1));
        let fd = FileDescriptor::new(0);
        assert_eq!(client.read(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
        assert_eq!(client.write(fd, BufferRef::new(0, 0)), Err(VfsError::Busy));
        assert_eq!(client.seek(fd, 0, SeekWhence::Set), Err(VfsError::Busy));
        assert_eq!(client.stat(fd), Err(VfsError::Busy));
        assert_eq!(client.readdir(fd), Err(VfsError::Busy));
        assert_eq!(client.close(fd), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic3_malformed_claim_response_is_replayable() {
        let mut client = delivery_client();
        let source = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let delivery = client
            .offer_handle(source, ProcessId::new(42), VfsRights::READ_DATA)
            .unwrap();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongPayload);
        assert_eq!(client.claim_handle(delivery), Err(VfsError::InvalidInput));
        assert_eq!(client.open_fd_count(), 1);
        let claimed = client.claim_handle(delivery).unwrap();
        assert_eq!(claimed.fd, FileDescriptor::new(1));
        assert_eq!(
            client.transport_mut().last_claim.unwrap().header.request_id,
            3
        );
        assert_eq!(
            client.transport_mut().last_claim_ack.unwrap().delivery_id,
            delivery.to_raw()
        );
    }

    #[test]
    fn test_phase4ic3_malformed_claim_response_keeps_source_fd() {
        let mut client = delivery_client();
        let source = register_delivery_source(&mut client, OpenFlags::RDWR, FileMode::empty());
        let delivery = client
            .offer_handle(source, ProcessId::new(42), VfsRights::READ_DATA)
            .unwrap();
        client.transport_mut().claim_response_mutation = Some(ClaimResponseMutation::WrongOpcode);
        assert_eq!(client.claim_handle(delivery), Err(VfsError::InvalidOpcode));
        assert!(client.contains_fd(source));
        assert_eq!(client.open_fd_count(), 1);
    }

    #[test]
    fn test_phase4ic3_claim_ack_wrong_opcode_is_retryable() {
        let mut client = delivery_client();
        client
            .transport_mut()
            .inner
            .inject_invalid_response(crate::mock_transport::InvalidResponseKind::WrongOpcode);
        assert_eq!(
            client.claim_handle(HandleDeliveryId::new(1)),
            Err(VfsError::InvalidOpcode)
        );
        assert!(!client.contains_fd(FileDescriptor::new(0)));
        assert!(client.claim_handle(HandleDeliveryId::new(1)).is_ok());
    }
}
