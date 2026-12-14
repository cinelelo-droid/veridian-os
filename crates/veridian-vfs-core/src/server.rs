//! VFS server skeleton mock — namespace/mount resolution, driver dispatch,
//! and per-process open file tracking.
//!
//! This module provides a [`VfsServer`] that ties together:
//!
//! * [`NamespaceTable`] + [`MountRegistry`] — path resolution with
//!   namespace isolation and longest-prefix mount matching.
//! * [`ProcessNamespaceMap`] — maps a [`ProcessId`] to its
//!   [`NamespaceId`].
//! * [`DriverRegistry`] — fixed-size pool of [`MockFsDriver`]
//!   instances indexed by [`FsDriverId`].
//! * [`OpenFileTable`] — server-side handle table mapping [`VfsHandle`]
//!   to an open file record (driver, driver-handle, flags, mode).
//!
//! # Limitations
//!
//! * Path bytes are passed as `&[u8]` to `handle_open` — a real server
//!   would copy them from the caller's address space via the IPC channel.
//! * No real filesystem, no block I/O, no persistence, except for
//!   block-backed drivers registered through
//!   [`VfsServer::register_block_driver`], which seed from and flush
//!   back to an owned D1 sector image (see
//!   [`crate::block_transport::D1BlockDriver`]).

use crate::block_transport::{D1BlockDriver, D1SectorImage};
use crate::error::{VfsError, VfsResult};
use crate::fs_mock::{InMemoryMockFs, MockNodeId};
use crate::ipc::{
    CloseRequest, CloseResponse, OpenRequest, OpenResponse, ReadDirRequest, ReadDirResponse,
    ReadRequest, ReadResponse, SeekRequest, SeekResponse, StatRequest, StatResponse, VfsDirEntry,
    VfsOpcode, VfsReplyHeader, WriteRequest, WriteResponse, VFS_DIRENT_NAME_MAX,
};
use crate::mount::{FsDriverId, MountFlags, MountId, MountRegistry};
use crate::namespace::{NamespaceFlags, NamespaceId, NamespaceTable};
use crate::path::{normalize_path_bytes, NormalizedPath};
use crate::security::{
    check_access, compute_granted_open_rights, AccessOperation, DelegationId, GroupId, PrincipalId,
    ProcessSecurityMap, SecurityContextId, SecurityEpoch, VfsCredentials, VfsRights,
    VFS_MAX_DELEGATIONS,
};
#[cfg(test)]
use crate::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
use crate::types::{FileMode, FileStat, FileType, OpenFlags, ProcessId, SeekWhence, VfsHandle};
use core::fmt;

#[cfg(test)]
extern crate std;

// ===========================================================================
// Constants
// ===========================================================================

/// Maximum number of process-to-namespace bindings.
pub const VFS_MAX_PROCESS_NAMESPACES: usize = 64;

/// Maximum number of registered drivers.
pub const VFS_MAX_DRIVERS: usize = 8;

/// Maximum number of open handles per mock driver.
pub const VFS_MAX_DRIVER_HANDLES: usize = 128;

/// Maximum number of server-global open file entries.
pub const VFS_MAX_OPEN_FILES: usize = 256;

// ===========================================================================
// ProcessNamespaceMap
// ===========================================================================

/// Fixed-size map from [`ProcessId`] to [`NamespaceId`].
#[derive(Clone)]
pub struct ProcessNamespaceMap {
    bindings: [Option<(ProcessId, NamespaceId)>; VFS_MAX_PROCESS_NAMESPACES],
}

impl fmt::Debug for ProcessNamespaceMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessNamespaceMap")
            .field("len", &self.len())
            .finish()
    }
}

impl Default for ProcessNamespaceMap {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessNamespaceMap {
    /// Create an empty map.
    pub const fn new() -> Self {
        const NONE: Option<(ProcessId, NamespaceId)> = None;
        Self {
            bindings: [NONE; VFS_MAX_PROCESS_NAMESPACES],
        }
    }

    /// Return the number of bindings.
    pub fn len(&self) -> usize {
        self.bindings.iter().filter(|b| b.is_some()).count()
    }

    /// Return `true` when no bindings exist.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Bind `pid` to `ns_id`.
    ///
    /// If `pid` is already bound, updates the binding silently.
    ///
    /// # Errors
    ///
    /// - `TooManyNamespaces` if the map is full.
    pub fn bind_process(&mut self, pid: ProcessId, ns_id: NamespaceId) -> VfsResult<()> {
        // Update existing binding.
        for slot in &mut self.bindings {
            if let Some((existing_pid, _)) = slot {
                if *existing_pid == pid {
                    *slot = Some((pid, ns_id));
                    return Ok(());
                }
            }
        }
        // Find a free slot.
        let idx = self
            .bindings
            .iter()
            .position(|b| b.is_none())
            .ok_or(VfsError::TooManyNamespaces)?;
        self.bindings[idx] = Some((pid, ns_id));
        Ok(())
    }

    /// Remove the binding for `pid`.
    ///
    /// # Errors
    ///
    /// - `ProcessNotBound` if the pid is not bound.
    pub fn unbind_process(&mut self, pid: ProcessId) -> VfsResult<()> {
        let idx = self
            .bindings
            .iter()
            .position(|b| b.is_some_and(|(p, _)| p == pid))
            .ok_or(VfsError::ProcessNotBound)?;
        self.bindings[idx] = None;
        Ok(())
    }

    /// Return the [`NamespaceId`] bound to `pid`.
    ///
    /// # Errors
    ///
    /// - `ProcessNotBound` if the pid is not bound.
    pub fn resolve_namespace(&self, pid: ProcessId) -> VfsResult<NamespaceId> {
        self.bindings
            .iter()
            .find_map(|b| b.and_then(|(p, ns)| (p == pid).then_some(ns)))
            .ok_or(VfsError::ProcessNotBound)
    }

    /// Return `true` if `pid` has a binding.
    pub fn contains_process(&self, pid: ProcessId) -> bool {
        self.bindings
            .iter()
            .any(|b| b.is_some_and(|(p, _)| p == pid))
    }
}

// ===========================================================================
// DriverHandle
// ===========================================================================

/// Opaque handle returned by a [`MockFsDriver`] to identify an open file
/// within that driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DriverHandle(pub u64);

impl DriverHandle {
    pub const INVALID: Self = Self(0);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

// ===========================================================================
// FsPool — filesystem instances owned by VfsServer
// ===========================================================================

/// Fixed-size pool of [`InMemoryMockFs`] instances, indexed by driver
/// registration order.
///
/// Each driver gets its own filesystem when registered.  This keeps the
/// [`MockFsDriver`] struct small (no inline fs data) so that
/// [`DriverRegistry`] fits on a 2 MB stack.
///
/// The pool array lives on the heap so that moving an [`FsPool`] (and,
/// transitively, a [`VfsServer`]) by value copies a pointer, not the
/// whole table.  All accessors behave exactly as before.
#[derive(Clone)]
pub struct FsPool {
    fses: alloc::boxed::Box<[Option<InMemoryMockFs>; VFS_MAX_DRIVERS]>,
}

impl Default for FsPool {
    fn default() -> Self {
        Self::new()
    }
}

impl FsPool {
    pub fn new() -> Self {
        // Wave47: build the array in place on the heap;
        // Box::new([NONE; N]) puts the whole array on the stack.
        let mut fses =
            alloc::boxed::Box::<[Option<InMemoryMockFs>; VFS_MAX_DRIVERS]>::new_uninit();
        let ptr = fses.as_mut_ptr();
        // SAFETY: every slot is written exactly once below before
        // assume_init; no slot is read or dropped while uninit.
        let fses = unsafe {
            for i in 0..VFS_MAX_DRIVERS {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr)[i]), None);
            }
            fses.assume_init()
        };
        Self { fses }
    }

    /// Allocate a new filesystem at the given pool index.
    pub fn allocate(&mut self, idx: usize) -> VfsResult<&mut InMemoryMockFs> {
        if idx >= VFS_MAX_DRIVERS {
            return Err(VfsError::TooManyDrivers);
        }
        if self.fses[idx].is_some() {
            return Err(VfsError::AlreadyExists);
        }
        self.fses[idx] = Some(InMemoryMockFs::new());
        Ok(self.fses[idx].as_mut().unwrap())
    }

    /// Release the filesystem at `idx`.
    pub fn release(&mut self, idx: usize) {
        if idx < VFS_MAX_DRIVERS {
            self.fses[idx] = None;
        }
    }

    /// Borrow a filesystem by index.
    pub fn get(&self, idx: usize) -> VfsResult<&InMemoryMockFs> {
        self.fses
            .get(idx)
            .and_then(|f| f.as_ref())
            .ok_or(VfsError::DriverNotFound)
    }

    /// Mutably borrow a filesystem by index.
    pub fn get_mut(&mut self, idx: usize) -> VfsResult<&mut InMemoryMockFs> {
        self.fses
            .get_mut(idx)
            .and_then(|f| f.as_mut())
            .ok_or(VfsError::DriverNotFound)
    }

    /// Return the number of allocated filesystems.
    pub fn len(&self) -> usize {
        self.fses.iter().filter(|f| f.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl fmt::Debug for FsPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FsPool").field("len", &self.len()).finish()
    }
}

// ===========================================================================
// MockFsDriver (no fs field — fs is passed as parameter)
// ===========================================================================

/// A mock filesystem driver with a fixed-size handle table.
///
/// The actual filesystem tree lives in [`FsPool`] (owned by [`VfsServer`]).
/// All driver methods take an `&InMemoryMockFs` / `&mut InMemoryMockFs`
/// parameter so they can operate on the driver's associated filesystem.
#[derive(Clone)]
pub struct MockFsDriver {
    handles: [Option<DriverHandleState>; VFS_MAX_DRIVER_HANDLES],
    next_handle: u64,
    /// Block backing attached by
    /// [`VfsServer::register_block_driver`]; `None` for plain mock
    /// drivers. When present, every mutating driver operation
    /// flushes the filesystem to the D1 sectors before returning,
    /// whether the caller is a `VfsServer` handler or the
    /// in-process transport's direct driver path.
    block_backing: Option<D1BlockDriver>,
    #[cfg(test)]
    pub(crate) read_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) write_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) seek_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) stat_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) readdir_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) close_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) duplicate_count: std::cell::Cell<usize>,
    #[cfg(test)]
    pub(crate) fail_next_duplicate: std::cell::Cell<bool>,
    /// Wave-10: next `read` reports one byte more than the dest buffer.
    #[cfg(test)]
    pub(crate) corrupt_next_read_overrun: std::cell::Cell<bool>,
    /// Wave-10: next `write` reports one byte more than the src buffer.
    #[cfg(test)]
    pub(crate) corrupt_next_write_overrun: std::cell::Cell<bool>,
    /// Wave-10: next `seek` returns `u64::MAX` (wraps negative as `i64`).
    #[cfg(test)]
    pub(crate) corrupt_next_seek_wrap: std::cell::Cell<bool>,
    /// Wave-10: next `stat` carries a nonzero `reserved` field.
    #[cfg(test)]
    pub(crate) corrupt_next_stat_reserved: std::cell::Cell<bool>,
    /// Wave-10: next `readdir` entry carries a nonzero `reserved` field.
    #[cfg(test)]
    pub(crate) corrupt_next_readdir_reserved: std::cell::Cell<bool>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum HandleKind {
    File,
    Directory,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct DriverHandleState {
    handle: DriverHandle,
    offset: i64,
    flags: OpenFlags,
    mode: FileMode,
    node_id: MockNodeId,
    kind: HandleKind,
    granted_rights: VfsRights,
}

/// Pre-mutation snapshot restored when a block flush refuses, so a
/// failed mutating operation leaves no trace in either view.
///
/// Callers hold this behind a [`alloc::boxed::Box`]. A by-value
/// `FlushSnapshot` (or `Option<FlushSnapshot>`) is reserved in the
/// caller's frame, and the prologue probes that reservation before
/// any no-backing early return can run.
struct FlushSnapshot {
    fs: InMemoryMockFs,
    handles: [Option<DriverHandleState>; VFS_MAX_DRIVER_HANDLES],
    next_handle: u64,
}

impl fmt::Debug for MockFsDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockFsDriver")
            .field("open_count", &self.open_count())
            .finish()
    }
}

impl PartialEq for MockFsDriver {
    fn eq(&self, other: &Self) -> bool {
        self.open_count() == other.open_count() && self.next_handle == other.next_handle
    }
}

impl Default for MockFsDriver {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct PreparedDriverClose {
    idx: usize,
    state: DriverHandleState,
}

impl MockFsDriver {
    fn prepare_close(
        &self,
        handle: DriverHandle,
        fs: &crate::fs_mock::InMemoryMockFs,
    ) -> crate::error::VfsResult<PreparedDriverClose> {
        let (idx, state) = self
            .handles
            .iter()
            .enumerate()
            .find_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|s| s.handle == handle)
                    .map(|s| (i, *s))
            })
            .ok_or(crate::error::VfsError::InternalError)?;

        let node = fs
            .get_node(state.node_id)
            .map_err(|_| crate::error::VfsError::InternalError)?;
        if node.open_count == 0 {
            return Err(crate::error::VfsError::InternalError);
        }

        Ok(PreparedDriverClose { idx, state })
    }

    fn commit_prepared_close(
        &mut self,
        prepared: PreparedDriverClose,
        fs: &mut crate::fs_mock::InMemoryMockFs,
    ) -> DriverHandleState {
        debug_assert!(self.handles[prepared.idx] == Some(prepared.state));

        #[cfg(test)]
        self.close_count.set(self.close_count.get() + 1);

        self.handles[prepared.idx] = None;
        let close_result = fs.close_node(prepared.state.node_id);
        debug_assert!(close_result == Ok(()));
        prepared.state
    }
}

impl MockFsDriver {
    #[cfg(test)]
    fn remove_for_test(&mut self, handle: DriverHandle) -> DriverHandleState {
        let idx = self
            .slot_idx(handle)
            .expect("test fixture driver handle must exist");
        self.handles[idx]
            .take()
            .expect("test fixture driver slot must be occupied")
    }

    #[cfg(test)]
    fn state_mut_for_test(&mut self, handle: DriverHandle) -> &mut DriverHandleState {
        self.state_mut(handle)
            .expect("test fixture driver handle must exist")
    }

    /// Create a new mock driver with no open handles.
    pub const fn new() -> Self {
        const NONE: Option<DriverHandleState> = None;
        Self {
            handles: [NONE; VFS_MAX_DRIVER_HANDLES],
            next_handle: 1,
            block_backing: None,
            #[cfg(test)]
            read_count: std::cell::Cell::new(0),
            #[cfg(test)]
            write_count: std::cell::Cell::new(0),
            #[cfg(test)]
            seek_count: std::cell::Cell::new(0),
            #[cfg(test)]
            stat_count: std::cell::Cell::new(0),
            #[cfg(test)]
            readdir_count: std::cell::Cell::new(0),
            #[cfg(test)]
            close_count: std::cell::Cell::new(0),
            #[cfg(test)]
            duplicate_count: std::cell::Cell::new(0),
            #[cfg(test)]
            fail_next_duplicate: std::cell::Cell::new(false),
            #[cfg(test)]
            corrupt_next_read_overrun: std::cell::Cell::new(false),
            #[cfg(test)]
            corrupt_next_write_overrun: std::cell::Cell::new(false),
            #[cfg(test)]
            corrupt_next_seek_wrap: std::cell::Cell::new(false),
            #[cfg(test)]
            corrupt_next_stat_reserved: std::cell::Cell::new(false),
            #[cfg(test)]
            corrupt_next_readdir_reserved: std::cell::Cell::new(false),
        }
    }

    /// Return the number of currently open handles.
    pub fn open_count(&self) -> usize {
        self.handles.iter().filter(|h| h.is_some()).count()
    }

    /// Attach (or clear) the block backing flushed to after every
    /// mutating operation. Crate-private: only
    /// [`VfsServer::register_block_driver`] installs one.
    pub(crate) fn set_block_backing(&mut self, backing: Option<D1BlockDriver>) {
        self.block_backing = backing;
    }

    /// The attached block backing, if any. This is the live copy:
    /// mutating driver operations flush into it.
    pub(crate) fn block_backing(&self) -> Option<&D1BlockDriver> {
        self.block_backing.as_ref()
    }

    /// Detach and return the block backing, if any.
    pub(crate) fn take_block_backing(&mut self) -> Option<D1BlockDriver> {
        self.block_backing.take()
    }

    /// Flush `fs` to the attached block backing, if any.
    ///
    /// A flush failure (state the D1 format cannot represent)
    /// surfaces as the operation error. Mutating driver operations
    /// snapshot before mutating and restore the snapshot on flush
    /// failure (see flush_or_rollback), so a refused flush leaves
    /// the filesystem view equal to the sector view: no phantom
    /// entries for pre-opened handles to observe, and no refused
    /// bytes for a later collateral flush to persist. Callers who
    /// mutated the filesystem directly and flush through
    /// VfsServer::flush_block_driver keep their own mutations on
    /// failure: flush itself never mutates the filesystem, and the
    /// D1 flush validates before touching any sector, so the
    /// sector view is unchanged by a refusal either way.
    fn flush_block_backing(&mut self, fs: &InMemoryMockFs) -> VfsResult<()> {
        match &mut self.block_backing {
            Some(backing) => backing.flush(fs),
            None => Ok(()),
        }
    }

    /// Snapshot the filesystem and handle-table state before a
    /// mutation, when a block backing is attached. Plain mock
    /// drivers return None: their flush is a no-op, so nothing
    /// needs rolling back.
    ///
    /// The return value is pointer-sized. The `None` path is a
    /// separate function that does not build a [`FlushSnapshot`],
    /// so a driver with no block backing does not reserve the
    /// filesystem in this frame.
    #[inline(never)]
    fn flush_snapshot(&self, fs: &InMemoryMockFs) -> Option<alloc::boxed::Box<FlushSnapshot>> {
        if self.block_backing.is_none() {
            return Self::flush_snapshot_absent();
        }
        Some(self.alloc_flush_snapshot(fs))
    }

    /// Pointer-sized absence of a snapshot.
    ///
    /// The body intentionally does not mention the snapshot or the
    /// filesystem. Naming either type here reserves it in the frame,
    /// and the prologue probes that reservation on the way out.
    #[inline(never)]
    fn flush_snapshot_absent() -> Option<alloc::boxed::Box<FlushSnapshot>> {
        None
    }

    /// Allocate a snapshot on the heap and fill it in place.
    ///
    /// `Box::new` of a struct literal, and `InMemoryMockFs::clone`,
    /// both materialise the filesystem on the stack first. The box
    /// is allocated uninitialised; each field is copied straight
    /// into that allocation.
    #[inline(never)]
    fn alloc_flush_snapshot(&self, fs: &InMemoryMockFs) -> alloc::boxed::Box<FlushSnapshot> {
        let mut boxed = alloc::boxed::Box::<FlushSnapshot>::new_uninit();
        // SAFETY: `boxed` is a unique allocation sized and aligned
        // for `FlushSnapshot`. `fs` and `self.handles` are valid,
        // and neither overlaps `dest`. All three fields are written
        // before `assume_init`. The field types have no destructor
        // that must run on the previous, uninitialised contents.
        unsafe {
            let dest = boxed.as_mut_ptr();
            core::ptr::copy_nonoverlapping(fs, core::ptr::addr_of_mut!((*dest).fs), 1);
            core::ptr::copy_nonoverlapping(
                &self.handles,
                core::ptr::addr_of_mut!((*dest).handles),
                1,
            );
            core::ptr::addr_of_mut!((*dest).next_handle).write(self.next_handle);
            boxed.assume_init()
        }
    }

    /// Flush, restoring the pre-mutation snapshot on failure so the
    /// filesystem view and handle table match the untouched sectors.
    #[inline(never)]
    fn flush_or_rollback(
        &mut self,
        fs: &mut InMemoryMockFs,
        snap: Option<alloc::boxed::Box<FlushSnapshot>>,
    ) -> VfsResult<()> {
        match self.flush_block_backing(fs) {
            Ok(()) => Ok(()),
            Err(e) => {
                if let Some(snap) = snap {
                    self.restore_flush_snapshot(fs, &snap);
                }
                Err(e)
            }
        }
    }

    /// Copy the snapshot back over the live filesystem and handle
    /// table.
    ///
    /// A whole-struct assignment, `mem::swap`, or `mem::replace` of
    /// `InMemoryMockFs` lowers to a stack temporary the size of the
    /// tree. [`InMemoryMockFs::copy_from`] and the handle-table
    /// slice copy write the destination in place.
    #[inline(never)]
    fn restore_flush_snapshot(&mut self, fs: &mut InMemoryMockFs, snap: &FlushSnapshot) {
        fs.copy_from(&snap.fs);
        self.handles.copy_from_slice(&snap.handles);
        self.next_handle = snap.next_handle;
    }

    /// Open a file or directory, returning a new [`DriverHandle`].
    ///
    /// If the path does not exist and `CREATE` is set, the file is created.
    /// If `CREATE` and `EXCL` are both set and the path already exists,
    /// the open refuses with `AlreadyExists` before any type check or
    /// truncation. `EXCL` without `CREATE` is ignored (crate precedent:
    /// the read-only block transport likewise reacts only to `CREATE`).
    /// If `TRUNCATE` is set, the file is truncated to zero length.
    /// If `APPEND` is set, the offset starts at the end of the file.
    /// If `DIRECTORY` is set, the path must be an existing directory.
    ///
    /// Post-mutation legs (wave-31 INFO closure): after the
    /// truncate or create-as-open mutation and before
    /// flush_or_rollback, the only fallible calls are open_node,
    /// the second get_node, and file_size on the append path.
    /// None can fail for the just-resolved id: resolution by
    /// lookup or create_file returns an id below the node cap
    /// with a present node, single-threaded execution removes
    /// nothing between resolution and those calls, open_node
    /// only saturating-increments the count, and file_size runs
    /// only when the just-read kind is not a directory (the kind
    /// enum has exactly file and directory, so it is a file).
    /// The truncate and create_file calls themselves fail only
    /// before mutating for a resolved file or a creatable path
    /// (create_file checks room before allocating and linking,
    /// and open passes empty initial data so no data slot is
    /// allocated); the wave-31 pins in the test module prove
    /// each leg. A flush failure still restores the pre-open
    /// snapshot, so a refused open leaves no truncate, create,
    /// or open-count trace for a later collateral flush to
    /// persist.
    ///
    /// # Errors
    ///
    /// * `NotFound` if the path does not exist without `CREATE`.
    /// * `AlreadyExists` if `CREATE` and `EXCL` are set and the path
    ///   already exists (after the admission pre-checks below, before
    ///   `IsDirectory`/`NotDirectory` and before truncation).
    /// * `IsDirectory` if the path is a directory and `DIRECTORY` is not set.
    /// * `NotDirectory` if the path is a file and `DIRECTORY` is set.
    /// * `TooManyOpenFilesGlobal` if the handle table is full.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        path: &NormalizedPath,
        flags: OpenFlags,
        mode: FileMode,
        fs: &mut InMemoryMockFs,
        owner: PrincipalId,
        group: GroupId,
        granted_rights: VfsRights,
    ) -> VfsResult<DriverHandle> {
        // Admission before mutation: a failed open must never truncate,
        // create, or bump open counts. Verify a free handle slot (and a
        // usable handle counter) before touching the filesystem, mirroring
        // the capacity pre-checks in `duplicate_handle`, `OpenFileTable`
        // and `DelegationTable`.
        if self.next_handle == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .handles
            .iter()
            .position(|h| h.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_handle_after = self
            .next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        let snap = self.flush_snapshot(fs);
        let node_id = if fs.exists(path) {
            // Exclusive create refuses on any existing path, before the
            // directory/type checks and before truncation, so a refused
            // CREATE|EXCL|TRUNC open never loses data. Admission above
            // still wins on a full table (pinned discipline). EXCL
            // without CREATE falls through and is ignored.
            if flags.is_create() && flags.contains(OpenFlags::EXCL) {
                return Err(VfsError::AlreadyExists);
            }
            let id = fs.lookup(path)?;
            let node = fs.get_node(id)?;
            let is_dir = node.is_directory();
            if flags.is_directory() && !is_dir {
                return Err(VfsError::NotDirectory);
            }
            if !flags.is_directory() && is_dir {
                return Err(VfsError::IsDirectory);
            }
            if !is_dir && flags.is_truncate() && flags.can_write() {
                fs.truncate(id)?;
            }
            id
        } else if flags.is_create() && !flags.is_directory() {
            fs.create_file(path, mode, b"", owner, group)?
        } else if flags.is_create() && flags.is_directory() {
            return Err(VfsError::NotDirectory);
        } else {
            return Err(VfsError::NotFound);
        };

        // Track open count on the node.
        fs.open_node(node_id)?;

        let handle = DriverHandle::new(self.next_handle);
        self.next_handle = next_handle_after;

        let is_dir = {
            let node = fs.get_node(node_id)?;
            node.is_directory()
        };

        let initial_offset = if flags.is_append() && !is_dir {
            fs.file_size(node_id)? as i64
        } else {
            0
        };

        let kind = if is_dir {
            HandleKind::Directory
        } else {
            HandleKind::File
        };

        self.handles[idx] = Some(DriverHandleState {
            handle,
            offset: initial_offset,
            flags,
            mode,
            node_id,
            kind,
            granted_rights,
        });
        self.flush_or_rollback(fs, snap)?;
        Ok(handle)
    }

    /// Close a handle.
    ///
    /// # Errors
    ///
    /// - `BadHandle` if the handle is not open.
    pub fn close(&mut self, handle: DriverHandle, fs: &mut InMemoryMockFs) -> VfsResult<()> {
        #[cfg(test)]
        self.close_count.set(self.close_count.get() + 1);

        let idx = self.slot_idx(handle).ok_or(VfsError::BadHandle)?;
        let state = self.handles[idx].take();
        match state {
            Some(dhs) => {
                fs.close_node(dhs.node_id)?;
                Ok(())
            }
            None => Err(VfsError::BadHandle),
        }
    }

    /// Read data from the file into `dest`.
    ///
    /// Returns the number of bytes actually read (0 at EOF).
    /// Fails with `IsDirectory` if the handle is a directory.
    pub fn read(
        &mut self,
        handle: DriverHandle,
        dest: &mut [u8],
        fs: &InMemoryMockFs,
    ) -> VfsResult<u64> {
        #[cfg(test)]
        self.read_count.set(self.read_count.get() + 1);
        #[cfg(test)]
        if self.corrupt_next_read_overrun.get() {
            self.corrupt_next_read_overrun.set(false);
            return Ok(dest.len() as u64 + 1);
        }
        let state = self.state(handle).ok_or(VfsError::BadHandle)?;
        if state.kind == HandleKind::Directory {
            return Err(VfsError::IsDirectory);
        }
        let node_id = state.node_id;
        let offset = state.offset;
        let max_len = dest.len() as u64;
        let n = fs.read_data(node_id, offset as u64, dest)?;
        let actual = core::cmp::min(n, max_len);
        if let Some(state) = self.state_mut(handle) {
            state.offset = offset.wrapping_add(actual as i64);
        }
        Ok(actual)
    }

    /// Write data from `src` into the file.
    ///
    /// Fails with `IsDirectory` if the handle is a directory.
    pub fn write(
        &mut self,
        handle: DriverHandle,
        src: &[u8],
        fs: &mut InMemoryMockFs,
    ) -> VfsResult<u64> {
        #[cfg(test)]
        self.write_count.set(self.write_count.get() + 1);
        #[cfg(test)]
        if self.corrupt_next_write_overrun.get() {
            self.corrupt_next_write_overrun.set(false);
            return Ok(src.len() as u64 + 1);
        }
        let state = self.state(handle).ok_or(VfsError::BadHandle)?;
        if state.kind == HandleKind::Directory {
            return Err(VfsError::IsDirectory);
        }
        let node_id = state.node_id;
        let offset = state.offset;
        let snap = self.flush_snapshot(fs);
        let n = fs.write_data(node_id, offset as u64, src)?;
        self.flush_or_rollback(fs, snap)?;
        if let Some(state) = self.state_mut(handle) {
            state.offset = offset.wrapping_add(n as i64);
        }
        Ok(n)
    }

    /// Seek to a new offset.
    pub fn seek(
        &mut self,
        handle: DriverHandle,
        offset: i64,
        whence: SeekWhence,
        fs: &InMemoryMockFs,
    ) -> VfsResult<u64> {
        #[cfg(test)]
        self.seek_count.set(self.seek_count.get() + 1);
        #[cfg(test)]
        if self.corrupt_next_seek_wrap.get() {
            self.corrupt_next_seek_wrap.set(false);
            return Ok(u64::MAX);
        }
        let (node_id, current_offset) = {
            let state = self.state(handle).ok_or(VfsError::BadHandle)?;
            (state.node_id, state.offset)
        };
        let new_off = match whence {
            SeekWhence::Set => offset,
            SeekWhence::Cur => current_offset.wrapping_add(offset),
            SeekWhence::End => {
                let size = fs.file_size(node_id)? as i64;
                size.wrapping_add(offset)
            }
        };
        if new_off < 0 {
            return Err(VfsError::InvalidInput);
        }
        if let Some(state) = self.state_mut(handle) {
            state.offset = new_off;
        }
        Ok(new_off as u64)
    }

    /// Return [`FileStat`] for the node associated with this handle.
    pub fn stat(&self, handle: DriverHandle, fs: &InMemoryMockFs) -> VfsResult<FileStat> {
        #[cfg(test)]
        self.stat_count.set(self.stat_count.get() + 1);

        let state = self.state(handle).ok_or(VfsError::BadHandle)?;
        let mut stat = fs.stat_node(state.node_id)?;
        #[cfg(test)]
        if self.corrupt_next_stat_reserved.get() {
            self.corrupt_next_stat_reserved.set(false);
            stat.reserved = 1;
        }
        Ok(stat)
    }

    /// Read the next directory entry.
    ///
    /// The `offset` field of the handle tracks the current directory index.
    /// Returns `Ok(None)` at EOF.
    /// Fails with `NotDirectory` if the handle is not a directory.
    pub fn readdir(
        &mut self,
        handle: DriverHandle,
        fs: &InMemoryMockFs,
    ) -> VfsResult<Option<VfsDirEntry>> {
        #[cfg(test)]
        self.readdir_count.set(self.readdir_count.get() + 1);
        let state = self.state(handle).ok_or(VfsError::BadHandle)?;
        if state.kind != HandleKind::Directory {
            return Err(VfsError::NotDirectory);
        }
        let node_id = state.node_id;
        let index = state.offset as u32;
        let mut entry = fs.read_dir_entry(node_id, index)?;
        #[cfg(test)]
        if self.corrupt_next_readdir_reserved.get() {
            self.corrupt_next_readdir_reserved.set(false);
            if let Some(e) = entry.as_mut() {
                e.reserved = 1;
            }
        }
        if entry.is_some() {
            if let Some(s) = self.state_mut(handle) {
                s.offset = (index as i64).wrapping_add(1);
            }
        }
        Ok(entry)
    }

    /// Duplicate an existing driver handle for delegation.
    ///
    /// Creates a new [`DriverHandle`] pointing to the same node,
    /// incrementing `open_count`. The new handle starts at the same
    /// offset as the source then tracks independently.
    /// No path lookup, DAC re-evaluation, or truncation is performed.
    pub fn duplicate_handle(
        &mut self,
        source: DriverHandle,
        fs: &mut InMemoryMockFs,
        granted_rights: VfsRights,
    ) -> VfsResult<DriverHandle> {
        // Test-only: increment counter and honour fail injection before creating
        // anything new. The counter fires even if the injection causes a return.
        #[cfg(test)]
        {
            self.duplicate_count.set(self.duplicate_count.get() + 1);
            if self.fail_next_duplicate.get() {
                self.fail_next_duplicate.set(false);
                return Err(VfsError::InternalError);
            }
        }
        // Copy state before mutating self to avoid borrow conflict.
        let (s_node_id, s_offset, s_flags, s_mode, s_kind) = {
            let state = self.state(source).ok_or(VfsError::BadHandle)?;
            (
                state.node_id,
                state.offset,
                state.flags,
                state.mode,
                state.kind,
            )
        };
        if self.next_handle == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .handles
            .iter()
            .position(|h| h.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_handle_after = self
            .next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        let handle = DriverHandle::new(self.next_handle);
        fs.open_node(s_node_id)?;
        self.next_handle = next_handle_after;
        self.handles[idx] = Some(DriverHandleState {
            handle,
            offset: s_offset,
            flags: s_flags,
            mode: s_mode,
            node_id: s_node_id,
            kind: s_kind,
            granted_rights,
        });
        Ok(handle)
    }

    /// Create a new file explicitly (like open with exclusive create).
    ///
    /// Returns a [`DriverHandle`] to the newly created file.
    /// Handle admission (free slot, counter with room to advance)
    /// is verified before the file is created, mirroring [`Self::open`],
    /// so a refused create leaves no phantom file in the fs view.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &mut self,
        path: &NormalizedPath,
        flags: OpenFlags,
        mode: FileMode,
        fs: &mut InMemoryMockFs,
        owner: PrincipalId,
        group: GroupId,
        granted_rights: VfsRights,
    ) -> VfsResult<DriverHandle> {
        // Admission before mutation, mirroring open: a failed
        // create must never leave a phantom file in the fs view.
        if self.next_handle == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .handles
            .iter()
            .position(|h| h.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_handle_after = self
            .next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        let snap = self.flush_snapshot(fs);
        let node_id = fs.create_file(path, mode, b"", owner, group)?;
        let handle = DriverHandle::new(self.next_handle);
        self.next_handle = next_handle_after;
        self.handles[idx] = Some(DriverHandleState {
            handle,
            offset: 0,
            flags,
            mode,
            node_id,
            kind: HandleKind::File,
            granted_rights,
        });
        self.flush_or_rollback(fs, snap)?;
        Ok(handle)
    }

    /// Create a new directory.
    pub fn mkdir(
        &mut self,
        path: &NormalizedPath,
        mode: FileMode,
        fs: &mut InMemoryMockFs,
        owner: PrincipalId,
        group: GroupId,
    ) -> VfsResult<()> {
        let snap = self.flush_snapshot(fs);
        fs.create_dir(path, mode, owner, group)?;
        self.flush_or_rollback(fs, snap)
    }

    /// Unlink (remove) a file.
    pub fn unlink(&mut self, path: &NormalizedPath, fs: &mut InMemoryMockFs) -> VfsResult<()> {
        let snap = self.flush_snapshot(fs);
        fs.unlink(path)?;
        self.flush_or_rollback(fs, snap)
    }

    /// Remove an empty directory.
    pub fn rmdir(&mut self, path: &NormalizedPath, fs: &mut InMemoryMockFs) -> VfsResult<()> {
        let snap = self.flush_snapshot(fs);
        fs.rmdir(path)?;
        self.flush_or_rollback(fs, snap)
    }

    /// Rename (move) a file or directory within the same filesystem.
    pub fn rename(
        &mut self,
        old_path: &NormalizedPath,
        new_path: &NormalizedPath,
        fs: &mut InMemoryMockFs,
    ) -> VfsResult<()> {
        let snap = self.flush_snapshot(fs);
        fs.rename(old_path, new_path)?;
        self.flush_or_rollback(fs, snap)
    }

    // -- internal helpers ---------------------------------------------------

    fn slot_idx(&self, handle: DriverHandle) -> Option<usize> {
        if !handle.is_valid() {
            return None;
        }
        // Linear search through the handles array — handles are not
        // guaranteed to map 1:1 to array indices after a close.
        self.handles
            .iter()
            .position(|h| h.as_ref().is_some_and(|s| s.handle == handle))
    }

    fn state_mut(&mut self, handle: DriverHandle) -> Option<&mut DriverHandleState> {
        let idx = self.slot_idx(handle)?;
        self.handles[idx].as_mut()
    }

    fn state(&self, handle: DriverHandle) -> Option<&DriverHandleState> {
        let idx = self.slot_idx(handle)?;
        self.handles[idx].as_ref()
    }
}

// ===========================================================================
// DriverRegistry
// ===========================================================================

/// Fixed-size registry mapping [`FsDriverId`] to [`MockFsDriver`].
///
/// Each registered driver is paired with an index into the [`FsPool`]
/// (owned by [`VfsServer`]).
#[derive(Clone)]
pub struct DriverRegistry {
    drivers: [Option<(FsDriverId, MockFsDriver)>; VFS_MAX_DRIVERS],
    fs_indices: [Option<usize>; VFS_MAX_DRIVERS],
}

impl fmt::Debug for DriverRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DriverRegistry")
            .field("registered", &self.len())
            .finish()
    }
}

impl Default for DriverRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DriverRegistry {
    /// Create an empty registry.
    pub const fn new() -> Self {
        const NONE: Option<(FsDriverId, MockFsDriver)> = None;
        const NONE_IDX: Option<usize> = None;
        Self {
            drivers: [NONE; VFS_MAX_DRIVERS],
            fs_indices: [NONE_IDX; VFS_MAX_DRIVERS],
        }
    }

    /// Heap-construct in place (wave47): see
    /// `NamespaceTable::new_boxed` for why `Box::new(Self::new())`
    /// is not stack-safe for these tables.
    pub fn new_boxed() -> alloc::boxed::Box<Self> {
        let mut boxed = alloc::boxed::Box::<Self>::new_uninit();
        let ptr = boxed.as_mut_ptr();
        // SAFETY: every field is written exactly once below before
        // assume_init; no field is read or dropped while uninit.
        unsafe {
            for i in 0..VFS_MAX_DRIVERS {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).drivers[i]), None);
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).fs_indices[i]), None);
            }
            boxed.assume_init()
        }
    }

    /// Return the number of registered drivers.
    pub fn len(&self) -> usize {
        self.drivers.iter().filter(|d| d.is_some()).count()
    }

    /// Return `true` if no drivers are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Register a new driver and allocate a filesystem from `pool`.
    ///
    /// # Errors
    ///
    /// - `AlreadyExists` if the driver id is already registered.
    /// - `TooManyDrivers` if the registry is full.
    /// - Propagates errors from [`FsPool::allocate`].
    pub fn register_mock_driver(
        &mut self,
        driver_id: FsDriverId,
        driver: MockFsDriver,
        pool: &mut FsPool,
    ) -> VfsResult<()> {
        if self.find_slot(driver_id).is_some() {
            return Err(VfsError::AlreadyExists);
        }
        let idx = self
            .drivers
            .iter()
            .position(|d| d.is_none())
            .ok_or(VfsError::TooManyDrivers)?;
        // Allocate a filesystem from the pool.
        pool.allocate(idx)?;
        self.drivers[idx] = Some((driver_id, driver));
        self.fs_indices[idx] = Some(idx);
        Ok(())
    }

    /// Unregister a driver and release its filesystem from `pool`.
    pub fn unregister_driver(&mut self, driver_id: FsDriverId, pool: &mut FsPool) -> VfsResult<()> {
        let idx = self.find_slot(driver_id).ok_or(VfsError::DriverNotFound)?;
        self.drivers[idx] = None;
        self.fs_indices[idx] = None;
        pool.release(idx);
        Ok(())
    }

    /// Borrow a driver by id.
    pub fn get_driver(&self, driver_id: FsDriverId) -> VfsResult<&MockFsDriver> {
        self.drivers
            .iter()
            .find_map(|d| {
                d.as_ref()
                    .and_then(|(id, drv)| (*id == driver_id).then_some(drv))
            })
            .ok_or(VfsError::DriverNotFound)
    }

    /// Mutably borrow a driver by id.
    pub fn get_driver_mut(&mut self, driver_id: FsDriverId) -> VfsResult<&mut MockFsDriver> {
        self.drivers
            .iter_mut()
            .find_map(|d| {
                d.as_mut()
                    .and_then(|(id, drv)| (*id == driver_id).then_some(drv))
            })
            .ok_or(VfsError::DriverNotFound)
    }

    /// Borrow both a driver and its filesystem by driver id.
    pub fn get_driver_and_fs<'a, 'b>(
        &'a self,
        driver_id: FsDriverId,
        pool: &'b FsPool,
    ) -> VfsResult<(&'a MockFsDriver, &'b InMemoryMockFs)> {
        let idx = self.find_slot(driver_id).ok_or(VfsError::DriverNotFound)?;
        let driver = self.drivers[idx]
            .as_ref()
            .map(|(_, d)| d)
            .ok_or(VfsError::DriverNotFound)?;
        let fs_idx = self.fs_indices[idx].ok_or(VfsError::DriverNotFound)?;
        let fs = pool.get(fs_idx)?;
        Ok((driver, fs))
    }

    /// Mutably borrow both a driver and its filesystem by driver id.
    ///
    /// # Safety / Invariants
    ///
    /// This function is safe because:
    /// - `self` and `pool` are separate, independently borrowed values.
    ///   Rust's borrow checker can prove that `&mut self.drivers[idx]`
    ///   and `&mut pool.fses[fs_idx]` do not alias.
    /// - The indices have been validated above.
    /// - No assumptions about pointer width, endianness, or memory layout.
    pub fn get_driver_mut_and_fs_mut<'a, 'b>(
        &'a mut self,
        driver_id: FsDriverId,
        pool: &'b mut FsPool,
    ) -> VfsResult<(&'a mut MockFsDriver, &'b mut InMemoryMockFs)> {
        let idx = self.find_slot(driver_id).ok_or(VfsError::DriverNotFound)?;
        let fs_idx = self.fs_indices[idx].ok_or(VfsError::DriverNotFound)?;
        let driver = self.drivers[idx]
            .as_mut()
            .map(|(_, d)| d)
            .ok_or(VfsError::DriverNotFound)?;
        let fs = pool.get_mut(fs_idx)?;
        Ok((driver, fs))
    }

    /// Borrow a driver by id (immutable) and its filesystem (mutable).
    pub fn get_driver_and_fs_mut<'a, 'b>(
        &'a self,
        driver_id: FsDriverId,
        pool: &'b mut FsPool,
    ) -> VfsResult<(&'a MockFsDriver, &'b mut InMemoryMockFs)> {
        let idx = self.find_slot(driver_id).ok_or(VfsError::DriverNotFound)?;
        let fs_idx = self.fs_indices[idx].ok_or(VfsError::DriverNotFound)?;
        let driver = self.drivers[idx]
            .as_ref()
            .map(|(_, d)| d)
            .ok_or(VfsError::DriverNotFound)?;
        let fs = pool.get_mut(fs_idx)?;
        Ok((driver, fs))
    }

    fn find_slot(&self, driver_id: FsDriverId) -> Option<usize> {
        self.drivers
            .iter()
            .position(|d| d.as_ref().is_some_and(|(id, _)| *id == driver_id))
    }
}

// ===========================================================================
// OpenFileEntry + OpenFileTable
// ===========================================================================

/// Report returned by [`VfsServer::cleanup_process`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanupReport {
    pub closed_handles: u16,
    pub revoked_delegations: u16,
    pub removed_delegations: u16,
    pub cancelled_deliveries: u16,
    pub failed_delivery_cancellations: u16,
    pub namespace_unbound: bool,
    pub security_unbound: bool,
}

impl CleanupReport {
    pub const fn new() -> Self {
        Self {
            closed_handles: 0,
            revoked_delegations: 0,
            removed_delegations: 0,
            cancelled_deliveries: 0,
            failed_delivery_cancellations: 0,
            namespace_unbound: false,
            security_unbound: false,
        }
    }
}

impl Default for CleanupReport {
    fn default() -> Self {
        Self::new()
    }
}

// ===========================================================================
// Delegation types
// ===========================================================================

/// The state of a delegation record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelegationState {
    Active = 1,
    Revoked = 2,
}

/// A delegation record that tracks handle cloning between two processes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelegationRecord {
    pub delegation_id: DelegationId,
    pub source_pid: ProcessId,
    pub source_handle: VfsHandle,
    pub source_context_id: SecurityContextId,
    pub source_context_epoch: SecurityEpoch,
    pub target_pid: ProcessId,
    pub target_handle: VfsHandle,
    pub granted_rights: VfsRights,
    pub state: DelegationState,
}

/// Fixed-size table of delegation records.
///
/// IDs are monotonic and never wrap. Slots (internal) can be reused,
/// but a stale `DelegationId` never resolves to a different record.
/// Capacity is `VFS_MAX_DELEGATIONS` (128).
#[derive(Debug, Clone)]
pub struct DelegationTable {
    records: [Option<DelegationRecord>; VFS_MAX_DELEGATIONS],
    next_id: u64,
}

impl Default for DelegationTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct PreparedDelegationAllocation {
    idx: usize,
    delegation_id: DelegationId,
    next_id_after: u64,
}

#[derive(Debug)]
struct PreparedDelegationRemoval {
    idx: usize,
    record: DelegationRecord,
}

impl DelegationTable {
    fn prepare_exact_removal(
        &self,
        delegation_id: DelegationId,
    ) -> crate::error::VfsResult<PreparedDelegationRemoval> {
        let (idx, record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|r| r.delegation_id == delegation_id)
                    .map(|r| (i, *r))
            })
            .ok_or(crate::error::VfsError::InternalError)?;
        Ok(PreparedDelegationRemoval { idx, record })
    }

    fn commit_prepared_delivery_removal(
        &mut self,
        prepared: PreparedDelegationRemoval,
    ) -> DelegationRecord {
        debug_assert!(
            self.records[prepared.idx].map(|r| r.delegation_id)
                == Some(prepared.record.delegation_id)
        );
        self.records[prepared.idx] = None;
        prepared.record
    }
}

impl DelegationTable {
    pub const fn new() -> Self {
        const NONE: Option<DelegationRecord> = None;
        Self {
            records: [NONE; VFS_MAX_DELEGATIONS],
            next_id: 1,
        }
    }

    /// Heap-construct in place (wave47): see
    /// `NamespaceTable::new_boxed`.
    pub fn new_boxed() -> alloc::boxed::Box<Self> {
        let mut boxed = alloc::boxed::Box::<Self>::new_uninit();
        let ptr = boxed.as_mut_ptr();
        // SAFETY: every field is written exactly once below before
        // assume_init; no field is read or dropped while uninit.
        unsafe {
            for i in 0..VFS_MAX_DELEGATIONS {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).records[i]), None);
            }
            core::ptr::write(core::ptr::addr_of_mut!((*ptr).next_id), 1);
            boxed.assume_init()
        }
    }

    fn prepare_allocation(&self) -> VfsResult<PreparedDelegationAllocation> {
        if self.next_id == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .records
            .iter()
            .position(|r| r.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_id_after = self.next_id.checked_add(1).ok_or(VfsError::InternalError)?;
        Ok(PreparedDelegationAllocation {
            idx,
            delegation_id: DelegationId::new(self.next_id),
            next_id_after,
        })
    }

    fn commit_prepared_allocation(
        &mut self,
        prepared: PreparedDelegationAllocation,
        record: DelegationRecord,
    ) {
        debug_assert!(self.records[prepared.idx].is_none());
        debug_assert_eq!(record.delegation_id, prepared.delegation_id);

        self.records[prepared.idx] = Some(record);
        self.next_id = prepared.next_id_after;
    }

    pub fn allocate(&mut self, record: DelegationRecord) -> VfsResult<DelegationId> {
        let idx = self
            .records
            .iter()
            .position(|r| r.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let id = DelegationId::new(self.next_id);
        let next = self.next_id.checked_add(1).ok_or(VfsError::InternalError)?;
        self.next_id = next;
        self.records[idx] = Some(DelegationRecord {
            delegation_id: id,
            ..record
        });
        Ok(id)
    }

    pub fn resolve(&self, id: DelegationId) -> VfsResult<&DelegationRecord> {
        self.records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .and_then(|r| (r.delegation_id == id).then_some(r))
            })
            .ok_or(VfsError::NotFound)
    }

    pub fn resolve_mut(&mut self, id: DelegationId) -> VfsResult<&mut DelegationRecord> {
        let idx = self
            .records
            .iter()
            .position(|r| r.as_ref().is_some_and(|r| r.delegation_id == id))
            .ok_or(VfsError::NotFound)?;
        self.records[idx].as_mut().ok_or(VfsError::NotFound)
    }

    pub fn revoke(&mut self, id: DelegationId) -> VfsResult<()> {
        let rec = self.resolve_mut(id)?;
        rec.state = DelegationState::Revoked;
        Ok(())
    }

    pub fn remove(&mut self, id: DelegationId) -> VfsResult<DelegationRecord> {
        let idx = self
            .records
            .iter()
            .position(|r| r.as_ref().is_some_and(|r| r.delegation_id == id))
            .ok_or(VfsError::NotFound)?;
        self.records[idx].take().ok_or(VfsError::NotFound)
    }

    pub fn len(&self) -> usize {
        self.records.iter().filter(|r| r.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_full(&self) -> bool {
        self.records.iter().all(|r| r.is_some())
    }

    /// Force `next_id` for testing delegation-ID overflow scenarios.
    #[cfg(test)]
    pub(crate) fn set_next_id(&mut self, id: u64) {
        self.next_id = id;
    }

    pub fn collect_by_source_pid(&self, pid: ProcessId, out: &mut [DelegationId]) -> usize {
        let mut count = 0;
        for rec in self.records.iter().flatten() {
            if rec.source_pid == pid && count < out.len() {
                out[count] = rec.delegation_id;
                count += 1;
            }
        }
        count
    }

    pub fn collect_by_target_pid(&self, pid: ProcessId, out: &mut [DelegationId]) -> usize {
        let mut count = 0;
        for rec in self.records.iter().flatten() {
            if rec.target_pid == pid && count < out.len() {
                out[count] = rec.delegation_id;
                count += 1;
            }
        }
        count
    }

    pub fn collect_by_source_context(
        &self,
        ctx_id: SecurityContextId,
        out: &mut [DelegationId],
    ) -> usize {
        let mut count = 0;
        for rec in self.records.iter().flatten() {
            if rec.source_context_id == ctx_id && count < out.len() {
                out[count] = rec.delegation_id;
                count += 1;
            }
        }
        count
    }

    pub fn has_context_reference(&self, ctx_id: SecurityContextId) -> bool {
        self.records
            .iter()
            .flatten()
            .any(|r| r.source_context_id == ctx_id)
    }
}

/// Server-side info returned by [`VfsServer::delegate_handle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelegatedHandleInfo {
    pub delegation_id: DelegationId,
    pub handle: VfsHandle,
    pub granted_rights: VfsRights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandleActivationState {
    Active,
    PendingDelivery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaimedHandleInfo {
    pub delivery_id: crate::security::HandleDeliveryId,
    pub handle: VfsHandle,
    pub flags: OpenFlags,
    pub mode: FileMode,
    pub granted_rights: VfsRights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandleMoveObservation {
    Pending,
    Claimed,
    Cancelled,
}

/// A server-side open file record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenFileEntry {
    /// Server-global VFS handle identifying this open file.
    pub handle: VfsHandle,
    activation_state: HandleActivationState,
    delivery_id: Option<crate::security::HandleDeliveryId>,
    /// The driver that owns the file.
    pub driver_id: FsDriverId,
    /// The driver-local handle.
    pub driver_handle: DriverHandle,
    /// Flags used when opening.
    pub flags: OpenFlags,
    /// Mode used when opening.
    pub mode: FileMode,
    /// Process that opened this entry.
    pub pid: ProcessId,
    /// Rights granted at open time.
    pub granted_rights: VfsRights,
    /// Security context under which the handle was opened.
    pub security_context_id: SecurityContextId,
    /// Epoch of the security context at open time.
    pub security_epoch: SecurityEpoch,
    /// If this handle was created via delegation, the delegation record ID.
    pub delegation_id: Option<DelegationId>,
}

/// Fixed-size table mapping [`VfsHandle`] → [`OpenFileEntry`].
#[derive(Clone)]
pub struct OpenFileTable {
    entries: [Option<OpenFileEntry>; VFS_MAX_OPEN_FILES],
    next_handle: u64,
}

impl fmt::Debug for OpenFileTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenFileTable")
            .field("open_count", &self.open_count())
            .finish()
    }
}

impl Default for OpenFileTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct PreparedOftAllocation {
    idx: usize,
    handle: VfsHandle,
    next_handle_after: u64,
}

#[derive(Debug)]
struct PreparedOftActivation {
    idx: usize,
    entry: OpenFileEntry,
}

#[derive(Debug)]
struct PreparedOftRemoval {
    idx: usize,
    entry: OpenFileEntry,
}

impl OpenFileTable {
    fn prepare_pending_delivery_removal(
        &self,
        target_handle: crate::types::VfsHandle,
        target_pid: crate::types::ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> crate::error::VfsResult<PreparedOftRemoval> {
        let (idx, entry) = self
            .entries
            .iter()
            .enumerate()
            .find_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|e| e.handle == target_handle)
                    .map(|e| (i, *e))
            })
            .ok_or(crate::error::VfsError::InternalError)?;

        if entry.pid != target_pid
            || entry.activation_state != HandleActivationState::PendingDelivery
            || entry.delivery_id != Some(delivery_id)
            || entry.delegation_id.is_none()
        {
            return Err(crate::error::VfsError::InternalError);
        }

        Ok(PreparedOftRemoval { idx, entry })
    }

    fn commit_prepared_removal(&mut self, prepared: PreparedOftRemoval) -> OpenFileEntry {
        debug_assert_eq!(
            self.entries[prepared.idx].map(|entry| entry.handle),
            Some(prepared.entry.handle),
        );

        self.entries[prepared.idx] = None;

        prepared.entry
    }

    fn prepare_move_pending_delivery_removal(
        &self,
        target_handle: VfsHandle,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<PreparedOftRemoval> {
        let (idx, entry) = self
            .entries
            .iter()
            .enumerate()
            .find_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|e| e.handle == target_handle)
                    .map(|e| (i, *e))
            })
            .ok_or(VfsError::InternalError)?;

        if entry.pid != target_pid
            || entry.activation_state != HandleActivationState::PendingDelivery
            || entry.delivery_id != Some(delivery_id)
        {
            return Err(VfsError::InternalError);
        }

        Ok(PreparedOftRemoval { idx, entry })
    }

    fn prepare_active_move_source_removal(
        &self,
        source_handle: VfsHandle,
        source_pid: ProcessId,
    ) -> VfsResult<PreparedOftRemoval> {
        let (idx, entry) = self
            .entries
            .iter()
            .enumerate()
            .find_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|e| e.handle == source_handle)
                    .map(|e| (i, *e))
            })
            .ok_or(VfsError::InternalError)?;

        if entry.pid != source_pid
            || entry.activation_state != HandleActivationState::Active
            || entry.delivery_id.is_some()
            || entry.delegation_id.is_some()
        {
            return Err(VfsError::InternalError);
        }

        Ok(PreparedOftRemoval { idx, entry })
    }

    fn prepare_active_move_source_validation(
        &self,
        source_handle: VfsHandle,
        source_pid: ProcessId,
    ) -> VfsResult<OpenFileEntry> {
        let entry = self
            .get(source_handle)
            .copied()
            .ok_or(VfsError::InternalError)?;

        if entry.pid != source_pid
            || entry.activation_state != HandleActivationState::Active
            || entry.delivery_id.is_some()
            || entry.delegation_id.is_some()
        {
            return Err(VfsError::InternalError);
        }

        Ok(entry)
    }
}

impl OpenFileTable {
    /// Create an empty table.
    pub const fn new() -> Self {
        const NONE: Option<OpenFileEntry> = None;
        Self {
            entries: [NONE; VFS_MAX_OPEN_FILES],
            next_handle: 1,
        }
    }

    /// Heap-construct in place (wave47): see
    /// `NamespaceTable::new_boxed`.
    pub fn new_boxed() -> alloc::boxed::Box<Self> {
        let mut boxed = alloc::boxed::Box::<Self>::new_uninit();
        let ptr = boxed.as_mut_ptr();
        // SAFETY: every field is written exactly once below before
        // assume_init; no field is read or dropped while uninit.
        unsafe {
            for i in 0..VFS_MAX_OPEN_FILES {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).entries[i]), None);
            }
            core::ptr::write(core::ptr::addr_of_mut!((*ptr).next_handle), 1);
            boxed.assume_init()
        }
    }

    fn prepare_delivery_activation(
        &self,
        target_handle: VfsHandle,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<PreparedOftActivation> {
        let (idx, entry) = self
            .entries
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                Some(entry) if entry.handle == target_handle => Some((idx, *entry)),
                _ => None,
            })
            .ok_or(VfsError::InternalError)?;

        if entry.pid != target_pid {
            return Err(VfsError::InternalError);
        }
        if entry.activation_state != HandleActivationState::PendingDelivery {
            return Err(VfsError::InternalError);
        }
        if entry.delivery_id != Some(delivery_id) {
            return Err(VfsError::InternalError);
        }

        Ok(PreparedOftActivation { idx, entry })
    }

    fn commit_prepared_activation(&mut self, prepared: PreparedOftActivation) -> OpenFileEntry {
        debug_assert_eq!(
            self.entries[prepared.idx].map(|e| e.handle),
            Some(prepared.entry.handle)
        );

        let mut entry = prepared.entry;
        entry.activation_state = HandleActivationState::Active;
        entry.delivery_id = None;

        self.entries[prepared.idx] = Some(entry);
        entry
    }

    /// Return the number of open entries.
    pub fn open_count(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    /// Return `true` if no entries are open.
    pub fn is_empty(&self) -> bool {
        self.open_count() == 0
    }

    /// Override `next_handle` for testing ID-overflow rollback scenarios.
    #[cfg(test)]
    pub(crate) fn set_next_handle(&mut self, handle: u64) {
        self.next_handle = handle;
    }

    /// Admission pre-check for a future allocate: a free slot must
    /// exist and the handle counter must be usable (nonzero, with
    /// room to advance). Mirrors the driver admission checks in
    /// MockFsDriver open and create, and the error ordering of
    /// allocate itself (slot first), so handlers can refuse before
    /// any driver mutation with the same typed errors allocate
    /// would return afterwards. A zero counter refuses
    /// InternalError here, matching driver admission, instead of
    /// producing an invalid handle after the driver call.
    fn check_admission(&self) -> VfsResult<()> {
        if self.entries.iter().all(|e| e.is_some()) {
            return Err(VfsError::TooManyOpenFilesGlobal);
        }
        if self.next_handle == 0 {
            return Err(VfsError::InternalError);
        }
        self.next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        Ok(())
    }

    fn prepare_allocation(&self) -> VfsResult<PreparedOftAllocation> {
        if self.next_handle == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .entries
            .iter()
            .position(|e| e.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_handle_after = self
            .next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        Ok(PreparedOftAllocation {
            idx,
            handle: VfsHandle::new(self.next_handle),
            next_handle_after,
        })
    }

    fn commit_prepared_allocation(
        &mut self,
        prepared: PreparedOftAllocation,
        entry: OpenFileEntry,
    ) {
        debug_assert!(self.entries[prepared.idx].is_none());
        debug_assert_eq!(entry.handle, prepared.handle);

        self.entries[prepared.idx] = Some(entry);
        self.next_handle = prepared.next_handle_after;
    }

    /// Allocate a new entry, returning a [`VfsHandle`].
    ///
    /// # Errors
    ///
    /// - `TooManyOpenFilesGlobal` if the table is full.
    #[allow(clippy::too_many_arguments)]
    pub fn allocate(
        &mut self,
        pid: ProcessId,
        driver_id: FsDriverId,
        driver_handle: DriverHandle,
        flags: OpenFlags,
        mode: FileMode,
        granted_rights: VfsRights,
        security_context_id: SecurityContextId,
        security_epoch: SecurityEpoch,
        delegation_id: Option<DelegationId>,
    ) -> VfsResult<VfsHandle> {
        let idx = self
            .entries
            .iter()
            .position(|e| e.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let handle = VfsHandle::new(self.next_handle);
        self.next_handle = self
            .next_handle
            .checked_add(1)
            .ok_or(VfsError::InternalError)?;
        self.entries[idx] = Some(OpenFileEntry {
            handle,
            activation_state: HandleActivationState::Active,
            delivery_id: None,
            driver_id,
            driver_handle,
            flags,
            mode,
            pid,
            granted_rights,
            security_context_id,
            security_epoch,
            delegation_id,
        });
        Ok(handle)
    }

    /// Look up an entry by handle.
    pub fn get(&self, handle: VfsHandle) -> Option<&OpenFileEntry> {
        if !handle.is_valid() {
            return None;
        }
        self.entries.iter().find_map(|e| {
            e.as_ref()
                .and_then(|entry| (entry.handle == handle).then_some(entry))
        })
    }

    /// Mutably look up an entry by handle.
    pub fn get_mut(&mut self, handle: VfsHandle) -> Option<&mut OpenFileEntry> {
        if !handle.is_valid() {
            return None;
        }
        self.entries.iter_mut().find_map(|e| {
            e.as_mut()
                .and_then(|entry| (entry.handle == handle).then_some(entry))
        })
    }

    /// Close (remove) an entry by handle.
    ///
    /// # Errors
    ///
    /// - `BadHandle` if the handle is not open.
    pub fn close(&mut self, handle: VfsHandle) -> VfsResult<OpenFileEntry> {
        let idx = self
            .entries
            .iter()
            .position(|e| e.as_ref().is_some_and(|entry| entry.handle == handle))
            .ok_or(VfsError::BadHandle)?;
        self.entries[idx].take().ok_or(VfsError::BadHandle)
    }

    /// Collect all handles belonging to `pid` into `out`, returning the count.
    ///
    /// This is used by [`VfsServer::cleanup_process`] to enumerate handles
    /// without borrowing the table.
    fn collect_active_handles_by_pid(&self, pid: ProcessId, out: &mut [VfsHandle]) -> usize {
        let mut count = 0;
        for entry in self.entries.iter().flatten() {
            if entry.pid == pid
                && entry.activation_state == HandleActivationState::Active
                && count < out.len()
            {
                out[count] = entry.handle;
                count += 1;
            }
        }
        count
    }

    pub fn collect_handles_by_pid(&self, pid: ProcessId, out: &mut [VfsHandle]) -> usize {
        let mut count = 0;
        for entry in self.entries.iter().flatten() {
            if entry.pid == pid && count < out.len() {
                out[count] = entry.handle;
                count += 1;
            }
        }
        count
    }

    /// Return `true` if any open handle references the given security context.
    pub fn has_any_handle_for_context(&self, context_id: SecurityContextId) -> bool {
        self.entries
            .iter()
            .flatten()
            .any(|e| e.security_context_id == context_id)
    }
}

// ===========================================================================
// Delivery types
// ===========================================================================

#[derive(Clone)]
pub struct HandleDeliveryTable {
    records:
        [Option<crate::security::HandleDeliveryRecord>; crate::security::VFS_MAX_HANDLE_DELIVERIES],
    next_id: u64,
}

impl Default for HandleDeliveryTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct PreparedDeliveryAllocation {
    idx: usize,
    delivery_id: crate::security::HandleDeliveryId,
    next_id_after: u64,
}

#[derive(Debug)]
struct PreparedDeliveryClaim {
    idx: usize,
    record: crate::security::HandleDeliveryRecord,
}

#[derive(Debug)]
struct PreparedDeliveryCancellation {
    idx: usize,
    record: crate::security::HandleDeliveryRecord,
}

impl HandleDeliveryTable {
    fn prepare_copy_cancellation(
        &self,
        delivery_id: crate::security::HandleDeliveryId,
        source_pid: crate::types::ProcessId,
    ) -> crate::error::VfsResult<PreparedDeliveryCancellation> {
        let (idx, record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                Some(record) if record.delivery_id == delivery_id => Some((idx, *record)),
                _ => None,
            })
            .ok_or(crate::error::VfsError::NotFound)?;

        if record.source_pid != source_pid {
            return Err(crate::error::VfsError::NotFound);
        }
        if record.state != crate::security::HandleDeliveryState::Pending {
            return Err(crate::error::VfsError::NotFound);
        }
        if record.mode != crate::security::HandleDeliveryMode::Copy {
            return Err(crate::error::VfsError::Unsupported);
        }

        Ok(PreparedDeliveryCancellation { idx, record })
    }

    fn prepare_move_cancellation(
        &self,
        delivery_id: crate::security::HandleDeliveryId,
        source_pid: ProcessId,
    ) -> VfsResult<PreparedDeliveryCancellation> {
        let (idx, record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                Some(record) if record.delivery_id == delivery_id => Some((idx, *record)),
                _ => None,
            })
            .ok_or(VfsError::NotFound)?;

        if record.source_pid != source_pid {
            return Err(VfsError::NotFound);
        }
        if record.state != crate::security::HandleDeliveryState::Pending {
            return Err(VfsError::NotFound);
        }
        if record.mode != crate::security::HandleDeliveryMode::Move {
            return Err(VfsError::Unsupported);
        }

        Ok(PreparedDeliveryCancellation { idx, record })
    }

    fn commit_prepared_cancellation(
        &mut self,
        prepared: PreparedDeliveryCancellation,
    ) -> crate::security::HandleDeliveryRecord {
        debug_assert!(
            self.records[prepared.idx].map(|record| record.delivery_id)
                == Some(prepared.record.delivery_id)
        );

        self.records[prepared.idx] = None;

        crate::security::HandleDeliveryRecord {
            state: crate::security::HandleDeliveryState::Cancelled,
            ..prepared.record
        }
    }

    fn commit_move_cancelled(
        &mut self,
        prepared: PreparedDeliveryCancellation,
    ) -> crate::security::HandleDeliveryRecord {
        debug_assert_eq!(
            self.records[prepared.idx].map(|record| record.delivery_id),
            Some(prepared.record.delivery_id),
        );
        let terminal = crate::security::HandleDeliveryRecord {
            state: crate::security::HandleDeliveryState::Cancelled,
            source_terminal_acknowledged: false,
            target_claim_acknowledged: true,
            ..prepared.record
        };
        self.records[prepared.idx] = Some(terminal);
        terminal
    }
}

impl HandleDeliveryTable {
    pub const fn new() -> Self {
        const NONE: Option<crate::security::HandleDeliveryRecord> = None;
        Self {
            records: [NONE; crate::security::VFS_MAX_HANDLE_DELIVERIES],
            next_id: 1,
        }
    }

    /// Heap-construct in place (wave47): see
    /// `NamespaceTable::new_boxed`.
    pub fn new_boxed() -> alloc::boxed::Box<Self> {
        let mut boxed = alloc::boxed::Box::<Self>::new_uninit();
        let ptr = boxed.as_mut_ptr();
        // SAFETY: every field is written exactly once below before
        // assume_init; no field is read or dropped while uninit.
        unsafe {
            for i in 0..crate::security::VFS_MAX_HANDLE_DELIVERIES {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).records[i]), None);
            }
            core::ptr::write(core::ptr::addr_of_mut!((*ptr).next_id), 1);
            boxed.assume_init()
        }
    }

    fn prepare_allocation(&self) -> VfsResult<PreparedDeliveryAllocation> {
        if self.next_id == 0 {
            return Err(VfsError::InternalError);
        }
        let idx = self
            .records
            .iter()
            .position(|r| r.is_none())
            .ok_or(VfsError::TooManyOpenFilesGlobal)?;
        let next_id_after = self.next_id.checked_add(1).ok_or(VfsError::InternalError)?;
        Ok(PreparedDeliveryAllocation {
            idx,
            delivery_id: crate::security::HandleDeliveryId::new(self.next_id),
            next_id_after,
        })
    }

    fn collect_pending_by_process(
        &self,
        pid: ProcessId,
        delivery_ids: &mut [crate::security::HandleDeliveryId],
        source_pids: &mut [ProcessId],
    ) -> usize {
        let capacity = core::cmp::min(delivery_ids.len(), source_pids.len());
        let mut count = 0;
        for record in self.records.iter().flatten() {
            if record.state == crate::security::HandleDeliveryState::Pending
                && (record.source_pid == pid || record.target_pid == pid)
                && count < capacity
            {
                delivery_ids[count] = record.delivery_id;
                source_pids[count] = record.source_pid;
                count += 1;
            }
        }
        count
    }

    fn commit_prepared_allocation(
        &mut self,
        prepared: PreparedDeliveryAllocation,
        record: crate::security::HandleDeliveryRecord,
    ) {
        debug_assert!(self.records[prepared.idx].is_none());
        debug_assert_eq!(record.delivery_id, prepared.delivery_id);

        self.records[prepared.idx] = Some(record);
        self.next_id = prepared.next_id_after;
    }

    fn prepare_copy_claim(
        &self,
        delivery_id: crate::security::HandleDeliveryId,
        target_pid: ProcessId,
    ) -> VfsResult<PreparedDeliveryClaim> {
        let (idx, record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                Some(record) if record.delivery_id == delivery_id => Some((idx, *record)),
                _ => None,
            })
            .ok_or(VfsError::NotFound)?;

        if record.target_pid != target_pid {
            return Err(VfsError::NotFound);
        }
        if record.state != crate::security::HandleDeliveryState::Pending {
            return Err(VfsError::NotFound);
        }
        if record.mode != crate::security::HandleDeliveryMode::Copy {
            return Err(VfsError::Unsupported);
        }

        Ok(PreparedDeliveryClaim { idx, record })
    }

    fn prepare_move_claim(
        &self,
        delivery_id: crate::security::HandleDeliveryId,
        target_pid: ProcessId,
    ) -> VfsResult<PreparedDeliveryClaim> {
        let (idx, record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| match slot {
                Some(record) if record.delivery_id == delivery_id => Some((idx, *record)),
                _ => None,
            })
            .ok_or(VfsError::NotFound)?;

        if record.target_pid != target_pid {
            return Err(VfsError::NotFound);
        }
        if record.state != crate::security::HandleDeliveryState::Pending {
            return Err(VfsError::NotFound);
        }
        if record.mode != crate::security::HandleDeliveryMode::Move {
            return Err(VfsError::Unsupported);
        }

        Ok(PreparedDeliveryClaim { idx, record })
    }

    fn has_pending_move_source(&self, source_pid: ProcessId, source_handle: VfsHandle) -> bool {
        self.records.iter().flatten().any(|record| {
            record.mode == crate::security::HandleDeliveryMode::Move
                && record.state == crate::security::HandleDeliveryState::Pending
                && record.source_pid == source_pid
                && record.source_handle == source_handle
        })
    }

    fn has_pending_context(&self, context_id: SecurityContextId) -> bool {
        self.records.iter().flatten().any(|record| {
            record.state == crate::security::HandleDeliveryState::Pending
                && (record.source_context_id == context_id
                    || record.target_context_id == context_id)
        })
    }

    fn find_offer(
        &self,
        source_pid: ProcessId,
        offer_request_id: u64,
    ) -> Option<crate::security::HandleDeliveryRecord> {
        if offer_request_id == 0 {
            return None;
        }
        self.records.iter().flatten().find_map(|record| {
            (record.source_pid == source_pid && record.offer_request_id == offer_request_id)
                .then_some(*record)
        })
    }

    fn commit_prepared_claim(
        &mut self,
        prepared: PreparedDeliveryClaim,
    ) -> crate::security::HandleDeliveryRecord {
        debug_assert_eq!(
            self.records[prepared.idx].map(|record| record.delivery_id),
            Some(prepared.record.delivery_id),
        );

        let terminal = crate::security::HandleDeliveryRecord {
            state: crate::security::HandleDeliveryState::Claimed,
            source_terminal_acknowledged: true,
            target_claim_acknowledged: false,
            ..prepared.record
        };
        self.records[prepared.idx] = Some(terminal);
        terminal
    }

    fn commit_move_terminal(
        &mut self,
        prepared: PreparedDeliveryClaim,
        state: crate::security::HandleDeliveryState,
    ) -> crate::security::HandleDeliveryRecord {
        debug_assert!(matches!(
            state,
            crate::security::HandleDeliveryState::Claimed
                | crate::security::HandleDeliveryState::Cancelled
        ));
        debug_assert_eq!(
            self.records[prepared.idx].map(|record| record.delivery_id),
            Some(prepared.record.delivery_id),
        );
        let terminal = crate::security::HandleDeliveryRecord {
            state,
            source_terminal_acknowledged: false,
            target_claim_acknowledged: false,
            ..prepared.record
        };
        self.records[prepared.idx] = Some(terminal);
        terminal
    }

    fn acknowledge_source_move(
        &mut self,
        delivery_id: crate::security::HandleDeliveryId,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        state: crate::security::HandleDeliveryState,
    ) -> VfsResult<()> {
        let (idx, mut record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| {
                slot.filter(|record| record.delivery_id == delivery_id)
                    .map(|record| (idx, record))
            })
            .ok_or(VfsError::NotFound)?;
        if record.mode != crate::security::HandleDeliveryMode::Move
            || record.source_pid != source_pid
            || record.source_handle != source_handle
        {
            return Err(VfsError::NotFound);
        }
        if record.state == crate::security::HandleDeliveryState::Pending {
            return Err(VfsError::Busy);
        }
        if record.state != state {
            return Err(VfsError::NotFound);
        }
        record.source_terminal_acknowledged = true;
        if record.target_claim_acknowledged {
            self.records[idx] = None;
        } else {
            self.records[idx] = Some(record);
        }
        Ok(())
    }

    fn acknowledge_target_claim(
        &mut self,
        delivery_id: crate::security::HandleDeliveryId,
        target_pid: ProcessId,
        target_handle: VfsHandle,
    ) -> VfsResult<()> {
        let (idx, mut record) = self
            .records
            .iter()
            .enumerate()
            .find_map(|(idx, slot)| {
                slot.filter(|record| record.delivery_id == delivery_id)
                    .map(|record| (idx, record))
            })
            .ok_or(VfsError::NotFound)?;
        if record.state == crate::security::HandleDeliveryState::Pending {
            return Err(VfsError::Busy);
        }
        if record.target_pid != target_pid || record.target_handle != target_handle {
            return Err(VfsError::NotFound);
        }
        if record.state == crate::security::HandleDeliveryState::Cancelled {
            return Err(VfsError::NotFound);
        }
        record.target_claim_acknowledged = true;
        if record.mode == crate::security::HandleDeliveryMode::Copy
            || record.source_terminal_acknowledged
        {
            self.records[idx] = None;
        } else {
            self.records[idx] = Some(record);
        }
        Ok(())
    }

    fn cleanup_terminal_receipts(&mut self, pid: ProcessId) {
        for slot in &mut self.records {
            let Some(mut record) = *slot else {
                continue;
            };
            match (record.mode, record.state) {
                (
                    crate::security::HandleDeliveryMode::Copy,
                    crate::security::HandleDeliveryState::Claimed,
                ) if record.target_pid == pid => *slot = None,
                (
                    crate::security::HandleDeliveryMode::Move,
                    crate::security::HandleDeliveryState::Claimed,
                ) => {
                    if record.source_pid == pid {
                        record.source_terminal_acknowledged = true;
                    }
                    if record.target_pid == pid {
                        record.target_claim_acknowledged = true;
                    }
                    if record.source_terminal_acknowledged && record.target_claim_acknowledged {
                        *slot = None;
                    } else {
                        *slot = Some(record);
                    }
                }
                (
                    crate::security::HandleDeliveryMode::Move,
                    crate::security::HandleDeliveryState::Cancelled,
                ) if record.source_pid == pid => *slot = None,
                _ => {}
            }
        }
    }
}

// ===========================================================================
// VfsServer
// ===========================================================================

/// Mock VFS server skeleton that ties together namespace resolution,
/// driver dispatch, and open file tracking.
///
/// Every large fixed-size table lives on the heap behind a `Box`, so a
/// `VfsServer` (and an [`InProcessVfsTransport`](crate::inprocess_transport::InProcessVfsTransport)
/// wrapping one) is a handful of pointers: moving one by value copies
/// pointers instead of hundreds of KiB, and construction plus chained
/// by-value transfers fit comfortably on default test-thread stacks.
/// All accessors behave exactly as before.
#[derive(Clone)]
pub struct VfsServer {
    namespace_table: alloc::boxed::Box<NamespaceTable>,
    mount_registry: MountRegistry,
    process_namespaces: ProcessNamespaceMap,
    driver_registry: alloc::boxed::Box<DriverRegistry>,
    open_files: alloc::boxed::Box<OpenFileTable>,
    fs_pool: FsPool,
    /// Block-backed registration flags per registry slot, parallel
    /// to `FsPool`, indexed by the same slot
    /// `DriverRegistry::find_slot` returns. The sectors themselves
    /// live inside the registered `MockFsDriver` (attached at
    /// registration); this flag only records which slots took the
    /// block registration path, for cleanup symmetry.
    block_slots: alloc::boxed::Box<[bool; VFS_MAX_DRIVERS]>,
    /// Security credentials per process.
    process_security: alloc::boxed::Box<ProcessSecurityMap>,
    delegation_table: alloc::boxed::Box<DelegationTable>,
    delivery_table: alloc::boxed::Box<HandleDeliveryTable>,
}

impl fmt::Debug for VfsServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VfsServer")
            .field("namespaces", &self.namespace_table.len())
            .field("mounts", &self.mount_registry.len())
            .field("bindings", &self.process_namespaces.len())
            .field("drivers", &self.driver_registry.len())
            .field("open_files", &self.open_files.open_count())
            .field("securities", &self.process_security.len())
            .field("delegations", &self.delegation_table.len())
            .finish()
    }
}

impl VfsServer {
    /// Create a new empty VFS server.
    pub fn new() -> Self {
        Self {
            // Wave47: every large table is heap-constructed in
            // place; Box::new(Table::new()) overflowed init's
            // stack in the TCG boot (boot_vfs_server).
            namespace_table: NamespaceTable::new_boxed(),
            mount_registry: MountRegistry::new(),
            process_namespaces: ProcessNamespaceMap::new(),
            driver_registry: DriverRegistry::new_boxed(),
            open_files: OpenFileTable::new_boxed(),
            fs_pool: FsPool::new(),
            block_slots: alloc::boxed::Box::new([false; VFS_MAX_DRIVERS]),
            process_security: ProcessSecurityMap::new_boxed(),
            delegation_table: DelegationTable::new_boxed(),
            delivery_table: HandleDeliveryTable::new_boxed(),
        }
    }

    // -- accessors ----------------------------------------------------------

    pub fn namespace_table(&self) -> &NamespaceTable {
        &self.namespace_table
    }

    pub fn namespace_table_mut(&mut self) -> &mut NamespaceTable {
        &mut self.namespace_table
    }

    pub fn mount_registry(&self) -> &MountRegistry {
        &self.mount_registry
    }

    pub fn mount_registry_mut(&mut self) -> &mut MountRegistry {
        &mut self.mount_registry
    }

    pub fn process_namespaces(&self) -> &ProcessNamespaceMap {
        &self.process_namespaces
    }

    pub fn process_namespaces_mut(&mut self) -> &mut ProcessNamespaceMap {
        &mut self.process_namespaces
    }

    pub fn driver_registry(&self) -> &DriverRegistry {
        &self.driver_registry
    }

    pub fn driver_registry_mut(&mut self) -> &mut DriverRegistry {
        &mut self.driver_registry
    }

    pub fn open_files(&self) -> &OpenFileTable {
        &self.open_files
    }

    pub fn open_files_mut(&mut self) -> &mut OpenFileTable {
        &mut self.open_files
    }

    pub fn fs_pool(&self) -> &FsPool {
        &self.fs_pool
    }

    pub fn fs_pool_mut(&mut self) -> &mut FsPool {
        &mut self.fs_pool
    }

    pub fn process_security(&self) -> &ProcessSecurityMap {
        &self.process_security
    }

    pub fn process_security_mut(&mut self) -> &mut ProcessSecurityMap {
        &mut self.process_security
    }

    // -- credential management -----------------------------------------------

    /// Bind security credentials to a process.
    pub fn bind_process_credentials(
        &mut self,
        pid: ProcessId,
        credentials: VfsCredentials,
    ) -> VfsResult<()> {
        self.process_security.bind(pid, credentials)
    }

    /// Update security credentials for a process.
    pub fn update_process_credentials(
        &mut self,
        pid: ProcessId,
        credentials: VfsCredentials,
    ) -> VfsResult<()> {
        self.process_security.update(pid, credentials)
    }

    /// Remove security credentials for a process.
    ///
    /// After unbinding, if the context was privately owned and has no
    /// remaining bindings or open handles, it is reclaimed.
    pub fn unbind_process_credentials(&mut self, pid: ProcessId) -> VfsResult<()> {
        // Save the context ID before unbinding (resolve will fail after).
        let ctx_id = self
            .process_security
            .binding_table()
            .resolve_process_context(pid)?;
        self.process_security.unbind(pid)?;
        // Try to reclaim the private context if no handles reference it.
        if !self.open_files.has_any_handle_for_context(ctx_id) {
            let _ = self.process_security.try_reclaim_context(ctx_id);
        }
        Ok(())
    }

    /// Resolve credentials for a process, or return `PermissionDenied`.
    pub fn resolve_credentials(&self, pid: ProcessId) -> VfsResult<&VfsCredentials> {
        self.process_security.resolve(pid)
    }

    /// Resolve the security context ID and epoch for a process.
    pub fn resolve_security_context(
        &self,
        pid: ProcessId,
    ) -> VfsResult<(SecurityContextId, SecurityEpoch)> {
        let ctx_id = self
            .process_security
            .binding_table()
            .resolve_process_context(pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        let epoch = self
            .process_security
            .context_table()
            .current_epoch(ctx_id)
            .map_err(|_| VfsError::PermissionDenied)?;
        Ok((ctx_id, epoch))
    }

    /// Check that an open file entry's epoch still matches its context.
    ///
    /// Returns `Err(Revoked)` if the context no longer exists or the epoch
    /// has changed (i.e. explicit revoke was called).
    fn check_epoch(&self, entry: &OpenFileEntry) -> VfsResult<()> {
        if !self
            .process_security
            .context_table()
            .contains_context(entry.security_context_id)
        {
            return Err(VfsError::Revoked);
        }
        let current = self
            .process_security
            .context_table()
            .current_epoch(entry.security_context_id)
            .map_err(|_| VfsError::Revoked)?;
        if current != entry.security_epoch {
            return Err(VfsError::Revoked);
        }
        Ok(())
    }

    /// Validate that a delegation record is still valid.
    ///
    /// Checks the source context still exists with the same epoch,
    /// and the record is `Active`.
    fn check_delegation(&self, record: &DelegationRecord) -> VfsResult<()> {
        if record.state != DelegationState::Active {
            return Err(VfsError::Revoked);
        }
        if !self
            .process_security
            .context_table()
            .contains_context(record.source_context_id)
        {
            return Err(VfsError::Revoked);
        }
        let current = self
            .process_security
            .context_table()
            .current_epoch(record.source_context_id)
            .map_err(|_| VfsError::Revoked)?;
        if current != record.source_context_epoch {
            return Err(VfsError::Revoked);
        }
        Ok(())
    }

    /// Look up an open file entry by handle, verifying PID ownership
    /// and that the handle has not been revoked.
    ///
    /// For normal handles: checks PID, then epoch.
    /// For delegated handles: also checks the delegation record,
    /// source context epoch, and target context epoch.
    ///
    /// Returns a copy of the entry so the caller does not hold a borrow.
    pub(crate) fn lookup_handle(
        &self,
        handle: VfsHandle,
        pid: ProcessId,
    ) -> VfsResult<OpenFileEntry> {
        let entry = self.open_files.get(handle).ok_or(VfsError::BadHandle)?;
        if entry.pid != pid {
            return Err(VfsError::BadHandle);
        }
        if entry.activation_state == HandleActivationState::PendingDelivery {
            return Err(VfsError::BadHandle);
        }
        self.check_epoch(entry)?;
        if let Some(did) = entry.delegation_id {
            let record = self
                .delegation_table
                .resolve(did)
                .map_err(|_| VfsError::InternalError)?;
            if record.target_handle != handle {
                return Err(VfsError::InternalError);
            }
            self.check_delegation(record)?;
        }
        Ok(*entry)
    }

    // -- revocation API -----------------------------------------------------

    /// Explicitly revoke a security context, incrementing its epoch.
    ///
    /// After revocation, all handles opened under this context will fail
    /// with `Revoked` on any operation except close by the PID owner.
    ///
    /// If the context is shared between multiple processes, all handles
    /// opened by any process under this context are revoked.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    /// - `InternalError` if the epoch would overflow `u64::MAX`.
    pub fn revoke_security_context(
        &mut self,
        context_id: SecurityContextId,
    ) -> VfsResult<SecurityEpoch> {
        self.process_security
            .context_table_mut()
            .bump_epoch(context_id)
    }

    /// Remove a security context after verifying no references remain references are gone.
    ///
    /// This is the safe server-side API for context removal. It checks that:
    /// - No PIDs are bound to this context
    /// - No normal handles reference this context
    /// - No delegation records reference this context (as source or target)
    ///
    /// If any references exist, returns `Busy`.
    ///
    /// # Errors
    ///
    /// - `NotFound` if the context does not exist.
    /// - `Busy` if the context has any remaining references.
    pub fn remove_security_context(&mut self, context_id: SecurityContextId) -> VfsResult<()> {
        // Check bindings
        if self
            .process_security
            .binding_table()
            .any_binding_for_context(context_id)
        {
            return Err(VfsError::Busy);
        }

        // Check for normal handles (open files) referencing this context
        if self.open_files.has_any_handle_for_context(context_id) {
            return Err(VfsError::Busy);
        }

        // Check delegation records - both source and target
        let delegation_table = self.delegation_table();
        if delegation_table.has_context_reference(context_id) {
            return Err(VfsError::Busy);
        }

        if self.delivery_table.has_pending_context(context_id) {
            return Err(VfsError::Busy);
        }

        // Safe to remove - no references remain
        self.process_security
            .context_table_mut()
            .remove_context_unchecked(context_id)?;
        Ok(())
    }

    /// Revoke the security context for a process by bumping its context epoch.
    ///
    /// If the context is shared with other processes, their handles
    /// are also revoked.
    ///
    /// # Errors
    ///
    /// - `PermissionDenied` if the PID is not bound to a context.
    /// - `InternalError` if the epoch would overflow.
    pub fn delegation_table(&self) -> &DelegationTable {
        &self.delegation_table
    }

    pub fn delegation_table_mut(&mut self) -> &mut DelegationTable {
        &mut self.delegation_table
    }

    pub fn revoke_process_context(&mut self, pid: ProcessId) -> VfsResult<SecurityEpoch> {
        let ctx_id = self
            .process_security
            .binding_table()
            .resolve_process_context(pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        self.revoke_security_context(ctx_id)
    }

    // -- delegation API -----------------------------------------------------

    /// Delegate a handle to another process with attenuated rights.
    ///
    /// This is an atomic operation. On failure, no state is changed.
    pub fn delegate_handle(
        &mut self,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) -> VfsResult<DelegatedHandleInfo> {
        // 1. Validate requested rights against delegable set.
        VfsRights::validate_delegable_rights(requested_rights)?;

        // 2. Resolve source credentials — require DELEGATE_HANDLE.
        let source_creds = self
            .process_security
            .resolve(source_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !source_creds.has_right(VfsRights::DELEGATE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }

        // 3. Resolve target security context — require RECEIVE_HANDLE.
        let target_creds = self
            .process_security
            .resolve(target_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !target_creds.has_right(VfsRights::RECEIVE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }
        let (target_ctx_id, target_epoch) = self.resolve_security_context(target_pid)?;

        // 4. Resolve source handle and check ownership (copy data first).
        let src_entry_data = {
            let entry = self
                .open_files
                .get(source_handle)
                .ok_or(VfsError::BadHandle)?;
            if entry.pid != source_pid {
                return Err(VfsError::BadHandle);
            }
            self.check_epoch(entry)?;
            if entry.delegation_id.is_some() {
                return Err(VfsError::PermissionDenied);
            }
            if !entry.granted_rights.contains(requested_rights) {
                return Err(VfsError::PermissionDenied);
            }
            (
                entry.driver_id,
                entry.driver_handle,
                entry.flags,
                entry.mode,
                entry.security_context_id,
                entry.security_epoch,
            )
        };
        let (src_driver_id, src_driver_handle, src_flags, src_mode, src_ctx_id, src_epoch) =
            src_entry_data;
        let granted = requested_rights;

        // 5. Check capacity of all three tables before mutating.
        if self
            .driver_registry
            .get_driver(src_driver_id)
            .map(|d| d.open_count() >= VFS_MAX_DRIVER_HANDLES)
            .unwrap_or(true)
        {
            return Err(VfsError::TooManyOpenFilesGlobal);
        }
        if self.open_files.open_count() >= VFS_MAX_OPEN_FILES {
            return Err(VfsError::TooManyOpenFilesGlobal);
        }
        if self.delegation_table.is_full() {
            return Err(VfsError::TooManyOpenFilesGlobal);
        }

        // 6. Duplicate the driver handle.
        let dup_drv_handle = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_mut_and_fs_mut(src_driver_id, &mut self.fs_pool)
                .map_err(|_| VfsError::InternalError)?;
            driver.duplicate_handle(src_driver_handle, fs, granted)?
        };

        // 7. Allocate OpenFileTable entry first.
        let new_handle = match self.open_files.allocate(
            target_pid,
            src_driver_id,
            dup_drv_handle,
            src_flags,
            src_mode,
            granted,
            target_ctx_id,
            target_epoch,
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                if let Ok((driver, fs)) = self
                    .driver_registry
                    .get_driver_mut_and_fs_mut(src_driver_id, &mut self.fs_pool)
                {
                    let _ = driver.close(dup_drv_handle, fs);
                }
                return Err(e);
            }
        };

        // Allocate delegation record.
        let record = DelegationRecord {
            delegation_id: DelegationId::new(0), // filled by allocate
            source_pid,
            source_handle,
            source_context_id: src_ctx_id,
            source_context_epoch: src_epoch,
            target_pid,
            target_handle: new_handle,
            granted_rights: granted,
            state: DelegationState::Active,
        };

        let del_id = match self.delegation_table.allocate(record) {
            Ok(id) => id,
            Err(e) => {
                // Rollback: close OFT entry and driver handle.
                if let Ok(drv_entry) = self.open_files.close(new_handle) {
                    if let Ok((driver, fs)) = self
                        .driver_registry
                        .get_driver_mut_and_fs_mut(src_driver_id, &mut self.fs_pool)
                    {
                        let _ = driver.close(drv_entry.driver_handle, fs);
                    }
                }
                return Err(e);
            }
        };

        // Link delegation_id to the target OpenFileEntry.
        if let Some(entry) = self.open_files.get_mut(new_handle) {
            entry.delegation_id = Some(del_id);
        }

        Ok(DelegatedHandleInfo {
            delegation_id: del_id,
            handle: new_handle,
            granted_rights: granted,
        })
    }

    /// Create a copy-only delivery offer from `source_pid` to `target_pid`.
    ///
    /// The source handle is validated, duplicated, and placed in the target's
    /// open file table in [`HandleActivationState::PendingDelivery`] state.
    /// The source handle is unaffected.  The caller receives a
    /// [`HandleDeliveryId`] that identifies the pending delivery.
    ///
    /// # Transactional contract
    ///
    /// 1. **Validate** — all authentication and policy checks; no mutation.
    /// 2. **Prepare** — preview free allocations without mutation in OFT, DelegationTable, DeliveryTable
    ///    (side-effect-free reads).
    /// 3. **Duplicate** — the one operation that can still fail.
    /// 4. **Commit** — three infallible commits, then `Ok(delivery_id)`.
    ///
    /// # Errors
    ///
    /// Returns `Err` before any mutation on any validation or prepare failure,
    /// or if the driver duplicate fails.
    ///
    /// # Note on Phase 4I-B2 / IPC wiring
    ///
    /// This crate-internal operation is dispatched by
    /// `handle_offer_handle` through the Phase 4I-B2 wire ABI.
    #[cfg(test)]
    pub(crate) fn offer_delegated_handle(
        &mut self,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) -> VfsResult<crate::security::HandleDeliveryId> {
        self.offer_delegated_handle_with_request(
            source_pid,
            source_handle,
            target_pid,
            requested_rights,
            0,
        )
    }

    fn offer_delegated_handle_with_request(
        &mut self,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        requested_rights: VfsRights,
        offer_request_id: u64,
    ) -> VfsResult<crate::security::HandleDeliveryId> {
        // ----------------------------------------------------------------
        // 1. VALIDATE — no mutations in this block
        // ----------------------------------------------------------------

        // 1a. Validate requested_rights are delegable (policy check).
        VfsRights::validate_delegable_rights(requested_rights)?;

        if let Some(existing) = self.delivery_table.find_offer(source_pid, offer_request_id) {
            if existing.mode == crate::security::HandleDeliveryMode::Copy
                && existing.source_handle == source_handle
                && existing.target_pid == target_pid
                && existing.granted_rights == requested_rights
            {
                return Ok(existing.delivery_id);
            }
            return Err(VfsError::InternalError);
        }

        // 1b. Source process must have DELEGATE_HANDLE capability.
        let source_creds = self
            .process_security
            .resolve(source_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !source_creds.has_right(VfsRights::DELEGATE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }

        // 1c. Target process must have RECEIVE_HANDLE capability.
        let target_creds = self
            .process_security
            .resolve(target_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !target_creds.has_right(VfsRights::RECEIVE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }

        // 1d. Resolve source handle — authenticated path validates:
        //     existence, PID ownership, Active state (not PendingDelivery),
        //     epoch, and delegation integrity if source is a delegated handle.
        let source_entry = self.lookup_handle(source_handle, source_pid)?;

        // 1e. A delegated source handle may not re-delegate (same policy as
        //     delegate_handle: the source must be a primary handle).
        if source_entry.delegation_id.is_some() {
            return Err(VfsError::PermissionDenied);
        }

        // 1f. Rights narrowing: requested_rights must be a subset of
        //     source_entry.granted_rights (same error as delegate_handle).
        if !source_entry.granted_rights.contains(requested_rights) {
            return Err(VfsError::PermissionDenied);
        }

        // 1g. Resolve target security context and epoch.
        let (target_context_id, target_epoch) = self.resolve_security_context(target_pid)?;

        // 1h. Capture all source fields needed for later stages.
        let src_driver_id = source_entry.driver_id;
        let src_driver_handle = source_entry.driver_handle;
        let src_flags = source_entry.flags;
        let src_mode = source_entry.mode;
        let src_ctx_id = source_entry.security_context_id;
        let src_epoch = source_entry.security_epoch;

        // ----------------------------------------------------------------
        // 2. PREPARE — three side-effect-free allocation previews
        // ----------------------------------------------------------------

        let prepared_oft = self.open_files.prepare_allocation()?;
        let prepared_delegation = self.delegation_table.prepare_allocation()?;
        let prepared_delivery = self.delivery_table.prepare_allocation()?;

        // Save delivery_id before any mutation (used in commit and Ok return).
        let delivery_id = prepared_delivery.delivery_id;

        // ----------------------------------------------------------------
        // 3. DUPLICATE — last operation that can fail
        //    (LAST_FALLIBLE_OPERATION: driver duplicate)
        // ----------------------------------------------------------------

        let duplicated_driver_handle = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_mut_and_fs_mut(src_driver_id, &mut self.fs_pool)
                .map_err(|_| VfsError::InternalError)?;
            driver.duplicate_handle(src_driver_handle, fs, requested_rights)?
        };

        // ----------------------------------------------------------------
        // 4. COMMIT — infallible from this point; no ?, no Result helpers,
        //    no lookups, no checked_add, no driver/FS access, no slot search.
        // ----------------------------------------------------------------

        // Build target OpenFileEntry.
        let target_entry = OpenFileEntry {
            handle: prepared_oft.handle,
            activation_state: HandleActivationState::PendingDelivery,
            delivery_id: Some(delivery_id),
            driver_id: src_driver_id,
            driver_handle: duplicated_driver_handle,
            flags: src_flags,
            mode: src_mode,
            pid: target_pid,
            granted_rights: requested_rights,
            security_context_id: target_context_id,
            security_epoch: target_epoch,
            delegation_id: Some(prepared_delegation.delegation_id),
        };

        // Build DelegationRecord.
        let delegation_record = DelegationRecord {
            delegation_id: prepared_delegation.delegation_id,
            source_pid,
            source_handle,
            source_context_id: src_ctx_id,
            source_context_epoch: src_epoch,
            target_pid,
            target_handle: prepared_oft.handle,
            granted_rights: requested_rights,
            state: DelegationState::Active,
        };

        // Build HandleDeliveryRecord.
        let delivery_record = crate::security::HandleDeliveryRecord {
            delivery_id,
            mode: crate::security::HandleDeliveryMode::Copy,
            state: crate::security::HandleDeliveryState::Pending,
            source_pid,
            target_pid,
            source_handle,
            target_handle: prepared_oft.handle,
            source_context_id: src_ctx_id,
            source_epoch: src_epoch,
            target_context_id,
            target_epoch,
            granted_rights: requested_rights,
            offer_request_id,
            source_terminal_acknowledged: true,
            target_claim_acknowledged: false,
        };

        // Three infallible commits.
        debug_assert!(prepared_oft.handle != VfsHandle::INVALID);
        debug_assert!(duplicated_driver_handle != src_driver_handle);

        self.open_files
            .commit_prepared_allocation(prepared_oft, target_entry);

        self.delegation_table
            .commit_prepared_allocation(prepared_delegation, delegation_record);

        self.delivery_table
            .commit_prepared_allocation(prepared_delivery, delivery_record);

        Ok(delivery_id)
    }

    /// Offer a handle using MOVE delivery semantics.
    ///
    /// The source remains active until the target claims the delivery.  The
    /// duplicate driver handle is owned by the pending target entry and is
    /// closed on cancellation; the original driver handle is closed only by
    /// the atomic claim commit.
    #[cfg(test)]
    pub(crate) fn offer_moved_handle(
        &mut self,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        requested_rights: VfsRights,
    ) -> VfsResult<crate::security::HandleDeliveryId> {
        self.offer_moved_handle_with_request(
            source_pid,
            source_handle,
            target_pid,
            requested_rights,
            0,
        )
    }

    fn offer_moved_handle_with_request(
        &mut self,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        requested_rights: VfsRights,
        offer_request_id: u64,
    ) -> VfsResult<crate::security::HandleDeliveryId> {
        VfsRights::validate_delegable_rights(requested_rights)?;

        if let Some(existing) = self.delivery_table.find_offer(source_pid, offer_request_id) {
            if existing.mode == crate::security::HandleDeliveryMode::Move
                && existing.source_handle == source_handle
                && existing.target_pid == target_pid
                && existing.granted_rights == requested_rights
            {
                return Ok(existing.delivery_id);
            }
            return Err(VfsError::InternalError);
        }

        let source_creds = self
            .process_security
            .resolve(source_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !source_creds.has_right(VfsRights::DELEGATE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }

        let target_creds = self
            .process_security
            .resolve(target_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        if !target_creds.has_right(VfsRights::RECEIVE_HANDLE) {
            return Err(VfsError::PermissionDenied);
        }

        let source_entry = self.lookup_handle(source_handle, source_pid)?;
        if source_entry.delegation_id.is_some() {
            return Err(VfsError::PermissionDenied);
        }
        if !source_entry.granted_rights.contains(requested_rights) {
            return Err(VfsError::PermissionDenied);
        }
        if self
            .delivery_table
            .has_pending_move_source(source_pid, source_handle)
        {
            return Err(VfsError::AlreadyExists);
        }

        let (target_context_id, target_epoch) = self.resolve_security_context(target_pid)?;
        let src_driver_id = source_entry.driver_id;
        let src_driver_handle = source_entry.driver_handle;
        let src_flags = source_entry.flags;
        let src_mode = source_entry.mode;
        let src_ctx_id = source_entry.security_context_id;
        let src_epoch = source_entry.security_epoch;

        let prepared_oft = self.open_files.prepare_allocation()?;
        let prepared_delivery = self.delivery_table.prepare_allocation()?;
        let delivery_id = prepared_delivery.delivery_id;

        // This is deliberately the last fallible operation before commit.
        let duplicated_driver_handle = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_mut_and_fs_mut(src_driver_id, &mut self.fs_pool)
                .map_err(|_| VfsError::InternalError)?;
            driver.duplicate_handle(src_driver_handle, fs, requested_rights)?
        };

        let target_entry = OpenFileEntry {
            handle: prepared_oft.handle,
            activation_state: HandleActivationState::PendingDelivery,
            delivery_id: Some(delivery_id),
            driver_id: src_driver_id,
            driver_handle: duplicated_driver_handle,
            flags: src_flags,
            mode: src_mode,
            pid: target_pid,
            granted_rights: requested_rights,
            security_context_id: target_context_id,
            security_epoch: target_epoch,
            delegation_id: None,
        };
        let delivery_record = crate::security::HandleDeliveryRecord {
            delivery_id,
            mode: crate::security::HandleDeliveryMode::Move,
            state: crate::security::HandleDeliveryState::Pending,
            source_pid,
            target_pid,
            source_handle,
            target_handle: prepared_oft.handle,
            source_context_id: src_ctx_id,
            source_epoch: src_epoch,
            target_context_id,
            target_epoch,
            granted_rights: requested_rights,
            offer_request_id,
            source_terminal_acknowledged: false,
            target_claim_acknowledged: false,
        };

        debug_assert!(duplicated_driver_handle != src_driver_handle);
        self.open_files
            .commit_prepared_allocation(prepared_oft, target_entry);
        self.delivery_table
            .commit_prepared_allocation(prepared_delivery, delivery_record);

        Ok(delivery_id)
    }

    /// Observe an exactly identified bounded MOVE receipt without mutation.
    pub(crate) fn observe_moved_handle(
        &self,
        source_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
        source_handle: VfsHandle,
    ) -> VfsResult<HandleMoveObservation> {
        if delivery_id.to_raw() == 0 || !source_handle.is_valid() {
            return Err(VfsError::NotFound);
        }

        let delivery = self
            .delivery_table
            .resolve(delivery_id)
            .copied()
            .ok_or(VfsError::NotFound)?;
        if delivery.source_pid != source_pid
            || delivery.source_handle != source_handle
            || delivery.mode != crate::security::HandleDeliveryMode::Move
        {
            return Err(VfsError::NotFound);
        }

        match delivery.state {
            crate::security::HandleDeliveryState::Claimed => {
                if self.open_files.get(source_handle).is_some() {
                    return Err(VfsError::InternalError);
                }
                return Ok(HandleMoveObservation::Claimed);
            }
            crate::security::HandleDeliveryState::Cancelled => {
                return Ok(HandleMoveObservation::Cancelled);
            }
            crate::security::HandleDeliveryState::Pending => {}
        }

        let source_entry = self
            .open_files
            .prepare_active_move_source_validation(source_handle, source_pid)?;
        if source_entry.security_context_id != delivery.source_context_id
            || source_entry.security_epoch != delivery.source_epoch
            || !source_entry
                .granted_rights
                .contains(delivery.granted_rights)
        {
            return Err(VfsError::InternalError);
        }

        let prepared_target = self.open_files.prepare_delivery_activation(
            delivery.target_handle,
            delivery.target_pid,
            delivery_id,
        )?;
        let target_entry = prepared_target.entry;
        if target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
            || target_entry.delegation_id.is_some()
        {
            return Err(VfsError::InternalError);
        }
        self.validate_move_driver_cross_links(source_entry, target_entry)?;
        Ok(HandleMoveObservation::Pending)
    }

    pub(crate) fn acknowledge_moved_handle(
        &mut self,
        source_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
        source_handle: VfsHandle,
        terminal_status: u16,
    ) -> VfsResult<()> {
        let state = match terminal_status {
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED => {
                crate::security::HandleDeliveryState::Claimed
            }
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED => {
                crate::security::HandleDeliveryState::Cancelled
            }
            _ => return Err(VfsError::InvalidInput),
        };
        if self.delivery_table.resolve(delivery_id).is_none() {
            return Ok(());
        }
        self.delivery_table
            .acknowledge_source_move(delivery_id, source_pid, source_handle, state)
    }

    pub(crate) fn acknowledge_handle_claim(
        &mut self,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
        target_handle: VfsHandle,
    ) -> VfsResult<()> {
        if self.delivery_table.resolve(delivery_id).is_none() {
            return Ok(());
        }
        self.delivery_table
            .acknowledge_target_claim(delivery_id, target_pid, target_handle)
    }

    pub(crate) fn cancel_handle_delivery(
        &mut self,
        source_pid: crate::types::ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> crate::error::VfsResult<()> {
        let mode = self
            .delivery_table
            .resolve(delivery_id)
            .ok_or(VfsError::NotFound)?
            .mode;
        if mode == crate::security::HandleDeliveryMode::Move {
            return self.cancel_moved_handle(source_pid, delivery_id);
        }

        let prepared_cancellation = self
            .delivery_table
            .prepare_copy_cancellation(delivery_id, source_pid)?;
        let delivery = prepared_cancellation.record;

        let prepared_target_removal = self.open_files.prepare_pending_delivery_removal(
            delivery.target_handle,
            delivery.target_pid,
            delivery_id,
        )?;
        let target_entry = prepared_target_removal.entry;

        let delegation_id = target_entry
            .delegation_id
            .ok_or(crate::error::VfsError::InternalError)?;
        let prepared_delegation_removal =
            self.delegation_table.prepare_exact_removal(delegation_id)?;
        let delegation = prepared_delegation_removal.record;

        let prepared_driver_close = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_and_fs(target_entry.driver_id, &self.fs_pool)
                .map_err(|_| crate::error::VfsError::InternalError)?;
            driver.prepare_close(target_entry.driver_handle, fs)?
        };
        let state = prepared_driver_close.state;

        if target_entry.handle != delivery.target_handle
            || target_entry.pid != delivery.target_pid
            || target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
            || target_entry.activation_state != HandleActivationState::PendingDelivery
            || target_entry.delivery_id != Some(delivery_id)
            || target_entry.delegation_id.is_none()
        {
            return Err(crate::error::VfsError::InternalError);
        }

        if delegation.delegation_id != delegation_id
            || delegation.source_pid != delivery.source_pid
            || delegation.source_handle != delivery.source_handle
            || delegation.source_context_id != delivery.source_context_id
            || delegation.source_context_epoch != delivery.source_epoch
            || delegation.target_pid != delivery.target_pid
            || delegation.target_handle != delivery.target_handle
            || delegation.granted_rights != delivery.granted_rights
            || !matches!(
                delegation.state,
                DelegationState::Active | DelegationState::Revoked
            )
        {
            return Err(crate::error::VfsError::InternalError);
        }

        if state.handle != target_entry.driver_handle
            || state.flags != target_entry.flags
            || state.mode != target_entry.mode
            || state.granted_rights != target_entry.granted_rights
        {
            return Err(crate::error::VfsError::InternalError);
        }

        let (driver, fs) = self
            .driver_registry
            .get_driver_mut_and_fs_mut(target_entry.driver_id, &mut self.fs_pool)
            .map_err(|_| crate::error::VfsError::InternalError)?;

        let _closed_driver_state = driver.commit_prepared_close(prepared_driver_close, fs);
        let _removed_target = self
            .open_files
            .commit_prepared_removal(prepared_target_removal);
        let _removed_delegation = self
            .delegation_table
            .commit_prepared_delivery_removal(prepared_delegation_removal);
        let _cancelled_delivery = self
            .delivery_table
            .commit_prepared_cancellation(prepared_cancellation);

        Ok(())
    }

    fn validate_move_driver_cross_links(
        &self,
        source_entry: OpenFileEntry,
        target_entry: OpenFileEntry,
    ) -> VfsResult<()> {
        if source_entry.driver_id != target_entry.driver_id
            || source_entry.driver_handle == target_entry.driver_handle
        {
            return Err(VfsError::InternalError);
        }

        let (driver, _fs) = self
            .driver_registry
            .get_driver_and_fs(source_entry.driver_id, &self.fs_pool)
            .map_err(|_| VfsError::InternalError)?;
        let source_driver_state = driver
            .state(source_entry.driver_handle)
            .ok_or(VfsError::InternalError)?;
        let target_driver_state = driver
            .state(target_entry.driver_handle)
            .ok_or(VfsError::InternalError)?;

        if source_driver_state.handle != source_entry.driver_handle
            || source_driver_state.flags != source_entry.flags
            || source_driver_state.mode != source_entry.mode
            || source_driver_state.granted_rights != source_entry.granted_rights
            || target_driver_state.handle != target_entry.driver_handle
            || target_driver_state.flags != target_entry.flags
            || target_driver_state.mode != target_entry.mode
            || target_driver_state.granted_rights != target_entry.granted_rights
            || source_driver_state.node_id != target_driver_state.node_id
            || source_driver_state.kind != target_driver_state.kind
        {
            return Err(VfsError::InternalError);
        }

        Ok(())
    }

    fn cancel_moved_handle(
        &mut self,
        source_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<()> {
        let prepared_cancellation = self
            .delivery_table
            .prepare_move_cancellation(delivery_id, source_pid)?;
        let delivery = prepared_cancellation.record;
        let prepared_target_removal = self.open_files.prepare_move_pending_delivery_removal(
            delivery.target_handle,
            delivery.target_pid,
            delivery_id,
        )?;
        let target_entry = prepared_target_removal.entry;
        if target_entry.delegation_id.is_some() {
            return Err(VfsError::InternalError);
        }
        if target_entry.handle != delivery.target_handle
            || target_entry.pid != delivery.target_pid
            || target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
            || target_entry.activation_state != HandleActivationState::PendingDelivery
            || target_entry.delivery_id != Some(delivery_id)
        {
            return Err(VfsError::InternalError);
        }

        let source_entry = self
            .open_files
            .prepare_active_move_source_validation(delivery.source_handle, delivery.source_pid)?;
        if source_entry.handle != delivery.source_handle
            || source_entry.pid != delivery.source_pid
            || source_entry.security_context_id != delivery.source_context_id
            || source_entry.security_epoch != delivery.source_epoch
            || !source_entry
                .granted_rights
                .contains(delivery.granted_rights)
        {
            return Err(VfsError::InternalError);
        }

        self.validate_move_driver_cross_links(source_entry, target_entry)?;

        let prepared_driver_close = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_and_fs(target_entry.driver_id, &self.fs_pool)
                .map_err(|_| VfsError::InternalError)?;
            driver.prepare_close(target_entry.driver_handle, fs)?
        };
        // This is the final registry reacquisition; it occurs before all
        // commits, so failure remains non-consuming.
        let (driver, fs) = self
            .driver_registry
            .get_driver_mut_and_fs_mut(target_entry.driver_id, &mut self.fs_pool)
            .map_err(|_| VfsError::InternalError)?;
        let _closed_driver_state = driver.commit_prepared_close(prepared_driver_close, fs);
        let _removed_target = self
            .open_files
            .commit_prepared_removal(prepared_target_removal);
        let _cancelled_delivery = self
            .delivery_table
            .commit_move_cancelled(prepared_cancellation);
        Ok(())
    }

    pub(crate) fn claim_handle_delivery(
        &mut self,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<ClaimedHandleInfo> {
        let record = self
            .delivery_table
            .resolve(delivery_id)
            .ok_or(VfsError::NotFound)?;
        if record.target_pid != target_pid {
            return Err(VfsError::NotFound);
        }
        match record.state {
            crate::security::HandleDeliveryState::Claimed => {
                return self.replay_claimed_handle(target_pid, delivery_id);
            }
            crate::security::HandleDeliveryState::Cancelled => return Err(VfsError::NotFound),
            crate::security::HandleDeliveryState::Pending => {}
        }
        match record.mode {
            crate::security::HandleDeliveryMode::Copy => {
                self.claim_copied_handle(target_pid, delivery_id)
            }
            crate::security::HandleDeliveryMode::Move => {
                self.claim_moved_handle(target_pid, delivery_id)
            }
        }
    }

    fn replay_claimed_handle(
        &self,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<ClaimedHandleInfo> {
        let delivery = self
            .delivery_table
            .resolve(delivery_id)
            .ok_or(VfsError::NotFound)?;
        if delivery.target_pid != target_pid
            || delivery.state != crate::security::HandleDeliveryState::Claimed
        {
            return Err(VfsError::NotFound);
        }
        let target_entry = self
            .open_files
            .get(delivery.target_handle)
            .copied()
            .ok_or(VfsError::InternalError)?;
        if target_entry.pid != target_pid
            || target_entry.handle != delivery.target_handle
            || target_entry.activation_state != HandleActivationState::Active
            || target_entry.delivery_id.is_some()
            || target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
        {
            return Err(VfsError::InternalError);
        }
        let (driver, _fs) = self
            .get_driver_and_fs(target_entry.driver_id)
            .map_err(|_| VfsError::InternalError)?;
        let state = driver
            .state(target_entry.driver_handle)
            .ok_or(VfsError::InternalError)?;
        if state.handle != target_entry.driver_handle
            || state.flags != target_entry.flags
            || state.mode != target_entry.mode
            || state.granted_rights != target_entry.granted_rights
        {
            return Err(VfsError::InternalError);
        }
        if delivery.mode == crate::security::HandleDeliveryMode::Copy {
            let delegation_id = target_entry.delegation_id.ok_or(VfsError::InternalError)?;
            let delegation = self
                .delegation_table
                .resolve(delegation_id)
                .map_err(|_| VfsError::InternalError)?;
            if !matches!(
                delegation.state,
                DelegationState::Active | DelegationState::Revoked
            ) || delegation.source_pid != delivery.source_pid
                || delegation.target_pid != delivery.target_pid
                || delegation.source_handle != delivery.source_handle
                || delegation.target_handle != delivery.target_handle
                || delegation.source_context_id != delivery.source_context_id
                || delegation.source_context_epoch != delivery.source_epoch
                || delegation.granted_rights != delivery.granted_rights
            {
                return Err(VfsError::InternalError);
            }
        } else if target_entry.delegation_id.is_some() {
            return Err(VfsError::InternalError);
        }
        Ok(ClaimedHandleInfo {
            delivery_id,
            handle: target_entry.handle,
            flags: target_entry.flags,
            mode: target_entry.mode,
            granted_rights: target_entry.granted_rights,
        })
    }

    fn claim_copied_handle(
        &mut self,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<ClaimedHandleInfo> {
        let prepared_claim = self
            .delivery_table
            .prepare_copy_claim(delivery_id, target_pid)?;

        let delivery = prepared_claim.record;

        let current_target_context = self
            .process_security
            .binding_table()
            .resolve_process_context(target_pid)
            .map_err(|_| VfsError::PermissionDenied)?;

        let (current_target_epoch, target_can_receive) = {
            let context_entry = self
                .process_security
                .context_table()
                .resolve_context(current_target_context)
                .map_err(|_| VfsError::Revoked)?;

            (
                context_entry.epoch,
                context_entry
                    .credentials
                    .has_right(VfsRights::RECEIVE_HANDLE),
            )
        };

        if !target_can_receive {
            return Err(VfsError::PermissionDenied);
        }

        if current_target_context != delivery.target_context_id
            || current_target_epoch != delivery.target_epoch
        {
            return Err(VfsError::Revoked);
        }

        let current_source_epoch = self
            .process_security
            .context_table()
            .current_epoch(delivery.source_context_id)
            .map_err(|_| VfsError::Revoked)?;

        if current_source_epoch != delivery.source_epoch {
            return Err(VfsError::Revoked);
        }

        let prepared_activation = self.open_files.prepare_delivery_activation(
            delivery.target_handle,
            target_pid,
            delivery_id,
        )?;

        let target_entry = prepared_activation.entry;

        if target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
        {
            return Err(VfsError::InternalError);
        }

        let delegation_id = target_entry.delegation_id.ok_or(VfsError::InternalError)?;

        let delegation = self
            .delegation_table
            .resolve(delegation_id)
            .ok()
            .ok_or(VfsError::InternalError)?;

        if delegation.state != DelegationState::Active {
            return Err(VfsError::Revoked);
        }

        if delegation.source_pid != delivery.source_pid
            || delegation.target_pid != delivery.target_pid
            || delegation.source_handle != delivery.source_handle
            || delegation.target_handle != delivery.target_handle
            || delegation.source_context_id != delivery.source_context_id
            || delegation.source_context_epoch != delivery.source_epoch
            || delegation.granted_rights != delivery.granted_rights
        {
            return Err(VfsError::InternalError);
        }

        let claimed_info = ClaimedHandleInfo {
            delivery_id,
            handle: target_entry.handle,
            flags: target_entry.flags,
            mode: target_entry.mode,
            granted_rights: target_entry.granted_rights,
        };

        // LAST_FALLIBLE_OPERATION: target driver-handle existence validation
        let (target_driver, _target_fs) = self
            .get_driver_and_fs(target_entry.driver_id)
            .map_err(|_| VfsError::InternalError)?;

        target_driver
            .state(target_entry.driver_handle)
            .ok_or(VfsError::InternalError)?;

        let active_entry = self
            .open_files
            .commit_prepared_activation(prepared_activation);

        let claimed_delivery = self.delivery_table.commit_prepared_claim(prepared_claim);

        debug_assert_eq!(active_entry.activation_state, HandleActivationState::Active);
        debug_assert_eq!(active_entry.delivery_id, None);
        debug_assert_eq!(
            claimed_delivery.state,
            crate::security::HandleDeliveryState::Claimed
        );
        debug_assert_eq!(claimed_delivery.delivery_id, delivery_id);

        Ok(claimed_info)
    }

    fn claim_moved_handle(
        &mut self,
        target_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsResult<ClaimedHandleInfo> {
        let prepared_claim = self
            .delivery_table
            .prepare_move_claim(delivery_id, target_pid)?;
        let delivery = prepared_claim.record;

        let current_target_context = self
            .process_security
            .binding_table()
            .resolve_process_context(target_pid)
            .map_err(|_| VfsError::PermissionDenied)?;
        let (current_target_epoch, target_can_receive) = {
            let context_entry = self
                .process_security
                .context_table()
                .resolve_context(current_target_context)
                .map_err(|_| VfsError::Revoked)?;
            (
                context_entry.epoch,
                context_entry
                    .credentials
                    .has_right(VfsRights::RECEIVE_HANDLE),
            )
        };
        if !target_can_receive {
            return Err(VfsError::PermissionDenied);
        }
        if current_target_context != delivery.target_context_id
            || current_target_epoch != delivery.target_epoch
        {
            return Err(VfsError::Revoked);
        }

        let current_source_epoch = self
            .process_security
            .context_table()
            .current_epoch(delivery.source_context_id)
            .map_err(|_| VfsError::Revoked)?;
        if current_source_epoch != delivery.source_epoch {
            return Err(VfsError::Revoked);
        }

        let prepared_target_activation = self.open_files.prepare_delivery_activation(
            delivery.target_handle,
            target_pid,
            delivery_id,
        )?;
        let target_entry = prepared_target_activation.entry;
        if target_entry.security_context_id != delivery.target_context_id
            || target_entry.security_epoch != delivery.target_epoch
            || target_entry.granted_rights != delivery.granted_rights
            || target_entry.delegation_id.is_some()
        {
            return Err(VfsError::InternalError);
        }

        let prepared_source_removal = self
            .open_files
            .prepare_active_move_source_removal(delivery.source_handle, delivery.source_pid)?;
        let source_entry = prepared_source_removal.entry;
        if source_entry.security_context_id != delivery.source_context_id
            || source_entry.security_epoch != delivery.source_epoch
            || !source_entry
                .granted_rights
                .contains(delivery.granted_rights)
        {
            return Err(VfsError::InternalError);
        }

        self.validate_move_driver_cross_links(source_entry, target_entry)?;

        // The source driver close is the final fallible operation.  It is
        // prepared before any commit so a close failure consumes nothing.
        let prepared_source_close = {
            let (driver, fs) = self
                .driver_registry
                .get_driver_and_fs(source_entry.driver_id, &self.fs_pool)
                .map_err(|_| VfsError::InternalError)?;
            driver.prepare_close(source_entry.driver_handle, fs)?
        };
        if prepared_source_close.state.handle != source_entry.driver_handle
            || prepared_source_close.state.flags != source_entry.flags
            || prepared_source_close.state.mode != source_entry.mode
            || prepared_source_close.state.granted_rights != source_entry.granted_rights
        {
            return Err(VfsError::InternalError);
        }
        let claimed_info = ClaimedHandleInfo {
            delivery_id,
            handle: target_entry.handle,
            flags: target_entry.flags,
            mode: target_entry.mode,
            granted_rights: target_entry.granted_rights,
        };

        // This is the final registry reacquisition; it occurs before all
        // commits, so failure remains non-consuming.
        let (driver, fs) = self
            .driver_registry
            .get_driver_mut_and_fs_mut(source_entry.driver_id, &mut self.fs_pool)
            .map_err(|_| VfsError::InternalError)?;
        let _closed_source = driver.commit_prepared_close(prepared_source_close, fs);
        let _removed_source = self
            .open_files
            .commit_prepared_removal(prepared_source_removal);
        let _activated_target = self
            .open_files
            .commit_prepared_activation(prepared_target_activation);
        let _claimed_delivery = self.delivery_table.commit_move_terminal(
            prepared_claim,
            crate::security::HandleDeliveryState::Claimed,
        );

        Ok(claimed_info)
    }

    /// Explicitly revoke a delegation by its ID.
    ///
    /// Only the source PID that created the delegation may revoke it.
    /// After revocation, the target handle will return `Revoked` on
    /// operations (close still permitted by target PID).
    ///
    /// Second revoke is idempotent (returns `Ok`).
    pub fn revoke_delegation(
        &mut self,
        source_pid: ProcessId,
        delegation_id: DelegationId,
    ) -> VfsResult<()> {
        let record = self.delegation_table.resolve(delegation_id)?;
        if record.source_pid != source_pid {
            return Err(VfsError::PermissionDenied);
        }
        // Idempotent: if already revoked, still return success.
        self.delegation_table.revoke(delegation_id)
    }

    /// Look up an open file entry for close operations.
    ///
    /// Close is permitted even for revoked or delegated handles (by the
    /// PID owner). This skips epoch and delegation validation but still
    /// checks PID ownership.
    fn lookup_handle_for_close(
        &self,
        handle: VfsHandle,
        pid: ProcessId,
    ) -> VfsResult<OpenFileEntry> {
        let entry = self.open_files.get(handle).ok_or(VfsError::BadHandle)?;
        if entry.pid != pid {
            return Err(VfsError::BadHandle);
        }
        if entry.activation_state == HandleActivationState::PendingDelivery {
            return Err(VfsError::BadHandle);
        }
        Ok(*entry)
    }

    // -- cleanup API --------------------------------------------------------

    /// Clean up all resources held by a process.
    ///
    /// This operation:
    /// 1. Closes all `VfsHandle`s belonging to the PID (including revoked ones).
    /// 2. Closes corresponding `DriverHandle`s.
    /// 3. Unbinds the PID from its namespace.
    /// 4. Unbinds the PID from its security context (does **not** remove
    ///    the context if shared).
    ///
    /// The operation is infallible after validation — it continues past
    /// individual handle close failures and returns a [`CleanupReport`].
    ///
    /// # Errors
    ///
    /// Returns `Err` only if the PID is not bound to a namespace or
    /// security context at the start.  Handle close errors are accumulated
    /// but do not abort the operation.
    pub fn cleanup_process(&mut self, pid: ProcessId) -> VfsResult<CleanupReport> {
        let mut report = CleanupReport::new();

        // Phase 0A: snapshot pending deliveries.
        let mut pending_delivery_ids =
            [crate::security::HandleDeliveryId::new(0); crate::security::VFS_MAX_HANDLE_DELIVERIES];
        let mut pending_source_pids =
            [ProcessId::new(0); crate::security::VFS_MAX_HANDLE_DELIVERIES];
        let pending_delivery_count = self.delivery_table.collect_pending_by_process(
            pid,
            &mut pending_delivery_ids,
            &mut pending_source_pids,
        );

        // Phase 0B: transactional cancellation.
        for index in 0..pending_delivery_count {
            let delivery_id = pending_delivery_ids[index];
            let stored_source_pid = pending_source_pids[index];

            match self.cancel_handle_delivery(stored_source_pid, delivery_id) {
                Ok(()) => {
                    report.cancelled_deliveries = report.cancelled_deliveries.saturating_add(1);
                }
                Err(_) => {
                    report.failed_delivery_cancellations =
                        report.failed_delivery_cancellations.saturating_add(1);
                }
            }
        }

        // Phase 0C: failure barrier.
        if report.failed_delivery_cancellations != 0 {
            return Ok(report);
        }

        self.delivery_table.cleanup_terminal_receipts(pid);

        // Phase 1: Revoke all delegations where this PID is the source.
        let mut del_ids = [DelegationId::new(0); VFS_MAX_DELEGATIONS];
        let del_count = self
            .delegation_table
            .collect_by_source_pid(pid, &mut del_ids);
        for &did in del_ids.iter().take(del_count) {
            if self.delegation_table.revoke(did).is_ok() {
                report.revoked_delegations = report.revoked_delegations.wrapping_add(1);
            }
        }

        // Phase 2: Remove delegation records where this PID is the target,
        // and close the associated handles.
        let mut target_del_ids = [DelegationId::new(0); VFS_MAX_DELEGATIONS];
        let target_del_count = self
            .delegation_table
            .collect_by_target_pid(pid, &mut target_del_ids);
        for &did in target_del_ids.iter().take(target_del_count) {
            if self.delegation_table.remove(did).is_ok() {
                report.removed_delegations = report.removed_delegations.wrapping_add(1);
            }
        }

        // Phase 3: Collect all open handles belonging to this PID (including
        // revoked) into a local array to avoid borrow conflicts with the driver.
        let mut handles = [VfsHandle::INVALID; VFS_MAX_OPEN_FILES];
        let handle_count = self
            .open_files
            .collect_active_handles_by_pid(pid, &mut handles);

        for &handle in handles.iter().take(handle_count) {
            // Close in open file table.
            if let Ok(entry) = self.open_files.close(handle) {
                // Close the driver handle, if possible.
                if let Ok((driver, fs)) = self
                    .driver_registry
                    .get_driver_mut_and_fs_mut(entry.driver_id, &mut self.fs_pool)
                {
                    let _ = driver.close(entry.driver_handle, fs);
                }
                report.closed_handles = report.closed_handles.wrapping_add(1);
            }
        }

        // Unbind from namespace.
        if self.process_namespaces.unbind_process(pid).is_ok() {
            report.namespace_unbound = true;
        }

        // Save the context ID before unbinding (resolve will fail after).
        let sec_ctx_id = self
            .process_security
            .binding_table()
            .resolve_process_context(pid)
            .ok();

        // Unbind from security context (does not remove shared contexts).
        if self.process_security.unbind(pid).is_ok() {
            report.security_unbound = true;
        }

        // Try to reclaim the private context if no handles reference it.
        if let Some(ctx_id) = sec_ctx_id {
            if !self.open_files.has_any_handle_for_context(ctx_id)
                && !self.delegation_table.has_context_reference(ctx_id)
            {
                let _ = self.process_security.try_reclaim_context(ctx_id);
            }
        }

        Ok(report)
    }

    // -- convenience helpers ------------------------------------------------

    /// Create a new namespace in the server.
    pub fn create_namespace(
        &mut self,
        root_path: NormalizedPath,
        flags: NamespaceFlags,
    ) -> VfsResult<NamespaceId> {
        self.namespace_table.create_namespace(root_path, flags)
    }

    /// Mount a filesystem visible in the given namespace.
    pub fn mount_in_namespace(
        &mut self,
        ns_id: NamespaceId,
        path: NormalizedPath,
        driver_id: FsDriverId,
        flags: MountFlags,
    ) -> VfsResult<MountId> {
        let ns = self.namespace_table.get_mut(ns_id)?;
        ns.mount(path, driver_id, flags, &mut self.mount_registry)
    }

    /// Bind a process to a namespace.
    pub fn bind_process_to_namespace(
        &mut self,
        pid: ProcessId,
        ns_id: NamespaceId,
    ) -> VfsResult<()> {
        self.process_namespaces.bind_process(pid, ns_id)
    }

    /// Register a mock driver (allocates a filesystem from the pool).
    pub fn register_driver(
        &mut self,
        driver_id: FsDriverId,
        driver: MockFsDriver,
    ) -> VfsResult<()> {
        self.driver_registry
            .register_mock_driver(driver_id, driver, &mut self.fs_pool)?;
        // A reused slot must not inherit a previous block registration.
        if let Some(idx) = self.driver_registry.find_slot(driver_id) {
            self.block_slots[idx] = false;
        }
        Ok(())
    }

    /// Register a block-backed driver over an owned D1 sector image.
    ///
    /// Allocates a mock driver and filesystem from the pool exactly
    /// like [`VfsServer::register_driver`], seeds the filesystem
    /// from the image sectors via [`D1BlockDriver::seed`], and
    /// attaches the backing to the driver so every mutating driver
    /// operation flushes back to the sectors before returning (see
    /// [`D1BlockDriver`]). Mount and namespace setup afterwards
    /// is the caller's, identical to a mock driver.
    ///
    /// The driver owns the image while registered. Extract it with
    /// [`VfsServer::take_block_driver_image`] (or inspect it through
    /// [`VfsServer::block_driver_image`]) and register it on a fresh
    /// server to reopen the persisted state.
    ///
    /// # Errors
    ///
    /// Propagates registration errors (`AlreadyExists`,
    /// `TooManyDrivers`) and seed errors (`InvalidInput`, `IoError`,
    /// `FileTooLarge`). On any error the half-registered driver is
    /// rolled back, so the id and slot stay reusable.
    pub fn register_block_driver(
        &mut self,
        driver_id: FsDriverId,
        image: D1SectorImage,
    ) -> VfsResult<()> {
        let backing = D1BlockDriver::new(image)?;
        if let Err(e) = self.register_driver(driver_id, MockFsDriver::new()) {
            return Err(e);
        }
        let idx = match self.driver_registry.find_slot(driver_id) {
            Some(idx) => idx,
            None => return Err(VfsError::DriverNotFound),
        };
        let seeded = match self.fs_pool.get_mut(idx) {
            Ok(fs) => backing.seed(fs),
            Err(e) => Err(e),
        };
        if let Err(e) = seeded {
            let _ = self
                .driver_registry
                .unregister_driver(driver_id, &mut self.fs_pool);
            self.block_slots[idx] = false;
            return Err(e);
        }
        // Attach the backing to the driver itself: the in-process
        // transport calls driver read/write directly (bypassing the
        // `handle_*` methods), so write-through must live in the
        // driver's mutating operations, not only in handler tails.
        // The driver holds the one live copy of the sectors; the
        // slot flag is only the registration record.
        match self.driver_registry.get_driver_mut(driver_id) {
            Ok(driver) => driver.set_block_backing(Some(backing)),
            Err(e) => {
                let _ = self
                    .driver_registry
                    .unregister_driver(driver_id, &mut self.fs_pool);
                return Err(e);
            }
        }
        self.block_slots[idx] = true;
        Ok(())
    }

    /// Unregister a driver and drop any block backing for its slot.
    ///
    /// The sector image leaves with the driver and is not modified;
    /// unmounting does not flush. Prefer this over
    /// `driver_registry_mut().unregister_driver`, which cannot clear
    /// the registration flag parallel to the pool. Extract the
    /// image first with [`VfsServer::take_block_driver_image`] if
    /// it must survive.
    pub fn unregister_block_driver(&mut self, driver_id: FsDriverId) -> VfsResult<()> {
        let idx = self
            .driver_registry
            .find_slot(driver_id)
            .ok_or(VfsError::DriverNotFound)?;
        self.driver_registry
            .unregister_driver(driver_id, &mut self.fs_pool)?;
        self.block_slots[idx] = false;
        Ok(())
    }

    /// Return the sector image backing `driver_id`, if the driver
    /// was registered as block-backed and is still registered.
    pub fn block_driver_image(&self, driver_id: FsDriverId) -> Option<&D1SectorImage> {
        let driver = self.driver_registry.get_driver(driver_id).ok()?;
        driver.block_backing().map(|b| b.sectors())
    }

    /// Detach `driver_id`'s block backing and return its sector
    /// image, for reopening on a fresh server or serving through
    /// the standalone read-only transport. The driver stays
    /// registered as a plain mock driver (further mutations are
    /// not persisted); returns `None` if the driver has no backing.
    pub fn take_block_driver_image(
        &mut self,
        driver_id: FsDriverId,
    ) -> Option<D1SectorImage> {
        let idx = self.driver_registry.find_slot(driver_id)?;
        let driver = self.driver_registry.get_driver_mut(driver_id).ok()?;
        let backing = driver.take_block_backing()?;
        self.block_slots[idx] = false;
        Some(backing.into_sectors())
    }

    /// Flush `driver_id`'s filesystem back to its sector image.
    ///
    /// No-op (`Ok(())`) for drivers without a block backing. The
    /// block-backed driver's mutating operations already flush
    /// internally; this explicit form is the recovery point for
    /// changes made by directly borrowing the filesystem through
    /// [`VfsServer::get_driver_and_fs_mut`], which bypasses the
    /// driver operations.
    pub fn flush_block_driver(&mut self, driver_id: FsDriverId) -> VfsResult<()> {
        let (driver, fs) = self
            .driver_registry
            .get_driver_mut_and_fs_mut(driver_id, &mut self.fs_pool)?;
        driver.flush_block_backing(fs)
    }

    /// Convenience: get a driver and its filesystem by driver id (both mutable).
    pub fn get_driver_and_fs_mut(
        &mut self,
        driver_id: FsDriverId,
    ) -> VfsResult<(&mut MockFsDriver, &mut InMemoryMockFs)> {
        self.driver_registry
            .get_driver_mut_and_fs_mut(driver_id, &mut self.fs_pool)
    }

    /// Convenience: get a driver and its filesystem by driver id (immutable driver).
    pub fn get_driver_and_fs(
        &self,
        driver_id: FsDriverId,
    ) -> VfsResult<(&MockFsDriver, &InMemoryMockFs)> {
        self.driver_registry
            .get_driver_and_fs(driver_id, &self.fs_pool)
    }

    // -- request handlers ---------------------------------------------------

    /// Handle an `OP_OPEN` request.
    ///
    /// `path_bytes` simulates the raw path bytes that a real IPC
    /// implementation would copy from the caller's address space.
    pub fn handle_open(&mut self, req: &OpenRequest, path_bytes: &[u8]) -> OpenResponse {
        // Validate the request.
        if let Err(e) = req.validate() {
            return self.mk_err_open(req, e);
        }

        // Normalise the path.
        let normalised = match normalize_path_bytes(path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Resolve the caller's namespace.
        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Resolve path within namespace.
        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_open(req, e),
        };
        let resolution = match ns.resolve(&normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Resolve the caller's security credentials and context.
        let pid = req.header.pid;
        let creds = match self.process_security.resolve(pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_open(req, e),
        };
        let (sec_ctx_id, sec_epoch) = match self.resolve_security_context(pid) {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Look up the driver and its filesystem.
        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(resolution.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Authorise path traversal + target access.
        let rel = &resolution.relative_path;
        let (_node_sec, open_rights) = if fs.exists(rel) {
            // Existing node: check traverse on parents, then check operation.
            let node_id = match fs.lookup_authorized(rel, &creds) {
                Ok(id) => id,
                Err(e) => return self.mk_err_open(req, e),
            };
            let sec = match fs.get_node_security(node_id) {
                Ok(s) => s,
                Err(e) => return self.mk_err_open(req, e),
            };
            // Check the requested access on the existing node.
            if req.flags.can_read() || req.flags.is_directory() {
                let op = if req.flags.is_directory() {
                    AccessOperation::ListDirectory
                } else {
                    AccessOperation::ReadData
                };
                if let Err(e) = check_access(&creds, &sec, op) {
                    return self.mk_err_open(req, e);
                }
            }
            if req.flags.can_write() {
                if let Err(e) = check_access(&creds, &sec, AccessOperation::WriteData) {
                    return self.mk_err_open(req, e);
                }
            }
            let rights = compute_granted_open_rights(&creds, &sec, req.flags);
            (sec, rights)
        } else if req.flags.is_create() && !req.flags.is_empty() {
            // File does not exist but CREATE is set — authorise parent.
            let parent = match rel.parent() {
                Some(p) => p,
                None => return self.mk_err_open(req, VfsError::InvalidPath),
            };
            let parent_id = match fs.lookup_authorized(&parent, &creds) {
                Ok(id) => id,
                Err(e) => return self.mk_err_open(req, e),
            };
            let parent_sec = match fs.get_node_security(parent_id) {
                Ok(s) => s,
                Err(e) => return self.mk_err_open(req, e),
            };
            if let Err(e) = check_access(&creds, &parent_sec, AccessOperation::CreateFile) {
                return self.mk_err_open(req, e);
            }
            // The new file inherits the parent's DAC mode-ish but the
            // effective rights come from the process capabilites.
            (
                parent_sec,
                compute_granted_open_rights(&creds, &parent_sec, req.flags),
            )
        } else {
            return self.mk_err_open(req, VfsError::NotFound);
        };

        // OFT admission before driver mutation: a refused open
        // must never leave a created or truncated node behind.
        if let Err(e) = self.open_files.check_admission() {
            return self.mk_err_open(req, e);
        }

        // Open in the driver with the caller's identity.
        let driver_handle = match driver.open(
            rel,
            req.flags,
            req.mode,
            fs,
            creds.principal,
            creds.primary_group,
            open_rights,
        ) {
            Ok(h) => h,
            Err(e) => return self.mk_err_open(req, e),
        };

        // Allocate a server-side open file entry with granted rights
        // and security epoch snapshot.
        let handle = match self.open_files.allocate(
            req.header.pid,
            resolution.driver_id,
            driver_handle,
            req.flags,
            req.mode,
            open_rights,
            sec_ctx_id,
            sec_epoch,
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                // Rollback: close the driver handle.
                let _ = driver.close(driver_handle, fs);
                return self.mk_err_open(req, e);
            }
        };

        if handle == VfsHandle::INVALID {
            // Wave-10 parity: never emit a success reply carrying
            // INVALID (the client refuses it too). Unreachable today
            // because allocation rejects a zero counter.
            let _ = driver.close(driver_handle, fs);
            return self.mk_err_open(req, VfsError::InvalidInput);
        }

        let rsp = OpenResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Open,
                req.header.request_id,
                req.header.pid,
                OpenResponse::payload_size(),
            ),
            handle,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_open(req, e);
        }
        rsp
    }

    /// Handle an `OP_CLOSE` request.
    ///
    /// Close is permitted by the PID owner even if the handle has been
    /// revoked (i.e. epoch check is skipped for close).
    pub fn handle_close(&mut self, req: &CloseRequest) -> CloseResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_close(req, e);
        }

        // Check PID ownership (no epoch check — close allowed even when revoked).
        let entry = match self.lookup_handle_for_close(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_close(req, e),
        };

        if self
            .delivery_table
            .has_pending_move_source(req.header.pid, req.handle)
        {
            return self.mk_err_close(req, VfsError::Busy);
        }

        // If this is a delegated handle, also remove the delegation record.
        if let Some(did) = entry.delegation_id {
            let _ = self.delegation_table.remove(did);
        }

        if let Ok(closed) = self.open_files.close(req.handle) {
            if let Ok((driver, fs)) = self
                .driver_registry
                .get_driver_mut_and_fs_mut(closed.driver_id, &mut self.fs_pool)
            {
                let _ = driver.close(closed.driver_handle, fs);
            }
        }

        let rsp = CloseResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Close,
                req.header.request_id,
                req.header.pid,
                CloseResponse::payload_size(),
            ),
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_close(req, e);
        }
        rsp
    }

    /// Handle an `OP_READ` request.
    ///
    /// Reads data from the driver into `dest` (a caller-provided buffer).
    /// The number of bytes actually read is returned in the response.
    pub fn handle_read(&mut self, req: &ReadRequest, dest: &mut [u8]) -> ReadResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_read(req, e);
        }

        let entry = match self.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_read(req, e),
        };

        // Check that the handle was granted read rights at open time.
        if !entry.granted_rights.contains(VfsRights::READ_DATA) {
            return self.mk_err_read(req, VfsError::PermissionDenied);
        }

        // Also check the open flags as before (local sanity check).
        if !entry.flags.can_read() {
            return self.mk_err_read(req, VfsError::PermissionDenied);
        }

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(entry.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_read(req, e),
        };

        let bytes = match driver.read(entry.driver_handle, dest, fs) {
            Ok(n) => n,
            Err(e) => return self.mk_err_read(req, e),
        };
        if bytes > dest.len() as u64 {
            // Wave-10 parity: an overrun count is a malformed success
            // body (the client refuses it); downgrade to a typed error.
            return self.mk_err_read(req, VfsError::InvalidInput);
        }

        let rsp = ReadResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Read,
                req.header.request_id,
                req.header.pid,
                ReadResponse::payload_size(),
            ),
            bytes,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_read(req, e);
        }
        rsp
    }

    /// Handle an `OP_WRITE` request.
    ///
    /// Writes data from `src` (caller-provided buffer) to the file via
    /// the driver.
    pub fn handle_write(&mut self, req: &WriteRequest, src: &[u8]) -> WriteResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_write(req, e);
        }

        let entry = match self.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_write(req, e),
        };

        // Check granted write rights + open flags.
        if !entry.granted_rights.contains(VfsRights::WRITE_DATA) {
            return self.mk_err_write(req, VfsError::PermissionDenied);
        }
        if !entry.flags.can_write() {
            return self.mk_err_write(req, VfsError::PermissionDenied);
        }

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(entry.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_write(req, e),
        };

        let bytes = match driver.write(entry.driver_handle, src, fs) {
            Ok(n) => n,
            Err(e) => return self.mk_err_write(req, e),
        };
        if bytes > src.len() as u64 {
            return self.mk_err_write(req, VfsError::InvalidInput);
        }

        let rsp = WriteResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
                WriteResponse::payload_size(),
            ),
            bytes,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_write(req, e);
        }
        rsp
    }

    /// Handle an `OP_SEEK` request.
    pub fn handle_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_seek(req, e);
        }

        let entry = match self.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_seek(req, e),
        };

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(entry.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_seek(req, e),
        };

        let offset = match driver.seek(entry.driver_handle, req.offset, req.whence, fs) {
            Ok(o) => o,
            Err(e) => return self.mk_err_seek(req, e),
        };
        let offset = offset as i64;
        if offset < 0 {
            // Includes a wrapped `u64` offset above `i64::MAX`.
            return self.mk_err_seek(req, VfsError::InvalidInput);
        }

        let rsp = SeekResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Seek,
                req.header.request_id,
                req.header.pid,
                SeekResponse::payload_size(),
            ),
            offset,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_seek(req, e);
        }
        rsp
    }

    /// Handle an `OP_STAT` request.
    pub fn handle_stat(&mut self, req: &StatRequest) -> StatResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_stat(req, e);
        }

        let entry = match self.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_stat(req, e),
        };

        // Check that the handle was granted READ_METADATA.
        if !entry.granted_rights.contains(VfsRights::READ_METADATA) {
            return self.mk_err_stat(req, VfsError::PermissionDenied);
        }

        let (driver, fs) = match self
            .driver_registry
            .get_driver_and_fs(entry.driver_id, &self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_stat(req, e),
        };

        let stat = match driver.stat(entry.driver_handle, fs) {
            Ok(s) => s,
            Err(e) => return self.mk_err_stat(req, e),
        };

        let rsp = StatResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Stat,
                req.header.request_id,
                req.header.pid,
                StatResponse::payload_size(),
            ),
            stat,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_stat(req, e);
        }
        rsp
    }

    /// Handle a `ReadDir` request.
    ///
    /// Returns one directory entry at a time.  When there are no more
    /// entries (EOF), `has_entry` is cleared and `end_of_dir` is set.
    pub fn handle_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_readdir(req, e);
        }

        let open_entry = match self.lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(e) => return self.mk_err_readdir(req, e),
        };

        // First determine the nature of the handle via the driver.
        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(open_entry.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_readdir(req, e),
        };

        // Stat the handle to check if it is a directory.
        let st = match driver.stat(open_entry.driver_handle, fs) {
            Ok(s) => s,
            Err(e) => return self.mk_err_readdir(req, e),
        };
        if st.file_type != FileType::Dir {
            return self.mk_err_readdir(req, VfsError::NotDirectory);
        }

        // Check that the handle was granted LIST_DIRECTORY.
        if !open_entry
            .granted_rights
            .contains(VfsRights::LIST_DIRECTORY)
        {
            return self.mk_err_readdir(req, VfsError::PermissionDenied);
        }

        match driver.readdir(open_entry.driver_handle, fs) {
            Ok(Some(dir_entry)) => {
                let rsp = ReadDirResponse {
                    header: VfsReplyHeader::ok(
                        VfsOpcode::ReadDir,
                        req.header.request_id,
                        req.header.pid,
                        ReadDirResponse::payload_size(),
                    ),
                    entry: dir_entry,
                    has_entry: 1,
                    end_of_dir: 0,
                    reserved: 0,
                };
                // `validate()` bounds the entry (name_len, reserved,
                // trailing bytes) but does not judge the name itself:
                // the walker owns name semantics (wave-9 decision).
                if let Err(e) = rsp.validate() {
                    return self.mk_err_readdir(req, e);
                }
                rsp
            }
            Ok(None) => {
                let rsp = ReadDirResponse {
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
                        name: [0u8; VFS_DIRENT_NAME_MAX],
                    },
                    has_entry: 0,
                    end_of_dir: 1,
                    reserved: 0,
                };
                // EOF shape: `validate()` dispatches the empty entry
                // through `VfsDirEntry::validate_eof`.
                if let Err(e) = rsp.validate() {
                    return self.mk_err_readdir(req, e);
                }
                rsp
            }
            Err(e) => self.mk_err_readdir(req, e),
        }
    }

    /// Handle an `OP_CREATE` request.
    pub fn handle_create(
        &mut self,
        req: &crate::ipc::CreateRequest,
        path_bytes: &[u8],
    ) -> crate::ipc::CreateResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_create(req, e);
        }

        let normalised = match normalize_path_bytes(path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_create(req, e),
        };

        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_create(req, e),
        };

        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_create(req, e),
        };
        let resolution = match ns.resolve(&normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_create(req, e),
        };

        // Resolve credentials and context first (before borrowing driver).
        let creds = match self.process_security.resolve(req.header.pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_create(req, e),
        };
        let (sec_ctx_id, sec_epoch) = match self.resolve_security_context(req.header.pid) {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_create(req, e),
        };

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(resolution.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_create(req, e),
        };
        let rel = &resolution.relative_path;
        let parent = match rel.parent() {
            Some(p) => p,
            None => return self.mk_err_create(req, VfsError::InvalidPath),
        };
        let parent_id = match fs.lookup_authorized(&parent, &creds) {
            Ok(id) => id,
            Err(e) => return self.mk_err_create(req, e),
        };
        let parent_sec = match fs.get_node_security(parent_id) {
            Ok(s) => s,
            Err(e) => return self.mk_err_create(req, e),
        };
        if let Err(e) = check_access(&creds, &parent_sec, AccessOperation::CreateFile) {
            return self.mk_err_create(req, e);
        }

        let open_rights = compute_granted_open_rights(&creds, &parent_sec, req.flags);

        // OFT admission before driver mutation: a refused create
        // must never leave a created node behind.
        if let Err(e) = self.open_files.check_admission() {
            return self.mk_err_create(req, e);
        }

        let driver_handle = match driver.create(
            rel,
            req.flags,
            req.mode,
            fs,
            creds.principal,
            creds.primary_group,
            open_rights,
        ) {
            Ok(h) => h,
            Err(e) => return self.mk_err_create(req, e),
        };

        let handle = match self.open_files.allocate(
            req.header.pid,
            resolution.driver_id,
            driver_handle,
            req.flags,
            req.mode,
            open_rights,
            sec_ctx_id,
            sec_epoch,
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                let _ = driver.close(driver_handle, fs);
                return self.mk_err_create(req, e);
            }
        };

        if handle == VfsHandle::INVALID {
            let _ = driver.close(driver_handle, fs);
            return self.mk_err_create(req, VfsError::InvalidInput);
        }

        let rsp = crate::ipc::CreateResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Create,
                req.header.request_id,
                req.header.pid,
                crate::ipc::CreateResponse::payload_size(),
            ),
            handle,
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_create(req, e);
        }
        rsp
    }

    /// Handle an `OP_MKDIR` request.
    pub fn handle_mkdir(
        &mut self,
        req: &crate::ipc::MkdirRequest,
        path_bytes: &[u8],
    ) -> crate::ipc::MkdirResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_mkdir(req, e);
        }

        let normalised = match normalize_path_bytes(path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_mkdir(req, e),
        };

        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_mkdir(req, e),
        };

        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_mkdir(req, e),
        };
        let resolution = match ns.resolve(&normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_mkdir(req, e),
        };

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(resolution.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_mkdir(req, e),
        };

        // Resolve credentials and authorise MKDIR on the parent directory.
        let creds = match self.process_security.resolve(req.header.pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_mkdir(req, e),
        };
        let rel = &resolution.relative_path;
        let parent = match rel.parent() {
            Some(p) => p,
            None => return self.mk_err_mkdir(req, VfsError::InvalidPath),
        };
        let parent_id = match fs.lookup_authorized(&parent, &creds) {
            Ok(id) => id,
            Err(e) => return self.mk_err_mkdir(req, e),
        };
        let parent_sec = match fs.get_node_security(parent_id) {
            Ok(s) => s,
            Err(e) => return self.mk_err_mkdir(req, e),
        };
        if let Err(e) = check_access(&creds, &parent_sec, AccessOperation::CreateDirectory) {
            return self.mk_err_mkdir(req, e);
        }

        if let Err(e) = driver.mkdir(rel, req.mode, fs, creds.principal, creds.primary_group) {
            return self.mk_err_mkdir(req, e);
        }

        let rsp = crate::ipc::MkdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Mkdir,
                req.header.request_id,
                req.header.pid,
                crate::ipc::MkdirResponse::payload_size(),
            ),
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_mkdir(req, e);
        }
        rsp
    }

    /// Handle an `OP_UNLINK` request.
    pub fn handle_unlink(
        &mut self,
        req: &crate::ipc::UnlinkRequest,
        path_bytes: &[u8],
    ) -> crate::ipc::UnlinkResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_unlink(req, e);
        }

        let normalised = match normalize_path_bytes(path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_unlink(req, e),
        };

        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_unlink(req, e),
        };

        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_unlink(req, e),
        };
        let resolution = match ns.resolve(&normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_unlink(req, e),
        };

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(resolution.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_unlink(req, e),
        };

        // Resolve credentials and authorise UNLINK on the parent directory.
        let creds = match self.process_security.resolve(req.header.pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_unlink(req, e),
        };
        let rel = &resolution.relative_path;
        let (_target_id, parent_sec) = match rel.parent() {
            Some(parent) => {
                let parent_id = match fs.lookup_authorized(&parent, &creds) {
                    Ok(id) => id,
                    Err(e) => return self.mk_err_unlink(req, e),
                };
                let sec = match fs.get_node_security(parent_id) {
                    Ok(s) => s,
                    Err(e) => return self.mk_err_unlink(req, e),
                };
                (parent_id, sec)
            }
            None => {
                // Root of the mount — check the node itself.
                let root_id = match fs.lookup_authorized(rel, &creds) {
                    Ok(id) => id,
                    Err(e) => return self.mk_err_unlink(req, e),
                };
                let sec = match fs.get_node_security(root_id) {
                    Ok(s) => s,
                    Err(e) => return self.mk_err_unlink(req, e),
                };
                (root_id, sec)
            }
        };
        if let Err(e) = check_access(&creds, &parent_sec, AccessOperation::RemoveFile) {
            return self.mk_err_unlink(req, e);
        }

        if let Err(e) = driver.unlink(rel, fs) {
            return self.mk_err_unlink(req, e);
        }

        let rsp = crate::ipc::UnlinkResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Unlink,
                req.header.request_id,
                req.header.pid,
                crate::ipc::UnlinkResponse::payload_size(),
            ),
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_unlink(req, e);
        }
        rsp
    }

    /// Handle an `OP_RMDIR` request.
    pub fn handle_rmdir(
        &mut self,
        req: &crate::ipc::RmdirRequest,
        path_bytes: &[u8],
    ) -> crate::ipc::RmdirResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_rmdir(req, e);
        }

        let normalised = match normalize_path_bytes(path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_rmdir(req, e),
        };

        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_rmdir(req, e),
        };

        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_rmdir(req, e),
        };

        let resolution = match ns.resolve(&normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_rmdir(req, e),
        };

        // Reject if the path is exactly a mount point.
        if resolution.relative_path.is_empty() {
            return self.mk_err_rmdir(req, VfsError::Busy);
        }

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(resolution.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_rmdir(req, e),
        };

        // Resolve credentials and authorise RMDIR on the parent directory.
        let creds = match self.process_security.resolve(req.header.pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_rmdir(req, e),
        };
        let rel = &resolution.relative_path;
        let parent = match rel.parent() {
            Some(p) => p,
            None => return self.mk_err_rmdir(req, VfsError::InvalidPath),
        };
        let parent_id = match fs.lookup_authorized(&parent, &creds) {
            Ok(id) => id,
            Err(e) => return self.mk_err_rmdir(req, e),
        };
        let parent_sec = match fs.get_node_security(parent_id) {
            Ok(s) => s,
            Err(e) => return self.mk_err_rmdir(req, e),
        };
        if let Err(e) = check_access(&creds, &parent_sec, AccessOperation::RemoveDirectory) {
            return self.mk_err_rmdir(req, e);
        }

        if let Err(e) = driver.rmdir(rel, fs) {
            return self.mk_err_rmdir(req, e);
        }

        let rsp = crate::ipc::RmdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Rmdir,
                req.header.request_id,
                req.header.pid,
                crate::ipc::RmdirResponse::payload_size(),
            ),
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_rmdir(req, e);
        }
        rsp
    }

    /// Handle an `OP_RENAME` request.
    ///
    /// Both paths must resolve to the same mounted filesystem.
    pub fn handle_rename(
        &mut self,
        req: &crate::ipc::RenameRequest,
        old_path_bytes: &[u8],
        new_path_bytes: &[u8],
    ) -> crate::ipc::RenameResponse {
        if let Err(e) = req.validate() {
            return self.mk_err_rename(req, e);
        }

        let old_normalised = match normalize_path_bytes(old_path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_rename(req, e),
        };
        let new_normalised = match normalize_path_bytes(new_path_bytes) {
            Ok(p) => p,
            Err(e) => return self.mk_err_rename(req, e),
        };

        let ns_id = match self.process_namespaces.resolve_namespace(req.header.pid) {
            Ok(id) => id,
            Err(e) => return self.mk_err_rename(req, e),
        };

        let ns = match self.namespace_table.get(ns_id) {
            Ok(ns) => ns,
            Err(e) => return self.mk_err_rename(req, e),
        };

        // Resolve both paths in the same namespace.
        let old_res = match ns.resolve(&old_normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_rename(req, e),
        };
        let new_res = match ns.resolve(&new_normalised, &self.mount_registry) {
            Ok(r) => r,
            Err(e) => return self.mk_err_rename(req, e),
        };

        // Cross-mount check.
        if old_res.driver_id != new_res.driver_id {
            return self.mk_err_rename(req, VfsError::CrossDevice);
        }

        let (driver, fs) = match self
            .driver_registry
            .get_driver_mut_and_fs_mut(old_res.driver_id, &mut self.fs_pool)
        {
            Ok(pair) => pair,
            Err(e) => return self.mk_err_rename(req, e),
        };

        // Resolve credentials and authorise RENAME.
        // Requires RemoveFile on the source parent and CreateFile on the
        // dest parent.
        let creds = match self.process_security.resolve(req.header.pid) {
            Ok(c) => *c,
            Err(e) => return self.mk_err_rename(req, e),
        };

        let old_rel = &old_res.relative_path;
        let new_rel = &new_res.relative_path;

        let old_parent = match old_rel.parent() {
            Some(p) => p,
            None => return self.mk_err_rename(req, VfsError::InvalidPath),
        };
        let old_parent_id = match fs.lookup_authorized(&old_parent, &creds) {
            Ok(id) => id,
            Err(e) => return self.mk_err_rename(req, e),
        };
        let old_parent_sec = match fs.get_node_security(old_parent_id) {
            Ok(s) => s,
            Err(e) => return self.mk_err_rename(req, e),
        };
        if let Err(e) = check_access(&creds, &old_parent_sec, AccessOperation::Rename) {
            return self.mk_err_rename(req, e);
        }

        let new_parent = match new_rel.parent() {
            Some(p) => p,
            None => return self.mk_err_rename(req, VfsError::InvalidPath),
        };
        let new_parent_id = match fs.lookup_authorized(&new_parent, &creds) {
            Ok(id) => id,
            Err(e) => return self.mk_err_rename(req, e),
        };
        let new_parent_sec = match fs.get_node_security(new_parent_id) {
            Ok(s) => s,
            Err(e) => return self.mk_err_rename(req, e),
        };
        if let Err(e) = check_access(&creds, &new_parent_sec, AccessOperation::Rename) {
            return self.mk_err_rename(req, e);
        }

        if let Err(e) = driver.rename(old_rel, new_rel, fs) {
            return self.mk_err_rename(req, e);
        }

        let rsp = crate::ipc::RenameResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Rename,
                req.header.request_id,
                req.header.pid,
                crate::ipc::RenameResponse::payload_size(),
            ),
        };
        if let Err(e) = rsp.validate() {
            return self.mk_err_rename(req, e);
        }
        rsp
    }

    // -- error response helpers ---------------------------------------------

    /// Build an error reply header and confirm it passes
    /// `VfsReplyHeader::validate`, falling back to `InternalError`.
    ///
    /// Wave-10 parity: error replies use the header-only gate, not the
    /// full typed `validate()`, because the plain-op typed validators
    /// encode the success payload shape (`payload_size` must equal the
    /// full payload) while the wire error shape is `payload_size == 0`
    /// with a zeroed body — the same split the wave-9 client applies
    /// (typed `validate()` on success bodies only). Bodies are zeroed
    /// by construction in each `mk_err_*` helper; this gate covers the
    /// header fields (ABI, opcode, result code, flags, reserved).
    fn checked_err_header(
        opcode: VfsOpcode,
        request_id: u64,
        pid: ProcessId,
        error: VfsError,
    ) -> VfsReplyHeader {
        let header = VfsReplyHeader::err(opcode, request_id, pid, error);
        if header.validate().is_ok() {
            header
        } else {
            VfsReplyHeader::err(opcode, request_id, pid, VfsError::InternalError)
        }
    }

    fn mk_err_open(&self, req: &OpenRequest, err: VfsError) -> OpenResponse {
        OpenResponse {
            header: Self::checked_err_header(
                VfsOpcode::Open,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            handle: VfsHandle::INVALID,
        }
    }

    fn mk_err_close(&self, req: &CloseRequest, err: VfsError) -> CloseResponse {
        CloseResponse {
            header: Self::checked_err_header(
                VfsOpcode::Close,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        }
    }

    fn mk_err_read(&self, req: &ReadRequest, err: VfsError) -> ReadResponse {
        ReadResponse {
            header: Self::checked_err_header(
                VfsOpcode::Read,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            bytes: 0,
        }
    }

    fn mk_err_write(&self, req: &WriteRequest, err: VfsError) -> WriteResponse {
        WriteResponse {
            header: Self::checked_err_header(
                VfsOpcode::Write,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            bytes: 0,
        }
    }

    fn mk_err_seek(&self, req: &SeekRequest, err: VfsError) -> SeekResponse {
        SeekResponse {
            header: Self::checked_err_header(
                VfsOpcode::Seek,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            offset: 0,
        }
    }

    fn mk_err_stat(&self, req: &StatRequest, err: VfsError) -> StatResponse {
        StatResponse {
            header: Self::checked_err_header(
                VfsOpcode::Stat,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            stat: FileStat::new(FileType::Unknown, 0, FileMode::empty(), 0),
        }
    }

    fn mk_err_readdir(&self, req: &ReadDirRequest, err: VfsError) -> ReadDirResponse {
        ReadDirResponse {
            header: Self::checked_err_header(
                VfsOpcode::ReadDir,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            entry: VfsDirEntry {
                file_type: FileType::Unknown,
                name_len: 0,
                reserved: 0,
                size: 0,
                name: [0u8; VFS_DIRENT_NAME_MAX],
            },
            has_entry: 0,
            end_of_dir: 0,
            reserved: 0,
        }
    }

    fn mk_err_create(
        &self,
        req: &crate::ipc::CreateRequest,
        err: VfsError,
    ) -> crate::ipc::CreateResponse {
        crate::ipc::CreateResponse {
            header: Self::checked_err_header(
                VfsOpcode::Create,
                req.header.request_id,
                req.header.pid,
                err,
            ),
            handle: VfsHandle::INVALID,
        }
    }

    fn mk_err_mkdir(
        &self,
        req: &crate::ipc::MkdirRequest,
        err: VfsError,
    ) -> crate::ipc::MkdirResponse {
        crate::ipc::MkdirResponse {
            header: Self::checked_err_header(
                VfsOpcode::Mkdir,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        }
    }

    fn mk_err_unlink(
        &self,
        req: &crate::ipc::UnlinkRequest,
        err: VfsError,
    ) -> crate::ipc::UnlinkResponse {
        crate::ipc::UnlinkResponse {
            header: Self::checked_err_header(
                VfsOpcode::Unlink,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        }
    }

    fn mk_err_rmdir(
        &self,
        req: &crate::ipc::RmdirRequest,
        err: VfsError,
    ) -> crate::ipc::RmdirResponse {
        crate::ipc::RmdirResponse {
            header: Self::checked_err_header(
                VfsOpcode::Rmdir,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        }
    }

    fn mk_err_rename(
        &self,
        req: &crate::ipc::RenameRequest,
        err: VfsError,
    ) -> crate::ipc::RenameResponse {
        crate::ipc::RenameResponse {
            header: Self::checked_err_header(
                VfsOpcode::Rename,
                req.header.request_id,
                req.header.pid,
                err,
            ),
        }
    }

    pub fn handle_offer_handle(
        &mut self,
        req: &crate::ipc::OfferHandleRequest,
    ) -> crate::ipc::OfferHandleResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_offer_handle(req, error);
        }
        let requested_rights = match crate::security::VfsRights::try_from_raw(req.requested_rights)
        {
            Ok(rights) => rights,
            Err(error) => return self.mk_err_offer_handle(req, error),
        };
        let offer_result = match req.delivery_mode {
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY => self.offer_delegated_handle_with_request(
                req.header.pid,
                req.source_handle,
                req.target_pid,
                requested_rights,
                req.header.request_id,
            ),
            crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE => self.offer_moved_handle_with_request(
                req.header.pid,
                req.source_handle,
                req.target_pid,
                requested_rights,
                req.header.request_id,
            ),
            _ => Err(VfsError::Unsupported),
        };
        match offer_result {
            Ok(delivery_id) => {
                let rsp = crate::ipc::OfferHandleResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::OfferHandle,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::OfferHandleResponse::payload_size(),
                    ),
                    delivery_id: delivery_id.to_raw(),
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_offer_handle(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_offer_handle(req, error),
        }
    }

    pub fn handle_claim_handle(
        &mut self,
        req: &crate::ipc::ClaimHandleRequest,
    ) -> crate::ipc::ClaimHandleResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_claim_handle(req, error);
        }
        let delivery_id = crate::security::HandleDeliveryId::new(req.delivery_id);
        match self.claim_handle_delivery(req.header.pid, delivery_id) {
            Ok(info) => {
                let rsp = crate::ipc::ClaimHandleResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::ClaimHandle,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::ClaimHandleResponse::payload_size(),
                    ),
                    handle: info.handle,
                    flags: info.flags.raw(),
                    granted_rights: info.granted_rights.to_raw(),
                    mode: info.mode.raw(),
                    reserved: [0; 6],
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_claim_handle(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_claim_handle(req, error),
        }
    }

    pub fn handle_cancel_handle(
        &mut self,
        req: &crate::ipc::CancelHandleRequest,
    ) -> crate::ipc::CancelHandleResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_cancel_handle(req, error);
        }
        match self.cancel_handle_delivery(
            req.header.pid,
            crate::security::HandleDeliveryId::new(req.delivery_id),
        ) {
            Ok(_) => {
                let rsp = crate::ipc::CancelHandleResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::CancelHandle,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::CancelHandleResponse::payload_size(),
                    ),
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_cancel_handle(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_cancel_handle(req, error),
        }
    }

    pub fn handle_observe_handle_move(
        &self,
        req: &crate::ipc::ObserveHandleMoveRequest,
    ) -> crate::ipc::ObserveHandleMoveResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_observe_handle_move(req, error);
        }
        let delivery_id = crate::security::HandleDeliveryId::new(req.delivery_id);
        let source_handle = VfsHandle::new(req.source_handle);
        match self.observe_moved_handle(req.header.pid, delivery_id, source_handle) {
            Ok(observation) => {
                let status = match observation {
                    HandleMoveObservation::Pending => crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING,
                    HandleMoveObservation::Claimed => crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
                    HandleMoveObservation::Cancelled => {
                        crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
                    }
                };
                let rsp = crate::ipc::ObserveHandleMoveResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::ObserveHandleMove,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::ObserveHandleMoveResponse::payload_size(),
                    ),
                    delivery_id: req.delivery_id,
                    source_handle: req.source_handle,
                    status,
                    reserved0: 0,
                    reserved1: 0,
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_observe_handle_move(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_observe_handle_move(req, error),
        }
    }

    pub fn handle_acknowledge_handle_move(
        &mut self,
        req: &crate::ipc::AcknowledgeHandleMoveRequest,
    ) -> crate::ipc::AcknowledgeHandleMoveResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_acknowledge_handle_move(req, error);
        }
        match self.acknowledge_moved_handle(
            req.header.pid,
            crate::security::HandleDeliveryId::new(req.delivery_id),
            VfsHandle::new(req.source_handle),
            req.status,
        ) {
            Ok(()) => {
                let rsp = crate::ipc::AcknowledgeHandleMoveResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::AcknowledgeHandleMove,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::AcknowledgeHandleMoveResponse::payload_size(),
                    ),
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_acknowledge_handle_move(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_acknowledge_handle_move(req, error),
        }
    }

    pub fn handle_acknowledge_handle_claim(
        &mut self,
        req: &crate::ipc::AcknowledgeHandleClaimRequest,
    ) -> crate::ipc::AcknowledgeHandleClaimResponse {
        if let Err(error) = req.validate() {
            return self.mk_err_acknowledge_handle_claim(req, error);
        }
        match self.acknowledge_handle_claim(
            req.header.pid,
            crate::security::HandleDeliveryId::new(req.delivery_id),
            VfsHandle::new(req.target_handle),
        ) {
            Ok(()) => {
                let rsp = crate::ipc::AcknowledgeHandleClaimResponse {
                    header: crate::ipc::VfsReplyHeader::ok(
                        crate::ipc::VfsOpcode::AcknowledgeHandleClaim,
                        req.header.request_id,
                        req.header.pid,
                        crate::ipc::AcknowledgeHandleClaimResponse::payload_size(),
                    ),
                };
                if let Err(e) = rsp.validate() {
                    return self.mk_err_acknowledge_handle_claim(req, e);
                }
                rsp
            }
            Err(error) => self.mk_err_acknowledge_handle_claim(req, error),
        }
    }

    fn mk_err_offer_handle(
        &self,
        req: &crate::ipc::OfferHandleRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::OfferHandleResponse {
        crate::ipc::OfferHandleResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::OfferHandle,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            delivery_id: 0,
        }
    }

    fn mk_err_claim_handle(
        &self,
        req: &crate::ipc::ClaimHandleRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::ClaimHandleResponse {
        crate::ipc::ClaimHandleResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::ClaimHandle,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            handle: crate::types::VfsHandle::INVALID,
            flags: 0,
            granted_rights: 0,
            mode: 0,
            reserved: [0; 6],
        }
    }

    fn mk_err_cancel_handle(
        &self,
        req: &crate::ipc::CancelHandleRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::CancelHandleResponse {
        crate::ipc::CancelHandleResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::CancelHandle,
                req.header.request_id,
                req.header.pid,
                error,
            ),
        }
    }

    fn mk_err_observe_handle_move(
        &self,
        req: &crate::ipc::ObserveHandleMoveRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::ObserveHandleMoveResponse {
        crate::ipc::ObserveHandleMoveResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                req.header.request_id,
                req.header.pid,
                error,
            ),
            delivery_id: 0,
            source_handle: 0,
            status: 0,
            reserved0: 0,
            reserved1: 0,
        }
    }

    fn mk_err_acknowledge_handle_move(
        &self,
        req: &crate::ipc::AcknowledgeHandleMoveRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::AcknowledgeHandleMoveResponse {
        crate::ipc::AcknowledgeHandleMoveResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::AcknowledgeHandleMove,
                req.header.request_id,
                req.header.pid,
                error,
            ),
        }
    }

    fn mk_err_acknowledge_handle_claim(
        &self,
        req: &crate::ipc::AcknowledgeHandleClaimRequest,
        error: crate::error::VfsError,
    ) -> crate::ipc::AcknowledgeHandleClaimResponse {
        crate::ipc::AcknowledgeHandleClaimResponse {
            header: Self::checked_err_header(
                crate::ipc::VfsOpcode::AcknowledgeHandleClaim,
                req.header.request_id,
                req.header.pid,
                error,
            ),
        }
    }
}

impl Default for VfsServer {
    fn default() -> Self {
        Self::new()
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
impl OpenFileTable {
    fn occupancy_for_test(&self) -> [bool; VFS_MAX_OPEN_FILES] {
        let mut occ = [false; VFS_MAX_OPEN_FILES];
        for (i, e) in self.entries.iter().enumerate() {
            occ[i] = e.is_some();
        }
        occ
    }

    fn set_next_handle_for_test(&mut self, next: u64) {
        self.next_handle = next;
    }

    fn remove_for_test(&mut self, handle: VfsHandle) {
        for slot in self.entries.iter_mut() {
            if let Some(entry) = slot {
                if entry.handle == handle {
                    *slot = None;
                    return;
                }
            }
        }
    }

    fn fill_for_test(&mut self) {
        let dummy = OpenFileEntry {
            handle: VfsHandle::new(1),
            activation_state: HandleActivationState::Active,
            delivery_id: None,
            driver_id: FsDriverId(1),
            driver_handle: DriverHandle::new(1),
            flags: OpenFlags::empty(),
            mode: FileMode::empty(),
            pid: crate::types::ProcessId::new(1),
            granted_rights: VfsRights::from_raw_truncate(0),
            security_context_id: SecurityContextId::new(1),
            security_epoch: SecurityEpoch::new(1),
            delegation_id: None,
        };
        for entry in self.entries.iter_mut() {
            *entry = Some(dummy);
        }
    }

    #[cfg(test)]
    fn mark_pending_delivery_for_test(
        &mut self,
        handle: VfsHandle,
        delivery_id: crate::security::HandleDeliveryId,
    ) {
        let entry = self
            .entries
            .iter_mut()
            .find_map(|slot| slot.as_mut().filter(|entry| entry.handle == handle))
            .expect("test fixture handle must exist");

        entry.activation_state = HandleActivationState::PendingDelivery;
        entry.delivery_id = Some(delivery_id);
    }
}

#[cfg(test)]
impl DelegationTable {
    fn occupancy_for_test(&self) -> [bool; VFS_MAX_DELEGATIONS] {
        let mut occ = [false; VFS_MAX_DELEGATIONS];
        for (i, r) in self.records.iter().enumerate() {
            occ[i] = r.is_some();
        }
        occ
    }

    fn set_next_id_for_test(&mut self, next: u64) {
        self.next_id = next;
    }

    fn remove_for_test(&mut self, id: crate::server::DelegationId) {
        for slot in self.records.iter_mut() {
            if let Some(record) = slot {
                if record.delegation_id == id {
                    *slot = None;
                    return;
                }
            }
        }
    }

    fn fill_for_test(&mut self) {
        let dummy = DelegationRecord {
            delegation_id: DelegationId::new(1),
            source_pid: crate::types::ProcessId::new(1),
            target_pid: crate::types::ProcessId::new(2),
            source_handle: VfsHandle::new(1),
            source_context_id: SecurityContextId::new(1),
            source_context_epoch: SecurityEpoch::new(1),
            target_handle: VfsHandle::INVALID,
            granted_rights: VfsRights::from_raw_truncate(0),
            state: DelegationState::Active,
        };
        for record in self.records.iter_mut() {
            *record = Some(dummy);
        }
    }
}

#[cfg(test)]
impl HandleDeliveryTable {
    fn occupancy_for_test(&self) -> [bool; crate::security::VFS_MAX_HANDLE_DELIVERIES] {
        let mut occ = [false; crate::security::VFS_MAX_HANDLE_DELIVERIES];
        for (i, r) in self.records.iter().enumerate() {
            occ[i] = r.is_some();
        }
        occ
    }

    fn active_count_for_test(&self) -> usize {
        self.records.iter().filter(|r| r.is_some()).count()
    }

    fn set_next_id_for_test(&mut self, next: u64) {
        self.next_id = next;
    }

    fn fill_for_test(&mut self) {
        let dummy = crate::security::HandleDeliveryRecord {
            delivery_id: crate::security::HandleDeliveryId::new(1),
            mode: crate::security::HandleDeliveryMode::Copy,
            state: crate::security::HandleDeliveryState::Pending,
            source_pid: crate::types::ProcessId::new(1),
            target_pid: crate::types::ProcessId::new(2),
            source_handle: VfsHandle::new(1),
            source_context_id: SecurityContextId::new(1),
            source_epoch: SecurityEpoch::new(1),
            target_context_id: SecurityContextId::new(2),
            target_epoch: SecurityEpoch::new(2),
            target_handle: VfsHandle::INVALID,
            granted_rights: VfsRights::from_raw_truncate(0),
            offer_request_id: 0,
            source_terminal_acknowledged: true,
            target_claim_acknowledged: false,
        };
        for record in self.records.iter_mut() {
            *record = Some(dummy);
        }
    }

    fn resolve_mut_for_test(
        &mut self,
        id: crate::security::HandleDeliveryId,
    ) -> &mut crate::security::HandleDeliveryRecord {
        self.records
            .iter_mut()
            .flatten()
            .find(|record| record.delivery_id == id)
            .expect("test delivery record must exist")
    }
}

impl HandleDeliveryTable {
    pub(crate) fn resolve(
        &self,
        id: crate::security::HandleDeliveryId,
    ) -> Option<&crate::security::HandleDeliveryRecord> {
        self.records.iter().flatten().find(|r| r.delivery_id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{VfsMessageHeader, VFS_ABI_VERSION};
    use crate::mount::MountFlags;
    use crate::namespace::NamespaceFlags;
    use crate::path::normalize_path_bytes;
    use crate::security::{
        HandleDeliveryMode, HandleDeliveryState, SecurityContextId, SecurityEpoch,
    };
    use crate::types::{
        BufferRef, FileMode, FileType, OpenFlags, PathRef, ProcessId, SeekWhence, VfsHandle,
    };

    fn np(path: &str) -> NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    // -----------------------------------------------------------------------
    // ProcessNamespaceMap
    // -----------------------------------------------------------------------

    #[test]
    fn test_pnm_bind_resolve() {
        let mut map = ProcessNamespaceMap::new();
        assert!(map.is_empty());
        map.bind_process(ProcessId::new(1), NamespaceId(10))
            .unwrap();
        assert_eq!(map.len(), 1);
        assert!(map.contains_process(ProcessId::new(1)));
        assert_eq!(
            map.resolve_namespace(ProcessId::new(1)).unwrap(),
            NamespaceId(10)
        );
    }

    #[test]
    fn test_pnm_unbind() {
        let mut map = ProcessNamespaceMap::new();
        map.bind_process(ProcessId::new(1), NamespaceId(10))
            .unwrap();
        map.unbind_process(ProcessId::new(1)).unwrap();
        assert!(map.is_empty());
        assert!(!map.contains_process(ProcessId::new(1)));
    }

    #[test]
    fn test_pnm_unbind_not_bound_fails() {
        let mut map = ProcessNamespaceMap::new();
        assert_eq!(
            map.unbind_process(ProcessId::new(99)),
            Err(VfsError::ProcessNotBound)
        );
    }

    #[test]
    fn test_pnm_resolve_not_bound_fails() {
        let map = ProcessNamespaceMap::new();
        assert_eq!(
            map.resolve_namespace(ProcessId::new(99)),
            Err(VfsError::ProcessNotBound)
        );
    }

    #[test]
    fn test_pnm_update_binding() {
        let mut map = ProcessNamespaceMap::new();
        map.bind_process(ProcessId::new(1), NamespaceId(10))
            .unwrap();
        map.bind_process(ProcessId::new(1), NamespaceId(20))
            .unwrap();
        assert_eq!(map.len(), 1);
        assert_eq!(
            map.resolve_namespace(ProcessId::new(1)).unwrap(),
            NamespaceId(20)
        );
    }

    #[test]
    fn test_pnm_full() {
        let mut map = ProcessNamespaceMap::new();
        for i in 0..VFS_MAX_PROCESS_NAMESPACES {
            map.bind_process(ProcessId::new(i as u64), NamespaceId(1))
                .unwrap();
        }
        let result = map.bind_process(ProcessId::new(100), NamespaceId(1));
        assert_eq!(result, Err(VfsError::TooManyNamespaces));
    }

    // -----------------------------------------------------------------------
    // DriverRegistry
    // -----------------------------------------------------------------------

    #[test]
    fn test_driver_registry_register_get() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        assert!(reg.is_empty());
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        assert_eq!(reg.len(), 1);
        assert!(reg.get_driver_and_fs(FsDriverId(1), &pool).is_ok());
    }

    #[test]
    fn test_driver_registry_duplicate_fails() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        let result = reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool);
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_driver_registry_get_missing_fails() {
        let reg = DriverRegistry::new();
        let pool = FsPool::new();
        let result = reg.get_driver_and_fs(FsDriverId(99), &pool);
        assert!(result.is_err());
    }

    #[test]
    fn test_driver_registry_get_mut() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(5), MockFsDriver::new(), &mut pool)
            .unwrap();
        let (drv, fs) = reg
            .get_driver_mut_and_fs_mut(FsDriverId(5), &mut pool)
            .unwrap();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert!(h.is_valid());
    }

    #[test]
    fn test_driver_registry_unregister() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        reg.unregister_driver(FsDriverId(1), &mut pool).unwrap();
        assert!(reg.is_empty());
    }

    #[test]
    fn test_driver_registry_unregister_missing_fails() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        assert_eq!(
            reg.unregister_driver(FsDriverId(99), &mut pool),
            Err(VfsError::DriverNotFound)
        );
    }

    #[test]
    fn test_driver_registry_full() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        for i in 0..VFS_MAX_DRIVERS {
            reg.register_mock_driver(FsDriverId(i as u64), MockFsDriver::new(), &mut pool)
                .unwrap();
        }
        let result = reg.register_mock_driver(FsDriverId(99), MockFsDriver::new(), &mut pool);
        assert_eq!(result, Err(VfsError::TooManyDrivers));
    }

    // -----------------------------------------------------------------------
    // Driver/FS boundary regression tests (formerly unsafe boundary)
    // -----------------------------------------------------------------------

    #[test]
    fn test_boundary_driver_not_found() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        assert_eq!(
            reg.get_driver_mut_and_fs_mut(FsDriverId(99), &mut pool),
            Err(VfsError::DriverNotFound)
        );
    }

    #[test]
    fn test_boundary_unregister_frees_fs_slot() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        reg.unregister_driver(FsDriverId(1), &mut pool).unwrap();
        // The fs slot at index 0 should now be free — re-register a new driver
        // and confirm it gets a working fs.
        reg.register_mock_driver(FsDriverId(2), MockFsDriver::new(), &mut pool)
            .unwrap();
        let (drv, fs) = reg
            .get_driver_mut_and_fs_mut(FsDriverId(2), &mut pool)
            .unwrap();
        let _ = drv
            .open(
                &np("/test"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
    }

    #[test]
    fn test_boundary_reregister_works() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        for round in 0..3 {
            reg.register_mock_driver(FsDriverId(round), MockFsDriver::new(), &mut pool)
                .unwrap();
            let (drv, fs) = reg
                .get_driver_mut_and_fs_mut(FsDriverId(round), &mut pool)
                .unwrap();
            let _ = drv
                .open(
                    &np("/f"),
                    OpenFlags::RDONLY | OpenFlags::CREATE,
                    FileMode::new_regular(0o644),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                    VfsRights::ALL,
                )
                .unwrap();
            reg.unregister_driver(FsDriverId(round), &mut pool).unwrap();
        }
    }

    #[test]
    fn test_boundary_two_drivers_do_not_cross_fs() {
        let mut reg = DriverRegistry::new();
        let mut pool = FsPool::new();
        reg.register_mock_driver(FsDriverId(1), MockFsDriver::new(), &mut pool)
            .unwrap();
        reg.register_mock_driver(FsDriverId(2), MockFsDriver::new(), &mut pool)
            .unwrap();

        // Create a file in driver 1's fs.
        let (drv1, fs1) = reg
            .get_driver_mut_and_fs_mut(FsDriverId(1), &mut pool)
            .unwrap();
        let _ = drv1
            .open(
                &np("/fileA"),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                fs1,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();

        // Create a file in driver 2's fs.
        let (drv2, fs2) = reg
            .get_driver_mut_and_fs_mut(FsDriverId(2), &mut pool)
            .unwrap();
        let _ = drv2
            .open(
                &np("/fileB"),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                fs2,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();

        // Driver 1's fs should have /fileA, NOT /fileB.
        let (drv1_again, fs1_again) = reg
            .get_driver_mut_and_fs_mut(FsDriverId(1), &mut pool)
            .unwrap();
        let h = drv1_again
            .open(
                &np("/fileA"),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
                fs1_again,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv1_again.close(h, fs1_again).unwrap();
        assert_eq!(
            drv1_again.open(
                &np("/fileB"),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o644),
                fs1_again,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
            Err(VfsError::NotFound)
        );
    }

    // -----------------------------------------------------------------------
    // MockFsDriver
    // -----------------------------------------------------------------------

    /// Helper: create a fresh MockFsDriver and an InMemoryMockFs for tests.
    fn make_drv_and_fs() -> (MockFsDriver, InMemoryMockFs) {
        (MockFsDriver::new(), InMemoryMockFs::new())
    }

    #[test]
    fn test_driver_open_returns_incremental_handle() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h1 = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let h2 = drv
            .open(
                &np("/g"),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(h1, DriverHandle::new(1));
        assert_eq!(h2, DriverHandle::new(2));
        assert_eq!(drv.open_count(), 2);
    }

    #[test]
    fn test_driver_open_full_table_truncate_is_refused_without_data_loss() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let victim = np("/victim");
        fs.create_file(
            &victim,
            FileMode::new_regular(0o644),
            b"precious",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        for _ in 0..VFS_MAX_DRIVER_HANDLES {
            drv.open(
                &victim,
                OpenFlags::RDONLY,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        }
        assert_eq!(drv.open_count(), VFS_MAX_DRIVER_HANDLES);

        // Admission fails before mutation: no truncate, no new handle.
        let result = drv.open(
            &victim,
            OpenFlags::RDWR | OpenFlags::TRUNC,
            FileMode::empty(),
            &mut fs,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::ALL,
        );
        assert_eq!(result, Err(VfsError::TooManyOpenFilesGlobal));
        let id = fs.lookup(&victim).unwrap();
        assert_eq!(fs.file_size(id).unwrap(), 8);
        assert_eq!(drv.open_count(), VFS_MAX_DRIVER_HANDLES);
    }

    #[test]
    fn test_driver_open_full_table_create_is_refused_without_phantom_file() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let filler = np("/f");
        fs.create_file(
            &filler,
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        for _ in 0..VFS_MAX_DRIVER_HANDLES {
            drv.open(
                &filler,
                OpenFlags::RDONLY,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        }

        let fresh = np("/brand-new");
        let result = drv.open(
            &fresh,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
            &mut fs,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::ALL,
        );
        assert_eq!(result, Err(VfsError::TooManyOpenFilesGlobal));
        assert!(!fs.exists(&fresh));
    }

    #[test]
    fn test_server_driver_create_excl_matrix() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let victim = np("/victim");
        fs.create_file(
            &victim,
            FileMode::new_regular(0o644),
            b"precious",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        // CREATE|EXCL on an existing path refuses AlreadyExists before
        // truncation: data and handle table untouched.
        let result = drv.open(
            &victim,
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL | OpenFlags::TRUNC,
            FileMode::new_regular(0o644),
            &mut fs,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::ALL,
        );
        assert_eq!(result, Err(VfsError::AlreadyExists));
        let id = fs.lookup(&victim).unwrap();
        assert_eq!(fs.file_size(id).unwrap(), 8);
        assert_eq!(drv.open_count(), 0);

        // Plain CREATE on the existing path still opens it (unchanged).
        let h = drv
            .open(
                &victim,
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(h, &mut fs).unwrap();

        // EXCL without CREATE is ignored on an existing path (pinned
        // crate precedent, matching the block transport).
        let h = drv
            .open(
                &victim,
                OpenFlags::RDONLY | OpenFlags::EXCL,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(h, &mut fs).unwrap();

        // EXCL without CREATE on a missing path stays NotFound.
        let missing = np("/missing");
        assert_eq!(
            drv.open(
                &missing,
                OpenFlags::RDONLY | OpenFlags::EXCL,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
            Err(VfsError::NotFound)
        );

        // CREATE|EXCL on a missing path creates it.
        let fresh = np("/fresh");
        let h = drv
            .open(
                &fresh,
                OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert!(fs.exists(&fresh));
        drv.close(h, &mut fs).unwrap();
        assert_eq!(drv.open_count(), 0);
    }

    #[test]
    fn test_driver_close_removes_handle() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(h, &mut fs).unwrap();
        assert_eq!(drv.open_count(), 0);
    }

    #[test]
    fn test_driver_double_close_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(h, &mut fs).unwrap();
        assert_eq!(drv.close(h, &mut fs), Err(VfsError::BadHandle));
    }

    #[test]
    fn test_driver_read_returns_min() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.write(h, &[0xABu8; 200], &mut fs).unwrap();
        drv.seek(h, 0, SeekWhence::Set, &fs).unwrap();
        let mut buf1 = [0u8; 100];
        assert_eq!(drv.read(h, &mut buf1, &fs).unwrap(), 100);
        let mut buf2 = [0u8; 600];
        assert_eq!(drv.read(h, &mut buf2, &fs).unwrap(), 100);
    }

    #[test]
    fn test_driver_write_returns_len() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::WRONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(drv.write(h, &[0u8; 256], &mut fs).unwrap(), 256);
    }

    #[test]
    fn test_driver_cap_boundary_matrix() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/full"),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        // Exactly 4096 bytes: accepted, byte-identical on readback.
        let pattern: std::vec::Vec<u8> = (0..4096).map(|i| (i % 251) as u8).collect();
        assert_eq!(drv.write(h, &pattern, &mut fs).unwrap(), 4096);
        drv.seek(h, 0, SeekWhence::Set, &fs).unwrap();
        let mut readback = std::vec![0u8; 4096];
        assert_eq!(drv.read(h, &mut readback, &fs).unwrap(), 4096);
        assert_eq!(readback, pattern);

        // Crossing by one (seek 4095, len 2): typed refusal, the
        // handle offset stays put, and file bytes are unchanged.
        drv.seek(h, 4095, SeekWhence::Set, &fs).unwrap();
        assert_eq!(drv.write(h, b"XY", &mut fs), Err(VfsError::FileTooLarge));
        assert_eq!(drv.seek(h, 0, SeekWhence::Cur, &fs).unwrap(), 4095);
        drv.seek(h, 0, SeekWhence::Set, &fs).unwrap();
        let mut readback = std::vec![0u8; 4096];
        assert_eq!(drv.read(h, &mut readback, &fs).unwrap(), 4096);
        assert_eq!(readback, pattern);

        // 4097 bytes from offset 0: typed refusal, unchanged.
        drv.seek(h, 0, SeekWhence::Set, &fs).unwrap();
        assert_eq!(
            drv.write(h, &std::vec![0u8; 4097], &mut fs),
            Err(VfsError::FileTooLarge)
        );
        let id = fs.lookup(&np("/full")).unwrap();
        assert_eq!(fs.file_size(id).unwrap(), 4096);

        // Seek beyond the cap, then write: typed refusal.
        drv.seek(h, 5000, SeekWhence::Set, &fs).unwrap();
        assert_eq!(drv.write(h, b"x", &mut fs), Err(VfsError::FileTooLarge));
        assert_eq!(fs.file_size(id).unwrap(), 4096);

        // Read at EOF returns zero bytes.
        drv.seek(h, 4096, SeekWhence::Set, &fs).unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(drv.read(h, &mut buf, &fs).unwrap(), 0);
        drv.close(h, &mut fs).unwrap();
    }

    #[test]
    fn test_driver_seek_set() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let off = drv.seek(h, 42, SeekWhence::Set, &fs).unwrap();
        assert_eq!(off, 42);
    }

    #[test]
    fn test_driver_seek_cur() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.seek(h, 100, SeekWhence::Set, &fs).unwrap();
        let off = drv.seek(h, 50, SeekWhence::Cur, &fs).unwrap();
        assert_eq!(off, 150);
    }

    #[test]
    fn test_driver_seek_negative_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(
            drv.seek(h, -1, SeekWhence::Set, &fs),
            Err(VfsError::InvalidInput)
        );
    }

    #[test]
    fn test_driver_stat() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let st = drv.stat(h, &fs).unwrap();
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 0);
    }

    #[test]
    fn test_driver_invalid_handle_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        assert_eq!(
            drv.close(DriverHandle::INVALID, &mut fs),
            Err(VfsError::BadHandle)
        );
        let mut buf = [0u8; 10];
        assert_eq!(
            drv.read(DriverHandle::INVALID, &mut buf, &fs),
            Err(VfsError::BadHandle)
        );
        assert_eq!(
            drv.write(DriverHandle::INVALID, &buf, &mut fs),
            Err(VfsError::BadHandle)
        );
        assert_eq!(
            drv.seek(DriverHandle::INVALID, 0, SeekWhence::Set, &fs),
            Err(VfsError::BadHandle)
        );
        assert_eq!(
            drv.stat(DriverHandle::INVALID, &fs),
            Err(VfsError::BadHandle)
        );
        assert_eq!(
            drv.readdir(DriverHandle::INVALID, &fs),
            Err(VfsError::BadHandle)
        );
    }

    #[test]
    fn test_driver_open_directory_succeeds() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let d = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(drv.open_count(), 1);
        drv.close(d, &mut fs).unwrap();
        assert_eq!(drv.open_count(), 0);
    }

    #[test]
    fn test_driver_open_directory_without_directory_flag_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        assert_eq!(
            drv.open(
                &np("/"),
                OpenFlags::RDONLY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
            Err(VfsError::IsDirectory)
        );
    }

    #[test]
    fn test_driver_open_file_with_directory_flag_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        drv.open(
            &np("/f"),
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
            &mut fs,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::ALL,
        )
        .unwrap();
        assert_eq!(
            drv.open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
            Err(VfsError::NotDirectory)
        );
    }

    #[test]
    fn test_driver_read_dir_entries() {
        let (mut drv, mut fs) = make_drv_and_fs();
        // Create files in root
        fs.create_file(
            &np("/a"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/b"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/c"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let d = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();

        let e1 = drv.readdir(d, &fs).unwrap().unwrap();
        assert_eq!(e1.name_len, 1);
        assert_eq!(&e1.name[..1], b"a");

        let e2 = drv.readdir(d, &fs).unwrap().unwrap();
        assert_eq!(&e2.name[..1], b"b");

        let e3 = drv.readdir(d, &fs).unwrap().unwrap();
        assert_eq!(&e3.name[..1], b"c");

        assert!(drv.readdir(d, &fs).unwrap().is_none());

        drv.close(d, &mut fs).unwrap();
    }

    #[test]
    fn test_driver_readdir_on_file_handle_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let h = drv
            .open(
                &np("/f"),
                OpenFlags::RDONLY | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(drv.readdir(h, &fs), Err(VfsError::NotDirectory));
    }

    #[test]
    fn test_driver_read_write_on_directory_handle_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let d = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let mut buf = [0u8; 10];
        assert_eq!(drv.read(d, &mut buf, &fs), Err(VfsError::IsDirectory));
        assert_eq!(drv.write(d, &buf, &mut fs), Err(VfsError::IsDirectory));
    }

    #[test]
    fn test_driver_directory_stat() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let d = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let st = drv.stat(d, &fs).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
        assert_eq!(st.size, 0);
    }

    #[test]
    fn test_driver_directory_double_close_fails() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let d = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_regular(0o755),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(d, &mut fs).unwrap();
        assert_eq!(drv.close(d, &mut fs), Err(VfsError::BadHandle));
        assert_eq!(drv.readdir(d, &fs), Err(VfsError::BadHandle));
    }

    #[test]
    fn test_driver_stale_handle_rejected() {
        let (mut drv, mut fs) = make_drv_and_fs();

        // Create and open a file
        let h1 = drv
            .open(
                &np("/file1"),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();

        // Close it
        drv.close(h1, &mut fs).unwrap();

        // Open another file - gets a new handle
        let h2 = drv
            .open(
                &np("/file2"),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();

        // h1 is now stale - all operations should fail with BadHandle
        assert_eq!(drv.read(h1, &mut [0u8; 16], &fs), Err(VfsError::BadHandle));
        assert_eq!(drv.write(h1, &[0u8; 16], &mut fs), Err(VfsError::BadHandle));
        assert_eq!(
            drv.seek(h1, 0, SeekWhence::Set, &fs),
            Err(VfsError::BadHandle)
        );
        assert_eq!(drv.stat(h1, &fs), Err(VfsError::BadHandle));
        assert_eq!(drv.close(h1, &mut fs), Err(VfsError::BadHandle));

        // h2 should still work
        drv.write(h2, b"test", &mut fs).unwrap();
        drv.seek(h2, 0, SeekWhence::Set, &fs).unwrap();
        let mut buf = [0u8; 16];
        drv.read(h2, &mut buf, &fs).unwrap();
        assert_eq!(&buf[..4], b"test");
        drv.close(h2, &mut fs).unwrap();
    }

    // -----------------------------------------------------------------------
    // OpenFileTable
    // -----------------------------------------------------------------------

    #[test]
    fn test_oft_allocate_get_close() {
        let mut oft = OpenFileTable::new();
        assert!(oft.is_empty());
        let h = oft
            .allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(10),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        assert_eq!(oft.open_count(), 1);
        assert!(oft.get(h).is_some());
        let entry = oft.close(h).unwrap();
        assert_eq!(entry.driver_id, FsDriverId(1));
        assert!(oft.is_empty());
    }

    #[test]
    fn test_oft_double_close_fails() {
        let mut oft = OpenFileTable::new();
        let h = oft
            .allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(10),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        oft.close(h).unwrap();
        assert_eq!(oft.close(h), Err(VfsError::BadHandle));
    }

    #[test]
    fn test_oft_stale_handle_rejected() {
        let mut oft = OpenFileTable::new();
        // Allocate first handle
        let h1 = oft
            .allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(10),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        // Close it
        oft.close(h1).unwrap();
        // Allocate second handle
        let h2 = oft
            .allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(11),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        // h1 is stale
        assert_eq!(oft.get(h1), None);
        assert_eq!(oft.close(h1), Err(VfsError::BadHandle));
        // h2 should work
        assert!(oft.get(h2).is_some());
        oft.close(h2).unwrap();
    }

    #[test]
    fn test_oft_invalid_handle_fails() {
        let mut oft = OpenFileTable::new();
        assert!(oft.get(VfsHandle::INVALID).is_none());
        assert_eq!(oft.close(VfsHandle::INVALID), Err(VfsError::BadHandle));
    }

    #[test]
    fn test_oft_full() {
        let mut oft = OpenFileTable::new();
        for _ in 0..VFS_MAX_OPEN_FILES {
            oft.allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(1),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        }
        let result = oft.allocate(
            ProcessId::new(1),
            FsDriverId(1),
            DriverHandle::new(1),
            OpenFlags::RDONLY,
            FileMode::empty(),
            VfsRights::ALL,
            SecurityContextId::new(0),
            SecurityEpoch::new(0),
            None,
        );
        assert_eq!(result, Err(VfsError::TooManyOpenFilesGlobal));
    }

    #[test]
    fn test_oft_handle_counter_exhaustion() {
        let mut oft = OpenFileTable::new();
        // Force next_handle to u64::MAX - 1
        oft.next_handle = u64::MAX - 1;
        // Allocate should succeed (gets handle u64::MAX)
        let h = oft
            .allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(10),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            )
            .unwrap();
        oft.close(h).unwrap();
        // Now next_handle overflowed; checked_add(1) should fail
        assert_eq!(
            oft.allocate(
                ProcessId::new(1),
                FsDriverId(1),
                DriverHandle::new(10),
                OpenFlags::RDONLY,
                FileMode::empty(),
                VfsRights::ALL,
                SecurityContextId::new(0),
                SecurityEpoch::new(0),
                None,
            ),
            Err(VfsError::InternalError)
        );
    }

    // -----------------------------------------------------------------------
    // VfsServer — open flow
    // -----------------------------------------------------------------------

    /// Helper: build a server with namespace "/", pid 1 bound, root mount,
    /// and a registered driver.
    fn setup_server() -> (VfsServer, ProcessId, NamespaceId) {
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
        (srv, pid, ns_id)
    }

    fn make_open_req(
        pid: ProcessId,
        rid: u64,
        path_ptr: u64,
        path_len: u32,
        flags: OpenFlags,
        mode: FileMode,
    ) -> OpenRequest {
        OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, rid, pid, OpenRequest::payload_size()),
            path: PathRef::new(path_ptr, path_len),
            flags,
            mode,
            _pad: [0; 2],
        }
    }

    fn make_close_req(pid: ProcessId, rid: u64, handle: VfsHandle) -> CloseRequest {
        CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, rid, pid, CloseRequest::payload_size()),
            handle,
        }
    }

    fn make_read_req(
        pid: ProcessId,
        rid: u64,
        handle: VfsHandle,
        buf_ptr: u64,
        buf_len: u32,
    ) -> ReadRequest {
        ReadRequest {
            header: VfsMessageHeader::new(VfsOpcode::Read, rid, pid, ReadRequest::payload_size()),
            handle,
            buf: BufferRef::new(buf_ptr, buf_len),
        }
    }

    fn make_write_req(
        pid: ProcessId,
        rid: u64,
        handle: VfsHandle,
        buf_ptr: u64,
        buf_len: u32,
    ) -> WriteRequest {
        WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, rid, pid, WriteRequest::payload_size()),
            handle,
            buf: BufferRef::new(buf_ptr, buf_len),
        }
    }

    fn make_seek_req(
        pid: ProcessId,
        rid: u64,
        handle: VfsHandle,
        offset: i64,
        whence: SeekWhence,
    ) -> SeekRequest {
        SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, rid, pid, SeekRequest::payload_size()),
            handle,
            offset,
            whence,
            _pad: [0; 7],
        }
    }

    fn make_stat_req(pid: ProcessId, rid: u64, handle: VfsHandle) -> StatRequest {
        StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, rid, pid, StatRequest::payload_size()),
            handle,
        }
    }

    fn make_rmdir_req(
        pid: ProcessId,
        rid: u64,
        path_ptr: u64,
        path_len: u32,
        flags: u32,
    ) -> crate::ipc::RmdirRequest {
        crate::ipc::RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rmdir,
                rid,
                pid,
                crate::ipc::RmdirRequest::payload_size(),
            ),
            path: PathRef::new(path_ptr, path_len),
            flags,
            _pad: [0; 4],
        }
    }

    #[test]
    fn test_server_open_success() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/file");
        assert!(rsp.header.result.is_ok());
        assert!(rsp.handle.is_valid());
    }

    #[test]
    fn test_server_open_create_excl_refuses_existing_and_creates_missing() {
        let (mut srv, pid, _) = setup_server();

        // CREATE creates /f; write known bytes through the live handle.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let fh = rsp.handle;
        let wreq = make_write_req(pid, 2, fh, 0x3000, 8);
        let wrsp = srv.handle_write(&wreq, b"precious");
        assert!(wrsp.header.result.is_ok());

        // CREATE|EXCL|TRUNC on the existing path refuses with the typed
        // AlreadyExists code, carries INVALID, and truncates nothing:
        // the live handle still reads the original bytes back.
        let req = make_open_req(
            pid,
            3,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL | OpenFlags::TRUNC,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(rsp.header.result, VfsError::AlreadyExists.to_result_code());
        assert_eq!(rsp.handle, VfsHandle::INVALID);
        let sreq = make_seek_req(pid, 4, fh, 0, SeekWhence::Set);
        assert!(srv.handle_seek(&sreq).header.result.is_ok());
        let mut buf = [0u8; 8];
        let rreq = make_read_req(pid, 5, fh, 0x2000, 8);
        let rrsp = srv.handle_read(&rreq, &mut buf);
        assert!(rrsp.header.result.is_ok());
        assert_eq!(&buf, b"precious");

        // Plain CREATE on the existing path still opens (unchanged).
        let req = make_open_req(
            pid,
            6,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let creq = make_close_req(pid, 7, rsp.handle);
        assert!(srv.handle_close(&creq).header.result.is_ok());

        // EXCL without CREATE is ignored on an existing path (pinned).
        let req = make_open_req(
            pid,
            8,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::EXCL,
            FileMode::empty(),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let creq = make_close_req(pid, 9, rsp.handle);
        assert!(srv.handle_close(&creq).header.result.is_ok());

        // EXCL without CREATE on a missing path stays NotFound.
        let req = make_open_req(
            pid,
            10,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::EXCL,
            FileMode::empty(),
        );
        let rsp = srv.handle_open(&req, b"/nope");
        assert_eq!(rsp.header.result, VfsError::NotFound.to_result_code());
        assert_eq!(rsp.handle, VfsHandle::INVALID);

        // CREATE|EXCL on a missing path creates it; a second
        // CREATE|EXCL on the now-existing path refuses.
        let req = make_open_req(
            pid,
            11,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/g");
        assert!(rsp.header.result.is_ok());
        assert!(rsp.handle.is_valid());
        let req = make_open_req(
            pid,
            12,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/g");
        assert_eq!(rsp.header.result, VfsError::AlreadyExists.to_result_code());
        assert_eq!(rsp.handle, VfsHandle::INVALID);
    }

    #[test]
    fn test_server_open_no_namespace_fails() {
        let mut srv = VfsServer::new();
        let req = make_open_req(
            ProcessId::new(99),
            1,
            0x1000,
            5,
            OpenFlags::RDONLY,
            FileMode::empty(),
        );
        let rsp = srv.handle_open(&req, b"/file");
        assert!(rsp.header.result.is_err());
        assert_eq!(
            rsp.header.result,
            VfsError::ProcessNotBound.to_result_code()
        );
    }

    #[test]
    fn test_server_open_invalid_path_fails() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(pid, 1, 0x1000, 5, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_open_no_root_mount_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        let req = make_open_req(pid, 1, 0x1000, 5, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/file");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_open_missing_driver_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(99), MountFlags::empty())
            .unwrap();
        let req = make_open_req(pid, 1, 0x1000, 5, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/file");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_open_echoes_request_id_pid_opcode() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(pid, 42, 0x1000, 5, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/foo");
        assert_eq!(rsp.header.request_id, 42);
        assert_eq!(rsp.header.pid, pid);
        assert_eq!(rsp.header.opcode, VfsOpcode::Open.raw());
        assert_eq!(rsp.header.abi_version, VFS_ABI_VERSION);
    }

    #[test]
    fn test_server_open_response_validates() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/test");
        assert!(rsp.validate().is_ok());
    }

    // -----------------------------------------------------------------------
    // VfsServer — read / write / seek / stat / close flow
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_open_read_write_seek_stat_close() {
        let (mut srv, pid, _) = setup_server();
        // Open with CREATE so the file is created.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            8,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let open_rsp = srv.handle_open(&req, b"/mydata");
        assert!(open_rsp.header.result.is_ok());
        let handle = open_rsp.handle;

        // Write data first so there's something to read.
        let write_data = [0xABu8; 200];
        let write_req = make_write_req(pid, 2, handle, 0x3000, 200);
        let write_rsp = srv.handle_write(&write_req, &write_data);
        assert!(write_rsp.header.result.is_ok());
        assert_eq!(write_rsp.bytes, 200);

        // Seek to start
        let seek_req = make_seek_req(pid, 3, handle, 0, SeekWhence::Set);
        let seek_rsp = srv.handle_seek(&seek_req);
        assert!(seek_rsp.header.result.is_ok());
        assert_eq!(seek_rsp.offset, 0);

        // Read back
        let mut read_buf = [0u8; 100];
        let read_req = make_read_req(pid, 4, handle, 0x2000, 100);
        let read_rsp = srv.handle_read(&read_req, &mut read_buf);
        assert!(read_rsp.header.result.is_ok());
        assert_eq!(read_rsp.bytes, 100);

        // Stat
        let stat_req = make_stat_req(pid, 5, handle);
        let stat_rsp = srv.handle_stat(&stat_req);
        assert!(stat_rsp.header.result.is_ok());
        assert_eq!(stat_rsp.stat.file_type, FileType::File);
        assert_eq!(stat_rsp.stat.size, 200); // real size

        // Close
        let close_req = make_close_req(pid, 6, handle);
        let close_rsp = srv.handle_close(&close_req);
        assert!(close_rsp.header.result.is_ok());
    }

    #[test]
    fn test_server_double_close_fails() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let open_rsp = srv.handle_open(&req, b"/x");
        assert!(open_rsp.header.result.is_ok());
        let handle = open_rsp.handle;
        let close_req = make_close_req(pid, 2, handle);
        let r1 = srv.handle_close(&close_req);
        assert!(r1.header.result.is_ok());
        let r2 = srv.handle_close(&close_req);
        assert!(r2.header.result.is_err());
    }

    #[test]
    fn test_server_invalid_handle_fails() {
        let (mut srv, pid, _) = setup_server();
        let mut buf = [0u8; 100];
        let req = make_read_req(pid, 1, VfsHandle::INVALID, 0x2000, 100);
        let rsp = srv.handle_read(&req, &mut buf);
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_stale_handle_rejected() {
        let (mut srv, pid, _) = setup_server();

        // Open and close file A
        let req_a = make_open_req(
            pid,
            1,
            0x1000,
            3,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let open_a = srv.handle_open(&req_a, b"/A");
        assert!(open_a.header.result.is_ok());
        let h_a = open_a.handle;

        let close_a = make_close_req(pid, 2, h_a);
        let r = srv.handle_close(&close_a);
        assert!(r.header.result.is_ok());

        // Open file B — will get a different VfsHandle from OpenFileTable
        let req_b = make_open_req(
            pid,
            3,
            0x1000,
            3,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let open_b = srv.handle_open(&req_b, b"/B");
        assert!(open_b.header.result.is_ok());

        let mut buf = [0u8; 16];

        // h_a is stale — all operations through server should fail
        let r = make_read_req(pid, 10, h_a, 0x2000, 16);
        assert!(srv.handle_read(&r, &mut buf).header.result.is_err());

        let w = make_write_req(pid, 11, h_a, 0x3000, 4);
        assert!(srv.handle_write(&w, b"bad").header.result.is_err());

        let sk = make_seek_req(pid, 12, h_a, 0, SeekWhence::Set);
        assert!(srv.handle_seek(&sk).header.result.is_err());

        let st = make_stat_req(pid, 13, h_a);
        assert!(srv.handle_stat(&st).header.result.is_err());

        let cl = make_close_req(pid, 14, h_a);
        assert!(srv.handle_close(&cl).header.result.is_err());
    }

    #[test]
    fn test_server_too_many_open_files_global_from_oft() {
        let (mut srv, pid, _) = setup_server();
        // Open exactly VFS_MAX_DRIVER_HANDLES times — exhaust driver handle table
        // Each open goes through MockFsDriver and uses one driver handle slot.
        for i in 0..VFS_MAX_DRIVER_HANDLES {
            let req = make_open_req(
                pid,
                i as u64 + 1,
                0x1000,
                4,
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            );
            let rsp = srv.handle_open(&req, b"/F");
            assert!(rsp.header.result.is_ok(), "open #{} failed", i);
        }
        // One more should fail — driver handle table is full
        let req = make_open_req(
            pid,
            (VFS_MAX_DRIVER_HANDLES + 1) as u64,
            0x1000,
            4,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/F");
        assert!(rsp.header.result.is_err());
    }

    // -----------------------------------------------------------------------
    // VfsServer — response payload sizes
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_open_response_has_correct_payload_size() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(rsp.header.payload_size, OpenResponse::payload_size());
    }

    // -----------------------------------------------------------------------
    // VfsServer — rmdir flow
    // -----------------------------------------------------------------------

    fn setup_rmdir_server() -> (VfsServer, ProcessId) {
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

    #[test]
    fn test_server_rmdir_success() {
        let (mut srv, pid) = setup_rmdir_server();
        // Create a directory via the driver directly
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/emptydir"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
        }
        let req = make_rmdir_req(pid, 1, 0x1000, 10, 0);
        let rsp = srv.handle_rmdir(&req, b"/emptydir");
        assert!(rsp.header.result.is_ok());
    }

    #[test]
    fn test_server_rmdir_wrong_opcode_in_header() {
        let (mut srv, pid) = setup_rmdir_server();
        let mut req = make_rmdir_req(pid, 1, 0x1000, 5, 0);
        req.header.opcode = VfsOpcode::Unlink.raw();
        let rsp = srv.handle_rmdir(&req, b"/emptydir");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_rmdir_invalid_path_fails() {
        let (mut srv, pid) = setup_rmdir_server();
        let req = make_rmdir_req(pid, 1, 0x1000, 5, 0);
        let rsp = srv.handle_rmdir(&req, b"");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_rmdir_no_namespace_fails() {
        let mut srv = VfsServer::new();
        let req = make_rmdir_req(ProcessId::new(99), 1, 0x1000, 5, 0);
        let rsp = srv.handle_rmdir(&req, b"/emptydir");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_rmdir_no_driver_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        // Mount with a driver that doesn't exist
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(99), MountFlags::empty())
            .unwrap();
        let req = make_rmdir_req(pid, 1, 0x1000, 5, 0);
        let rsp = srv.handle_rmdir(&req, b"/emptydir");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_rmdir_no_mount_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        // Namespace has no mounts
        let req = make_rmdir_req(pid, 1, 0x1000, 5, 0);
        let rsp = srv.handle_rmdir(&req, b"/emptydir");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_rmdir_mount_point_busy() {
        let (mut srv, pid) = setup_rmdir_server();
        let req = make_rmdir_req(pid, 1, 0x1000, 1, 0);
        let rsp = srv.handle_rmdir(&req, b"/");
        assert_eq!(rsp.header.result, VfsError::Busy.to_result_code());
    }

    #[test]
    fn test_server_rmdir_echoes_request_id_pid_opcode() {
        let (mut srv, pid) = setup_rmdir_server();
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/d"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
        }
        let req = make_rmdir_req(pid, 42, 0x1000, 2, 0);
        let rsp = srv.handle_rmdir(&req, b"/d");
        assert_eq!(rsp.header.request_id, 42);
        assert_eq!(rsp.header.pid, pid);
        assert_eq!(rsp.header.opcode, VfsOpcode::Rmdir.raw());
        assert_eq!(rsp.header.abi_version, VFS_ABI_VERSION);
    }

    #[test]
    fn test_server_rmdir_response_validates() {
        let (mut srv, pid) = setup_rmdir_server();
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/d"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
        }
        let req = make_rmdir_req(pid, 1, 0x1000, 2, 0);
        let rsp = srv.handle_rmdir(&req, b"/d");
        assert!(rsp.validate().is_ok());
    }

    // -----------------------------------------------------------------------
    // Wave-10 — server reply-validate parity
    //
    // Success replies must pass their typed `validate()` before leaving
    // the handler; adversarial internal state (driver/fs layer) must
    // downgrade to a typed error reply, never a malformed success body.
    // Error replies keep the wire error shape (payload 0, zeroed body)
    // and pass the header gate.
    // -----------------------------------------------------------------------

    fn make_readdir_req(pid: ProcessId, rid: u64, handle: VfsHandle) -> crate::ipc::ReadDirRequest {
        crate::ipc::ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                rid,
                pid,
                crate::ipc::ReadDirRequest::payload_size(),
            ),
            handle,
        }
    }

    fn corrupt_driver(srv: &mut VfsServer) -> &mut MockFsDriver {
        srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap().0
    }

    #[test]
    fn test_server_read_overrun_from_driver_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);
        srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        corrupt_driver(&mut srv).corrupt_next_read_overrun.set(true);
        let mut buf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 3, handle, 0x2000, 3), &mut buf);
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.bytes, 0);
        assert!(rsp.header.validate().is_ok());
        assert_eq!(rsp.header.payload_size, 0);
    }

    #[test]
    fn test_server_write_overrun_from_driver_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);
        corrupt_driver(&mut srv)
            .corrupt_next_write_overrun
            .set(true);
        let rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.bytes, 0);
        assert!(rsp.header.validate().is_ok());
    }

    #[test]
    fn test_server_seek_wrapped_offset_from_driver_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);
        corrupt_driver(&mut srv).corrupt_next_seek_wrap.set(true);
        let rsp = srv.handle_seek(&make_seek_req(pid, 2, handle, 0, SeekWhence::Set));
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.offset, 0);
        assert!(rsp.header.validate().is_ok());
    }

    #[test]
    fn test_server_stat_reserved_from_driver_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);
        corrupt_driver(&mut srv)
            .corrupt_next_stat_reserved
            .set(true);
        let rsp = srv.handle_stat(&make_stat_req(pid, 2, handle));
        assert_eq!(
            rsp.header.result,
            VfsError::InvalidReservedField.to_result_code()
        );
        assert_eq!(rsp.stat.reserved, 0);
        assert!(rsp.header.validate().is_ok());
        assert_eq!(rsp.header.payload_size, 0);
    }

    #[test]
    fn test_server_readdir_reserved_from_driver_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_dir(&mut srv, pid, 1);
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_file(
                &np("/d/child"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        corrupt_driver(&mut srv)
            .corrupt_next_readdir_reserved
            .set(true);
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 2, handle));
        assert_eq!(
            rsp.header.result,
            VfsError::InvalidReservedField.to_result_code()
        );
        assert_eq!(rsp.has_entry, 0);
        assert_eq!(rsp.entry.reserved, 0);
        assert!(rsp.header.validate().is_ok());
    }

    #[test]
    fn test_server_readdir_oversized_name_len_from_fs_yields_typed_error() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_dir(&mut srv, pid, 1);
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            let child = fs
                .create_file(
                    &np("/d/child"),
                    FileMode::new_regular(0o644),
                    b"",
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            // Adversarial internal state: name_len beyond the wire bound.
            fs.get_node_mut(child).unwrap().name_len = (VFS_DIRENT_NAME_MAX + 1) as u16;
        }
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 2, handle));
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.has_entry, 0);
        assert_eq!(rsp.entry.name_len, 0);
        assert!(rsp.header.validate().is_ok());
    }

    #[test]
    fn test_server_readdir_zero_name_len_is_not_server_rejected() {
        // Wave-9 decision: name semantics belong to the walker, so the
        // server bounds-checks via typed `validate()` only and must not
        // reject a zero-length name on an entry reply.
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_dir(&mut srv, pid, 1);
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            let child = fs
                .create_file(
                    &np("/d/child"),
                    FileMode::new_regular(0o644),
                    b"",
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            fs.get_node_mut(child).unwrap().name_len = 0;
        }
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 2, handle));
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.has_entry, 1);
        assert_eq!(rsp.entry.name_len, 0);
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_server_readdir_eof_shape_validates_via_validate_eof() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_dir(&mut srv, pid, 1);
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 2, handle));
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.has_entry, 0);
        assert_eq!(rsp.end_of_dir, 1);
        assert!(rsp.entry.validate_eof().is_ok());
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_server_reply_validate_sweep_plain_ops() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        assert!(rsp.header.result.is_ok() && rsp.validate().is_ok());

        let rsp = srv.handle_seek(&make_seek_req(pid, 3, handle, 0, SeekWhence::Set));
        assert!(rsp.header.result.is_ok() && rsp.validate().is_ok());

        let mut buf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 4, handle, 0x2000, 3), &mut buf);
        assert!(rsp.header.result.is_ok() && rsp.validate().is_ok());
        assert_eq!(&buf, b"abc");

        let rsp = srv.handle_stat(&make_stat_req(pid, 5, handle));
        assert!(rsp.header.result.is_ok() && rsp.validate().is_ok());

        // Error shape: header gate passes, payload stays zero, body zeroed.
        let rsp = srv.handle_stat(&make_stat_req(pid, 6, VfsHandle::new(9999)));
        assert!(rsp.header.result.is_err());
        assert!(rsp.header.validate().is_ok());
        assert_eq!(rsp.header.payload_size, 0);
        assert_eq!(rsp.stat.reserved, 0);

        let rsp = srv.handle_close(&make_close_req(pid, 7, handle));
        assert!(rsp.header.result.is_ok() && rsp.validate().is_ok());
    }

    #[test]
    fn test_server_reply_validate_sweep_delivery_ops() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            src_pid,
            1,
            b"/phase4ic1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let offer_req = phase4ic1_wire_offer(src_pid, source, tgt_pid);
        let offer = srv.handle_offer_handle(&offer_req);
        assert!(offer.header.result.is_ok() && offer.validate().is_ok());
        assert_ne!(offer.delivery_id, 0);
        let delivery_id = offer.delivery_id;

        let observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                11,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id,
            source_handle: source.raw(),
        };
        let observed = srv.handle_observe_handle_move(&observe_req);
        assert!(observed.header.result.is_ok() && observed.validate().is_ok());

        let claim_req = crate::ipc::ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                12,
                tgt_pid,
                crate::ipc::ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let claim = srv.handle_claim_handle(&claim_req);
        assert!(claim.header.result.is_ok() && claim.validate().is_ok());

        let ack_claim_req = crate::ipc::AcknowledgeHandleClaimRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::AcknowledgeHandleClaim,
                13,
                tgt_pid,
                crate::ipc::AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id,
            target_handle: claim.handle.raw(),
        };
        let ack_claim = srv.handle_acknowledge_handle_claim(&ack_claim_req);
        assert!(ack_claim.header.result.is_ok() && ack_claim.validate().is_ok());

        let ack_move_req = crate::ipc::AcknowledgeHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::AcknowledgeHandleMove,
                14,
                src_pid,
                crate::ipc::AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id,
            source_handle: source.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        };
        let ack_move = srv.handle_acknowledge_handle_move(&ack_move_req);
        assert!(ack_move.header.result.is_ok() && ack_move.validate().is_ok());

        // Delivery error shapes pass the full typed validate (zeroed body).
        let bad_claim_req = crate::ipc::ClaimHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ClaimHandle,
                15,
                tgt_pid,
                crate::ipc::ClaimHandleRequest::payload_size(),
            ),
            delivery_id: 4242,
        };
        let bad_claim = srv.handle_claim_handle(&bad_claim_req);
        assert!(bad_claim.header.result.is_err() && bad_claim.validate().is_ok());

        let bad_observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                16,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 4242,
            source_handle: source.raw(),
        };
        let bad_observed = srv.handle_observe_handle_move(&bad_observe_req);
        assert!(bad_observed.header.result.is_err() && bad_observed.validate().is_ok());
    }

    #[test]
    fn test_server_reply_validate_sweep_delivery_cancel() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            src_pid,
            1,
            b"/phase4ic1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let offer = srv.handle_offer_handle(&phase4ic1_wire_offer(src_pid, source, tgt_pid));
        assert!(offer.header.result.is_ok() && offer.validate().is_ok());

        let cancel_req = crate::ipc::CancelHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::CancelHandle,
                12,
                src_pid,
                crate::ipc::CancelHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let cancelled = srv.handle_cancel_handle(&cancel_req);
        assert!(cancelled.header.result.is_ok() && cancelled.validate().is_ok());

        let observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                13,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            source_handle: source.raw(),
        };
        let observed = srv.handle_observe_handle_move(&observe_req);
        assert!(observed.header.result.is_ok() && observed.validate().is_ok());
        assert_eq!(
            observed.status,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
        );
    }

    // -- Wave-11 cross-layer validate-clean invariant (server) ------------
    //
    // `wave11_check_plain_server` encodes the wave-9/10 split exactly:
    // SUCCESS (result == SUCCESS, not merely non-negative) requires the
    // full typed `validate()`; any error result requires only
    // `header.validate()` with payload_size == 0. Delivery replies are
    // checked with the full typed `validate()` in both shapes.

    fn wave11_check_plain_server(header: &VfsReplyHeader, typed: VfsResult<()>, ctx: &str) {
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

    fn wave11_check_delivery_server(header: &VfsReplyHeader, typed: VfsResult<()>, ctx: &str) {
        assert!(
            typed.is_ok(),
            "{ctx}: delivery reply failed typed validate: {typed:?}"
        );
        if header.result.is_err() {
            assert_eq!(header.payload_size, 0, "{ctx}: delivery error payload");
        }
    }

    #[test]
    fn test_server_wave11_every_plain_reply_validates_per_split() {
        let (mut srv, pid, _) = setup_server();

        // Open of a missing path without CREATE: plain error shape.
        let req = make_open_req(pid, 1, 0x1000, 8, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/missing");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 open missing");
        assert!(rsp.header.result.is_err());
        assert_eq!(rsp.handle, VfsHandle::INVALID);

        // Create-by-open, then write/seek/read/stat successes.
        let req = make_open_req(
            pid,
            2,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 open create");
        assert!(rsp.header.result.is_ok() && rsp.handle.is_valid());
        let fh = rsp.handle;

        let rsp = srv.handle_write(&make_write_req(pid, 3, fh, 0x3000, 3), b"abc");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 write");
        assert!(rsp.header.result.is_ok() && rsp.bytes == 3);

        let rsp = srv.handle_seek(&make_seek_req(pid, 4, fh, 0, SeekWhence::Set));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 seek set0");
        assert!(rsp.header.result.is_ok() && rsp.offset == 0);

        let mut buf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 5, fh, 0x2000, 3), &mut buf);
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 read");
        assert!(rsp.header.result.is_ok() && rsp.bytes == 3 && &buf == b"abc");

        // Read at EOF: zero-byte success shape.
        let rsp = srv.handle_read(&make_read_req(pid, 6, fh, 0x2000, 3), &mut buf);
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 read eof");
        assert!(rsp.header.result.is_ok() && rsp.bytes == 0);

        let rsp = srv.handle_stat(&make_stat_req(pid, 7, fh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 stat");
        assert!(rsp.header.result.is_ok() && rsp.stat.size == 3);

        // handle_create success, then close it so unlink sees a closed file.
        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                8,
                pid,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp = srv.handle_create(&create_req, b"/g");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 create");
        assert!(rsp.header.result.is_ok() && rsp.handle.is_valid());
        let gh = rsp.handle;
        let rsp = srv.handle_close(&make_close_req(pid, 9, gh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 close created");
        assert!(rsp.header.result.is_ok());

        // mkdir / unlink / rmdir / rename successes.
        let mkdir_req = crate::ipc::MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                10,
                pid,
                crate::ipc::MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 7),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0u8; 4],
        };
        let rsp = srv.handle_mkdir(&mkdir_req, b"/newdir");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 mkdir");
        assert!(rsp.header.result.is_ok());

        let unlink_req = crate::ipc::UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                11,
                pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_unlink(&unlink_req, b"/g");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 unlink");
        assert!(rsp.header.result.is_ok());

        let rsp = srv.handle_rmdir(&make_rmdir_req(pid, 12, 0x1000, 7, 0), b"/newdir");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 rmdir");
        assert!(rsp.header.result.is_ok());

        let rename_req = crate::ipc::RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                13,
                pid,
                crate::ipc::RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 2),
            new_path: PathRef::new(0x1100, 3),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_rename(&rename_req, b"/f", b"/f2");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 rename");
        assert!(rsp.header.result.is_ok());

        // Directory open, EOF readdir, one entry, EOF again.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/d"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let req = make_open_req(
            pid,
            14,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::new_directory(0o755),
        );
        let rsp = srv.handle_open(&req, b"/d");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 open dir");
        assert!(rsp.header.result.is_ok() && rsp.handle.is_valid());
        let dh = rsp.handle;

        let rsp = srv.handle_readdir(&make_readdir_req(pid, 15, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir eof empty");
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.has_entry, 0);
        assert_eq!(rsp.end_of_dir, 1);
        assert!(rsp.entry.validate_eof().is_ok());
        assert!(rsp.entry.name_len <= VFS_DIRENT_NAME_MAX as u16);

        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_file(
                &np("/d/child"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 16, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir entry");
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.has_entry, 1);
        assert_eq!(rsp.entry.name_len, 5);
        assert!(rsp.entry.name_len <= VFS_DIRENT_NAME_MAX as u16);
        assert!(rsp.entry.validate().is_ok());

        let rsp = srv.handle_readdir(&make_readdir_req(pid, 17, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir eof after entry");
        assert!(rsp.header.result.is_ok() && rsp.has_entry == 0 && rsp.end_of_dir == 1);
        assert!(rsp.entry.validate_eof().is_ok());

        // Wrong-kind handles: plain error shapes.
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 18, fh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir on file");
        assert!(rsp.header.result.is_err());
        let mut dbuf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 19, dh, 0x2000, 3), &mut dbuf);
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 read on dir");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);
        let rsp = srv.handle_write(&make_write_req(pid, 20, dh, 0x3000, 3), b"abc");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 write on dir");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);

        // Plain error shapes: bad handles on every handle-bound op.
        let bad = VfsHandle::new(9999);
        let rsp = srv.handle_close(&make_close_req(pid, 21, bad));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 close bad handle");
        assert!(rsp.header.result.is_err());
        let mut bbuf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 22, bad, 0x2000, 3), &mut bbuf);
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 read bad handle");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);
        let rsp = srv.handle_write(&make_write_req(pid, 23, bad, 0x3000, 3), b"abc");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 write bad handle");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);
        let rsp = srv.handle_seek(&make_seek_req(pid, 24, bad, 0, SeekWhence::Set));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 seek bad handle");
        assert!(rsp.header.result.is_err() && rsp.offset == 0);
        let rsp = srv.handle_stat(&make_stat_req(pid, 25, bad));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 stat bad handle");
        assert!(rsp.header.result.is_err() && rsp.stat.reserved == 0);
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 26, bad));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir bad handle");
        assert!(rsp.header.result.is_err() && rsp.has_entry == 0);

        // Negative seek target on a live file: plain error shape.
        let rsp = srv.handle_seek(&make_seek_req(pid, 27, fh, -1, SeekWhence::Set));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 seek negative");
        assert!(rsp.header.result.is_err() && rsp.offset == 0);

        // Plain error shapes: path ops against existing/missing paths.
        // (CREATE|EXCL on an existing path refusing AlreadyExists is
        // pinned by the dedicated wave-12 tests below; a missing parent
        // is the open error shape used here instead.)
        let req = make_open_req(pid, 28, 0x1000, 7, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/nope/x");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 open missing parent");
        assert!(rsp.header.result.is_err() && rsp.handle == VfsHandle::INVALID);

        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                29,
                pid,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 3),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp = srv.handle_create(&create_req, b"/f2");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 create existing");
        assert!(rsp.header.result.is_err() && rsp.handle == VfsHandle::INVALID);

        let mkdir_req = crate::ipc::MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                30,
                pid,
                crate::ipc::MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0u8; 4],
        };
        let rsp = srv.handle_mkdir(&mkdir_req, b"/d");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 mkdir existing");
        assert!(rsp.header.result.is_err());

        let unlink_req = crate::ipc::UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                31,
                pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 5),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_unlink(&unlink_req, b"/nope");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 unlink missing");
        assert!(rsp.header.result.is_err());

        let rsp = srv.handle_rmdir(&make_rmdir_req(pid, 32, 0x1000, 6, 0), b"/nope2");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 rmdir missing");
        assert!(rsp.header.result.is_err());

        let rename_req = crate::ipc::RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                33,
                pid,
                crate::ipc::RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 5),
            new_path: PathRef::new(0x1100, 2),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_rename(&rename_req, b"/nope", b"/x");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 rename missing");
        assert!(rsp.header.result.is_err());

        // Corrupt driver states (wave-10 one-shot flags): the malformed
        // success body must downgrade to the header-valid error shape.
        corrupt_driver(&mut srv).corrupt_next_write_overrun.set(true);
        let rsp = srv.handle_write(&make_write_req(pid, 34, fh, 0x3000, 3), b"abc");
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 write overrun");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);

        corrupt_driver(&mut srv).corrupt_next_seek_wrap.set(true);
        let rsp = srv.handle_seek(&make_seek_req(pid, 35, fh, 0, SeekWhence::Set));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 seek wrap");
        assert!(rsp.header.result.is_err() && rsp.offset == 0);

        corrupt_driver(&mut srv).corrupt_next_read_overrun.set(true);
        let mut cbuf = [0u8; 3];
        let rsp = srv.handle_read(&make_read_req(pid, 36, fh, 0x2000, 3), &mut cbuf);
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 read overrun");
        assert!(rsp.header.result.is_err() && rsp.bytes == 0);

        corrupt_driver(&mut srv).corrupt_next_stat_reserved.set(true);
        let rsp = srv.handle_stat(&make_stat_req(pid, 37, fh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 stat reserved");
        assert!(rsp.header.result.is_err() && rsp.stat.reserved == 0);

        // Readdir corruptions need a fresh unconsumed entry each time.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_file(
                &np("/d/child2"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        corrupt_driver(&mut srv).corrupt_next_readdir_reserved.set(true);
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 38, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir reserved");
        assert!(rsp.header.result.is_err() && rsp.has_entry == 0 && rsp.entry.reserved == 0);

        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            let child = fs
                .create_file(
                    &np("/d/child3"),
                    FileMode::new_regular(0o644),
                    b"",
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            fs.get_node_mut(child).unwrap().name_len = (VFS_DIRENT_NAME_MAX + 1) as u16;
        }
        let rsp = srv.handle_readdir(&make_readdir_req(pid, 39, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 readdir oversized name");
        assert!(rsp.header.result.is_err() && rsp.has_entry == 0 && rsp.entry.name_len == 0);

        // Final closes: success typed-clean, then the closed-handle error.
        let rsp = srv.handle_close(&make_close_req(pid, 40, dh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 close dir");
        assert!(rsp.header.result.is_ok());
        let rsp = srv.handle_close(&make_close_req(pid, 41, fh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 close file");
        assert!(rsp.header.result.is_ok());
        let rsp = srv.handle_close(&make_close_req(pid, 42, fh));
        wave11_check_plain_server(&rsp.header, rsp.validate(), "wave11 close closed file");
        assert!(rsp.header.result.is_err());
    }

    #[test]
    fn test_server_wave11_every_delivery_reply_validates_typed() {
        // MOVE-offer chain: every success reply typed-clean.
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            src_pid,
            1,
            b"/phase4ic1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let offer = srv.handle_offer_handle(&phase4ic1_wire_offer(src_pid, source, tgt_pid));
        wave11_check_delivery_server(&offer.header, offer.validate(), "wave11 offer move");
        assert!(offer.header.result.is_ok() && offer.delivery_id != 0);
        let delivery_id = offer.delivery_id;

        let observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                11,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id,
            source_handle: source.raw(),
        };
        let observed = srv.handle_observe_handle_move(&observe_req);
        wave11_check_delivery_server(&observed.header, observed.validate(), "wave11 observe pending");
        assert!(observed.header.result.is_ok());

        let claim_req = crate::ipc::ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                12,
                tgt_pid,
                crate::ipc::ClaimHandleRequest::payload_size(),
            ),
            delivery_id,
        };
        let claim = srv.handle_claim_handle(&claim_req);
        wave11_check_delivery_server(&claim.header, claim.validate(), "wave11 claim");
        assert!(claim.header.result.is_ok() && claim.handle.is_valid());

        let ack_claim_req = crate::ipc::AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                13,
                tgt_pid,
                crate::ipc::AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id,
            target_handle: claim.handle.raw(),
        };
        let ack_claim = srv.handle_acknowledge_handle_claim(&ack_claim_req);
        wave11_check_delivery_server(&ack_claim.header, ack_claim.validate(), "wave11 ack claim");
        assert!(ack_claim.header.result.is_ok());

        let ack_move_req = crate::ipc::AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                14,
                src_pid,
                crate::ipc::AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id,
            source_handle: source.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        };
        let ack_move = srv.handle_acknowledge_handle_move(&ack_move_req);
        wave11_check_delivery_server(&ack_move.header, ack_move.validate(), "wave11 ack move");
        assert!(ack_move.header.result.is_ok());

        // Delivery error shapes: full typed validate with zeroed bodies.
        let bad_offer_req = crate::ipc::OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                15,
                src_pid,
                crate::ipc::OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(9999),
            target_pid: tgt_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let bad_offer = srv.handle_offer_handle(&bad_offer_req);
        wave11_check_delivery_server(&bad_offer.header, bad_offer.validate(), "wave11 offer bad source");
        assert!(bad_offer.header.result.is_err() && bad_offer.delivery_id == 0);

        let mut bad_mode_req = phase4ic1_wire_offer(src_pid, source, tgt_pid);
        bad_mode_req.delivery_mode = 99;
        bad_mode_req.header.request_id = 16;
        let bad_mode = srv.handle_offer_handle(&bad_mode_req);
        wave11_check_delivery_server(&bad_mode.header, bad_mode.validate(), "wave11 offer bad mode");
        assert!(bad_mode.header.result.is_err() && bad_mode.delivery_id == 0);

        let bad_claim_req = crate::ipc::ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                17,
                tgt_pid,
                crate::ipc::ClaimHandleRequest::payload_size(),
            ),
            delivery_id: 4242,
        };
        let bad_claim = srv.handle_claim_handle(&bad_claim_req);
        wave11_check_delivery_server(&bad_claim.header, bad_claim.validate(), "wave11 claim unknown");
        assert!(bad_claim.header.result.is_err() && bad_claim.handle == VfsHandle::INVALID);

        let bad_cancel_req = crate::ipc::CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                18,
                src_pid,
                crate::ipc::CancelHandleRequest::payload_size(),
            ),
            delivery_id: 4242,
        };
        let bad_cancel = srv.handle_cancel_handle(&bad_cancel_req);
        wave11_check_delivery_server(&bad_cancel.header, bad_cancel.validate(), "wave11 cancel unknown");
        assert!(bad_cancel.header.result.is_err());

        let bad_observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                19,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 4242,
            source_handle: source.raw(),
        };
        let bad_observed = srv.handle_observe_handle_move(&bad_observe_req);
        wave11_check_delivery_server(&bad_observed.header, bad_observed.validate(), "wave11 observe unknown");
        assert!(bad_observed.header.result.is_err() && bad_observed.delivery_id == 0 && bad_observed.status == 0);

        // Unknown-delivery acks are idempotent successes by design
        // (acknowledge_* returns Ok when the record is gone), so they
        // take the success typed shape; the ack ERROR shapes are
        // reached via invalid requests instead.
        let ack_unknown_move_req = crate::ipc::AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                20,
                src_pid,
                crate::ipc::AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: 4242,
            source_handle: source.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        };
        let ack_unknown_move = srv.handle_acknowledge_handle_move(&ack_unknown_move_req);
        wave11_check_delivery_server(&ack_unknown_move.header, ack_unknown_move.validate(), "wave11 ack move unknown idempotent");
        assert!(ack_unknown_move.header.result.is_ok());

        let bad_ack_move_req = crate::ipc::AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                200,
                src_pid,
                crate::ipc::AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: delivery_id,
            source_handle: source.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING,
            reserved0: 0,
            reserved1: 0,
        };
        let bad_ack_move = srv.handle_acknowledge_handle_move(&bad_ack_move_req);
        wave11_check_delivery_server(&bad_ack_move.header, bad_ack_move.validate(), "wave11 ack move pending status");
        assert!(bad_ack_move.header.result.is_err());

        let ack_unknown_claim_req = crate::ipc::AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                21,
                tgt_pid,
                crate::ipc::AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: 4242,
            target_handle: claim.handle.raw(),
        };
        let ack_unknown_claim = srv.handle_acknowledge_handle_claim(&ack_unknown_claim_req);
        wave11_check_delivery_server(&ack_unknown_claim.header, ack_unknown_claim.validate(), "wave11 ack claim unknown idempotent");
        assert!(ack_unknown_claim.header.result.is_ok());

        let bad_ack_claim_req = crate::ipc::AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                210,
                tgt_pid,
                crate::ipc::AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: delivery_id,
            target_handle: 0,
        };
        let bad_ack_claim = srv.handle_acknowledge_handle_claim(&bad_ack_claim_req);
        wave11_check_delivery_server(&bad_ack_claim.header, bad_ack_claim.validate(), "wave11 ack claim zero handle");
        assert!(bad_ack_claim.header.result.is_err());

        // Cancel chain on a fresh server: offer + cancel + observe(cancelled).
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            src_pid,
            1,
            b"/phase4ic1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let offer = srv.handle_offer_handle(&phase4ic1_wire_offer(src_pid, source, tgt_pid));
        wave11_check_delivery_server(&offer.header, offer.validate(), "wave11 offer for cancel");
        assert!(offer.header.result.is_ok());

        let cancel_req = crate::ipc::CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                12,
                src_pid,
                crate::ipc::CancelHandleRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
        };
        let cancelled = srv.handle_cancel_handle(&cancel_req);
        wave11_check_delivery_server(&cancelled.header, cancelled.validate(), "wave11 cancel");
        assert!(cancelled.header.result.is_ok());

        let observe_req = crate::ipc::ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                13,
                src_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: offer.delivery_id,
            source_handle: source.raw(),
        };
        let observed = srv.handle_observe_handle_move(&observe_req);
        wave11_check_delivery_server(&observed.header, observed.validate(), "wave11 observe cancelled");
        assert!(observed.header.result.is_ok());
        assert_eq!(observed.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED);
    }

    #[test]
    fn test_server_rmdir_not_empty_fails() {
        let (mut srv, pid) = setup_rmdir_server();
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/dir"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            fs.create_file(
                &np("/dir/file"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let req = make_rmdir_req(pid, 1, 0x1000, 4, 0);
        let rsp = srv.handle_rmdir(&req, b"/dir");
        assert_eq!(
            rsp.header.result,
            VfsError::DirectoryNotEmpty.to_result_code()
        );
    }

    #[test]
    fn test_server_rmdir_stale_handles_not_interfered() {
        let (mut srv, pid) = setup_rmdir_server();
        // Create a directory
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/d"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
        }
        // Open the directory
        let open_req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::new_directory(0o755),
        );
        let open_rsp = srv.handle_open(&open_req, b"/d");
        assert!(open_rsp.header.result.is_ok());
        let handle = open_rsp.handle;

        // Rmdir
        let rmdir_req = make_rmdir_req(pid, 2, 0x1000, 2, 0);
        let rmdir_rsp = srv.handle_rmdir(&rmdir_req, b"/d");
        assert!(rmdir_rsp.header.result.is_ok());

        // Stat via handle should still work (link_count = 0)
        let stat_req = make_stat_req(pid, 3, handle);
        let stat_rsp = srv.handle_stat(&stat_req);
        assert!(stat_rsp.header.result.is_ok());
        assert_eq!(stat_rsp.stat.link_count, 0);

        // Close handle
        let close_req = make_close_req(pid, 4, handle);
        let close_rsp = srv.handle_close(&close_req);
        assert!(close_rsp.header.result.is_ok());
    }

    #[test]
    fn test_server_rmdir_failure_does_not_change_open_file_table() {
        let (mut srv, pid) = setup_rmdir_server();
        let open_before = srv.open_files.open_count();
        // Attempt rmdir on non-existent path
        let req = make_rmdir_req(pid, 1, 0x1000, 5, 0);
        let rsp = srv.handle_rmdir(&req, b"/nonexistent");
        assert!(rsp.header.result.is_err());
        assert_eq!(srv.open_files.open_count(), open_before);
    }

    // -----------------------------------------------------------------------
    // Authorization — server-side security tests
    // -----------------------------------------------------------------------

    /// Helper: build a raw `VfsServer` with custom credentials for a test
    /// that directly verifies authorization at the server-handler level.
    fn setup_auth_server(pid: ProcessId, include_creds: bool, rights: VfsRights) -> VfsServer {
        let mut srv = VfsServer::new();
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        if include_creds {
            srv.bind_process_credentials(
                pid,
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, rights),
            )
            .unwrap();
        }
        srv
    }

    #[test]
    fn test_server_auth_wrong_pid_on_read_rejected() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let handle = rsp.handle;

        // PID 2 tries to read PID 1's handle.
        let mut buf = [0u8; 8];
        let read_req = make_read_req(ProcessId::new(2), 2, handle, 0x2000, 8);
        let read_rsp = srv.handle_read(&read_req, &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());
        // PID 2 cannot close it either.
        let close_req = make_close_req(ProcessId::new(2), 3, handle);
        let close_rsp = srv.handle_close(&close_req);
        assert_eq!(
            close_rsp.header.result,
            VfsError::BadHandle.to_result_code()
        );
        // PID 1's handle is still valid.
        let close_req_ok = make_close_req(pid, 4, handle);
        assert!(srv.handle_close(&close_req_ok).header.result.is_ok());
    }

    #[test]
    fn test_server_auth_pid_ownership_all_operations() {
        let (mut srv, pid, _) = setup_server();
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        let handle = rsp.handle;
        let wrong_pid = ProcessId::new(99);

        let mut buf = [0u8; 8];
        assert_eq!(
            srv.handle_read(&make_read_req(wrong_pid, 1, handle, 0x2000, 8), &mut buf)
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );
        assert_eq!(
            srv.handle_write(&make_write_req(wrong_pid, 2, handle, 0x3000, 4), b"x")
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );
        assert_eq!(
            srv.handle_seek(&make_seek_req(wrong_pid, 3, handle, 0, SeekWhence::Set))
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );
        assert_eq!(
            srv.handle_stat(&make_stat_req(wrong_pid, 4, handle))
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );
        assert_eq!(
            srv.handle_close(&make_close_req(wrong_pid, 5, handle))
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );

        // PID 1's handle remains valid
        assert!(srv
            .handle_close(&make_close_req(pid, 6, handle))
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_server_auth_no_credentials_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, false, VfsRights::NONE);
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_read_without_read_data_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::WRITE_DATA); // no READ_DATA
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_write_without_write_data_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no WRITE_DATA
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_read_with_handle_granted_only_read_works_write_denied() {
        let (mut srv, pid, _) = setup_server();
        // Open with RDONLY — handle grants only read.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/file");
        assert!(rsp.header.result.is_ok());
        let handle = rsp.handle;

        let mut buf = [0u8; 8];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle, 0x2000, 8), &mut buf);
        assert!(read_rsp.header.result.is_ok());

        // Write should be denied because the handle wasn't granted WRITE_DATA.
        let write_rsp = srv.handle_write(&make_write_req(pid, 3, handle, 0x3000, 4), b"x");
        assert_eq!(
            write_rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_stat_requires_read_metadata() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::NONE); // no metadata rights
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        // Without READ_METADATA, stat on the handle should fail.
        if rsp.header.result.is_ok() {
            let handle = rsp.handle;
            let stat_rsp = srv.handle_stat(&make_stat_req(pid, 2, handle));
            assert_eq!(
                stat_rsp.header.result,
                VfsError::PermissionDenied.to_result_code()
            );
        }
    }

    #[test]
    fn test_server_auth_unlink_requires_remove_file() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no REMOVE_FILE
                                                                          // Create a file first through the driver directly.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_file(
                &np("/target"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let unlink_req = crate::ipc::UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                1,
                pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 7),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_unlink(&unlink_req, b"/target");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    // -----------------------------------------------------------------------
    // Snapshot of rights — open time rights are fixed for handle lifetime
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_rights_snapshot_at_open_time() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(
            pid,
            true,
            VfsRights::READ_DATA
                | VfsRights::WRITE_DATA
                | VfsRights::TRAVERSE
                | VfsRights::CREATE_FILE,
        );
        // Open with RDWR — gets both rights.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let handle = rsp.handle;

        // Update credentials to remove WRITE_DATA.
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA),
        )
        .unwrap();

        // The old handle still has WRITE_DATA (snapshot).
        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 4), b"x");
        assert!(
            write_rsp.header.result.is_ok(),
            "snapshot should preserve write right"
        );

        // Unbind the PID altogether.
        srv.unbind_process_credentials(pid).unwrap();

        // Old handle still works (snapshot).
        let mut buf = [0u8; 4];
        let read_rsp = srv.handle_read(&make_read_req(pid, 3, handle, 0x2000, 4), &mut buf);
        assert!(
            read_rsp.header.result.is_ok(),
            "snapshot should survive unbind"
        );
    }

    // -----------------------------------------------------------------------
    // Path traversal — each intermediate directory is checked
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_path_traversal_blocked_at_intermediate() {
        let pid = ProcessId::new(1);
        let mut srv = VfsServer::new();
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
            ),
        )
        .unwrap();

        // Build path /a/b/file where /a has no execute bit.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/a"),
                FileMode::new_directory(0o644),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap(); // no execute on /a
            fs.create_dir(
                &np("/a/b"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_file(
                &np("/a/b/file"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }

        // Open /a/b/file must fail — cannot traverse /a without execute.
        let req = make_open_req(pid, 1, 0x1000, 9, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/a/b/file");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "traversal of /a without execute must fail"
        );
    }

    #[test]
    fn test_server_auth_create_at_grandchild_requires_traverse_all() {
        let pid = ProcessId::new(1);
        let mut srv = VfsServer::new();
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
            ),
        )
        .unwrap();

        // /a (no execute), /a/b (execute ok)
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/a"),
                FileMode::new_directory(0o644),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap(); // no execute
            fs.create_dir(
                &np("/a/b"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }

        // Create /a/b/newfile must be blocked at /a.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            13,
            OpenFlags::WRONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/a/b/newfile");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "traversal of /a without execute must block create"
        );
    }

    // -----------------------------------------------------------------------
    // Atomicity — rejected auth does not modify state
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_atomicity_create_denied_no_node() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no CREATE_FILE
        let before_count = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let req = make_open_req(
            pid,
            1,
            0x1000,
            5,
            OpenFlags::WRONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/file");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
        let after_count = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(
            before_count, after_count,
            "denied create must not add nodes"
        );
    }

    #[test]
    fn test_server_auth_atomicity_unlink_denied_no_remove() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no REMOVE_FILE
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_file(
                &np("/target"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let before = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let unlink_req = crate::ipc::UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                1,
                pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 7),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_unlink(&unlink_req, b"/target");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
        let after = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(before, after, "denied unlink must not remove nodes");
    }

    #[test]
    fn test_server_auth_atomicity_open_denied_does_not_allocate_handle() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::NONE);
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_err());
        assert_eq!(srv.open_files.open_count(), 0);
    }

    // -----------------------------------------------------------------------
    // BYPASS_DAC cannot cross namespace boundaries
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_bypass_dac_does_not_cross_namespace() {
        let pid_a = ProcessId::new(1);
        let pid_b = ProcessId::new(2);
        let mut srv = VfsServer::new();

        let ns_a = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_a, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(pid_a, ns_a).unwrap();
        srv.bind_process_credentials(
            pid_a,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let ns_b = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.register_driver(FsDriverId(20), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_b, np("/"), FsDriverId(20), MountFlags::empty())
            .unwrap();
        srv.bind_process_to_namespace(pid_b, ns_b).unwrap();
        srv.bind_process_credentials(
            pid_b,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let req = make_open_req(pid_a, 1, 0x1000, 5, OpenFlags::RDONLY, FileMode::empty());
        let rsp = srv.handle_open(&req, b"/file");
        assert_eq!(
            rsp.header.result,
            VfsError::NotFound.to_result_code(),
            "BYPASS_DAC must not cross namespace boundaries"
        );
    }

    #[test]
    fn test_server_auth_rename_old_parent_denied_no_tree_change() {
        let pid = ProcessId::new(1);
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/a"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_dir(
                &np("/b"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_file(
                &np("/a/file"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_file(
                &np("/b/file"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::READ_DATA | VfsRights::WRITE_DATA,
            ),
        )
        .unwrap();

        let before = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let rename_req = crate::ipc::RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                pid,
                crate::ipc::RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 4),
            new_path: PathRef::new(0x1100, 4),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_rename(&rename_req, b"/a/f", b"/b/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
        let after = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(before, after, "denied rename must not change tree");
    }

    // -----------------------------------------------------------------------
    // No root magic — server-level tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_system_principal_no_rights_denied() {
        // SYSTEM_PRINCIPAL_ID with VfsRights::NONE cannot open anything.
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::NONE);
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "SYSTEM_PRINCIPAL_ID with NONE rights must be denied"
        );
    }

    // -----------------------------------------------------------------------
    // mkdir / rmdir authorization
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_mkdir_missing_capability_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no CREATE_DIRECTORY
        let mkdir_req = crate::ipc::MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                pid,
                crate::ipc::MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0u8; 4],
        };
        let rsp = srv.handle_mkdir(&mkdir_req, b"/d");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_rmdir_missing_capability_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no REMOVE_DIRECTORY
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/emptydir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let rmdir_req = make_rmdir_req(pid, 1, 0x1000, 9, 0);
        let rsp = srv.handle_rmdir(&rmdir_req, b"/emptydir");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    #[test]
    fn test_server_auth_create_missing_capability_denied() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no CREATE_FILE
        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                pid,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp = srv.handle_create(&create_req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
    }

    // -----------------------------------------------------------------------
    // Atomicity — more failure cases
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_atomicity_mkdir_denied_no_dir() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no CREATE_DIRECTORY
        let before = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let mkdir_req = crate::ipc::MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                pid,
                crate::ipc::MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 2),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0u8; 4],
        };
        let rsp = srv.handle_mkdir(&mkdir_req, b"/d");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
        let after = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(before, after, "denied mkdir must not create directories");
    }

    #[test]
    fn test_server_auth_atomicity_rmdir_denied_no_remove() {
        let pid = ProcessId::new(1);
        let mut srv = setup_auth_server(pid, true, VfsRights::READ_DATA); // no REMOVE_DIRECTORY
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/d"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let before = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let rmdir_req = make_rmdir_req(pid, 1, 0x1000, 2, 0);
        let rsp = srv.handle_rmdir(&rmdir_req, b"/d");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code()
        );
        let after = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(before, after, "denied rmdir must not remove directories");
    }

    #[test]
    fn test_server_auth_rename_new_parent_denied_no_tree_change() {
        let pid = ProcessId::new(1);
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/olddir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_dir(
                &np("/newdir_noaccess"),
                FileMode::new_directory(0o700),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            fs.create_file(
                &np("/olddir/f"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        // Update to only have READ_DATA — no RENAME capability.
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC | VfsRights::RENAME),
            ),
        )
        .unwrap();

        // Strip RENAME from the new parent's DAC too: make it 0o700 owned by other user
        // so the process can't write to it.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            // Change newdir to have no group/other write (0o700, owner != pid)
            if let Ok(node) = fs.get_node_mut(fs.lookup(&np("/newdir_noaccess")).unwrap()) {
                node.mode = FileMode::new_directory(0o700);
                node.owner = PrincipalId::new(999);
                node.group = GroupId::new(999);
            }
        }

        let before_count = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        let rename_req = crate::ipc::RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                pid,
                crate::ipc::RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 7),
            new_path: PathRef::new(0x1100, 18),
            flags: 0,
            _pad: [0; 4],
        };
        let rsp = srv.handle_rename(&rename_req, b"/olddir/f", b"/newdir_noaccess/f");
        // The test expects PermissionDenied — either from missing RENAME capability
        // or from DAC deny on the new parent.
        assert!(
            rsp.header.result.is_err(),
            "rename denied by capability or DAC must fail"
        );
        let after_count = {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.len()
        };
        assert_eq!(
            before_count, after_count,
            "denied rename must not change tree"
        );
    }

    // -----------------------------------------------------------------------
    // Rights snapshot — old handle does not gain new rights
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_snapshot_old_handle_no_new_rights() {
        let pid = ProcessId::new(1);
        // Start with all rights needed for traversal and creation.
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let handle = rsp.handle;

        // Write works initially.
        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 4), b"x");
        assert!(write_rsp.header.result.is_ok(), "initial write must work");

        // Update credentials to remove WRITE_DATA (keep rest including TRAVERSE).
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC | VfsRights::WRITE_DATA),
            ),
        )
        .unwrap();

        // Old handle still has WRITE_DATA via snapshot.
        let write_rsp2 = srv.handle_write(&make_write_req(pid, 3, handle, 0x3000, 4), b"y");
        assert!(
            write_rsp2.header.result.is_ok(),
            "old handle preserves write via snapshot"
        );

        // New open for create should still succeed (we still have CREATE_FILE from ALL minus WRITE_DATA).
        let req2 = make_open_req(
            pid,
            4,
            0x1000,
            3,
            OpenFlags::WRONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp2 = srv.handle_open(&req2, b"/g");
        assert!(
            rsp2.header.result.is_ok(),
            "new handle should get current rights"
        );
    }

    // -----------------------------------------------------------------------
    // Credentials update affects path operations, unbind blocks them
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_update_affects_path_ops() {
        let pid = ProcessId::new(1);
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        // Create a directory first.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/dir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        // Remove CREATE_FILE capability.
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA),
        )
        .unwrap();

        // Create should fail after update.
        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                pid,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 7),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp = srv.handle_create(&create_req, b"/dir/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "update that removes CREATE_FILE must block create"
        );
    }

    #[test]
    fn test_server_auth_unbind_blocks_path_ops() {
        let pid = ProcessId::new(1);
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        // Unbind credentials.
        srv.unbind_process_credentials(pid).unwrap();

        // Open must fail.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert_eq!(
            rsp.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "unbind must make path operations fail"
        );
    }

    // -----------------------------------------------------------------------
    // Two PIDs in same namespace with different credentials
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_different_creds_same_namespace() {
        let pid_a = ProcessId::new(1);
        let pid_b = ProcessId::new(2);
        let mut srv = VfsServer::new();
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid_a, ns_id).unwrap();
        srv.bind_process_to_namespace(pid_b, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        // PID A has READ_DATA + TRAVERSE, PID B has ALL (minus BYPASS_DAC).
        srv.bind_process_credentials(
            pid_a,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::READ_DATA | VfsRights::TRAVERSE,
            ),
        )
        .unwrap();
        srv.bind_process_credentials(
            pid_b,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC),
            ),
        )
        .unwrap();
        // Create a directory and file owned by PID B's principal (so PID A falls to "other").
        // /dir has mode 0o777 so PID B (as other) can write, PID A (as other) can traverse+read.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/dir"),
                FileMode::new_directory(0o777),
                PrincipalId::new(2),
                GroupId::new(999),
            )
            .unwrap();
            fs.create_file(
                &np("/dir/f"),
                FileMode::new_regular(0o644),
                b"data",
                PrincipalId::new(2),
                GroupId::new(999),
            )
            .unwrap();
        }

        // PID A: open /dir/f for read. /dir has mode 0o755 → other has r-x → PID A as other can traverse+read.
        let req_a = make_open_req(pid_a, 1, 0x1000, 7, OpenFlags::RDONLY, FileMode::empty());
        let rsp_a = srv.handle_open(&req_a, b"/dir/f");
        assert!(
            rsp_a.header.result.is_ok(),
            "PID A should read via other bits"
        );

        // PID A: create must fail (no CREATE_FILE capability).
        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                2,
                pid_a,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp_create = srv.handle_create(&create_req, b"/dir/g");
        assert_eq!(
            rsp_create.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "PID A must be denied create without CREATE_FILE"
        );

        // PID B: create must succeed.
        let create_req_b = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                3,
                pid_b,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::WRONLY,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp_create_b = srv.handle_create(&create_req_b, b"/dir/h");
        assert!(
            rsp_create_b.header.result.is_ok(),
            "PID B should be able to create"
        );
    }

    // -----------------------------------------------------------------------
    // Rights snapshot — new open after rights removal fails
    // -----------------------------------------------------------------------

    #[test]
    fn test_server_auth_snapshot_new_open_after_rights_removal_fails() {
        let pid = ProcessId::new(1);
        let mut srv =
            setup_auth_server(pid, true, VfsRights::ALL.difference(VfsRights::BYPASS_DAC));
        // Open with RDWR — gets both rights.
        let req = make_open_req(
            pid,
            1,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(rsp.header.result.is_ok());
        let handle = rsp.handle;

        // Update to remove WRITE_DATA (keep TRAVERSE, CREATE_FILE, etc. for path ops).
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC | VfsRights::WRITE_DATA),
            ),
        )
        .unwrap();

        // Old handle still writes (snapshot preserves WRITE_DATA).
        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 4), b"x");
        assert!(write_rsp.header.result.is_ok());

        // New open for RDWR succeeds (create path doesn't check WRITE_DATA on the file),
        // but the new handle should NOT have WRITE_DATA granted.
        let req2 = make_open_req(
            pid,
            3,
            0x1000,
            3,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp2 = srv.handle_open(&req2, b"/g");
        assert!(
            rsp2.header.result.is_ok(),
            "new open may succeed but handle must lack WRITE_DATA"
        );
        let handle2 = rsp2.handle;

        // Write should be denied on the new handle.
        let write_rsp2 = srv.handle_write(&make_write_req(pid, 4, handle2, 0x3000, 4), b"x");
        assert_eq!(
            write_rsp2.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "new handle after WRITE_DATA removal must not have write grant"
        );
    }

    // -----------------------------------------------------------------------
    // Footprint / stack sizing guards
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_server_not_excessive() {
        let s = core::mem::size_of::<VfsServer>();
        // VfsServer must fit in a kernel static allocation or a small
        // heap region.  Upper bound: 8 KiB.
        //
        // History: the server once measured ~464 KB by value (dominated
        // by MountRegistry at ~258 KB), which aborted host tests on
        // default thread stacks whenever it moved by value.  Every
        // large fixed-size table is now heap-boxed, leaving a struct
        // of ~1.6 KB.  The 8 KiB cap fails if ANY table is un-boxed
        // again (the smallest boxed table is ~8 KB on its own).
        assert!(
            s <= 8 * 1024,
            "VfsServer size = {} bytes ({:.1} KB); exceeds 8 KiB",
            s,
            s as f64 / 1024.0
        );
    }

    #[test]
    fn test_vfs_server_fits_on_stack() {
        // 32 KB is a conservative stack-size limit for kernel threads
        // on embedded/real-time targets.  VfsServer (~1.6 KB) now fits
        // comfortably, so construction and chained by-value transfers
        // (e.g. into InProcessVfsTransport) no longer overflow default
        // host test-thread stacks.  This inverts the old
        // 'no stack allocation' invariant: shrinking below this bound
        // is the requirement, and this test fails if the type bloats
        // past it again.
        let s = core::mem::size_of::<VfsServer>();
        assert!(
            s <= 32 * 1024,
            "VfsServer size = {} bytes; expected <= 32 KB to preserve \
             the stack-placeable invariant",
            s
        );
    }

    #[test]
    fn test_boxed_tables_stay_pointer_sized() {
        // FsPool (~280 KB), MountRegistry (~258 KB) and MockUserMemory
        // (~132 KB) keep their fixed-size arrays on the heap.  Each
        // wrapper must stay pointer-sized so that moving one by value
        // copies a pointer, not the whole table.
        let pool = core::mem::size_of::<FsPool>();
        let reg = core::mem::size_of::<crate::mount::MountRegistry>();
        let mem = core::mem::size_of::<crate::memory::MockUserMemory>();
        assert!(
            pool <= 64,
            "FsPool size = {} bytes; expected pointer-sized (<= 64)",
            pool
        );
        assert!(
            reg <= 64,
            "MountRegistry size = {} bytes; expected pointer-sized (<= 64)",
            reg
        );
        assert!(
            mem <= 64,
            "MockUserMemory size = {} bytes; expected pointer-sized (<= 64)",
            mem
        );
    }

    #[test]
    fn test_namespace_table_not_excessive() {
        let s = core::mem::size_of::<NamespaceTable>();
        // NamespaceTable previously grew to 2.1 MB; with 16 slots of
        // NamespaceView (~4.3 KB each) it should stay under 128 KB.
        assert!(
            s <= 128 * 1024,
            "NamespaceTable size = {} bytes ({:.1} KB); exceeds 128 KB",
            s,
            s as f64 / 1024.0
        );
    }

    #[test]
    fn test_in_memory_mock_fs_not_excessive() {
        let s = core::mem::size_of::<InMemoryMockFs>();
        // Each InMemoryMockFs instance should stay under 40 KB: the
        // data pool is 8 slots x 4096-byte files (32 KB) plus the
        // node table. FsPool heap-boxes the instances, so this does
        // not grow VfsServer itself.
        assert!(
            s <= 40 * 1024,
            "InMemoryMockFs size = {} bytes ({:.1} KB); exceeds 40 KB",
            s,
            s as f64 / 1024.0
        );
    }

    // -----------------------------------------------------------------------
    // Additional footprint regression tests (Phase 4B.2)
    // -----------------------------------------------------------------------

    #[test]
    fn test_mount_registry_not_excessive() {
        let s = core::mem::size_of::<crate::mount::MountRegistry>();
        // The 64-slot entry array (~258 KB) is heap-boxed; the wrapper
        // must stay pointer-sized.
        assert!(
            s <= 64,
            "MountRegistry size = {} bytes; exceeds 64 bytes (box removed?)",
            s
        );
    }

    #[test]
    fn test_vfs_client_not_excessive() {
        use crate::mock_transport::MockVfsTransport;
        let s = core::mem::size_of::<crate::client::VfsClient<MockVfsTransport>>();
        assert!(
            s <= 12 * 1024,
            "VfsClient<MockVfsTransport> size = {} bytes ({:.1} KB); exceeds 12 KB",
            s,
            s as f64 / 1024.0
        );
    }

    // =======================================================================
    // Phase 4G — Security epoch and handle revocation (server-side)
    // =======================================================================

    /// Helper: open a file with CREATE+RDWR at /f, return the handle.
    fn open_scratch_file(srv: &mut VfsServer, pid: ProcessId, rid: u64) -> VfsHandle {
        let req = make_open_req(
            pid,
            rid,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, b"/f");
        assert!(
            rsp.header.result.is_ok(),
            "open /f failed: {:?}",
            rsp.header.result
        );
        rsp.handle
    }

    /// Helper: open directory at /d, return the handle.
    fn open_scratch_dir(srv: &mut VfsServer, pid: ProcessId, rid: u64) -> VfsHandle {
        // Create the directory first via driver directly.
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            fs.create_dir(
                &np("/d"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        let req = make_open_req(
            pid,
            rid,
            0x1000,
            2,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::new_directory(0o755),
        );
        let rsp = srv.handle_open(&req, b"/d");
        assert!(
            rsp.header.result.is_ok(),
            "open /d failed: {:?}",
            rsp.header.result
        );
        rsp.handle
    }

    // -- Revocation matrix ---------------------------------------------------

    #[test]
    fn test_phase4g_revoke_context_read_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        // Write some data first.
        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        assert!(write_rsp.header.result.is_ok());

        // Resolve context and revoke it.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        // Read after revoke → Revoked.
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 3, handle, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4g_revoke_context_write_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        assert_eq!(write_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4g_revoke_context_seek_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        let seek_rsp = srv.handle_seek(&make_seek_req(pid, 2, handle, 0, SeekWhence::Set));
        assert_eq!(seek_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4g_revoke_context_stat_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        let stat_rsp = srv.handle_stat(&make_stat_req(pid, 2, handle));
        assert_eq!(stat_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4g_revoke_context_readdir_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_dir(&mut srv, pid, 1);

        // readdir works before revoke.
        let rd_req = crate::ipc::ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                2,
                pid,
                crate::ipc::ReadDirRequest::payload_size(),
            ),
            handle,
        };
        let rd_rsp = srv.handle_readdir(&rd_req);
        assert!(
            rd_rsp.header.result.is_ok(),
            "readdir before revoke must work"
        );

        // Revoke.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        // readdir after revoke → Revoked.
        let rd_rsp2 = srv.handle_readdir(&rd_req);
        assert_eq!(rd_rsp2.header.result, VfsError::Revoked.to_result_code());
    }

    // -- Close after revoke --------------------------------------------------

    #[test]
    fn test_phase4g_close_by_owner_after_revoke_succeeds() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        let close_rsp = srv.handle_close(&make_close_req(pid, 2, handle));
        assert!(
            close_rsp.header.result.is_ok(),
            "close by owner after revoke must succeed"
        );
    }

    #[test]
    fn test_phase4g_close_by_other_after_revoke_fails() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        let other_pid = ProcessId::new(999);
        let close_rsp = srv.handle_close(&make_close_req(other_pid, 2, handle));
        assert_eq!(
            close_rsp.header.result,
            VfsError::BadHandle.to_result_code()
        );
    }

    #[test]
    fn test_phase4g_after_close_revoked_handle_bad_handle() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        // Close first.
        let close_rsp = srv.handle_close(&make_close_req(pid, 2, handle));
        assert!(close_rsp.header.result.is_ok());

        // Then read → BadHandle (already closed).
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 3, handle, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());
    }

    // -- New open after revoke -----------------------------------------------

    #[test]
    fn test_phase4g_new_open_after_revoke_works() {
        let (mut srv, pid, _) = setup_server();
        let handle_a = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        // Old handle is revoked.
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle_a, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::Revoked.to_result_code());

        // New open works.
        let handle_b = open_scratch_file(&mut srv, pid, 3);
        let write_rsp = srv.handle_write(&make_write_req(pid, 4, handle_b, 0x3000, 3), b"abc");
        assert!(
            write_rsp.header.result.is_ok(),
            "new open after revoke must work"
        );
    }

    #[test]
    fn test_phase4g_second_revoke_affects_only_new_handle() {
        let (mut srv, pid, _) = setup_server();
        let handle_a = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();

        // First revoke.
        srv.revoke_security_context(ctx_id).unwrap();

        // Open after first revoke gets epoch 2.
        let handle_b = open_scratch_file(&mut srv, pid, 2);

        // Second revoke.
        srv.revoke_security_context(ctx_id).unwrap();

        // Both handles revoked (B was opened at epoch 2, now at epoch 3).
        let mut buf = [0u8; 3];
        let read_a = srv.handle_read(&make_read_req(pid, 3, handle_a, 0x2000, 3), &mut buf);
        assert_eq!(read_a.header.result, VfsError::Revoked.to_result_code());
        let read_b = srv.handle_read(&make_read_req(pid, 4, handle_b, 0x2000, 3), &mut buf);
        assert_eq!(read_b.header.result, VfsError::Revoked.to_result_code());

        // New open after second revoke gets epoch 3 and works.
        let handle_c = open_scratch_file(&mut srv, pid, 5);
        let write_rsp = srv.handle_write(&make_write_req(pid, 6, handle_c, 0x3000, 3), b"xyz");
        assert!(
            write_rsp.header.result.is_ok(),
            "third open after two revokes must work"
        );
    }

    // -- Update without revoke -----------------------------------------------

    #[test]
    fn test_phase4g_update_preserves_existing_handles() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        // Write works.
        let write_rsp = srv.handle_write(&make_write_req(pid, 2, handle, 0x3000, 3), b"abc");
        assert!(write_rsp.header.result.is_ok());

        // Update to remove WRITE_DATA.
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL.difference(VfsRights::BYPASS_DAC | VfsRights::WRITE_DATA),
            ),
        )
        .unwrap();

        // Old handle still has write via snapshot (epoch unchanged).
        let write_rsp2 = srv.handle_write(&make_write_req(pid, 3, handle, 0x3000, 3), b"xyz");
        assert!(
            write_rsp2.header.result.is_ok(),
            "update must preserve old handle rights"
        );

        // New open without WRITE_DATA should not get write.
        let req2 = make_open_req(
            pid,
            4,
            0x1000,
            2,
            OpenFlags::WRONLY | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp2 = srv.handle_open(&req2, b"/g");
        assert!(rsp2.header.result.is_ok(), "second open should succeed");
        let handle2 = rsp2.handle;
        let write_rsp3 = srv.handle_write(&make_write_req(pid, 5, handle2, 0x3000, 3), b"123");
        assert_eq!(
            write_rsp3.header.result,
            VfsError::PermissionDenied.to_result_code(),
            "new open after update must respect current credentials"
        );
    }

    #[test]
    fn test_phase4g_update_does_not_change_epoch() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        let epoch_before = srv
            .process_security()
            .context_table()
            .current_epoch(ctx_id)
            .unwrap();

        // Update credentials.
        srv.update_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::READ_DATA),
        )
        .unwrap();

        let epoch_after = srv
            .process_security()
            .context_table()
            .current_epoch(ctx_id)
            .unwrap();
        assert_eq!(epoch_before, epoch_after, "update must not change epoch");

        // Old handle still works.
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle, 0x2000, 3), &mut buf);
        assert!(read_rsp.header.result.is_ok());
    }

    // -- Shared contexts -----------------------------------------------------

    #[test]
    fn test_phase4g_shared_context_revoke_affects_both() {
        let (mut srv, pid_a, _) = setup_server();
        let pid_b = ProcessId::new(2);

        // Bind PID B to the same context as PID A by getting PID A's context.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid_a)
            .unwrap();
        srv.process_security_mut()
            .binding_table_mut()
            .bind_process_context(pid_b, ctx_id)
            .unwrap();

        // Also need to bind PID B to a namespace.
        let ns_id = srv.process_namespaces().resolve_namespace(pid_a).unwrap();
        srv.bind_process_to_namespace(pid_b, ns_id).unwrap();

        let handle_a = open_scratch_file(&mut srv, pid_a, 1);
        let handle_b = open_scratch_file(&mut srv, pid_b, 2);

        // Revoke the shared context.
        srv.revoke_security_context(ctx_id).unwrap();

        // Both handles are revoked.
        let mut buf = [0u8; 3];
        let read_a = srv.handle_read(&make_read_req(pid_a, 3, handle_a, 0x2000, 3), &mut buf);
        assert_eq!(read_a.header.result, VfsError::Revoked.to_result_code());

        let read_b = srv.handle_read(&make_read_req(pid_b, 4, handle_b, 0x2000, 3), &mut buf);
        assert_eq!(read_b.header.result, VfsError::Revoked.to_result_code());

        // Each owner can close their own handle.
        let close_a = srv.handle_close(&make_close_req(pid_a, 5, handle_a));
        assert!(close_a.header.result.is_ok());

        let close_b = srv.handle_close(&make_close_req(pid_b, 6, handle_b));
        assert!(close_b.header.result.is_ok());
    }

    // -- Different contexts --------------------------------------------------

    #[test]
    fn test_phase4g_different_contexts_isolated() {
        let (mut srv, pid_a, _) = setup_server();
        let pid_b = ProcessId::new(2);

        // Bind PID B with its own credentials (creates a separate private context).
        srv.bind_process_credentials(
            pid_b,
            VfsCredentials::new(PrincipalId::new(2), GroupId::new(2), VfsRights::ALL),
        )
        .unwrap();
        let ns_id = srv.process_namespaces().resolve_namespace(pid_a).unwrap();
        srv.bind_process_to_namespace(pid_b, ns_id).unwrap();

        let handle_a = open_scratch_file(&mut srv, pid_a, 1);
        let handle_b = open_scratch_file(&mut srv, pid_b, 2);

        // Revoke context of PID A only.
        let ctx_a = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid_a)
            .unwrap();
        srv.revoke_security_context(ctx_a).unwrap();

        // PID A's handle is revoked.
        let mut buf = [0u8; 3];
        let read_a = srv.handle_read(&make_read_req(pid_a, 3, handle_a, 0x2000, 3), &mut buf);
        assert_eq!(read_a.header.result, VfsError::Revoked.to_result_code());

        // PID B's handle still works.
        let read_b = srv.handle_read(&make_read_req(pid_b, 4, handle_b, 0x2000, 3), &mut buf);
        assert!(read_b.header.result.is_ok(), "PID B should not be affected");
    }

    // -- revoke_process_context (renamed from revoke_process_handles) ---------

    #[test]
    fn test_phase4g_revoke_process_context_works() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        // Use the renamed API.
        srv.revoke_process_context(pid).unwrap();

        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4g_revoke_process_context_not_bound_fails() {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(999);
        assert_eq!(
            srv.revoke_process_context(pid),
            Err(VfsError::PermissionDenied),
        );
    }

    // -- revoke_security_context on nonexistent ------------------------------

    #[test]
    fn test_phase4g_revoke_nonexistent_context_fails() {
        let mut srv = VfsServer::new();
        assert_eq!(
            srv.revoke_security_context(SecurityContextId::new(999)),
            Err(VfsError::NotFound),
        );
    }

    // -- Stale context (context removed) -------------------------------------

    #[test]
    fn test_phase4g_removed_context_returns_revoked() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        // Remove the context directly (simulates cleanup/reclaim).
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.process_security_mut()
            .context_table_mut()
            .remove_context_unchecked(ctx_id)
            .unwrap();

        // Handles referencing the removed context should return Revoked.
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    // -- cleanup_process -----------------------------------------------------

    #[test]
    fn test_phase4g_cleanup_process_no_handles() {
        let (mut srv, pid, _) = setup_server();
        let report = srv.cleanup_process(pid).unwrap();
        assert_eq!(report.closed_handles, 0);
        assert!(report.namespace_unbound);
        assert!(report.security_unbound);
    }

    #[test]
    fn test_phase4g_cleanup_process_one_handle() {
        let (mut srv, pid, _) = setup_server();
        let _handle = open_scratch_file(&mut srv, pid, 1);

        let report = srv.cleanup_process(pid).unwrap();
        assert_eq!(report.closed_handles, 1);
        assert!(report.namespace_unbound);
        assert!(report.security_unbound);
    }

    #[test]
    fn test_phase4g_cleanup_process_multiple_handles() {
        let (mut srv, pid, _) = setup_server();
        let _h1 = open_scratch_file(&mut srv, pid, 1);
        // Open a second file.
        let req2 = make_open_req(
            pid,
            2,
            0x1000,
            2,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp2 = srv.handle_open(&req2, b"/g");
        assert!(rsp2.header.result.is_ok());

        let report = srv.cleanup_process(pid).unwrap();
        assert_eq!(report.closed_handles, 2);
    }

    #[test]
    fn test_phase4g_cleanup_process_revoked_handles_also_closed() {
        let (mut srv, pid, _) = setup_server();
        let _handle = open_scratch_file(&mut srv, pid, 1);

        // Revoke the context first.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        srv.revoke_security_context(ctx_id).unwrap();

        // Cleanup should still close the revoked handle.
        let report = srv.cleanup_process(pid).unwrap();
        assert_eq!(report.closed_handles, 1);
    }

    #[test]
    fn test_phase4g_cleanup_process_does_not_affect_other_pids() {
        let (mut srv, pid_a, _) = setup_server();
        let pid_b = ProcessId::new(2);

        // Set up PID B separately.
        srv.bind_process_credentials(
            pid_b,
            VfsCredentials::new(PrincipalId::new(2), GroupId::new(2), VfsRights::ALL),
        )
        .unwrap();
        let ns_id = srv.process_namespaces().resolve_namespace(pid_a).unwrap();
        srv.bind_process_to_namespace(pid_b, ns_id).unwrap();

        let _handle_a = open_scratch_file(&mut srv, pid_a, 1);
        let handle_b = open_scratch_file(&mut srv, pid_b, 2);

        // Cleanup PID A only.
        srv.cleanup_process(pid_a).unwrap();

        // PID B's handle should still work.
        let mut buf = [0u8; 3];
        let read_b = srv.handle_read(&make_read_req(pid_b, 3, handle_b, 0x2000, 3), &mut buf);
        assert!(
            read_b.header.result.is_ok(),
            "PID B should not be affected by cleanup of PID A"
        );
    }

    #[test]
    fn test_phase4g_cleanup_process_then_handle_invalid() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_scratch_file(&mut srv, pid, 1);

        srv.cleanup_process(pid).unwrap();

        // Handle is now invalid.
        let mut buf = [0u8; 3];
        let read_rsp = srv.handle_read(&make_read_req(pid, 2, handle, 0x2000, 3), &mut buf);
        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());
    }

    #[test]
    fn test_phase4g_cleanup_process_twice_second_is_idempotent() {
        let (mut srv, pid, _) = setup_server();
        let _handle = open_scratch_file(&mut srv, pid, 1);

        let r1 = srv.cleanup_process(pid).unwrap();
        assert_eq!(r1.closed_handles, 1);

        // Second cleanup: nothing to close, flags are false.
        let r2 = srv.cleanup_process(pid).unwrap();
        assert_eq!(r2.closed_handles, 0);
        assert!(!r2.namespace_unbound);
        assert!(!r2.security_unbound);
    }

    #[test]
    fn test_phase4g_cleanup_process_reclaims_private_context_if_no_handles_remain() {
        let (mut srv, pid_a, _) = setup_server();
        // PID A created its own private context via bind.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid_a)
            .unwrap();

        let _handle_a = open_scratch_file(&mut srv, pid_a, 1);
        srv.cleanup_process(pid_a).unwrap();

        // Context should be reclaimed (no remaining handles or bindings).
        assert!(
            !srv.process_security()
                .context_table()
                .contains_context(ctx_id),
            "private context should be reclaimed after cleanup"
        );
    }

    #[test]
    fn test_phase4g_cleanup_process_shared_context_not_reclaimed() {
        let (mut srv, pid_a, _) = setup_server();
        let pid_b = ProcessId::new(2);

        // Share context: bind PID B to PID A's context.
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid_a)
            .unwrap();
        srv.process_security_mut()
            .binding_table_mut()
            .bind_process_context(pid_b, ctx_id)
            .unwrap();
        let ns_id = srv.process_namespaces().resolve_namespace(pid_a).unwrap();
        srv.bind_process_to_namespace(pid_b, ns_id).unwrap();

        let h_a = open_scratch_file(&mut srv, pid_a, 1);
        let h_b = open_scratch_file(&mut srv, pid_b, 2);

        // Cleanup PID A — PID B still has handles + binding.
        srv.cleanup_process(pid_a).unwrap();
        let _ = h_a; // suppress unused

        // Context should NOT be reclaimed (PID B still bound + handles).
        assert!(
            srv.process_security()
                .context_table()
                .contains_context(ctx_id),
            "shared context must not be reclaimed while another PID holds it"
        );

        // PID B's handle still works.
        let mut buf = [0u8; 3];
        let read_b = srv.handle_read(&make_read_req(pid_b, 3, h_b, 0x2000, 3), &mut buf);
        assert!(
            read_b.header.result.is_ok(),
            "PID B handle must survive cleanup of PID A"
        );
    }

    // -- unbind_process_credentials context reclaim -------------------------

    #[test]
    fn test_phase4g_unbind_process_credentials_reclaims_private_context() {
        let (mut srv, pid, _) = setup_server();
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();

        // Unbind (no handles exist, so context should be reclaimed).
        srv.unbind_process_credentials(pid).unwrap();

        assert!(
            !srv.process_security()
                .context_table()
                .contains_context(ctx_id),
            "unbind should reclaim private context when no handles exist"
        );
    }

    // -----------------------------------------------------------------------
    // Phase 4H — Attenuated capability delegation
    // -----------------------------------------------------------------------

    fn setup_delegation_server() -> (VfsServer, ProcessId, ProcessId, NamespaceId) {
        let mut srv = VfsServer::new();
        let src_pid = ProcessId::new(1);
        let tgt_pid = ProcessId::new(2);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        for &pid in &[src_pid, tgt_pid] {
            srv.bind_process_to_namespace(pid, ns_id).unwrap();
            srv.bind_process_credentials(
                pid,
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();
        }
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        (srv, src_pid, tgt_pid, ns_id)
    }

    fn open_file(
        srv: &mut VfsServer,
        pid: ProcessId,
        rid: u64,
        path: &[u8],
        flags: OpenFlags,
    ) -> VfsHandle {
        let req = make_open_req(
            pid,
            rid,
            0x1000,
            path.len() as u32,
            flags,
            FileMode::new_regular(0o644),
        );
        let rsp = srv.handle_open(&req, path);
        assert!(rsp.header.result.is_ok(), "open failed for pid {:?}", pid);
        rsp.handle
    }

    fn delegate(
        srv: &mut VfsServer,
        src_pid: ProcessId,
        handle: VfsHandle,
        tgt_pid: ProcessId,
        rights: VfsRights,
    ) -> DelegatedHandleInfo {
        srv.delegate_handle(src_pid, handle, tgt_pid, rights)
            .expect("delegation should succeed")
    }

    // -- Basic delegation ---------------------------------------------------

    #[test]
    fn test_phase4h_delegate_readonly() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Write data so there's something to read
        let w = srv.handle_write(&make_write_req(src_pid, 2, h, 0x3000, 4), b"abcd");
        assert!(w.header.result.is_ok());

        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert!(info.granted_rights.contains(VfsRights::READ_DATA));
        assert!(!info.granted_rights.contains(VfsRights::WRITE_DATA));

        // Target can read
        let seek_rsp =
            srv.handle_seek(&make_seek_req(tgt_pid, 11, info.handle, 0, SeekWhence::Set));
        assert!(seek_rsp.header.result.is_ok());
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(r.header.result.is_ok());
        assert_eq!(r.bytes, 4);
        assert_eq!(&buf, b"abcd");

        // Target cannot write
        let w = srv.handle_write(
            &make_write_req(tgt_pid, 11, info.handle, 0x3000, 4),
            b"test",
        );
        assert_eq!(w.header.result, VfsError::PermissionDenied.to_result_code());
    }

    #[test]
    fn test_phase4h_delegate_writeonly() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/w",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::WRITE_DATA);
        assert!(info.granted_rights.contains(VfsRights::WRITE_DATA));
        assert!(!info.granted_rights.contains(VfsRights::READ_DATA));

        // Target can write
        let w = srv.handle_write(
            &make_write_req(tgt_pid, 10, info.handle, 0x3000, 4),
            b"abcd",
        );
        assert!(w.header.result.is_ok());
        assert_eq!(w.bytes, 4);

        // Target cannot read
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 11, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::PermissionDenied.to_result_code());
    }

    // -- Rights escalation fails --------------------------------------------

    #[test]
    fn test_phase4h_delegate_rights_escalation_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/e",
            OpenFlags::RDONLY | OpenFlags::CREATE,
        );

        // Cannot delegate WRITE_DATA when source only has READ_DATA
        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::WRITE_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_delegate_invalid_rights_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/f",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // DELEGATE_HANDLE itself is not delegable
        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::DELEGATE_HANDLE);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    // -- Missing rights denied ----------------------------------------------

    #[test]
    fn test_phase4h_source_without_delegate_handle_fails() {
        let mut srv = VfsServer::new();
        let src_pid = ProcessId::new(1);
        let tgt_pid = ProcessId::new(2);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(src_pid, ns_id).unwrap();
        srv.bind_process_to_namespace(tgt_pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        // Source has ALL except DELEGATE_HANDLE
        let no_delegate = VfsRights::ALL.difference(VfsRights::DELEGATE_HANDLE);
        srv.bind_process_credentials(
            src_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, no_delegate),
        )
        .unwrap();
        srv.bind_process_credentials(
            tgt_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/x",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_target_without_receive_handle_fails() {
        let mut srv = VfsServer::new();
        let src_pid = ProcessId::new(1);
        let tgt_pid = ProcessId::new(2);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(src_pid, ns_id).unwrap();
        srv.bind_process_to_namespace(tgt_pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            src_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        // Target lacks RECEIVE_HANDLE
        let no_receive = VfsRights::ALL.difference(VfsRights::RECEIVE_HANDLE);
        srv.bind_process_credentials(
            tgt_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, no_receive),
        )
        .unwrap();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/y",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    // -- Wrong PID ----------------------------------------------------------

    #[test]
    fn test_phase4h_wrong_source_pid_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/z",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // PID 99 tries to delegate PID 1's handle — it lacks creds -> PermissionDenied
        let r = srv.delegate_handle(ProcessId::new(99), h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_wrong_target_lacks_creds_fails() {
        let mut srv = VfsServer::new();
        let src_pid = ProcessId::new(1);
        let tgt_pid = ProcessId::new(2);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(src_pid, ns_id).unwrap();
        srv.bind_process_to_namespace(tgt_pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        // Only source has creds; target has none
        srv.bind_process_credentials(
            src_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/z",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    // -- Explicit revoke ----------------------------------------------------

    #[test]
    fn test_phase4h_revoke_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/r",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Revoke
        srv.revoke_delegation(src_pid, info.delegation_id).unwrap();

        // Target can no longer use the handle
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::Revoked.to_result_code());

        // Target can still close
        let c = srv.handle_close(&make_close_req(tgt_pid, 11, info.handle));
        assert!(c.header.result.is_ok());
    }

    #[test]
    fn test_phase4h_revoke_delegation_idempotent() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/ri",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        assert!(srv.revoke_delegation(src_pid, info.delegation_id).is_ok());
        // Second revoke should still succeed
        assert!(srv.revoke_delegation(src_pid, info.delegation_id).is_ok());
    }

    // -- Context revocation breaks delegation --------------------------------

    #[test]
    fn test_phase4h_source_context_revoke_breaks_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/src",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Revoke source's security context
        srv.revoke_process_context(src_pid).unwrap();

        // Target sees Revoked
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::Revoked.to_result_code());

        // Target can close
        assert!(srv
            .handle_close(&make_close_req(tgt_pid, 11, info.handle))
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_phase4h_target_context_revoke_breaks_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/tgt",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Revoke target's security context
        srv.revoke_process_context(tgt_pid).unwrap();

        // Target sees Revoked (via check_epoch on the entry)
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::Revoked.to_result_code());
    }

    // -- Source close does not affect target ---------------------------------

    #[test]
    fn test_phase4h_source_close_does_not_affect_target() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/sc",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Write some data via source so there's something to read
        let w = srv.handle_write(&make_write_req(src_pid, 10, h, 0x3000, 4), b"data");
        assert!(w.header.result.is_ok());

        // Source closes original handle
        assert!(srv
            .handle_close(&make_close_req(src_pid, 11, h))
            .header
            .result
            .is_ok());

        // Target can still read
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 12, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(
            r.header.result.is_ok(),
            "target read after source close should work"
        );
        assert_eq!(r.bytes, 4);
    }

    // -- Target close cleans up delegation record ---------------------------

    #[test]
    fn test_phase4h_target_close_removes_delegation_record() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/tc",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let did = info.delegation_id;
        assert!(srv.delegation_table().resolve(did).is_ok());

        // Target closes
        assert!(srv
            .handle_close(&make_close_req(tgt_pid, 10, info.handle))
            .header
            .result
            .is_ok());

        // Delegation record should be gone
        assert!(srv.delegation_table().resolve(did).is_err());
    }

    // -- Handle close by wrong PID rejected ---------------------------------

    #[test]
    fn test_phase4h_target_cannot_close_source_original() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/soc",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Target tries to close source's original handle
        let c = srv.handle_close(&make_close_req(tgt_pid, 10, h));
        assert_eq!(c.header.result, VfsError::BadHandle.to_result_code());

        // Source tries to close target's delegated handle
        let c = srv.handle_close(&make_close_req(src_pid, 11, info.handle));
        assert_eq!(c.header.result, VfsError::BadHandle.to_result_code());
    }

    // -- Same-PID delegation -----------------------------------------------

    #[test]
    fn test_phase4h_delegate_to_self() {
        let (mut srv, src_pid, _, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/self",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Delegate to self
        let info = delegate(&mut srv, src_pid, h, src_pid, VfsRights::READ_DATA);
        assert_ne!(info.handle, h);

        // Both handles usable
        let mut buf = [0u8; 4];
        let r = srv.handle_read(&make_read_req(src_pid, 10, h, 0x2000, 4), &mut buf);
        assert!(r.header.result.is_ok());
        let r = srv.handle_read(
            &make_read_req(src_pid, 11, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(r.header.result.is_ok());
    }

    // -- Independent offsets ------------------------------------------------

    #[test]
    fn test_phase4h_independent_offsets() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/off",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Write bytes 0..3 = "AAAA"
        let w = srv.handle_write(&make_write_req(src_pid, 10, h, 0x3000, 4), b"AAAA");
        assert!(w.header.result.is_ok());

        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Seek source to offset 0
        let s = srv.handle_seek(&make_seek_req(src_pid, 11, h, 0, SeekWhence::Set));
        assert!(s.header.result.is_ok());
        assert_eq!(s.offset, 0);

        // Seek target to offset 2
        let s = srv.handle_seek(&make_seek_req(tgt_pid, 12, info.handle, 2, SeekWhence::Set));
        assert!(s.header.result.is_ok());
        assert_eq!(s.offset, 2);

        // Read from source — should see "AAAA" from offset 0
        let mut buf1 = [0u8; 4];
        let r1 = srv.handle_read(&make_read_req(src_pid, 13, h, 0x2000, 4), &mut buf1);
        assert!(r1.header.result.is_ok());
        assert_eq!(&buf1, b"AAAA");

        // Read from target — should see "AA" from offset 2
        let mut buf2 = [0u8; 2];
        let r2 = srv.handle_read(
            &make_read_req(tgt_pid, 14, info.handle, 0x2000, 2),
            &mut buf2,
        );
        assert!(r2.header.result.is_ok());
        assert_eq!(&buf2, b"AA");
    }

    // -- Transitive delegation denied ---------------------------------------

    #[test]
    fn test_phase4h_delegate_from_delegated_handle_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/td",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Target tries to re-delegate its received handle
        let r = srv.delegate_handle(
            tgt_pid,
            info.handle,
            ProcessId::new(3),
            VfsRights::READ_DATA,
        );
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    // -- Table exhaustion ---------------------------------------------------

    #[test]
    fn test_phase4h_resource_exhaustion_stops_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        // Delegate until exhaustion (driver handles, open files, or delegation
        // table — whichever hits first).
        let mut count = 0;
        let max_tries = VFS_MAX_DELEGATIONS + VFS_MAX_DRIVER_HANDLES + 10;
        for i in 0..max_tries {
            // open_file may itself fail when driver handles are exhausted
            let req = make_open_req(
                src_pid,
                (i * 2 + 1) as u64,
                0x1000,
                3,
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            );
            let rsp = srv.handle_open(&req, b"/ex");
            if rsp.header.result.is_err() {
                assert!(count > 0, "at least one delegation should succeed");
                return; // open failed = resources exhausted
            }
            let h = rsp.handle;
            match srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA) {
                Ok(_) => count += 1,
                Err(e) => {
                    assert_eq!(e, VfsError::TooManyOpenFilesGlobal);
                    assert!(count > 0, "at least one delegation should succeed");
                    return;
                }
            }
        }
        panic!(
            "expected exhaustion after at most {} tries, but {} succeeded",
            max_tries, count
        );
    }

    // -- Different namespaces -----------------------------------------------

    #[test]
    fn test_phase4h_different_namespaces() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        // Move target to a different namespace
        let ns2 = srv
            .create_namespace(np("/other"), NamespaceFlags::NONE)
            .unwrap();
        srv.bind_process_to_namespace(tgt_pid, ns2).unwrap();
        // Mount a different driver in ns2 (registration is global)
        srv.mount_in_namespace(ns2, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();

        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/ns",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(
            r.header.result.is_ok(),
            "delegation should work across namespaces"
        );
    }

    // -- Unlink lifecycle ---------------------------------------------------

    #[test]
    fn test_phase4h_unlink_with_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/ul",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Write via source
        let w = srv.handle_write(&make_write_req(src_pid, 10, h, 0x3000, 4), b"data");
        assert!(w.header.result.is_ok());

        // Unlink the file
        let unlink_req = crate::ipc::UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                11,
                src_pid,
                crate::ipc::UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 3),
            flags: 0,
            _pad: [0; 4],
        };
        let ul_rsp = srv.handle_unlink(&unlink_req, b"/ul");
        assert!(ul_rsp.header.result.is_ok());

        // Target can still read (file still open)
        let seek_rsp =
            srv.handle_seek(&make_seek_req(tgt_pid, 12, info.handle, 0, SeekWhence::Set));
        assert!(seek_rsp.header.result.is_ok());
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 13, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(r.header.result.is_ok());
        assert_eq!(&buf, b"data");
    }

    // -- Cleanup process includes delegation --------------------------------

    #[test]
    fn test_phase4h_cleanup_process_revokes_src_delegations() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/cu",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Cleanup source
        let report = srv.cleanup_process(src_pid).unwrap();
        assert!(
            report.revoked_delegations > 0 || report.removed_delegations > 0,
            "cleanup should handle delegation records"
        );

        // Target sees Revoked
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4h_delegate_echoes_handle_and_rights() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/echo",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let info = srv
            .delegate_handle(
                src_pid,
                h,
                tgt_pid,
                VfsRights::READ_DATA | VfsRights::READ_METADATA,
            )
            .unwrap();

        // Delegated handle must be different from source
        assert_ne!(info.handle, h);
        assert_eq!(
            info.granted_rights,
            VfsRights::READ_DATA | VfsRights::READ_METADATA
        );
    }

    #[test]
    fn test_phase4h_bogus_delegation_id_rejected() {
        let (mut srv, src_pid, _, _) = setup_delegation_server();
        let r = srv.revoke_delegation(src_pid, DelegationId::new(9999));
        assert_eq!(r, Err(VfsError::NotFound));
    }

    #[test]
    fn test_phase4h_revoke_wrong_pid_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/wr",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Target PID cannot revoke
        let r = srv.revoke_delegation(tgt_pid, info.delegation_id);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_revoke_target_after_source_still_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/wr2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Source revokes first
        srv.revoke_delegation(src_pid, info.delegation_id).unwrap();

        // Target tries to revoke after source already revoked — still PermissionDenied
        let r = srv.revoke_delegation(tgt_pid, info.delegation_id);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_revoke_nonexistent_delegation_fails() {
        let (mut srv, src_pid, _, _) = setup_delegation_server();
        let fake_id = crate::security::DelegationId::new(999);
        let r = srv.revoke_delegation(src_pid, fake_id);
        assert_eq!(r, Err(VfsError::NotFound));
    }

    // -- Update without revoke ------------------------------------------------

    #[test]
    fn test_phase4h_source_update_removes_delegate_right() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/supd",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Update source credentials to remove DELEGATE_HANDLE
        let mut no_delegate = VfsRights::ALL;
        no_delegate = no_delegate.difference(VfsRights::DELEGATE_HANDLE);
        srv.update_process_credentials(
            src_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, no_delegate),
        )
        .unwrap();

        // Existing delegation still works
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(r.header.result.is_ok());

        // But new delegation fails
        let h2 = open_file(
            &mut srv,
            src_pid,
            2,
            b"/supd2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let r = srv.delegate_handle(src_pid, h2, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_target_update_removes_receive_right() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/tupd",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Update target credentials to remove RECEIVE_HANDLE
        let mut no_receive = VfsRights::ALL;
        no_receive = no_receive.difference(VfsRights::RECEIVE_HANDLE);
        srv.update_process_credentials(
            tgt_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, no_receive),
        )
        .unwrap();

        // Existing delegation still works
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        assert!(r.header.result.is_ok());

        // But new delegation to this target fails
        let h2 = open_file(
            &mut srv,
            src_pid,
            2,
            b"/tupd2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let r = srv.delegate_handle(src_pid, h2, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));
    }

    #[test]
    fn test_phase4h_target_update_does_not_expand_handle_rights() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/te",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        // Delegate read-only
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Update target to have WRITE_DATA
        let mut expanded = VfsRights::ALL;
        expanded = expanded.difference(VfsRights::DELEGATE_HANDLE); // keep RECEIVE_HANDLE
        srv.update_process_credentials(
            tgt_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, expanded),
        )
        .unwrap();

        // Target still cannot write via delegated handle (attenuation preserved)
        let w = srv.handle_write(
            &make_write_req(tgt_pid, 10, info.handle, 0x3000, 4),
            b"test",
        );
        assert_eq!(w.header.result, VfsError::PermissionDenied.to_result_code());

        // But source can still write
        let w2 = srv.handle_write(&make_write_req(src_pid, 11, h, 0x3000, 4), b"test");
        assert!(w2.header.result.is_ok());
    }

    // -- rmdir lifecycle ------------------------------------------------------

    #[test]
    fn test_phase4h_rmdir_with_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        // Create directory
        {
            let (driver, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            driver
                .mkdir(
                    &np("/d"),
                    FileMode::new_directory(0o755),
                    fs,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
        }

        // Open and delegate directory with LIST_DIRECTORY + READ_METADATA
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/d",
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
        );
        let info = delegate(
            &mut srv,
            src_pid,
            h,
            tgt_pid,
            VfsRights::LIST_DIRECTORY | VfsRights::READ_METADATA,
        );

        // Target can stat the directory
        let st = srv.handle_stat(&make_stat_req(tgt_pid, 10, info.handle));
        assert!(st.header.result.is_ok());

        // Rmdir the directory
        let rmdir_req = make_rmdir_req(src_pid, 11, 0x1000, 2, 0);
        let rmdir_rsp = srv.handle_rmdir(&rmdir_req, b"/d");
        assert!(rmdir_rsp.header.result.is_ok());

        // Target stat shows link_count == 0
        let st2 = srv.handle_stat(&make_stat_req(tgt_pid, 12, info.handle));
        assert!(st2.header.result.is_ok());
        assert_eq!(st2.stat.link_count, 0);

        // Target close
        assert!(srv
            .handle_close(&make_close_req(tgt_pid, 13, info.handle))
            .header
            .result
            .is_ok());
    }

    // -- Cleanup when PID is target -------------------------------------------

    #[test]
    fn test_phase4h_cleanup_process_removes_target_delegations() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/ct",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Cleanup target
        let report = srv.cleanup_process(tgt_pid).unwrap();
        assert!(
            report.removed_delegations > 0,
            "cleanup should remove target delegation records"
        );

        // Source handle still works
        let w = srv.handle_write(&make_write_req(src_pid, 10, h, 0x3000, 4), b"data");
        assert!(w.header.result.is_ok());
    }

    // -- Cleanup when PID is both source and target ---------------------------

    #[test]
    fn test_phase4h_cleanup_process_source_and_target() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        // A delegates to B
        let h_a = open_file(
            &mut srv,
            src_pid,
            1,
            b"/a",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _info_a = delegate(&mut srv, src_pid, h_a, tgt_pid, VfsRights::READ_DATA);

        // B delegates to C (using different source file)
        let h_b = open_file(
            &mut srv,
            tgt_pid,
            2,
            b"/b",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let pid_c = ProcessId::new(3);
        // Bind PID C
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid_c, ns_id).unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid_c,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let info_b = delegate(&mut srv, tgt_pid, h_b, pid_c, VfsRights::READ_DATA);

        // Cleanup B (tgt_pid) - should close its received handle AND revoke its delegated handle
        let report = srv.cleanup_process(tgt_pid).unwrap();

        // B's received delegation (from A) is removed
        assert!(report.removed_delegations > 0);
        // B's emitted delegation (to C) is revoked
        assert!(report.revoked_delegations > 0);

        // C's handle is Revoked
        let mut buf = [0u8; 4];
        let r = srv.handle_read(
            &make_read_req(pid_c, 10, info_b.handle, 0x2000, 4),
            &mut buf,
        );
        assert_eq!(r.header.result, VfsError::Revoked.to_result_code());

        // A's handle still works
        let w = srv.handle_write(&make_write_req(src_pid, 11, h_a, 0x3000, 4), b"data");
        assert!(w.header.result.is_ok());
    }

    // -- remove_context and delegations ---------------------------------------

    #[test]
    fn test_phase4h_remove_context_with_delegations_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(src_pid)
            .unwrap();

        // Try to remove context while delegation exists using low-level API
        // (this bypasses server's safety checks)
        let _r = srv
            .process_security_mut()
            .context_table_mut()
            .remove_context_unchecked(ctx_id);
        // Low-level remove_context doesn't check delegations, so it may succeed
        // But then the delegation should be Revoked
        let mut buf = [0u8; 4];
        let r2 = srv.handle_read(
            &make_read_req(tgt_pid, 10, info.handle, 0x2000, 4),
            &mut buf,
        );
        // Delegation should now be Revoked because source context was removed
        assert_eq!(r2.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4h_remove_context_after_delegation_cleanup() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Close target handle (removes delegation record)
        assert!(srv
            .handle_close(&make_close_req(tgt_pid, 10, info.handle))
            .header
            .result
            .is_ok());

        // Now source context should be removable (no bindings, no handles, no delegations)
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(src_pid)
            .unwrap();
        srv.unbind_process_credentials(src_pid).unwrap();
        // Context should now be reclaimable (no handles, no bindings)
        let r = srv.process_security_mut().try_reclaim_context(ctx_id);
        assert!(r.is_ok(), "context should be reclaimable after cleanup");

        // Source handle is closed, so no delegation exists
    }

    #[test]
    fn test_phase4h_remove_security_context_busy_active_binding() {
        let (mut srv, pid, _) = setup_server();
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        // Active binding exists → Busy
        assert_eq!(srv.remove_security_context(ctx_id), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4h_remove_security_context_busy_open_handle() {
        let (mut srv, pid, _) = setup_server();
        let _h = open_scratch_file(&mut srv, pid, 1);
        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(pid)
            .unwrap();
        // Normal handle → Busy
        assert_eq!(srv.remove_security_context(ctx_id), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4h_remove_security_context_busy_source_delegation() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc3",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let _ = info;

        let ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(src_pid)
            .unwrap();
        // Active delegation → Busy
        assert_eq!(srv.remove_security_context(ctx_id), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4h_remove_security_context_busy_target_delegated_handle() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc4",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let _ = info;

        // Try to remove TARGET's context while delegated handle is open → Busy
        let tgt_ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(tgt_pid)
            .unwrap();
        assert_eq!(srv.remove_security_context(tgt_ctx_id), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4h_remove_security_context_busy_revoked_delegation_open_handle() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc5",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Revoke delegation but keep handle open
        srv.revoke_delegation(src_pid, info.delegation_id).unwrap();

        // Source context still referenced by revoked delegation record → Busy
        let src_ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(src_pid)
            .unwrap();
        assert_eq!(srv.remove_security_context(src_ctx_id), Err(VfsError::Busy));

        // Target context still referenced by open handle → Busy
        let tgt_ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(tgt_pid)
            .unwrap();
        assert_eq!(srv.remove_security_context(tgt_ctx_id), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4h_remove_security_context_success_after_close() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rc6",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let src_ctx_id = srv
            .process_security()
            .binding_table()
            .resolve_process_context(src_pid)
            .unwrap();

        // Close target handle (removes delegation record)
        assert!(srv
            .handle_close(&make_close_req(tgt_pid, 10, info.handle))
            .header
            .result
            .is_ok());

        // Close source handle, unbind PID
        let _ = srv.handle_close(&make_close_req(src_pid, 11, h));
        srv.unbind_process_credentials(src_pid).unwrap();

        // Context was auto-reclaimed during unbind (no handles reference it)
        assert!(
            !srv.process_security()
                .context_table()
                .contains_context(src_ctx_id),
            "private context should be reclaimed after unbind with zero handles"
        );
    }

    // -- DelegationId overflow ------------------------------------------------

    #[test]
    fn test_phase4h_delegation_id_overflow() {
        let mut table = DelegationTable::new();
        // Set next_id to near u64::MAX
        table.next_id = u64::MAX - 5;
        let record = DelegationRecord {
            delegation_id: DelegationId::new(0),
            source_pid: ProcessId::new(1),
            source_handle: VfsHandle::new(1),
            source_context_id: SecurityContextId::new(1),
            source_context_epoch: SecurityEpoch::INITIAL,
            target_pid: ProcessId::new(2),
            target_handle: VfsHandle::new(2),
            granted_rights: VfsRights::READ_DATA,
            state: DelegationState::Active,
        };
        // Should allocate a few successfully
        for _ in 0..5 {
            assert!(table.allocate(record).is_ok());
        }
        // Next should fail with InternalError
        let r = table.allocate(record);
        assert_eq!(r, Err(VfsError::InternalError));
    }

    // -- E2E via InProcessVfsTransport ----------------------------------------

    #[test]
    fn test_phase4h_e2e_delegate_via_transport() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/e2e",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Write via source
        let w = srv.handle_write(&make_write_req(src_pid, 10, h, 0x3000, 4), b"e2e");
        assert!(w.header.result.is_ok());

        // Read via target
        let mut buf = [0u8; 3];
        let seek_rsp =
            srv.handle_seek(&make_seek_req(tgt_pid, 11, info.handle, 0, SeekWhence::Set));
        assert!(seek_rsp.header.result.is_ok());
        let r = srv.handle_read(
            &make_read_req(tgt_pid, 12, info.handle, 0x2000, 3),
            &mut buf,
        );
        assert!(r.header.result.is_ok());
        assert_eq!(&buf, b"e2e");
    }

    // -- Rollback proofs ----------------------------------------------------

    #[test]
    fn test_phase4h_rollback_source_handle_intact_on_failure() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rr",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let entry_before = srv.open_files().get(h).unwrap();
        let orig_driver_handle = entry_before.driver_handle;
        let orig_rights = entry_before.granted_rights;
        assert!(entry_before.delegation_id.is_none());

        // Fill the driver to capacity (each delegation uses one driver handle).
        // With VFS_MAX_DRIVER_HANDLES = 128, slot 0 is the source handle h,
        // so we can make at most 127 delegations.
        let max_delegations = VFS_MAX_DRIVER_HANDLES.saturating_sub(1);
        for _ in 0..max_delegations {
            delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        }

        // One more must fail at the driver capacity pre-check.
        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert!(r.is_err());

        // Source handle is still valid.
        let entry_after = srv.open_files().get(h).unwrap();
        assert_eq!(entry_after.driver_handle, orig_driver_handle);
        assert_eq!(entry_after.granted_rights, orig_rights);
        assert!(entry_after.delegation_id.is_none());

        // Write through h to prove it still works.
        let w = srv.handle_write(&make_write_req(src_pid, 3, h, 0x3000, 5), b"still");
        assert!(w.header.result.is_ok());
    }

    #[test]
    fn test_phase4h_rollback_delegation_id_overflow() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rb_id",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Record counts before
        let drv_before = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        let oft_before = srv.open_files().open_count();
        let del_before = srv.delegation_table().len();

        let entry_before = srv.open_files().get(h).unwrap();
        let orig_rights = entry_before.granted_rights;
        assert!(entry_before.delegation_id.is_none());

        // Force delegation ID overflow
        srv.delegation_table_mut().set_next_id(u64::MAX);

        // This delegation must roll back the driver handle and OFT entry
        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::InternalError));

        // Driver handle count unchanged
        let drv_after = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        assert_eq!(
            drv_after, drv_before,
            "driver handle leaked on delegation ID overflow"
        );

        // OFT entry count unchanged
        let oft_after = srv.open_files().open_count();
        assert_eq!(
            oft_after, oft_before,
            "OFT entry leaked on delegation ID overflow"
        );

        // Delegation table unchanged
        let del_after = srv.delegation_table().len();
        assert_eq!(
            del_after, del_before,
            "delegation table modified on failed overflow delegation"
        );

        // Source handle intact
        let entry_after = srv.open_files().get(h).unwrap();
        assert_eq!(entry_after.granted_rights, orig_rights);
        assert!(entry_after.delegation_id.is_none());

        // Source handle still writable
        let w = srv.handle_write(&make_write_req(src_pid, 2, h, 0x3000, 5), b"still");
        assert!(w.header.result.is_ok());
    }

    #[test]
    fn test_phase4h_rollback_open_file_table_full() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rb_oft",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let drv_before = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        let _oft_before = srv.open_files().open_count();
        let del_before = srv.delegation_table().len();

        // Fill the driver to capacity so the next delegation fails at the
        // pre-check (step 5) before any allocation.
        let max_extra = VFS_MAX_DRIVER_HANDLES.saturating_sub(drv_before);
        let mut extra = [VfsHandle::INVALID; VFS_MAX_DRIVER_HANDLES];
        for (idx, slot) in extra.iter_mut().enumerate().take(max_extra) {
            let handle = srv
                .handle_open(
                    &make_open_req(
                        src_pid,
                        (100 + idx) as u64,
                        0x1000,
                        4,
                        OpenFlags::RDWR | OpenFlags::CREATE,
                        FileMode::new_regular(0o644),
                    ),
                    b"/rb_oft",
                )
                .handle;
            *slot = handle;
        }

        let drv_full = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        let oft_full = srv.open_files().open_count();

        // Delegation must fail at the capacity pre-check.
        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(
            r,
            Err(VfsError::TooManyOpenFilesGlobal),
            "should fail at driver capacity pre-check"
        );

        // No side effects: driver, OFT, and delegation table counts unchanged
        // from their post-fill values.
        assert_eq!(
            srv.driver_registry()
                .get_driver(FsDriverId(10))
                .unwrap()
                .open_count(),
            drv_full,
            "driver handle count must not change on failed delegation"
        );
        assert_eq!(
            srv.open_files().open_count(),
            oft_full,
            "OFT count must not change on failed delegation"
        );
        assert_eq!(
            srv.delegation_table().len(),
            del_before,
            "delegation table unchanged"
        );

        let entry = srv.open_files().get(h).unwrap();
        assert!(entry.delegation_id.is_none());

        // Clean up via close_process
        let _ = srv.cleanup_process(src_pid);
        // Remove the source handle h which was also cleaned up
    }

    #[test]
    fn test_phase4h_rollback_open_file_table_next_handle_overflow() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/rb_handle",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let drv_before = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        let oft_before = srv.open_files().open_count();

        // Force OFT next_handle to u64::MAX — next allocation fails with
        // InternalError rather than TooManyOpenFilesGlobal.
        srv.open_files_mut().set_next_handle(u64::MAX);

        let r = srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::InternalError));

        // Driver handle count unchanged
        let drv_after = srv
            .driver_registry()
            .get_driver(FsDriverId(10))
            .unwrap()
            .open_count();
        assert_eq!(
            drv_after, drv_before,
            "driver handle leaked on OFT next_handle overflow"
        );

        // OFT entry count unchanged
        let oft_after = srv.open_files().open_count();
        assert_eq!(
            oft_after, oft_before,
            "OFT entry leaked on OFT next_handle overflow"
        );

        let entry = srv.open_files().get(h).unwrap();
        assert!(entry.delegation_id.is_none());
    }

    // -- Invariant consistency -----------------------------------------------

    #[test]
    fn test_phase4h_delegation_invariant_record_entry() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/invariant",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // The record exists.
        let record = srv
            .delegation_table()
            .resolve(info.delegation_id)
            .expect("delegation record should exist");
        assert_eq!(record.source_pid, src_pid);
        assert_eq!(record.target_pid, tgt_pid);
        assert_eq!(record.granted_rights, VfsRights::READ_DATA);
        assert_eq!(record.state, DelegationState::Active);
        assert_eq!(record.source_handle, h);

        // The target entry exists in the open file table.
        let entry = srv
            .open_files()
            .get(info.handle)
            .expect("target handle should exist");
        assert_eq!(entry.pid, tgt_pid);
        assert_eq!(
            entry.delegation_id,
            Some(info.delegation_id),
            "OFT entry must reference the delegation record"
        );
        assert_eq!(
            entry.granted_rights,
            VfsRights::READ_DATA,
            "OFT entry rights must match delegation granted rights"
        );

        // The source entry is unchanged and does not carry the delegation ID.
        let source_entry = srv.open_files().get(h).unwrap();
        assert!(
            source_entry.delegation_id.is_none(),
            "source OFT entry must not reference the delegation"
        );

        // Revoke the delegation.
        srv.revoke_delegation(src_pid, info.delegation_id).unwrap();

        // Record is now revoked.
        let record_after = srv
            .delegation_table()
            .resolve(info.delegation_id)
            .expect("record should still exist after revoke");
        assert_eq!(record_after.state, DelegationState::Revoked);

        // Target entry still exists (handle stays open after revoke).
        let entry_after = srv.open_files().get(info.handle).unwrap();
        assert_eq!(entry_after.pid, tgt_pid);
        // After revoke, the entry is still there with delegation_id set.
        assert_eq!(entry_after.delegation_id, Some(info.delegation_id));
    }

    // -- Third-Party PID revoke ---------------------------------------------

    #[test]
    fn test_phase4h_revoke_third_party_pid_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let third_pid = ProcessId::new(99);

        // Give third PID credentials (but not RBAC override).
        srv.bind_process_credentials(
            third_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/third",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Third PID cannot revoke.
        let r = srv.revoke_delegation(third_pid, info.delegation_id);
        assert_eq!(
            r,
            Err(VfsError::PermissionDenied),
            "third PID must not be allowed to revoke"
        );

        // Original source can still revoke.
        assert!(srv.revoke_delegation(src_pid, info.delegation_id).is_ok());

        // Third PID also fails after source's own revocation (delegation is
        // still PermissionDenied, not NotFound, since record still exists).
        srv.delegate_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA)
            .unwrap();
        assert_eq!(
            srv.revoke_delegation(third_pid, info.delegation_id),
            Err(VfsError::PermissionDenied)
        );
    }

    #[test]
    fn test_phase4h_revoke_third_party_no_creds_fails() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let stranger = ProcessId::new(42);

        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/third2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Stranger PID (no credentials at all) => PermissionDenied
        assert_eq!(
            srv.revoke_delegation(stranger, info.delegation_id),
            Err(VfsError::PermissionDenied)
        );
    }

    // -- CleanupReport delegation counters ----------------------------------

    #[test]
    fn test_phase4h_cleanup_report_revokes_source() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/cleanup_src",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let _info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Clean up the source PID — this revokes the delegation (source role)
        // but does NOT close the target handle (it remains open as revoked).
        let report = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(
            report.revoked_delegations, 1,
            "expected 1 revoked delegation for source cleanup"
        );
        assert_eq!(
            report.removed_delegations, 0,
            "no removals expected (target PID still alive)"
        );

        // The source handle was closed
        assert_eq!(report.closed_handles, 1);
    }

    #[test]
    fn test_phase4h_cleanup_report_removes_target() {
        let (mut srv, src_pid, tgt_pid, _) = setup_delegation_server();

        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/cleanup_tgt",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _info = delegate(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Clean up the target PID — removes the delegation record (target
        // role) and closes the target handle.
        let report = srv.cleanup_process(tgt_pid).unwrap();

        assert_eq!(
            report.removed_delegations, 1,
            "expected 1 removed delegation for target cleanup"
        );
        assert_eq!(
            report.revoked_delegations, 0,
            "no revocations expected (target is not a source)"
        );

        // The delegated target handle was closed
        assert_eq!(report.closed_handles, 1);
    }

    #[test]
    fn test_phase4h_cleanup_report_both_roles() {
        let (mut srv, pid_a, pid_b, _) = setup_delegation_server();
        let pid_c = ProcessId::new(3);
        srv.bind_process_to_namespace(
            pid_c,
            srv.process_namespaces().resolve_namespace(pid_a).unwrap(),
        )
        .unwrap();
        srv.bind_process_credentials(
            pid_c,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

        // pid_a delegates to pid_b
        let h_ab = open_file(
            &mut srv,
            pid_a,
            1,
            b"/c_ab",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _ab = delegate(&mut srv, pid_a, h_ab, pid_b, VfsRights::READ_DATA);

        // pid_b delegates to pid_c
        let h_bc = open_file(
            &mut srv,
            pid_b,
            2,
            b"/c_bc",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _bc = delegate(&mut srv, pid_b, h_bc, pid_c, VfsRights::READ_DATA);

        // Clean up pid_b — it is source of bc and target of ab.
        let report = srv.cleanup_process(pid_b).unwrap();

        assert_eq!(
            report.revoked_delegations, 1,
            "pid_b is source of one delegation"
        );
        assert_eq!(
            report.removed_delegations, 1,
            "pid_b is target of one delegation"
        );
        // pid_b has 2 open handles (h_bc source, plus the delegated handle from ab)
        assert_eq!(report.closed_handles, 2);
    }

    // -- Footprint ----------------------------------------------------------

    #[test]
    fn test_phase4g_open_file_entry_footprint() {
        let s = core::mem::size_of::<OpenFileEntry>();
        assert!(s <= 96, "OpenFileEntry size = {} bytes; expected <= 96", s);
    }

    #[test]
    fn test_phase4g_open_file_table_footprint() {
        let s = core::mem::size_of::<OpenFileTable>();
        assert!(
            s <= 128 * 1024,
            "OpenFileTable size = {} bytes ({:.1} KB); expected <= 128 KiB",
            s,
            s as f64 / 1024.0
        );
    }

    #[test]
    fn test_phase4g_vfs_server_footprint() {
        let s = core::mem::size_of::<VfsServer>();
        assert!(
            s <= 8 * 1024,
            "VfsServer size = {} bytes ({:.1} KiB); expected <= 8 KiB",
            s,
            s as f64 / 1024.0
        );
    }

    // =======================================================================
    // Phase 4I-A2 - Server Structures
    // =======================================================================

    #[test]
    fn test_server_handle_activation_state() {
        assert_eq!(core::mem::size_of::<HandleActivationState>(), 1);
        let active = HandleActivationState::Active;
        let pending = HandleActivationState::PendingDelivery;
        assert_ne!(active, pending);
    }

    #[test]

    fn test_server_open_file_entry_footprint() {
        let size = core::mem::size_of::<OpenFileEntry>();
        assert!(size <= 96, "Footprint exceeded expectations");
    }

    #[test]
    fn test_phase4ia2_footprints() {
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedDeliveryCancellation>(),
            96
        );
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedOftRemoval>(),
            104
        );
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedDelegationRemoval>(),
            72
        );
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedDriverClose>(),
            40
        );

        assert_eq!(core::mem::size_of::<PreparedOftAllocation>(), 24);
        assert_eq!(core::mem::size_of::<PreparedDelegationAllocation>(), 24);
        assert_eq!(core::mem::size_of::<PreparedDeliveryAllocation>(), 24);
        assert_eq!(
            core::mem::size_of::<crate::security::HandleDeliveryRecord>(),
            88
        );
        assert_eq!(core::mem::size_of::<crate::server::ClaimedHandleInfo>(), 32);
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedDeliveryClaim>(),
            96
        );
        assert_eq!(
            core::mem::size_of::<crate::server::PreparedOftActivation>(),
            104
        );
        assert_eq!(core::mem::size_of::<HandleDeliveryTable>(), 11272);
        assert_eq!(core::mem::size_of::<OpenFileEntry>(), 96);
        assert_eq!(core::mem::size_of::<OpenFileTable>(), 24584);
        assert_eq!(core::mem::size_of::<CleanupReport>(), 12);
        // VfsServer was 464688 bytes by value before the tables were
        // heap-boxed; it must stay small enough for stack use.  A
        // bounded (not exact) assert tolerates toolchain padding drift
        // while still failing if any table is un-boxed again.
        assert!(
            core::mem::size_of::<VfsServer>() <= 8 * 1024,
            "VfsServer size = {} bytes; expected <= 8 KiB",
            core::mem::size_of::<VfsServer>()
        );
    }
    // =======================================================================
    // Phase 4I-A2 - Server Structures
    // =======================================================================
    // -- OpenFileTable --

    #[test]
    fn test_phase4ia2_prepare_oft_success_does_not_mutate() {
        let oft = OpenFileTable::new();
        let occupancy_before = oft.occupancy_for_test();
        let prev_count = oft.open_count();
        let prev_next_handle = oft.next_handle;
        let prep = oft.prepare_allocation().unwrap();
        let occupancy_after = oft.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(oft.open_count(), prev_count);
        assert_eq!(oft.next_handle, prev_next_handle);
        assert_eq!(prep.handle.0, prev_next_handle);
        assert_eq!(prep.idx, 0);
    }

    #[test]
    fn test_phase4ia2_prepare_oft_full() {
        let mut oft = OpenFileTable::new();
        oft.fill_for_test();
        let occupancy_before = oft.occupancy_for_test();
        let prev_count = oft.open_count();
        let prev_next_handle = oft.next_handle;
        assert_eq!(
            oft.prepare_allocation().unwrap_err(),
            VfsError::TooManyOpenFilesGlobal
        );
        let occupancy_after = oft.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(oft.open_count(), prev_count);
        assert_eq!(oft.next_handle, prev_next_handle);
    }

    #[test]
    fn test_phase4ia2_prepare_vfs_handle_zero_rejected() {
        let mut oft = OpenFileTable::new();
        oft.set_next_handle_for_test(0);
        let occupancy_before = oft.occupancy_for_test();
        let prev_count = oft.open_count();
        assert_eq!(
            oft.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = oft.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(oft.open_count(), prev_count);
        assert_eq!(oft.next_handle, 0);
    }

    #[test]
    fn test_phase4ia2_prepare_vfs_handle_overflow() {
        let mut oft = OpenFileTable::new();
        oft.set_next_handle_for_test(u64::MAX);
        let occupancy_before = oft.occupancy_for_test();
        let prev_count = oft.open_count();
        assert_eq!(
            oft.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = oft.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(oft.open_count(), prev_count);
        assert_eq!(oft.next_handle, u64::MAX);
    }

    // -- DelegationTable --

    #[test]
    fn test_phase4ia2_prepare_delegation_success_does_not_mutate() {
        let table = DelegationTable::new();
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.len();
        let prev_next_id = table.next_id;
        let prep = table.prepare_allocation().unwrap();
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.len(), prev_count);
        assert_eq!(table.next_id, prev_next_id);
        assert_eq!(prep.delegation_id.to_raw(), prev_next_id);
        assert_eq!(prep.idx, 0);
    }

    #[test]
    fn test_phase4ia2_prepare_delegation_table_full() {
        let mut table = DelegationTable::new();
        table.fill_for_test();
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.len();
        let prev_next_id = table.next_id;
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::TooManyOpenFilesGlobal
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.len(), prev_count);
        assert_eq!(table.next_id, prev_next_id);
    }

    #[test]
    fn test_phase4ia2_prepare_delegation_id_zero_rejected() {
        let mut table = DelegationTable::new();
        table.set_next_id_for_test(0);
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.len();
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.len(), prev_count);
        assert_eq!(table.next_id, 0);
    }

    #[test]
    fn test_phase4ia2_prepare_delegation_id_overflow() {
        let mut table = DelegationTable::new();
        table.set_next_id_for_test(u64::MAX);
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.len();
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.len(), prev_count);
        assert_eq!(table.next_id, u64::MAX);
    }

    // -- HandleDeliveryTable --

    #[test]
    fn test_phase4ia2_delivery_table_new_is_empty() {
        let table = HandleDeliveryTable::new();
        assert_eq!(table.active_count_for_test(), 0);
        assert_eq!(table.next_id, 1);
        let expected_occupancy = [false; crate::security::VFS_MAX_HANDLE_DELIVERIES];
        assert_eq!(table.occupancy_for_test(), expected_occupancy);
    }

    #[test]
    fn test_phase4ia2_delivery_table_prepare_success_does_not_mutate() {
        let table = HandleDeliveryTable::new();
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.active_count_for_test();
        let prev_next_id = table.next_id;
        let prep = table.prepare_allocation().unwrap();
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.active_count_for_test(), prev_count);
        assert_eq!(table.next_id, prev_next_id);
        assert_eq!(prep.delivery_id.to_raw(), prev_next_id);
        assert_eq!(prep.idx, 0);
    }

    #[test]
    fn test_phase4ia2_delivery_table_commit_and_resolve() {
        let mut table = HandleDeliveryTable::new();
        let prep = table.prepare_allocation().unwrap();
        let prepared_delivery_id = prep.delivery_id;
        let record = crate::security::HandleDeliveryRecord {
            delivery_id: prepared_delivery_id,
            mode: crate::security::HandleDeliveryMode::Copy,
            state: crate::security::HandleDeliveryState::Pending,
            source_pid: ProcessId::new(1),
            target_pid: ProcessId::new(2),
            source_handle: VfsHandle::new(11),
            source_context_id: SecurityContextId::new(1),
            source_epoch: SecurityEpoch::new(1),
            target_context_id: SecurityContextId::new(2),
            target_epoch: SecurityEpoch::new(2),
            target_handle: VfsHandle::new(12),
            granted_rights: VfsRights::from_raw_truncate(0),
            offer_request_id: 0,
            source_terminal_acknowledged: true,
            target_claim_acknowledged: false,
        };
        table.commit_prepared_allocation(prep, record);
        assert_eq!(table.active_count_for_test(), 1);
        assert_eq!(table.next_id, 2);

        let resolved = table
            .resolve(prepared_delivery_id)
            .expect("committed delivery must resolve");
        assert_eq!(resolved.delivery_id, prepared_delivery_id);
        assert!(matches!(
            resolved.mode,
            crate::security::HandleDeliveryMode::Copy
        ));
        assert!(matches!(
            resolved.state,
            crate::security::HandleDeliveryState::Pending
        ));
        assert_eq!(resolved.source_pid, ProcessId::new(1));
        assert_eq!(resolved.target_pid, ProcessId::new(2));
        assert_eq!(resolved.source_handle, VfsHandle::new(11));
        assert_eq!(resolved.target_handle, VfsHandle::new(12));
        assert_eq!(resolved.source_context_id, SecurityContextId::new(1));
        assert_eq!(resolved.source_epoch, SecurityEpoch::new(1));
        assert_eq!(resolved.target_context_id, SecurityContextId::new(2));
        assert_eq!(resolved.target_epoch, SecurityEpoch::new(2));
        assert_eq!(resolved.granted_rights, VfsRights::from_raw_truncate(0));
    }

    #[test]
    fn test_phase4ia2_delivery_table_full() {
        let mut table = HandleDeliveryTable::new();
        table.fill_for_test();
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.active_count_for_test();
        let prev_next_id = table.next_id;
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::TooManyOpenFilesGlobal
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.active_count_for_test(), prev_count);
        assert_eq!(table.next_id, prev_next_id);
    }

    #[test]
    fn test_phase4ia2_delivery_table_zero_id_rejected() {
        let mut table = HandleDeliveryTable::new();
        table.set_next_id_for_test(0);
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.active_count_for_test();
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.active_count_for_test(), prev_count);
        assert_eq!(table.next_id, 0);
    }

    #[test]
    fn test_phase4ia2_delivery_table_id_overflow() {
        let mut table = HandleDeliveryTable::new();
        table.set_next_id_for_test(u64::MAX);
        let occupancy_before = table.occupancy_for_test();
        let prev_count = table.active_count_for_test();
        assert_eq!(
            table.prepare_allocation().unwrap_err(),
            VfsError::InternalError
        );
        let occupancy_after = table.occupancy_for_test();
        assert_eq!(occupancy_before, occupancy_after);
        assert_eq!(table.active_count_for_test(), prev_count);
        assert_eq!(table.next_id, u64::MAX);
    }

    // =======================================================================
    // Phase 4I-A2 - Stage 3 - Pending Guards
    // =======================================================================

    fn open_pending_helper(srv: &mut VfsServer, pid: crate::types::ProcessId) -> VfsHandle {
        let req = make_open_req(
            pid,
            1,
            0x1000,
            8,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let open_rsp = srv.handle_open(&req, b"/mydata");
        assert!(open_rsp.header.result.is_ok());
        let handle = open_rsp.handle;

        let initial_data = [0x11, 0x22, 0x33, 0x44];
        let write_req = make_write_req(pid, 9, handle, 0x5000, 4);
        srv.handle_write(&write_req, &initial_data);

        srv.open_files
            .mark_pending_delivery_for_test(handle, crate::security::HandleDeliveryId::new(1));
        handle
    }

    #[cfg(test)]
    fn file_content_for_test(srv: &VfsServer, driver_handle: DriverHandle) -> std::vec::Vec<u8> {
        let driver = get_driver(srv);
        let idx = driver.slot_idx(driver_handle).unwrap();
        let state = driver.handles[idx].unwrap();
        let fs = srv
            .get_driver_and_fs(crate::mount::FsDriverId(10))
            .unwrap()
            .1;
        let size = fs.file_size(state.node_id).unwrap();
        let mut data = std::vec![0u8; size as usize];
        fs.read_data(state.node_id, 0, &mut data).unwrap();
        data
    }

    fn open_pending_dir_helper(srv: &mut VfsServer, pid: crate::types::ProcessId) -> VfsHandle {
        let mkdir_req = crate::ipc::MkdirRequest {
            header: crate::ipc::VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                pid,
                crate::ipc::MkdirRequest::payload_size(),
            ),
            path: crate::types::PathRef {
                ptr: 0x2000,
                len: 7,
                flags: 0,
            },
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0; 4],
        };
        srv.handle_mkdir(&mkdir_req, b"/mydir");

        let req = make_open_req(
            pid,
            2,
            0x2000,
            7,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::empty(),
        );
        let open_rsp = srv.handle_open(&req, b"/mydir");
        assert!(open_rsp.header.result.is_ok());
        let handle = open_rsp.handle;
        srv.open_files
            .mark_pending_delivery_for_test(handle, crate::security::HandleDeliveryId::new(1));
        handle
    }

    fn get_driver_mut(srv: &mut VfsServer) -> &mut MockFsDriver {
        srv.get_driver_and_fs_mut(crate::mount::FsDriverId(10))
            .unwrap()
            .0
    }

    fn get_driver(srv: &VfsServer) -> &MockFsDriver {
        srv.get_driver_and_fs(crate::mount::FsDriverId(10))
            .unwrap()
            .0
    }

    fn get_driver_offset(srv: &VfsServer, driver_handle: DriverHandle) -> i64 {
        let driver = get_driver(srv);
        let idx = driver.slot_idx(driver_handle).unwrap();
        driver.handles[idx].unwrap().offset
    }

    fn is_driver_handle_open(srv: &VfsServer, driver_handle: DriverHandle) -> bool {
        let driver = get_driver(srv);
        driver.slot_idx(driver_handle).is_some()
    }

    #[test]
    fn test_phase4ia2_pending_read_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let read_calls_before = get_driver(&srv).read_count.get();
        let dhandle = srv.open_files.get(handle).unwrap().driver_handle;
        let offset_before = get_driver_offset(&srv, dhandle);

        let mut read_buf = [0xA5u8; 100];
        let buffer_before = read_buf;
        let read_req = make_read_req(pid, 4, handle, 0x2000, 100);
        let read_rsp = srv.handle_read(&read_req, &mut read_buf);

        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());
        assert_eq!(read_buf, buffer_before);
        assert_eq!(get_driver(&srv).read_count.get(), read_calls_before);
        assert_eq!(get_driver_offset(&srv, dhandle), offset_before);
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    #[test]
    fn test_phase4ia2_pending_write_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let write_calls_before = get_driver(&srv).write_count.get();
        let dhandle = srv.open_files.get(handle).unwrap().driver_handle;
        let offset_before = get_driver_offset(&srv, dhandle);

        let content_before = file_content_for_test(&srv, dhandle);

        let write_data = [0xABu8; 100];
        let write_req = make_write_req(pid, 2, handle, 0x3000, 100);
        let write_rsp = srv.handle_write(&write_req, &write_data);

        assert_eq!(
            write_rsp.header.result,
            VfsError::BadHandle.to_result_code()
        );
        assert_eq!(get_driver(&srv).write_count.get(), write_calls_before);

        let content_after = file_content_for_test(&srv, dhandle);

        assert_eq!(content_before.len(), content_after.len());
        assert_eq!(content_before, content_after);
        assert_eq!(get_driver_offset(&srv, dhandle), offset_before);
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    #[test]
    fn test_phase4ia2_pending_seek_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let seek_calls_before = get_driver(&srv).seek_count.get();
        let dhandle = srv.open_files.get(handle).unwrap().driver_handle;
        let offset_before = get_driver_offset(&srv, dhandle);

        let seek_req = make_seek_req(pid, 3, handle, 10, SeekWhence::Set);
        let seek_rsp = srv.handle_seek(&seek_req);

        assert_eq!(seek_rsp.header.result, VfsError::BadHandle.to_result_code());
        assert_eq!(get_driver(&srv).seek_count.get(), seek_calls_before);
        assert_eq!(get_driver_offset(&srv, dhandle), offset_before);
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    #[test]
    fn test_phase4ia2_pending_stat_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let stat_calls_before = get_driver(&srv).stat_count.get();
        let driver_handle_before = srv.open_files.get(handle).unwrap().driver_handle;

        let req = make_stat_req(pid, 1, handle);
        let rsp = srv.handle_stat(&req);

        assert_eq!(rsp.header.result, VfsError::BadHandle.to_result_code());
        assert_eq!(rsp.stat.size, 0); // stat is zero initialized
        assert_eq!(get_driver(&srv).stat_count.get(), stat_calls_before);
        assert_eq!(
            srv.open_files.get(handle).unwrap().driver_handle,
            driver_handle_before
        );
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    #[test]
    fn test_phase4ia2_pending_readdir_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_dir_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let readdir_calls_before = get_driver(&srv).readdir_count.get();
        let dhandle = srv.open_files.get(handle).unwrap().driver_handle;
        let cursor_before = get_driver_offset(&srv, dhandle);

        let req = crate::ipc::ReadDirRequest {
            header: crate::ipc::VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                1,
                pid,
                crate::ipc::ReadDirRequest::payload_size(),
            ),
            handle,
        };
        let rsp = srv.handle_readdir(&req);

        assert_eq!(rsp.header.result, VfsError::BadHandle.to_result_code());
        // Verify response error defaults
        assert_eq!(rsp.has_entry, 0);
        assert_eq!(rsp.end_of_dir, 0);
        assert_eq!(rsp.reserved, 0);

        assert_eq!(get_driver(&srv).readdir_count.get(), readdir_calls_before);
        assert_eq!(get_driver_offset(&srv, dhandle), cursor_before);
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    #[test]
    fn test_phase4ia2_pending_close_rejected() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let del_table_occ = srv.delegation_table.occupancy_for_test();
        let delivery_table_occ = srv.delivery_table.occupancy_for_test();
        let close_calls_before = get_driver(&srv).close_count.get();

        let driver_handle = srv.open_files.get(handle).unwrap().driver_handle;
        let driver_handle_open_before = is_driver_handle_open(&srv, driver_handle);

        let req = make_close_req(pid, 1, handle);
        let rsp = srv.handle_close(&req);

        assert_eq!(rsp.header.result, VfsError::BadHandle.to_result_code());
        assert!(
            srv.open_files.get(handle).is_some(),
            "entry continua presente"
        );
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
        assert_eq!(get_driver(&srv).close_count.get(), close_calls_before);
        assert_eq!(
            is_driver_handle_open(&srv, driver_handle),
            driver_handle_open_before
        );
        assert!(is_driver_handle_open(&srv, driver_handle));
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_table_occ);
        assert_eq!(srv.delivery_table.occupancy_for_test(), delivery_table_occ);

        // Cleanup
        if let Some(entry) = srv
            .open_files
            .entries
            .iter_mut()
            .find_map(|e| e.as_mut().filter(|e| e.handle == handle))
        {
            entry.activation_state = HandleActivationState::Active;
        }
    }

    #[test]
    fn test_phase4ia2_pending_read_precedes_rights_check() {
        let (mut srv, pid, _) = setup_server();
        let handle = open_pending_helper(&mut srv, pid);

        // Remove rights
        if let Some(entry) = srv
            .open_files
            .entries
            .iter_mut()
            .find_map(|e| e.as_mut().filter(|e| e.handle == handle))
        {
            entry.granted_rights = VfsRights::from_raw_truncate(0);
        }

        let count_before = srv.open_files.open_count();
        let occ_before = srv.open_files.occupancy_for_test();
        let read_calls_before = get_driver(&srv).read_count.get();
        let dhandle = srv.open_files.get(handle).unwrap().driver_handle;
        let offset_before = get_driver_offset(&srv, dhandle);
        let mut read_buf = [0xA5u8; 100];
        let buffer_before = read_buf;

        let read_req = make_read_req(pid, 4, handle, 0x2000, 100);
        let read_req_clone = read_req;
        let read_rsp = srv.handle_read(&read_req_clone, &mut read_buf);

        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());
        assert_eq!(read_buf, buffer_before);
        assert_eq!(get_driver(&srv).read_count.get(), read_calls_before);
        assert_eq!(get_driver_offset(&srv, dhandle), offset_before);
        assert_eq!(srv.open_files.open_count(), count_before);
        assert_eq!(srv.open_files.occupancy_for_test(), occ_before);
    }

    // =========================================================================
    // Phase 4I-A2 Stage 4: Copy-Only Offer tests
    // =========================================================================

    /// Helper: create a server with two PIDs that both have ALL rights.
    fn setup_offer_server() -> (VfsServer, ProcessId, ProcessId) {
        let (srv, src_pid, tgt_pid, _) = setup_delegation_server();
        (srv, src_pid, tgt_pid)
    }

    /// Helper: offer a handle, expecting success, and return the delivery ID.
    fn offer_copy(
        srv: &mut VfsServer,
        src_pid: ProcessId,
        handle: VfsHandle,
        tgt_pid: ProcessId,
        rights: VfsRights,
    ) -> crate::security::HandleDeliveryId {
        srv.offer_delegated_handle(src_pid, handle, tgt_pid, rights)
            .expect("offer_delegated_handle should succeed")
    }

    #[test]
    fn test_phase4ia2_offer_copy_success_commits_exact_state() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let oft_count_before = srv.open_files.open_count();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let del_count_before = srv
            .delegation_table
            .records
            .iter()
            .filter(|r| r.is_some())
            .count();
        let delivery_count_before = srv.delivery_table.active_count_for_test();
        let drv_count_before = get_driver(&srv).open_count();
        let dup_count_before = get_driver(&srv).duplicate_count.get();

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Delivery ID must be valid and non-zero.
        assert_ne!(delivery_id.to_raw(), 0, "delivery_id must not be zero");

        // Counts must all be exactly +1.
        assert_eq!(srv.open_files.open_count(), oft_count_before + 1);
        assert_eq!(
            srv.delegation_table
                .records
                .iter()
                .filter(|r| r.is_some())
                .count(),
            del_count_before + 1
        );
        assert_eq!(
            srv.delivery_table.active_count_for_test(),
            delivery_count_before + 1
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before + 1);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_count_before + 1);

        // Source entry must be unchanged.
        let src_entry_after = *srv.open_files().get(h).unwrap();
        assert_eq!(
            src_entry_after, src_entry_before,
            "source entry must be unchanged"
        );
        assert_eq!(
            src_entry_after.activation_state,
            HandleActivationState::Active
        );

        // Target entry must exist and be correct.
        let tgt_handle = {
            // Find the new handle that belongs to tgt_pid.
            srv.open_files
                .entries
                .iter()
                .flatten()
                .find(|e| e.pid == tgt_pid)
                .expect("target entry must exist")
                .handle
        };
        let tgt_entry = *srv.open_files().get(tgt_handle).unwrap();
        assert_eq!(tgt_entry.pid, tgt_pid);
        assert_eq!(
            tgt_entry.activation_state,
            HandleActivationState::PendingDelivery
        );
        assert_eq!(tgt_entry.delivery_id, Some(delivery_id));
        assert!(tgt_entry.delegation_id.is_some());
        assert_eq!(tgt_entry.granted_rights, VfsRights::READ_DATA);
        assert_ne!(tgt_entry.driver_handle, src_entry_before.driver_handle);
        assert_eq!(tgt_entry.driver_id, src_entry_before.driver_id);

        // Target driver handle must reference same node (same offset at duplicate time).
        let src_drv = src_entry_before.driver_handle;
        let tgt_drv = tgt_entry.driver_handle;
        let src_node = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(src_drv).unwrap().node_id
        };
        let tgt_node = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(tgt_drv).unwrap().node_id
        };
        assert_eq!(src_node, tgt_node, "target handle must reference same node");

        // DelegationRecord must be correct.
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_record = srv
            .delegation_table
            .resolve(del_id)
            .expect("delegation record must exist");
        assert_eq!(del_record.source_pid, src_pid);
        assert_eq!(del_record.target_pid, tgt_pid);
        assert_eq!(del_record.source_handle, h);
        assert_eq!(del_record.target_handle, tgt_handle);
        assert_eq!(del_record.granted_rights, VfsRights::READ_DATA);
        assert_eq!(del_record.state, DelegationState::Active);
        assert_eq!(
            del_record.source_context_id,
            src_entry_before.security_context_id
        );
        assert_eq!(
            del_record.source_context_epoch,
            src_entry_before.security_epoch
        );

        // HandleDeliveryRecord must be correct.
        let delivery_record = srv
            .delivery_table
            .resolve(delivery_id)
            .expect("delivery record must exist");
        assert_eq!(delivery_record.delivery_id, delivery_id);
        assert!(matches!(
            delivery_record.mode,
            crate::security::HandleDeliveryMode::Copy
        ));
        assert!(matches!(
            delivery_record.state,
            crate::security::HandleDeliveryState::Pending
        ));
        assert_eq!(delivery_record.source_pid, src_pid);
        assert_eq!(delivery_record.target_pid, tgt_pid);
        assert_eq!(delivery_record.source_handle, h);
        assert_eq!(delivery_record.target_handle, tgt_handle);
        assert_eq!(delivery_record.granted_rights, VfsRights::READ_DATA);
        assert_ne!(delivery_record.target_handle, VfsHandle::INVALID);
        assert_ne!(delivery_record.source_handle, VfsHandle::INVALID);

        // Verify occupancy increments in delegation table.
        let del_occ_after = srv.delegation_table.occupancy_for_test();
        let added: usize = del_occ_after
            .iter()
            .zip(del_occ_before.iter())
            .filter(|(a, b)| **a && !**b)
            .count();
        assert_eq!(added, 1, "exactly one delegation slot must be occupied");

        let source_offset_at_copy = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(src_drv)
                .expect("source driver handle exists")
                .offset
        };
        let target_offset_at_copy = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(tgt_drv)
                .expect("target driver handle exists")
                .offset
        };
        assert_eq!(source_offset_at_copy, target_offset_at_copy);

        {
            let (d, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            let src_slot = d.slot_idx(src_drv).unwrap();
            d.handles[src_slot].as_mut().unwrap().offset = 999;
        }

        let source_offset_after = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(src_drv)
                .expect("source driver handle exists")
                .offset
        };
        let target_offset_after = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(tgt_drv)
                .expect("target driver handle exists")
                .offset
        };

        assert_eq!(source_offset_after, 999);
        assert_eq!(target_offset_after, target_offset_at_copy);
        assert_eq!(
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .0
                .state(src_drv)
                .unwrap()
                .node_id,
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .0
                .state(tgt_drv)
                .unwrap()
                .node_id
        );
    }

    #[test]
    fn test_phase4ia2_offer_copy_narrows_rights() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Source has all rights granted (RDWR opens grant READ_DATA | WRITE_DATA | READ_METADATA).
        let src_entry = *srv.open_files().get(h).unwrap();
        let src_rights = src_entry.granted_rights;
        assert!(src_rights.contains(VfsRights::READ_DATA));

        // Narrow: request only READ_DATA.
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Source rights unchanged.
        let src_after = *srv.open_files().get(h).unwrap();
        assert_eq!(src_after.granted_rights, src_rights);

        // Target entry gets only READ_DATA.
        let tgt_entry = srv
            .open_files
            .entries
            .iter()
            .flatten()
            .find(|e| e.pid == tgt_pid)
            .expect("target must exist");
        assert_eq!(tgt_entry.granted_rights, VfsRights::READ_DATA);
        assert!(!tgt_entry.granted_rights.contains(VfsRights::WRITE_DATA));

        // DelegationRecord and DeliveryRecord both show narrowed rights.
        let del_record = srv
            .delegation_table
            .resolve(tgt_entry.delegation_id.unwrap())
            .unwrap();
        assert_eq!(del_record.granted_rights, VfsRights::READ_DATA);

        let del_rec = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(del_rec.granted_rights, VfsRights::READ_DATA);
    }

    #[test]
    fn test_phase4ia2_offer_copy_rejects_rights_escalation() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        // Open with READ_ONLY so source only has READ_DATA (and READ_METADATA).
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDONLY | OpenFlags::CREATE,
        );

        let oft_before = srv.open_files.open_count();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();
        let src_entry_before = *srv.open_files().get(h).unwrap();

        // Request WRITE_DATA which the source handle doesn't have.
        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::WRITE_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));

        // All structures unchanged.
        assert_eq!(srv.open_files.open_count(), oft_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
        let src_entry_after = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry_after, src_entry_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_rejects_bad_source_handle() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let bad_handle = VfsHandle::new(9999);

        let oft_before = srv.open_files.open_count();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();

        let r = srv.offer_delegated_handle(src_pid, bad_handle, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::BadHandle));

        assert_eq!(srv.open_files.open_count(), oft_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_rejects_wrong_source_pid() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let wrong_pid = ProcessId::new(99);

        // Give wrong_pid credentials so validation reaches the handle check.
        srv.bind_process_credentials(
            wrong_pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        srv.bind_process_to_namespace(wrong_pid, {
            srv.process_namespaces
                .resolve_namespace(src_pid)
                .expect("src ns must exist")
        })
        .unwrap();

        let oft_before = srv.open_files.open_count();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();

        let r = srv.offer_delegated_handle(wrong_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::BadHandle));

        assert_eq!(srv.open_files.open_count(), oft_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_rejects_pending_source() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        // open_pending_helper creates a handle in PendingDelivery state.
        let pending_handle = open_pending_helper(&mut srv, src_pid);

        let oft_before = srv.open_files.open_count();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();

        let r = srv.offer_delegated_handle(src_pid, pending_handle, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::BadHandle));

        assert_eq!(srv.open_files.open_count(), oft_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_rejects_missing_target_context() {
        let (mut srv, src_pid, _) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // PID with no security context.
        let ghost_pid = ProcessId::new(77);

        let oft_before = srv.open_files.open_count();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();

        // ghost_pid has no credentials → PermissionDenied.
        let r = srv.offer_delegated_handle(src_pid, h, ghost_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::PermissionDenied));

        assert_eq!(srv.open_files.open_count(), oft_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_oft_full_is_side_effect_free() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Fill OFT leaving only the slot for src_pid's handle.
        srv.open_files.fill_for_test();
        // Reopen only the real source handle.
        srv.open_files
            .entries
            .iter_mut()
            .flatten()
            .filter(|e| e.handle != h)
            .for_each(|e| e.pid = ProcessId::new(0));

        // Confirm OFT is full (all entries occupied).
        assert_eq!(
            srv.open_files.open_count(),
            VFS_MAX_OPEN_FILES,
            "OFT must be full"
        );

        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();
        let src_entry_before = *srv.open_files().get(h).unwrap();

        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert!(r.is_err(), "must fail with full OFT");

        // No delegation, delivery, or driver handles allocated.
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_delegation_full_is_side_effect_free() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Fill delegation table.
        srv.delegation_table.fill_for_test();

        let oft_count_before = srv.open_files.open_count();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();
        let src_entry_before = *srv.open_files().get(h).unwrap();

        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert!(r.is_err(), "must fail with full delegation table");

        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_delivery_full_is_side_effect_free() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Fill delivery table.
        srv.delivery_table.fill_for_test();

        let oft_count_before = srv.open_files.open_count();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let drv_before = get_driver(&srv).open_count();
        let dup_before = get_driver(&srv).duplicate_count.get();
        let src_entry_before = *srv.open_files().get(h).unwrap();

        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert!(r.is_err(), "must fail with full delivery table");

        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(get_driver(&srv).open_count(), drv_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_duplicate_failure_is_side_effect_free() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let s_node = get_driver(&srv)
            .state(src_entry_before.driver_handle)
            .unwrap()
            .node_id;

        // --- Caso A: fail_next_duplicate ---
        {
            let (drv, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            drv.fail_next_duplicate.set(true);
        }

        let oft_count_before = srv.open_files.open_count();
        let driver_count_before = get_driver(&srv).open_count();
        let fs_open_before = srv
            .get_driver_and_fs(crate::mount::FsDriverId(10))
            .unwrap()
            .1
            .get_node(s_node)
            .unwrap()
            .open_count;
        let drv_next_before = get_driver(&srv).next_handle;
        let oft_next_before = srv.open_files.next_handle;
        let del_next_before = srv.delegation_table.next_id;
        let deliv_next_before = srv.delivery_table.next_id;
        let dup_before = get_driver(&srv).duplicate_count.get();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();

        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::InternalError));

        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(get_driver(&srv).open_count(), driver_count_before);
        assert_eq!(
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .1
                .get_node(s_node)
                .unwrap()
                .open_count,
            fs_open_before
        );
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before + 1);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);

        // --- Caso B: table full ---
        let driver_occupancy_before_offer = {
            let (drv, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            let dummy_mode = drv.state(src_entry_before.driver_handle).unwrap().mode;
            let dummy_kind = drv.state(src_entry_before.driver_handle).unwrap().kind;
            let dummy_flags = drv.state(src_entry_before.driver_handle).unwrap().flags;
            let dummy_rights = drv
                .state(src_entry_before.driver_handle)
                .unwrap()
                .granted_rights;
            for slot in drv.handles.iter_mut() {
                if slot.is_none() {
                    *slot = Some(DriverHandleState {
                        handle: DriverHandle::new(1),
                        offset: 0,
                        flags: dummy_flags,
                        mode: dummy_mode,
                        node_id: s_node,
                        kind: dummy_kind,
                        granted_rights: dummy_rights,
                    });
                }
            }
            drv.handles.iter().filter(|slot| slot.is_some()).count()
        };

        let dup_before = get_driver(&srv).duplicate_count.get();
        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::TooManyOpenFilesGlobal));

        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|slot| slot.is_some())
                .count(),
            driver_occupancy_before_offer
        );
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before + 1);
        assert_eq!(
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .1
                .get_node(s_node)
                .unwrap()
                .open_count,
            fs_open_before
        );
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);

        // Restore handle space for Case C & D
        {
            let (drv, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            for (i, slot) in drv.handles.iter_mut().enumerate() {
                if i > 5 {
                    // keep the first few just in case
                    *slot = None;
                }
            }
        }
        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .filter(|slot| slot.is_some())
            .count();
        let driver_count_before = get_driver(&srv).open_count();

        // --- Caso C: next_handle = 0 ---
        {
            let (drv, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            drv.next_handle = 0;
        }
        let dup_before = get_driver(&srv).duplicate_count.get();
        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::InternalError));
        assert_eq!(get_driver(&srv).next_handle, 0);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before + 1);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|slot| slot.is_some())
                .count(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), driver_count_before);
        assert_eq!(
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .1
                .get_node(s_node)
                .unwrap()
                .open_count,
            fs_open_before
        );
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);

        // --- Caso D: next_handle = u64::MAX ---
        {
            let (drv, _) = srv
                .get_driver_and_fs_mut(crate::mount::FsDriverId(10))
                .unwrap();
            drv.next_handle = u64::MAX;
        }
        let dup_before = get_driver(&srv).duplicate_count.get();
        let r = srv.offer_delegated_handle(src_pid, h, tgt_pid, VfsRights::READ_DATA);
        assert_eq!(r, Err(VfsError::InternalError));
        assert_eq!(get_driver(&srv).next_handle, u64::MAX);
        assert_eq!(get_driver(&srv).duplicate_count.get(), dup_before + 1);
        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|slot| slot.is_some())
                .count(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), driver_count_before);
        assert_eq!(
            srv.get_driver_and_fs(crate::mount::FsDriverId(10))
                .unwrap()
                .1
                .get_node(s_node)
                .unwrap()
                .open_count,
            fs_open_before
        );
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
    }

    #[test]
    fn test_phase4ia2_offer_copy_source_remains_usable() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // Write some data to the file via source.
        let w = srv.handle_write(&make_write_req(src_pid, 2, h, 0x3000, 4), b"test");
        assert!(w.header.result.is_ok());

        // Offer succeeds.
        let _delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Source lookup must still succeed.
        let src_entry = srv
            .lookup_handle(h, src_pid)
            .expect("source lookup must succeed");
        assert_eq!(src_entry.activation_state, HandleActivationState::Active);

        // Source can still perform an operation (seek).
        let seek_rsp = srv.handle_seek(&make_seek_req(src_pid, 10, h, 0, SeekWhence::Set));
        assert!(
            seek_rsp.header.result.is_ok(),
            "source seek must succeed after offer"
        );

        // Source driver handle is still open.
        let src_drv = src_entry.driver_handle;
        let drv_state = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(src_drv).is_some()
        };
        assert!(drv_state, "source driver handle must still be open");

        // Source delivery_id not altered.
        assert_eq!(src_entry.delivery_id, None);
    }

    #[test]
    fn test_phase4ia2_offer_copy_target_is_pending_and_hidden() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Find target handle.
        let tgt_handle = srv
            .open_files
            .entries
            .iter()
            .flatten()
            .find(|e| e.pid == tgt_pid)
            .expect("target entry must exist")
            .handle;

        // Internal state: PendingDelivery.
        let tgt_entry_before = *srv.open_files().get(tgt_handle).unwrap();
        assert_eq!(
            tgt_entry_before.activation_state,
            HandleActivationState::PendingDelivery
        );
        assert_eq!(tgt_entry_before.delivery_id, Some(delivery_id));

        let tgt_drv = tgt_entry_before.driver_handle;
        let oft_occ_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count_before = get_driver(&srv).open_count();
        let (n_id, off, f, m, _k, gr) = {
            let st = get_driver(&srv).state(tgt_drv).unwrap();
            (
                st.node_id,
                st.offset,
                st.flags,
                st.mode,
                st.kind,
                st.granted_rights,
            )
        };

        // read by target PID must be BadHandle.
        let mut rbuf = [0u8; 4];
        let read_rsp = srv.handle_read(
            &make_read_req(tgt_pid, 10, tgt_handle, 0x2000, 4),
            &mut rbuf,
        );
        assert_eq!(read_rsp.header.result, VfsError::BadHandle.to_result_code());

        // close by target PID must be BadHandle (pending guards close too).
        let close_rsp = srv.handle_close(&make_close_req(tgt_pid, 11, tgt_handle));
        assert_eq!(
            close_rsp.header.result,
            VfsError::BadHandle.to_result_code()
        );

        let tgt_entry_after = *srv.open_files().get(tgt_handle).unwrap();
        assert_eq!(
            tgt_entry_after, tgt_entry_before,
            "target entry continua presente e inalterado"
        );

        let drv_ok = {
            let (d, _) = srv.get_driver_and_fs(crate::mount::FsDriverId(10)).unwrap();
            d.state(tgt_drv).is_some()
        };
        assert!(drv_ok, "target driver handle continua aberto");

        assert_eq!(
            srv.open_files.occupancy_for_test(),
            oft_occ_before,
            "nenhuma tabela foi alterada"
        );
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before);

        let (n_id2, off2, f2, m2, gr2) = {
            let st = get_driver(&srv).state(tgt_drv).unwrap();
            (st.node_id, st.offset, st.flags, st.mode, st.granted_rights)
        };
        assert_eq!(n_id, n_id2);
        assert_eq!(off, off2);
        assert_eq!(f, f2);
        assert_eq!(m, m2);
        assert_eq!(gr, gr2);
    }

    #[test]
    fn test_phase4ia2_offer_copy_ids_and_handles_are_monotonic() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id_1 = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let delivery_id_2 = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        // Delivery IDs are monotonically increasing and non-zero.
        assert_ne!(delivery_id_1.to_raw(), 0);
        assert_ne!(delivery_id_2.to_raw(), 0);
        assert!(
            delivery_id_2.to_raw() > delivery_id_1.to_raw(),
            "delivery_id_2 must be > delivery_id_1"
        );

        // Find both target entries.
        let mut tgt_entries: std::vec::Vec<_> = srv
            .open_files
            .entries
            .iter()
            .flatten()
            .filter(|e| e.pid == tgt_pid)
            .copied()
            .collect();
        tgt_entries.sort_by_key(|e| e.handle.raw());
        assert_eq!(tgt_entries.len(), 2, "two target entries must exist");
        let e1 = tgt_entries[0];
        let e2 = tgt_entries[1];

        // Handles are monotonically increasing.
        assert!(
            e2.handle.raw() > e1.handle.raw(),
            "target_handle_2 must be > target_handle_1"
        );

        // Delegation IDs are monotonically increasing and non-zero.
        let del_id_1 = e1.delegation_id.unwrap();
        let del_id_2 = e2.delegation_id.unwrap();
        assert_ne!(del_id_1.to_raw(), 0);
        assert!(
            del_id_2.to_raw() > del_id_1.to_raw(),
            "delegation_id_2 must be > delegation_id_1"
        );

        // Driver handles are distinct.
        assert_ne!(e1.driver_handle, e2.driver_handle);

        // Source remains unchanged.
        let src_entry = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry.activation_state, HandleActivationState::Active);
        assert_eq!(src_entry.pid, src_pid);
    }
    #[test]
    fn test_phase4ia3_claim_copy_success_activates_exact_state() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                if let Some(rec) = r {
                    if rec.delivery_id == delivery_id {
                        Some(rec.target_handle)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .unwrap();

        let oft_occupancy_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let deliv_occupancy_before = srv.delivery_table.occupancy_for_test();
        let deliv_next_before = srv.delivery_table.next_id;
        let del_occupancy_before = srv.delegation_table.occupancy_for_test();
        let del_next_before = srv.delegation_table.next_id;

        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count_before = get_driver(&srv).open_count();

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let tgt_entry_before = *srv.open_files().get(target_handle).unwrap();

        let target_driver_state_before = *get_driver(&srv)
            .state(tgt_entry_before.driver_handle)
            .unwrap();
        let target_node_id = target_driver_state_before.node_id;
        let fs_open_count_before = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(target_node_id)
            .unwrap()
            .open_count;

        let del_record_before = *srv
            .delegation_table
            .resolve(tgt_entry_before.delegation_id.unwrap())
            .unwrap();

        let delivery_idx = srv
            .delivery_table
            .records
            .iter()
            .position(|r| r.is_some_and(|rec| rec.delivery_id == delivery_id))
            .expect("pending delivery must occupy one delivery-table slot");

        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        assert_eq!(
            get_driver(&srv)
                .state(tgt_entry_before.driver_handle)
                .copied(),
            Some(target_driver_state_before),
        );

        assert_eq!(claimed.delivery_id, delivery_id);
        assert_eq!(claimed.handle, target_handle);
        assert_eq!(claimed.flags, tgt_entry_before.flags);
        assert_eq!(claimed.mode, tgt_entry_before.mode);
        assert_eq!(claimed.granted_rights, tgt_entry_before.granted_rights);

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occupancy_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);

        let tgt_entry_after = *srv.open_files().get(target_handle).unwrap();
        assert_eq!(
            tgt_entry_after.activation_state,
            HandleActivationState::Active
        );
        assert_eq!(tgt_entry_after.delivery_id, None);
        assert_eq!(
            tgt_entry_after.delegation_id,
            tgt_entry_before.delegation_id
        );
        assert_eq!(
            tgt_entry_after.driver_handle,
            tgt_entry_before.driver_handle
        );
        assert_eq!(
            tgt_entry_after.security_context_id,
            tgt_entry_before.security_context_id
        );
        assert_eq!(
            tgt_entry_after.security_epoch,
            tgt_entry_before.security_epoch
        );
        assert_eq!(
            tgt_entry_after.granted_rights,
            tgt_entry_before.granted_rights
        );

        let mut expected_deliv_occ = deliv_occupancy_before;
        expected_deliv_occ[delivery_idx] = true;
        assert_eq!(srv.delivery_table.occupancy_for_test(), expected_deliv_occ);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        let delivery_after = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(delivery_after.state, HandleDeliveryState::Claimed);
        assert!(delivery_after.source_terminal_acknowledged);
        assert!(!delivery_after.target_claim_acknowledged);

        assert_eq!(
            srv.delegation_table.occupancy_for_test(),
            del_occupancy_before
        );
        assert_eq!(srv.delegation_table.next_id, del_next_before);

        let del_record_after = *srv
            .delegation_table
            .resolve(tgt_entry_before.delegation_id.unwrap())
            .unwrap();
        assert_eq!(del_record_after, del_record_before);

        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before);

        let current_fs_open_count = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(target_node_id)
            .unwrap()
            .open_count;
        assert_eq!(current_fs_open_count, fs_open_count_before);

        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry_before);
    }

    #[test]
    fn test_phase4ia3_claim_copy_target_becomes_usable() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(
            &mut srv,
            src_pid,
            h,
            tgt_pid,
            VfsRights::READ_DATA | VfsRights::WRITE_DATA,
        );
        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        let tgt_entry = *srv.open_files().get(claimed.handle).unwrap();
        assert_eq!(tgt_entry.activation_state, HandleActivationState::Active);
        assert_eq!(tgt_entry.pid, tgt_pid);
        assert!(tgt_entry
            .granted_rights
            .contains(VfsRights::READ_DATA | VfsRights::WRITE_DATA));

        let resolved = srv.lookup_handle(claimed.handle, tgt_pid).unwrap();
        assert_eq!(resolved.handle, claimed.handle);

        let read_req = make_read_req(tgt_pid, 1, claimed.handle, 0, 10);
        let mut dest = [0u8; 10];
        let read_resp = srv.handle_read(&read_req, &mut dest);
        assert!(read_resp.header.result.is_ok());

        let close_req = make_close_req(tgt_pid, 2, claimed.handle);
        let close_resp = srv.handle_close(&close_req);
        assert!(close_resp.header.result.is_ok());

        assert!(srv.open_files().get(claimed.handle).is_none());
        assert!(get_driver(&srv).state(tgt_entry.driver_handle).is_none());
    }

    #[test]
    fn test_phase4ia3_claim_copy_preserves_rights_attenuation() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        assert_eq!(claimed.granted_rights, VfsRights::READ_DATA);
        let tgt_entry = *srv.open_files().get(claimed.handle).unwrap();
        assert_eq!(tgt_entry.granted_rights, VfsRights::READ_DATA);
        let del_record = srv
            .delegation_table
            .resolve(tgt_entry.delegation_id.unwrap())
            .unwrap();
        assert_eq!(del_record.granted_rights, VfsRights::READ_DATA);

        let read_req = make_read_req(tgt_pid, 1, claimed.handle, 0, 10);
        let mut dest = [0u8; 10];
        let read_resp = srv.handle_read(&read_req, &mut dest);
        assert!(read_resp.header.result.is_ok());

        let write_req = make_write_req(tgt_pid, 2, claimed.handle, 0, 10);
        let src_data = [0u8; 10];
        let write_resp = srv.handle_write(&write_req, &src_data);
        assert_eq!(
            write_resp.header.result.0,
            VfsError::PermissionDenied as i32
        );
    }

    #[test]
    fn test_phase4ia3_claim_copy_source_remains_usable() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let src_driver_state_before = *get_driver(&srv)
            .state(src_entry_before.driver_handle)
            .unwrap();
        let src_offset_before = src_driver_state_before.offset;

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        let src_entry = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry, src_entry_before);
        assert_eq!(src_entry.activation_state, HandleActivationState::Active);
        assert_eq!(src_entry.delivery_id, None);
        assert_eq!(src_entry.pid, src_pid);
        assert_eq!(src_entry.driver_handle, src_entry_before.driver_handle);
        assert_eq!(src_entry.granted_rights, src_entry_before.granted_rights);

        let tgt_entry = *srv.open_files().get(claimed.handle).unwrap();
        let tgt_driver_state_before = *get_driver(&srv).state(tgt_entry.driver_handle).unwrap();
        let tgt_offset_before = tgt_driver_state_before.offset;

        let src_data = [1u8; 5];
        let src_write_req = make_write_req(src_pid, 2, h, 0, 5);
        let src_write_resp = srv.handle_write(&src_write_req, &src_data);
        assert!(src_write_resp.header.result.is_ok());

        let src_driver_state_final = *get_driver(&srv).state(src_entry.driver_handle).unwrap();
        let tgt_driver_state_final = *get_driver(&srv).state(tgt_entry.driver_handle).unwrap();

        assert_eq!(src_driver_state_final.offset, src_offset_before + 5);
        assert_eq!(tgt_driver_state_final.offset, tgt_offset_before);
        assert_ne!(
            tgt_driver_state_final.offset,
            tgt_driver_state_before.offset + 5
        );

        assert_eq!(
            src_driver_state_final.node_id,
            tgt_driver_state_final.node_id
        );
    }

    #[test]
    fn test_phase4ia3_claim_copy_source_may_close_before_claim() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let close_req = make_close_req(src_pid, 1, h);
        let close_resp = srv.handle_close(&close_req);
        assert!(close_resp.header.result.is_ok());
        assert!(srv.open_files().get(h).is_none());

        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        let read_req = make_read_req(tgt_pid, 2, claimed.handle, 0, 10);
        let mut dest = [0u8; 10];
        let read_resp = srv.handle_read(&read_req, &mut dest);
        assert!(read_resp.header.result.is_ok());

        let tgt_entry = *srv.open_files().get(claimed.handle).unwrap();
        let del_record = srv
            .delegation_table
            .resolve(tgt_entry.delegation_id.unwrap())
            .unwrap();
        assert_eq!(del_record.state, DelegationState::Active);
        let delivery_record = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(delivery_record.state, HandleDeliveryState::Claimed);
        assert!(delivery_record.source_terminal_acknowledged);
        assert!(!delivery_record.target_claim_acknowledged);
    }

    fn check_cancel_failure_is_non_consuming(
        srv: &mut VfsServer,
        src_pid: ProcessId,
        attempted_delivery_id: crate::security::HandleDeliveryId,
        tracked_delivery_id: Option<crate::security::HandleDeliveryId>,
        expected_error: VfsError,
    ) {
        let delivery_record_before = tracked_delivery_id.and_then(|id| {
            srv.delivery_table.records.iter().find_map(|r| {
                if let Some(rec) = r {
                    if rec.delivery_id == id {
                        Some(*rec)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
        });

        let target_handle = delivery_record_before.as_ref().map(|r| r.target_handle);
        let src_handle = delivery_record_before.as_ref().map(|r| r.source_handle);

        let oft_occ_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;

        let delivery_occ_before = srv.delivery_table.occupancy_for_test();
        let delivery_next_before = srv.delivery_table.next_id;

        let delegation_occ_before = srv.delegation_table.occupancy_for_test();
        let delegation_next_before = srv.delegation_table.next_id;

        let drv_occ_before = get_driver(srv)
            .handles
            .iter()
            .map(|s| s.is_some())
            .collect::<std::vec::Vec<_>>();
        let drv_count_before = get_driver(srv).open_count();
        let drv_next_before = get_driver(srv).next_handle;

        let tgt_entry_before = target_handle.and_then(|h| srv.open_files().get(h).copied());
        let src_entry_before = src_handle.and_then(|h| srv.open_files().get(h).copied());

        let target_driver_state_before =
            tgt_entry_before.and_then(|entry| get_driver(srv).state(entry.driver_handle).copied());

        let target_node_id = target_driver_state_before.map(|state| state.node_id);

        let fs_open_count_before = match (tgt_entry_before, target_node_id) {
            (Some(entry), Some(node_id)) => {
                if let Ok((_, fs)) = srv.get_driver_and_fs(entry.driver_id) {
                    if let Ok(node) = fs.get_node(node_id) {
                        Some(node.open_count)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            _ => None,
        };

        let delegation_id_before = tgt_entry_before.and_then(|entry| entry.delegation_id);
        let del_record_before =
            delegation_id_before.and_then(|id| srv.delegation_table.resolve(id).ok().copied());

        let result = srv.cancel_handle_delivery(src_pid, attempted_delivery_id);
        assert_eq!(result.unwrap_err(), expected_error);

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);

        assert_eq!(srv.delivery_table.occupancy_for_test(), delivery_occ_before);
        assert_eq!(srv.delivery_table.next_id, delivery_next_before);

        assert_eq!(
            srv.delegation_table.occupancy_for_test(),
            delegation_occ_before
        );
        assert_eq!(srv.delegation_table.next_id, delegation_next_before);

        assert_eq!(
            get_driver(srv)
                .handles
                .iter()
                .map(|s| s.is_some())
                .collect::<std::vec::Vec<_>>(),
            drv_occ_before
        );
        assert_eq!(get_driver(srv).open_count(), drv_count_before);
        assert_eq!(get_driver(srv).next_handle, drv_next_before);

        let delivery_record_after = tracked_delivery_id.and_then(|id| {
            srv.delivery_table.records.iter().find_map(|r| {
                if let Some(rec) = r {
                    if rec.delivery_id == id {
                        Some(*rec)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
        });
        assert_eq!(delivery_record_after, delivery_record_before);

        let tgt_entry_after = target_handle.and_then(|h| srv.open_files().get(h).copied());
        assert_eq!(tgt_entry_after, tgt_entry_before);

        let src_entry_after = src_handle.and_then(|h| srv.open_files().get(h).copied());
        assert_eq!(src_entry_after, src_entry_before);

        let target_driver_state_after =
            tgt_entry_after.and_then(|entry| get_driver(srv).state(entry.driver_handle).copied());
        assert_eq!(target_driver_state_after, target_driver_state_before);

        let fs_open_count_after = match (tgt_entry_after, target_node_id) {
            (Some(entry), Some(node_id)) => {
                if let Ok((_, fs)) = srv.get_driver_and_fs(entry.driver_id) {
                    if let Ok(node) = fs.get_node(node_id) {
                        Some(node.open_count)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            _ => None,
        };
        assert_eq!(fs_open_count_after, fs_open_count_before);

        let del_record_after =
            delegation_id_before.and_then(|id| srv.delegation_table.resolve(id).ok().copied());
        assert_eq!(del_record_after, del_record_before);
    }
    fn check_failure_is_non_consuming(
        srv: &mut VfsServer,
        tgt_pid: ProcessId,
        delivery_id: crate::security::HandleDeliveryId,
        expected_error: VfsError,
    ) {
        let delivery_record_before = srv.delivery_table.records.iter().find_map(|r| {
            if let Some(rec) = r {
                if rec.delivery_id == delivery_id {
                    Some(*rec)
                } else {
                    None
                }
            } else {
                None
            }
        });
        let target_handle = delivery_record_before.as_ref().map(|r| r.target_handle);
        let src_handle = delivery_record_before.as_ref().map(|r| r.source_handle);

        let oft_occupancy_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let delivery_occupancy_before = srv.delivery_table.occupancy_for_test();
        let delivery_next_before = srv.delivery_table.next_id;
        let delegation_occupancy_before = srv.delegation_table.occupancy_for_test();
        let delegation_next_before = srv.delegation_table.next_id;

        let drv_occ_before = get_driver(srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count_before = get_driver(srv).open_count();
        let drv_next_before = get_driver(srv).next_handle;

        let tgt_entry_before = target_handle.and_then(|h| srv.open_files().get(h).copied());
        let src_entry_before = src_handle.and_then(|h| srv.open_files().get(h).copied());

        let target_driver_state_before =
            tgt_entry_before.and_then(|entry| get_driver(srv).state(entry.driver_handle).copied());

        let target_node_id = target_driver_state_before.map(|state| state.node_id);

        let fs_open_count_before = match (tgt_entry_before, target_node_id) {
            (Some(entry), Some(node_id)) => Some(
                srv.get_driver_and_fs(entry.driver_id)
                    .expect("driver/fs pair exists")
                    .1
                    .get_node(node_id)
                    .expect("filesystem node exists")
                    .open_count,
            ),
            _ => None,
        };

        let delegation_id_before = tgt_entry_before.and_then(|entry| entry.delegation_id);

        let del_record_before =
            delegation_id_before.and_then(|id| srv.delegation_table.resolve(id).ok().copied());

        let result = srv.claim_handle_delivery(tgt_pid, delivery_id);
        assert_eq!(result.unwrap_err(), expected_error);

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occupancy_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);

        if let Some(h) = target_handle {
            if let Some(e) = tgt_entry_before {
                assert_eq!(*srv.open_files().get(h).unwrap(), e);
            }
        }
        if let Some(h) = src_handle {
            if let Some(e) = src_entry_before {
                assert_eq!(*srv.open_files().get(h).unwrap(), e);
            }
        }

        assert_eq!(
            srv.delivery_table.occupancy_for_test(),
            delivery_occupancy_before
        );
        assert_eq!(srv.delivery_table.next_id, delivery_next_before);
        if let Some(r) = delivery_record_before {
            let current_record = srv
                .delivery_table
                .records
                .iter()
                .find_map(|rec| {
                    if let Some(rr) = rec {
                        if rr.delivery_id == delivery_id {
                            Some(*rr)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(current_record, r);
        }

        assert_eq!(
            srv.delegation_table.occupancy_for_test(),
            delegation_occupancy_before
        );
        assert_eq!(srv.delegation_table.next_id, delegation_next_before);
        match (delegation_id_before, del_record_before) {
            (Some(id), Some(record_before)) => {
                assert_eq!(srv.delegation_table.resolve(id).copied(), Ok(record_before),);
            }
            (Some(id), None) => {
                assert!(srv.delegation_table.resolve(id).is_err(),);
            }
            (None, None) => {}
            (None, Some(_)) => {
                panic!("delegation record snapshot without delegation ID");
            }
        }

        assert_eq!(
            get_driver(srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ_before
        );
        assert_eq!(get_driver(srv).open_count(), drv_count_before);
        assert_eq!(get_driver(srv).next_handle, drv_next_before);

        if let Some(e) = tgt_entry_before {
            let current_driver_state = get_driver(srv).state(e.driver_handle).copied();
            assert_eq!(current_driver_state, target_driver_state_before);
            if let Some(node_id) = target_node_id {
                let current_fs_open_count = srv
                    .get_driver_and_fs(e.driver_id)
                    .unwrap()
                    .1
                    .get_node(node_id)
                    .unwrap()
                    .open_count;
                assert_eq!(Some(current_fs_open_count), fs_open_count_before);
            }
        }
    }

    #[test]
    fn test_phase4ia3_claim_copy_wrong_target_is_not_found_and_non_consuming() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let wrong_pid = ProcessId::new(30);
        let _ = srv.process_security_mut().bind(
            wrong_pid,
            crate::security::VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
        );
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        check_failure_is_non_consuming(&mut srv, wrong_pid, delivery_id, VfsError::NotFound);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        assert!(matches!(
            delivery_rec.state,
            crate::security::HandleDeliveryState::Pending
        ));
        let tgt_entry = *srv.open_files().get(delivery_rec.target_handle).unwrap();
        assert!(matches!(
            tgt_entry.activation_state,
            crate::server::HandleActivationState::PendingDelivery
        ));

        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();
        assert_eq!(claimed.delivery_id, delivery_id);
    }

    #[test]
    fn test_phase4ia3_claim_copy_double_claim_is_not_found() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();

        let oft_occ = srv.open_files.occupancy_for_test();
        let oft_count = srv.open_files.open_count();
        let oft_next = srv.open_files.next_handle;

        let tgt_entry = *srv.open_files().get(claimed.handle).unwrap();
        assert!(matches!(
            tgt_entry.activation_state,
            HandleActivationState::Active
        ));

        let deliv_occ = srv.delivery_table.occupancy_for_test();
        let deliv_next = srv.delivery_table.next_id;

        let del_occ = srv.delegation_table.occupancy_for_test();
        let del_next = srv.delegation_table.next_id;

        let del_record = tgt_entry
            .delegation_id
            .map(|id| *srv.delegation_table.resolve(id).unwrap());

        let drv_occ = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count = get_driver(&srv).open_count();
        let drv_next = get_driver(&srv).next_handle;
        let tgt_drv_state = *get_driver(&srv).state(tgt_entry.driver_handle).unwrap();

        let fs_open_count = srv
            .get_driver_and_fs(tgt_entry.driver_id)
            .unwrap()
            .1
            .get_node(tgt_drv_state.node_id)
            .unwrap()
            .open_count;

        let replayed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();
        assert_eq!(replayed, claimed);

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ);
        assert_eq!(srv.open_files.open_count(), oft_count);
        assert_eq!(srv.open_files.next_handle, oft_next);
        assert_eq!(*srv.open_files().get(claimed.handle).unwrap(), tgt_entry);

        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ);
        assert_eq!(srv.delivery_table.next_id, deliv_next);

        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ);
        assert_eq!(srv.delegation_table.next_id, del_next);
        if let Some(id) = tgt_entry.delegation_id {
            assert_eq!(
                *srv.delegation_table.resolve(id).unwrap(),
                del_record.unwrap()
            );
        }

        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count);
        assert_eq!(get_driver(&srv).next_handle, drv_next);
        assert_eq!(
            *get_driver(&srv).state(tgt_entry.driver_handle).unwrap(),
            tgt_drv_state
        );

        let fs_open_count_after = srv
            .get_driver_and_fs(tgt_entry.driver_id)
            .unwrap()
            .1
            .get_node(tgt_drv_state.node_id)
            .unwrap()
            .open_count;
        assert_eq!(fs_open_count_after, fs_open_count);
    }

    #[test]
    fn test_phase4ia3_claim_copy_unknown_and_zero_ids_are_not_found() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let valid_delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let assert_unaltered = |srv: &VfsServer| {
            let delivery_rec = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| {
                    r.as_ref()
                        .filter(|rec| rec.delivery_id == valid_delivery_id)
                })
                .unwrap();
            assert!(matches!(
                delivery_rec.state,
                crate::security::HandleDeliveryState::Pending
            ));
            let tgt_entry = *srv.open_files().get(delivery_rec.target_handle).unwrap();
            assert!(matches!(
                tgt_entry.activation_state,
                crate::server::HandleActivationState::PendingDelivery
            ));
        };

        let oft_occ = srv.open_files.occupancy_for_test();
        let oft_count = srv.open_files.open_count();
        let oft_next = srv.open_files.next_handle;

        let deliv_occ = srv.delivery_table.occupancy_for_test();
        let deliv_next = srv.delivery_table.next_id;

        let del_occ = srv.delegation_table.occupancy_for_test();
        let del_next = srv.delegation_table.next_id;

        let drv_occ = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count = get_driver(&srv).open_count();
        let drv_next = get_driver(&srv).next_handle;

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == valid_delivery_id)
            })
            .unwrap();
        let tgt_entry = *srv.open_files().get(delivery_rec.target_handle).unwrap();
        let tgt_drv_state = *get_driver(&srv).state(tgt_entry.driver_handle).unwrap();
        let fs_open_count = srv
            .get_driver_and_fs(tgt_entry.driver_id)
            .unwrap()
            .1
            .get_node(tgt_drv_state.node_id)
            .unwrap()
            .open_count;

        let delivery_record_before = *srv
            .delivery_table
            .records
            .iter()
            .find_map(|slot| {
                slot.as_ref()
                    .filter(|record| record.delivery_id == valid_delivery_id)
            })
            .expect("valid pending delivery must exist");

        let target_entry_before = *srv
            .open_files()
            .get(delivery_record_before.target_handle)
            .expect("pending target entry must exist");

        let source_entry_before = *srv
            .open_files()
            .get(delivery_record_before.source_handle)
            .expect("source entry must exist");

        let delegation_id = target_entry_before
            .delegation_id
            .expect("pending target must have delegation ID");

        let delegation_record_before = *srv
            .delegation_table
            .resolve(delegation_id)
            .expect("delegation record must exist");

        let verify_state = |srv: &VfsServer| {
            let delivery_record_after = *srv
                .delivery_table
                .records
                .iter()
                .find_map(|slot| {
                    slot.as_ref()
                        .filter(|record| record.delivery_id == valid_delivery_id)
                })
                .expect("valid delivery must remain pending");

            assert_eq!(delivery_record_after, delivery_record_before,);

            assert_eq!(
                *srv.open_files()
                    .get(delivery_record_before.target_handle)
                    .expect("target entry must remain present"),
                target_entry_before,
            );

            assert_eq!(
                *srv.open_files()
                    .get(delivery_record_before.source_handle)
                    .expect("source entry must remain present"),
                source_entry_before,
            );

            assert_eq!(
                *srv.delegation_table
                    .resolve(delegation_id)
                    .expect("delegation must remain present"),
                delegation_record_before,
            );

            assert_unaltered(srv);
            assert_eq!(srv.open_files.occupancy_for_test(), oft_occ);
            assert_eq!(srv.open_files.open_count(), oft_count);
            assert_eq!(srv.open_files.next_handle, oft_next);
            assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ);
            assert_eq!(srv.delivery_table.next_id, deliv_next);
            assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ);
            assert_eq!(srv.delegation_table.next_id, del_next);
            assert_eq!(
                get_driver(srv)
                    .handles
                    .iter()
                    .filter(|s| s.is_some())
                    .count(),
                drv_occ
            );
            assert_eq!(get_driver(srv).open_count(), drv_count);
            assert_eq!(get_driver(srv).next_handle, drv_next);
            let tgt_drv_state_after = *get_driver(srv).state(tgt_entry.driver_handle).unwrap();
            assert_eq!(tgt_drv_state_after, tgt_drv_state);
            let fs_open_count_after = srv
                .get_driver_and_fs(tgt_entry.driver_id)
                .unwrap()
                .1
                .get_node(tgt_drv_state.node_id)
                .unwrap()
                .open_count;
            assert_eq!(fs_open_count_after, fs_open_count);
        };

        let res = srv.claim_handle_delivery(tgt_pid, crate::security::HandleDeliveryId::new(0));
        assert_eq!(res.unwrap_err(), VfsError::NotFound);
        verify_state(&srv);

        let unknown_id = crate::security::HandleDeliveryId::new(srv.delivery_table.next_id + 5);
        let res = srv.claim_handle_delivery(tgt_pid, unknown_id);
        assert_eq!(res.unwrap_err(), VfsError::NotFound);
        verify_state(&srv);
    }

    #[test]
    fn test_phase4ia3_claim_copy_target_authorization_failures_are_non_consuming() {
        // target sem process binding -> PermissionDenied
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let _ = srv.process_security_mut().unbind(tgt_pid);
            check_failure_is_non_consuming(
                &mut srv,
                tgt_pid,
                delivery_id,
                VfsError::PermissionDenied,
            );
        }

        // target bound sem RECEIVE_HANDLE -> PermissionDenied
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let creds_no_rights = crate::security::VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                crate::security::VfsRights::NONE,
            );
            srv.process_security_mut()
                .update(tgt_pid, creds_no_rights)
                .unwrap();

            check_failure_is_non_consuming(
                &mut srv,
                tgt_pid,
                delivery_id,
                VfsError::PermissionDenied,
            );
        }
    }

    #[test]
    fn test_phase4ia3_claim_copy_source_context_revoked_is_non_consuming() {
        // source context removido -> Revoked
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let (src_ctx_id, _) = srv.resolve_security_context(src_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .remove_context_unchecked(src_ctx_id)
                .unwrap();

            check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
        }

        // source epoch alterado -> Revoked
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let (src_ctx_id, _) = srv.resolve_security_context(src_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .bump_epoch(src_ctx_id)
                .unwrap();

            check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
        }
    }

    #[test]
    fn test_phase4ia3_claim_copy_target_context_revoked_or_rebound_is_non_consuming() {
        // target epoch alterado -> Revoked
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let (tgt_ctx_id, _) = srv.resolve_security_context(tgt_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .bump_epoch(tgt_ctx_id)
                .unwrap();

            check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
        }

        // target rebound para outro context -> Revoked
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let _ = srv.process_security_mut().unbind(tgt_pid);
            srv.process_security_mut()
                .bind(
                    tgt_pid,
                    crate::security::VfsCredentials::new(
                        SYSTEM_PRINCIPAL_ID,
                        SYSTEM_GROUP_ID,
                        VfsRights::ALL,
                    ),
                )
                .unwrap();

            check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
        }

        // target context removido mantendo o binding -> Revoked
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let (tgt_ctx_id, _) = srv.resolve_security_context(tgt_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .remove_context_unchecked(tgt_ctx_id)
                .unwrap();
            // não executar unbind

            check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
        }
    }

    #[test]
    fn test_phase4ia3_claim_copy_delegation_revoked_is_non_consuming() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let tgt_entry = *srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();

        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.state = crate::server::DelegationState::Revoked;

        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::Revoked);
    }

    // A COPY-shaped target under a MOVE dispatch is internal corruption.
    fn subcase_1() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter_mut()
            .find_map(|r| r.as_mut().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        delivery_rec.mode = crate::security::HandleDeliveryMode::Move;
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // target entry delivery_id errado -> InternalError
    fn subcase_2() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap()
            .target_handle;
        let tgt_entry = srv.open_files_mut().get_mut(target_handle).unwrap();
        tgt_entry.delivery_id = Some(crate::security::HandleDeliveryId::new(9999));
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // target entry removida -> InternalError
    fn subcase_3() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let target_handle = delivery_rec.target_handle;
        let tgt_entry_before = *srv.open_files().get(target_handle).unwrap();

        let del_id = tgt_entry_before.delegation_id.unwrap();
        let del_rec_before = *srv.delegation_table.resolve(del_id).unwrap();

        let drv_state_before = *srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .state(tgt_entry_before.driver_handle)
            .unwrap();
        let node_id = drv_state_before.node_id;
        let node_open_count_before = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        let drv_open_count_before = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .open_count();
        let drv_next_handle_before = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .next_handle;

        srv.open_files_mut().remove_for_test(target_handle);

        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);

        assert!(
            srv.open_files().get(target_handle).is_none(),
            "failed claim must not recreate the missing target entry",
        );

        let del_rec_after = *srv.delegation_table.resolve(del_id).unwrap();
        assert_eq!(del_rec_after, del_rec_before);

        let drv_state_after = *srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .state(tgt_entry_before.driver_handle)
            .unwrap();
        assert_eq!(drv_state_after, drv_state_before);

        let node_open_count_after = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        assert_eq!(node_open_count_after, node_open_count_before);

        let drv_open_count_after = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .open_count();
        assert_eq!(drv_open_count_after, drv_open_count_before);

        let drv_next_handle_after = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .next_handle;
        assert_eq!(drv_next_handle_after, drv_next_handle_before);
    }
    // target driver handle removido -> InternalError
    fn subcase_4() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec_before = *srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry_before = *srv
            .open_files()
            .get(delivery_rec_before.target_handle)
            .unwrap();
        let del_id = tgt_entry_before.delegation_id.unwrap();
        let del_rec_before = *srv.delegation_table.resolve(del_id).unwrap();

        let drv_state_before = *srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .state(tgt_entry_before.driver_handle)
            .unwrap();
        let node_id = drv_state_before.node_id;
        let node_open_count_before = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        let removed = srv
            .get_driver_and_fs_mut(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .remove_for_test(tgt_entry_before.driver_handle);
        assert_eq!(removed, drv_state_before);

        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);

        let drv_state_after = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .0
            .state(tgt_entry_before.driver_handle);
        assert!(drv_state_after.is_none());

        let node_open_count_after = srv
            .get_driver_and_fs(tgt_entry_before.driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        assert_eq!(node_open_count_after, node_open_count_before);

        let tgt_entry_after = *srv
            .open_files()
            .get(delivery_rec_before.target_handle)
            .unwrap();
        assert_eq!(tgt_entry_after, tgt_entry_before);

        let delivery_rec_after = *srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        assert_eq!(delivery_rec_after, delivery_rec_before);

        let del_rec_after = *srv.delegation_table.resolve(del_id).unwrap();
        assert_eq!(del_rec_after, del_rec_before);
    }
    // DelegationRecord removido -> InternalError
    fn subcase_5() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        srv.delegation_table.remove_for_test(del_id);
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // DelegationRecord source_handle errado -> InternalError
    fn subcase_6() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.source_handle = VfsHandle::new(9999);
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // DelegationRecord target_handle errado -> InternalError
    fn subcase_7() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.target_handle = VfsHandle::new(9999);
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // DelegationRecord source_context_id errado -> InternalError
    fn subcase_8() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.source_context_id = crate::security::SecurityContextId::new(9999);
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // DelegationRecord source epoch errado -> InternalError
    fn subcase_9() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.source_context_epoch.0 += 1;
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // DelegationRecord rights errados -> InternalError
    fn subcase_10() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        let tgt_entry = srv.open_files().get(delivery_rec.target_handle).unwrap();
        let del_id = tgt_entry.delegation_id.unwrap();
        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.granted_rights = VfsRights::ALL;
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // target entry security_context_id errado -> InternalError
    fn subcase_11() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap()
            .target_handle;
        let tgt_entry = srv.open_files_mut().get_mut(target_handle).unwrap();
        tgt_entry.security_context_id = crate::security::SecurityContextId::new(9999);
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // target entry security_epoch errado -> InternalError
    fn subcase_12() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap()
            .target_handle;
        let tgt_entry = srv.open_files_mut().get_mut(target_handle).unwrap();
        tgt_entry.security_epoch.0 += 1;
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }
    // target entry granted_rights errados -> InternalError
    fn subcase_13() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap()
            .target_handle;
        let tgt_entry = srv.open_files_mut().get_mut(target_handle).unwrap();
        tgt_entry.granted_rights = VfsRights::ALL;
        check_failure_is_non_consuming(&mut srv, tgt_pid, delivery_id, VfsError::InternalError);
    }

    #[test]
    fn test_phase4ia3_claim_copy_rejects_non_copy_and_corrupt_cross_links() {
        subcase_1();
        subcase_2();
        subcase_3();
        subcase_4();
        subcase_5();
        subcase_6();
        subcase_7();
        subcase_8();
        subcase_9();
        subcase_10();
        subcase_11();
        subcase_12();
        subcase_13();
    }

    #[test]
    fn test_phase4ia3_claim_copy_stale_id_never_resolves_after_slot_reuse() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        // offer A
        let delivery_id_a = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let slot_a = srv
            .delivery_table
            .records
            .iter()
            .position(|r| {
                r.as_ref()
                    .is_some_and(|rec| rec.delivery_id == delivery_id_a)
            })
            .unwrap();

        // claim A
        let claimed_a = srv.claim_handle_delivery(tgt_pid, delivery_id_a).unwrap();
        srv.acknowledge_handle_claim(tgt_pid, delivery_id_a, claimed_a.handle)
            .unwrap();
        assert!(
            srv.delivery_table.records[slot_a].is_none(),
            "slot A should be free"
        );

        // offer B
        let delivery_id_b = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let slot_b = srv
            .delivery_table
            .records
            .iter()
            .position(|r| {
                r.as_ref()
                    .is_some_and(|rec| rec.delivery_id == delivery_id_b)
            })
            .unwrap();

        // check reused slot
        assert_eq!(slot_b, slot_a);
        assert!(delivery_id_b.0 > delivery_id_a.0);

        // claim A -> NotFound (stale)
        let res_a = srv.claim_handle_delivery(tgt_pid, delivery_id_a);
        assert_eq!(res_a.unwrap_err(), VfsError::NotFound);

        // ensure delivery B is still pending
        let delivery_rec_b = srv.delivery_table.records[slot_b].unwrap();
        assert!(matches!(
            delivery_rec_b.state,
            crate::security::HandleDeliveryState::Pending
        ));
        let tgt_entry_b = srv.open_files().get(delivery_rec_b.target_handle).unwrap();
        assert!(matches!(
            tgt_entry_b.activation_state,
            crate::server::HandleActivationState::PendingDelivery
        ));

        // claim B -> success
        let claimed_b = srv.claim_handle_delivery(tgt_pid, delivery_id_b).unwrap();
        assert_eq!(claimed_b.delivery_id, delivery_id_b);
    }

    #[test]
    fn test_phase4ia4_cancel_copy_success_removes_exact_state() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_record_before = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery_record_before.target_handle;
        let entry = *srv.open_files().get(target_handle).unwrap();
        let driver_id = entry.driver_id;
        let driver_handle = entry.driver_handle;
        let node_id = get_driver(&srv).state(driver_handle).unwrap().node_id;

        let (del_idx, _del_record) = srv
            .delegation_table
            .records
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                r.as_ref()
                    .filter(|rec| rec.delegation_id == entry.delegation_id.unwrap())
                    .map(|rec| (i, *rec))
            })
            .unwrap();
        let (target_idx, _) = srv
            .open_files
            .entries
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                r.as_ref()
                    .filter(|rec| rec.handle == target_handle)
                    .map(|rec| (i, *rec))
            })
            .unwrap();
        let delivery_idx = srv
            .delivery_table
            .records
            .iter()
            .position(|r| r.as_ref().map(|rec| rec.delivery_id) == Some(delivery_id))
            .unwrap();
        let driver_handle_idx = get_driver(&srv)
            .handles
            .iter()
            .position(|s| s.as_ref().map(|x| x.handle) == Some(driver_handle))
            .unwrap();

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let src_driver_state_before = *get_driver(&srv)
            .state(src_entry_before.driver_handle)
            .unwrap();

        let oft_occ_before = srv.open_files.occupancy_for_test();
        let _oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let deliv_next_before = srv.delivery_table.next_id;
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let del_next_before = srv.delegation_table.next_id;
        let drv_count_before = get_driver(&srv).open_count();
        let drv_next_before = get_driver(&srv).next_handle;
        let open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        let drv_occ_count_before = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        assert!(
            get_driver(&srv).handles[driver_handle_idx].is_none(),
            "the exact duplicated driver slot must be released"
        );

        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ_count_before - 1
        );
        assert!(srv.delivery_table.records[delivery_idx].is_none());
        assert!(srv.open_files.entries[target_idx].is_none());
        assert!(srv.delegation_table.records[del_idx].is_none());

        assert_eq!(
            srv.open_files
                .occupancy_for_test()
                .iter()
                .filter(|&&b| b)
                .count(),
            oft_occ_before.iter().filter(|&&b| b).count() - 1
        );
        assert_eq!(
            srv.delivery_table
                .occupancy_for_test()
                .iter()
                .filter(|&&b| b)
                .count(),
            deliv_occ_before.iter().filter(|&&b| b).count() - 1
        );
        assert_eq!(
            srv.delegation_table
                .occupancy_for_test()
                .iter()
                .filter(|&&b| b)
                .count(),
            del_occ_before.iter().filter(|&&b| b).count() - 1
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before - 1);
        assert_eq!(
            srv.get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id)
                .unwrap()
                .open_count,
            open_count_before - 1
        );

        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);

        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delivery_table.resolve(delivery_id).is_none());
        assert!(srv
            .delegation_table
            .resolve(entry.delegation_id.unwrap())
            .is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());

        let src_entry_after = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry_after, src_entry_before);
        let src_driver_state_after = *get_driver(&srv)
            .state(src_entry_after.driver_handle)
            .unwrap();
        assert_eq!(src_driver_state_after, src_driver_state_before);

        fn prove_cancelled_terminal_state() {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let prepared = srv
                .delivery_table
                .prepare_copy_cancellation(delivery_id, src_pid)
                .unwrap();
            let cancelled = srv.delivery_table.commit_prepared_cancellation(prepared);

            assert_eq!(
                cancelled.state,
                crate::security::HandleDeliveryState::Cancelled
            );
            assert!(srv
                .delivery_table
                .records
                .iter()
                .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        }

        prove_cancelled_terminal_state();
    }

    #[test]
    fn test_phase4ia4_cancel_copy_source_remains_usable_and_unchanged() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let src_entry_before = *srv.open_files().get(h).unwrap();
        let src_driver_state_before = *get_driver(&srv)
            .state(src_entry_before.driver_handle)
            .unwrap();
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        let src_entry_after = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry_before, src_entry_after);
        let src_driver_state_after = *get_driver(&srv)
            .state(src_entry_after.driver_handle)
            .unwrap();
        assert_eq!(src_driver_state_before, src_driver_state_after);

        let req = make_write_req(src_pid, 99, h, 0x1000, 4);
        let buf = [0u8; 4];
        let resp = srv.handle_write(&req, &buf);
        assert!(resp.header.result.is_ok());
        assert_eq!(resp.bytes, 4);
    }

    #[test]
    fn test_phase4ia4_cancel_copy_source_may_close_before_cancel() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .map(|rec| rec.target_handle)
            })
            .unwrap();
        let entry = srv.open_files().get(target_handle).unwrap();
        let del_id = entry.delegation_id.unwrap();
        let node_id = get_driver(&srv).state(entry.driver_handle).unwrap().node_id;
        let driver_id = entry.driver_id;
        let driver_handle = entry.driver_handle;

        let open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        let close_req = make_close_req(src_pid, 99, h);
        let resp = srv.handle_close(&close_req);
        assert!(resp.header.result.is_ok());
        assert!(srv.open_files().get(h).is_none());

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.delegation_table.resolve(del_id).is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());
        let open_count_after = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        assert_eq!(open_count_after, open_count_before - 2); // 1 for source, 1 for target
    }

    #[test]
    fn test_phase4ia4_cancelled_target_never_becomes_usable() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .map(|rec| rec.target_handle)
            })
            .unwrap();

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        let read_req = make_read_req(tgt_pid, 99, target_handle, 0x1000, 4);
        let mut buf = [0u8; 4];
        let resp = srv.handle_read(&read_req, &mut buf);
        assert_eq!(
            resp.header.result,
            crate::error::VfsError::BadHandle.to_result_code()
        );

        let close_req = make_close_req(tgt_pid, 100, target_handle);
        let resp = srv.handle_close(&close_req);
        assert_eq!(
            resp.header.result,
            crate::error::VfsError::BadHandle.to_result_code()
        );
    }

    #[test]
    fn test_phase4ia4_cancel_copy_wrong_source_and_target_are_not_found_and_non_consuming() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        check_cancel_failure_is_non_consuming(
            &mut srv,
            tgt_pid,
            delivery_id,
            Some(delivery_id),
            VfsError::NotFound,
        );
        check_cancel_failure_is_non_consuming(
            &mut srv,
            ProcessId(999),
            delivery_id,
            Some(delivery_id),
            VfsError::NotFound,
        );

        let rec = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == delivery_id))
            .unwrap();
        assert_eq!(rec.state, crate::security::HandleDeliveryState::Pending);

        let target_entry = srv.open_files().get(rec.target_handle).unwrap();
        assert_eq!(
            target_entry.activation_state,
            HandleActivationState::PendingDelivery
        );

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));
    }

    #[test]
    fn test_phase4ia4_cancel_copy_double_cancel_is_not_found() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        let oft_occ_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let deliv_next_before = srv.delivery_table.next_id;
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let del_next_before = srv.delegation_table.next_id;

        let src_entry_before = *srv.open_files().get(h).unwrap();
        let src_driver_state_before = *get_driver(&srv)
            .state(src_entry_before.driver_handle)
            .unwrap();
        let driver_id = src_entry_before.driver_id;
        let node_id = src_driver_state_before.node_id;

        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .map(|s| s.is_some())
            .collect::<std::vec::Vec<_>>();
        let drv_count_before = get_driver(&srv).open_count();
        let drv_next_before = get_driver(&srv).next_handle;
        let fs_open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        let res2 = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res2, Err(VfsError::NotFound));

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);

        let src_entry_after = *srv.open_files().get(h).unwrap();
        assert_eq!(src_entry_after, src_entry_before);
        let src_driver_state_after = *get_driver(&srv)
            .state(src_entry_after.driver_handle)
            .unwrap();
        assert_eq!(src_driver_state_after, src_driver_state_before);

        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .map(|s| s.is_some())
                .collect::<std::vec::Vec<_>>(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before);
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);
        assert_eq!(
            srv.get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id)
                .unwrap()
                .open_count,
            fs_open_count_before
        );

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
    }

    #[test]
    fn test_phase4ia4_cancel_copy_after_claim_is_not_found() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .claim_handle_delivery(tgt_pid, delivery_id)
            .unwrap()
            .handle;

        let src_entry = *srv.open_files().get(h).unwrap();
        let tgt_entry = *srv.open_files().get(target_handle).unwrap();
        let del_record = *srv
            .delegation_table
            .resolve(tgt_entry.delegation_id.unwrap())
            .unwrap();
        let driver_state = *get_driver(&srv).state(tgt_entry.driver_handle).unwrap();
        let driver_id = tgt_entry.driver_id;
        let node_id = driver_state.node_id;
        let fs_open_count = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        let oft_occ_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let deliv_next_before = srv.delivery_table.next_id;
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let del_next_before = srv.delegation_table.next_id;
        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .map(|s| s.is_some())
            .collect::<std::vec::Vec<_>>();
        let drv_count_before = get_driver(&srv).open_count();
        let drv_next_before = get_driver(&srv).next_handle;

        let delivery_record = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(delivery_record.state, HandleDeliveryState::Claimed);
        assert!(delivery_record.source_terminal_acknowledged);
        assert!(!delivery_record.target_claim_acknowledged);
        assert_eq!(
            tgt_entry.activation_state,
            crate::server::HandleActivationState::Active
        );

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Err(VfsError::NotFound));

        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry);
        assert_eq!(*srv.open_files().get(target_handle).unwrap(), tgt_entry);
        assert_eq!(
            *srv.delegation_table
                .resolve(tgt_entry.delegation_id.unwrap())
                .unwrap(),
            del_record
        );
        assert_eq!(
            *get_driver(&srv).state(tgt_entry.driver_handle).unwrap(),
            driver_state
        );
        assert_eq!(
            srv.get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id)
                .unwrap()
                .open_count,
            fs_open_count
        );

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .map(|s| s.is_some())
                .collect::<std::vec::Vec<_>>(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before);
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);
    }

    #[test]
    fn test_phase4ia4_claim_copy_after_cancel_is_not_found() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_record_before = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery_record_before.target_handle;
        let entry = *srv.open_files().get(target_handle).unwrap();
        let delegation_id = entry.delegation_id.unwrap();

        let driver_id = entry.driver_id;
        let driver_handle = entry.driver_handle;
        let driver_state = *get_driver(&srv).state(driver_handle).unwrap();
        let node_id = driver_state.node_id;
        let fs_open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        srv.cancel_handle_delivery(src_pid, delivery_id).unwrap();

        let src_entry = *srv.open_files().get(h).unwrap();
        let src_driver_state = *get_driver(&srv).state(src_entry.driver_handle).unwrap();

        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());
        let fs_open_count_after = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        assert_eq!(fs_open_count_after, fs_open_count_before - 1);

        let oft_occ_before = srv.open_files.occupancy_for_test();
        let oft_count_before = srv.open_files.open_count();
        let oft_next_before = srv.open_files.next_handle;
        let deliv_occ_before = srv.delivery_table.occupancy_for_test();
        let deliv_next_before = srv.delivery_table.next_id;
        let del_occ_before = srv.delegation_table.occupancy_for_test();
        let del_next_before = srv.delegation_table.next_id;
        let drv_occ_before = get_driver(&srv)
            .handles
            .iter()
            .map(|s| s.is_some())
            .collect::<std::vec::Vec<_>>();
        let drv_count_before = get_driver(&srv).open_count();
        let drv_next_before = get_driver(&srv).next_handle;

        let res = srv.claim_handle_delivery(tgt_pid, delivery_id);
        assert_eq!(res, Err(VfsError::NotFound));

        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());

        assert_eq!(*srv.open_files().get(h).unwrap(), src_entry);
        assert_eq!(
            *get_driver(&srv).state(src_entry.driver_handle).unwrap(),
            src_driver_state
        );
        assert_eq!(
            srv.get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id)
                .unwrap()
                .open_count,
            fs_open_count_after
        );

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ_before);
        assert_eq!(srv.open_files.open_count(), oft_count_before);
        assert_eq!(srv.open_files.next_handle, oft_next_before);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ_before);
        assert_eq!(srv.delivery_table.next_id, deliv_next_before);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ_before);
        assert_eq!(srv.delegation_table.next_id, del_next_before);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .map(|s| s.is_some())
                .collect::<std::vec::Vec<_>>(),
            drv_occ_before
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count_before);
        assert_eq!(get_driver(&srv).next_handle, drv_next_before);
    }

    #[test]
    fn test_phase4ia4_cancel_copy_unknown_and_zero_ids_are_not_found_and_non_consuming() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        check_cancel_failure_is_non_consuming(
            &mut srv,
            src_pid,
            crate::security::HandleDeliveryId(0),
            Some(delivery_id),
            VfsError::NotFound,
        );
        check_cancel_failure_is_non_consuming(
            &mut srv,
            src_pid,
            crate::security::HandleDeliveryId(999999),
            Some(delivery_id),
            VfsError::NotFound,
        );

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));
    }

    fn subcase_cancel_ignores_ctx(setup: impl Fn(&mut VfsServer, ProcessId, ProcessId)) {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_record = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery_record.target_handle;
        let target_entry = *srv.open_files().get(target_handle).unwrap();
        let delegation_record = *srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .unwrap();

        let driver_id = target_entry.driver_id;
        let driver_handle = target_entry.driver_handle;
        let driver_state = *get_driver(&srv).state(driver_handle).unwrap();
        let node_id = driver_state.node_id;

        let open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        setup(&mut srv, src_pid, tgt_pid);

        assert_eq!(srv.cancel_handle_delivery(src_pid, delivery_id), Ok(()));

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv
            .delegation_table
            .resolve(delegation_record.delegation_id)
            .is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());
        assert_eq!(
            srv.get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id)
                .unwrap()
                .open_count,
            open_count_before - 1
        );
    }

    #[test]
    fn test_phase4ia4_cancel_copy_ignores_current_context_state_for_cleanup() {
        // A. source unbound
        subcase_cancel_ignores_ctx(|srv, src_pid, _| {
            let _ = srv.process_security_mut().unbind(src_pid);
        });

        // B. source context removido
        subcase_cancel_ignores_ctx(|srv, src_pid, _| {
            let (ctx, _) = srv.resolve_security_context(src_pid).unwrap();
            let _ = srv
                .process_security_mut()
                .context_table_mut()
                .remove_context_unchecked(ctx);
        });

        // C. source epoch alterado
        subcase_cancel_ignores_ctx(|srv, src_pid, _| {
            let (ctx, _) = srv.resolve_security_context(src_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .bump_epoch(ctx)
                .unwrap();
        });

        // D. target unbound
        subcase_cancel_ignores_ctx(|srv, _, tgt_pid| {
            let _ = srv.process_security_mut().unbind(tgt_pid);
        });

        // E. target context removido
        subcase_cancel_ignores_ctx(|srv, _, tgt_pid| {
            let (ctx, _) = srv.resolve_security_context(tgt_pid).unwrap();
            let _ = srv
                .process_security_mut()
                .context_table_mut()
                .remove_context_unchecked(ctx);
        });

        // F. target epoch alterado
        subcase_cancel_ignores_ctx(|srv, _, tgt_pid| {
            let (ctx, _) = srv.resolve_security_context(tgt_pid).unwrap();
            srv.process_security_mut()
                .context_table_mut()
                .bump_epoch(ctx)
                .unwrap();
        });

        // G. target rebound para novo contexto
        subcase_cancel_ignores_ctx(|srv, _, tgt_pid| {
            let _ = srv.process_security_mut().unbind(tgt_pid);
            srv.process_security_mut()
                .bind(
                    tgt_pid,
                    crate::security::VfsCredentials::new(
                        crate::security::SYSTEM_PRINCIPAL_ID,
                        crate::security::SYSTEM_GROUP_ID,
                        VfsRights::ALL,
                    ),
                )
                .unwrap();
        });
    }

    #[test]
    fn test_phase4ia4_cancel_copy_revoked_delegation_still_succeeds() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let target_handle = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .map(|rec| rec.target_handle)
            })
            .unwrap();
        let entry = *srv.open_files().get(target_handle).unwrap();
        let del_id = entry.delegation_id.unwrap();
        let driver_id = entry.driver_id;
        let driver_handle = entry.driver_handle;
        let node_id = get_driver(&srv).state(driver_handle).unwrap().node_id;
        let open_count_before = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;

        let del_rec = srv.delegation_table.resolve_mut(del_id).unwrap();
        del_rec.state = crate::server::DelegationState::Revoked;

        let res = srv.cancel_handle_delivery(src_pid, delivery_id);
        assert_eq!(res, Ok(()));

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(del_id).is_err());
        assert!(get_driver(&srv).state(driver_handle).is_none());
        let open_count_after = srv
            .get_driver_and_fs(driver_id)
            .unwrap()
            .1
            .get_node(node_id)
            .unwrap()
            .open_count;
        assert_eq!(open_count_after, open_count_before - 1);
    }

    #[test]
    fn test_phase4ia4_cancel_copy_rejects_non_copy_and_corrupt_cross_links() {
        fn run_corruption(
            corrupt: fn(&mut VfsServer, crate::security::HandleDeliveryId),
            expected_error: VfsError,
        ) {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            corrupt(&mut srv, delivery_id);
            check_cancel_failure_is_non_consuming(
                &mut srv,
                src_pid,
                delivery_id,
                Some(delivery_id),
                expected_error,
            );
        }

        run_corruption(
            |srv, id| {
                let (idx, _) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                srv.delivery_table.records[idx].as_mut().unwrap().mode =
                    crate::security::HandleDeliveryMode::Move;
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.delivery_id = Some(crate::security::HandleDeliveryId(999999));
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.pid = ProcessId(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.security_context_id = crate::security::SecurityContextId::new(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.security_epoch = crate::security::SecurityEpoch(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.granted_rights = VfsRights::NONE;
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = srv.open_files.get_mut(target_handle).unwrap();
                entry.delegation_id = None;
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx] = None;
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .source_pid = ProcessId(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .source_handle = VfsHandle(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .source_context_id = crate::security::SecurityContextId::new(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .source_context_epoch = crate::security::SecurityEpoch(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .target_pid = ProcessId(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .target_handle = VfsHandle(999999);
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let (idx, _) = srv
                    .delegation_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delegation_id) == entry.delegation_id)
                    .unwrap();
                srv.delegation_table.records[idx]
                    .as_mut()
                    .unwrap()
                    .granted_rights = VfsRights::NONE;
            },
            VfsError::InternalError,
        );
    }

    #[test]
    fn test_phase4ia4_cancel_copy_driver_or_filesystem_corruption_is_non_consuming() {
        // Driver handle removed
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let delivery_record_before = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| {
                    r.as_ref()
                        .filter(|rec| rec.delivery_id == delivery_id)
                        .copied()
                })
                .unwrap();
            let target_handle = delivery_record_before.target_handle;
            let target_entry_before = *srv.open_files().get(target_handle).unwrap();
            let delegation_record_before = *srv
                .delegation_table
                .resolve(target_entry_before.delegation_id.unwrap())
                .unwrap();
            let driver_id = target_entry_before.driver_id;
            let driver_handle = target_entry_before.driver_handle;
            let driver_state_before = *get_driver(&srv).state(driver_handle).unwrap();
            let node_id_before = driver_state_before.node_id;
            let fs_open_count_before = srv
                .get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id_before)
                .unwrap()
                .open_count;

            let idx = get_driver(&srv)
                .handles
                .iter()
                .position(|s| s.as_ref().map(|x| x.handle) == Some(driver_handle))
                .unwrap();
            get_driver_mut(&mut srv).handles[idx] = None;
            assert!(get_driver(&srv).state(driver_handle).is_none());

            check_cancel_failure_is_non_consuming(
                &mut srv,
                src_pid,
                delivery_id,
                Some(delivery_id),
                VfsError::InternalError,
            );

            assert!(get_driver(&srv).state(driver_handle).is_none());
            assert_eq!(
                srv.get_driver_and_fs(driver_id)
                    .unwrap()
                    .1
                    .get_node(node_id_before)
                    .unwrap()
                    .open_count,
                fs_open_count_before
            );
            assert_eq!(
                *srv.open_files().get(target_handle).unwrap(),
                target_entry_before
            );
            assert_eq!(
                srv.delivery_table
                    .records
                    .iter()
                    .find_map(|r| r
                        .as_ref()
                        .filter(|rec| rec.delivery_id == delivery_id)
                        .copied())
                    .unwrap(),
                delivery_record_before
            );
            assert_eq!(
                *srv.delegation_table
                    .resolve(target_entry_before.delegation_id.unwrap())
                    .unwrap(),
                delegation_record_before
            );
        }

        // Invalid node ID
        {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

            let delivery_record_before = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| {
                    r.as_ref()
                        .filter(|rec| rec.delivery_id == delivery_id)
                        .copied()
                })
                .unwrap();
            let target_handle = delivery_record_before.target_handle;
            let target_entry_before = *srv.open_files().get(target_handle).unwrap();
            let delegation_record_before = *srv
                .delegation_table
                .resolve(target_entry_before.delegation_id.unwrap())
                .unwrap();
            let driver_id = target_entry_before.driver_id;
            let driver_handle = target_entry_before.driver_handle;
            let driver_state_before = *get_driver(&srv).state(driver_handle).unwrap();
            let node_id_before = driver_state_before.node_id;
            let fs_open_count_before = srv
                .get_driver_and_fs(driver_id)
                .unwrap()
                .1
                .get_node(node_id_before)
                .unwrap()
                .open_count;

            let idx = get_driver(&srv)
                .handles
                .iter()
                .position(|s| s.as_ref().map(|x| x.handle) == Some(driver_handle))
                .unwrap();
            get_driver_mut(&mut srv).handles[idx]
                .as_mut()
                .unwrap()
                .node_id = crate::fs_mock::MockNodeId(9999);
            let driver_state_corrupted = *get_driver(&srv).state(driver_handle).unwrap();

            check_cancel_failure_is_non_consuming(
                &mut srv,
                src_pid,
                delivery_id,
                Some(delivery_id),
                VfsError::InternalError,
            );

            assert_eq!(
                *get_driver(&srv).state(driver_handle).unwrap(),
                driver_state_corrupted
            );
            assert_eq!(
                srv.get_driver_and_fs(driver_id)
                    .unwrap()
                    .1
                    .get_node(node_id_before)
                    .unwrap()
                    .open_count,
                fs_open_count_before
            );
            assert_eq!(
                *srv.open_files().get(target_handle).unwrap(),
                target_entry_before
            );
            assert_eq!(
                srv.delivery_table
                    .records
                    .iter()
                    .find_map(|r| r
                        .as_ref()
                        .filter(|rec| rec.delivery_id == delivery_id)
                        .copied())
                    .unwrap(),
                delivery_record_before
            );
            assert_eq!(
                *srv.delegation_table
                    .resolve(target_entry_before.delegation_id.unwrap())
                    .unwrap(),
                delegation_record_before
            );
        }

        // Other corruptions using generic wrapper
        fn run_corruption(
            corrupt: fn(&mut VfsServer, crate::security::HandleDeliveryId),
            expected_error: VfsError,
        ) {
            let (mut srv, src_pid, tgt_pid) = setup_offer_server();
            let h = open_file(
                &mut srv,
                src_pid,
                1,
                b"/data",
                OpenFlags::RDWR | OpenFlags::CREATE,
            );
            let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
            corrupt(&mut srv, delivery_id);
            check_cancel_failure_is_non_consuming(
                &mut srv,
                src_pid,
                delivery_id,
                Some(delivery_id),
                expected_error,
            );
        }

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let idx = get_driver(srv)
                    .handles
                    .iter()
                    .position(|s| s.as_ref().map(|x| x.handle) == Some(entry.driver_handle))
                    .unwrap();
                get_driver_mut(srv).handles[idx].as_mut().unwrap().flags = OpenFlags::empty();
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let idx = get_driver(srv)
                    .handles
                    .iter()
                    .position(|s| s.as_ref().map(|x| x.handle) == Some(entry.driver_handle))
                    .unwrap();
                get_driver_mut(srv).handles[idx].as_mut().unwrap().mode =
                    crate::types::FileMode::empty();
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let idx = get_driver(srv)
                    .handles
                    .iter()
                    .position(|s| s.as_ref().map(|x| x.handle) == Some(entry.driver_handle))
                    .unwrap();
                get_driver_mut(srv).handles[idx]
                    .as_mut()
                    .unwrap()
                    .granted_rights = VfsRights::NONE;
            },
            VfsError::InternalError,
        );

        run_corruption(
            |srv, id| {
                let (_, rec) = srv
                    .delivery_table
                    .records
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(id))
                    .unwrap();
                let target_handle = rec.as_ref().unwrap().target_handle;
                let entry = *srv.open_files.get(target_handle).unwrap();
                let state = *get_driver(srv).state(entry.driver_handle).unwrap();
                srv.get_driver_and_fs_mut(entry.driver_id)
                    .unwrap()
                    .1
                    .get_node_mut(state.node_id)
                    .unwrap()
                    .open_count = 0;
            },
            VfsError::InternalError,
        );
    }

    #[test]
    fn test_phase4ia4_cancel_copy_stale_id_never_resolves_after_slot_reuse() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id_a = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let (slot_a, _) = srv
            .delivery_table
            .records
            .iter()
            .enumerate()
            .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(delivery_id_a))
            .unwrap();

        srv.cancel_handle_delivery(src_pid, delivery_id_a).unwrap();
        assert!(srv.delivery_table.records[slot_a].is_none());

        let delivery_id_b = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let (slot_b, _) = srv
            .delivery_table
            .records
            .iter()
            .enumerate()
            .find(|(_, r)| r.as_ref().map(|x| x.delivery_id) == Some(delivery_id_b))
            .unwrap();

        assert_eq!(slot_b, slot_a);
        assert!(delivery_id_b.0 > delivery_id_a.0);

        let target_handle = srv.delivery_table.records[slot_b]
            .as_ref()
            .unwrap()
            .target_handle;
        let entry = *srv.open_files().get(target_handle).unwrap();
        let del_record = *srv
            .delegation_table
            .resolve(entry.delegation_id.unwrap())
            .unwrap();
        let driver_state = *get_driver(&srv).state(entry.driver_handle).unwrap();
        let fs_open_count = srv
            .get_driver_and_fs(entry.driver_id)
            .unwrap()
            .1
            .get_node(driver_state.node_id)
            .unwrap()
            .open_count;
        let delivery_record = *srv.delivery_table.records[slot_b].as_ref().unwrap();

        let res = srv.cancel_handle_delivery(src_pid, delivery_id_a);
        assert_eq!(res, Err(VfsError::NotFound));

        assert_eq!(
            *srv.delivery_table.records[slot_b].as_ref().unwrap(),
            delivery_record
        );
        assert_eq!(*srv.open_files().get(target_handle).unwrap(), entry);
        assert_eq!(
            *srv.delegation_table
                .resolve(entry.delegation_id.unwrap())
                .unwrap(),
            del_record
        );
        assert_eq!(
            *get_driver(&srv).state(entry.driver_handle).unwrap(),
            driver_state
        );
        assert_eq!(
            srv.get_driver_and_fs(entry.driver_id)
                .unwrap()
                .1
                .get_node(driver_state.node_id)
                .unwrap()
                .open_count,
            fs_open_count
        );

        srv.cancel_handle_delivery(src_pid, delivery_id_b).unwrap();
    }

    // =======================================================================

    // =======================================================================
    // Phase 4I-A5 - Stage 6B: Cleanup Pending Deliveries
    // =======================================================================

    enum CleanupRole {
        Source,
        Target,
    }

    fn subcase_cleanup_ignores_ctx(
        mutate: impl Fn(&mut VfsServer, ProcessId, ProcessId) -> bool,
        role: CleanupRole,
    ) {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let cleanup_pid = match role {
            CleanupRole::Source => src_pid,
            CleanupRole::Target => tgt_pid,
        };

        // Capture full state before mutate
        let delivery_record = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery_record.target_handle;
        let target_entry = *srv.open_files().get(target_handle).unwrap();
        let delegation_id = target_entry.delegation_id.unwrap();
        let _delegation_record = *srv.delegation_table.resolve(delegation_id).unwrap();

        let target_driver_id = target_entry.driver_id;
        let target_driver_handle = target_entry.driver_handle;
        let target_driver_state = *get_driver(&srv).state(target_driver_handle).unwrap();
        let target_node_id = target_driver_state.node_id;

        let fs_open_count_before = srv
            .get_driver_and_fs(target_driver_id)
            .unwrap()
            .1
            .get_node(target_node_id)
            .unwrap()
            .open_count;

        // Perform mutation
        let expects_unbound = mutate(&mut srv, src_pid, tgt_pid);

        let report = srv.cleanup_process(cleanup_pid).unwrap();
        assert_eq!(report.cancelled_deliveries, 1);
        assert_eq!(report.failed_delivery_cancellations, 0);

        // Verify absence of pending delivery structures
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(target_driver_handle).is_none());

        let fs_open_count_after = srv
            .get_driver_and_fs(target_driver_id)
            .unwrap()
            .1
            .get_node(target_node_id)
            .unwrap()
            .open_count;

        match role {
            CleanupRole::Source => {
                // Source cleanup also closes the source handle, so node open count drops by 2
                assert_eq!(fs_open_count_after, fs_open_count_before - 2);
            }
            CleanupRole::Target => {
                // Target cleanup only cancels the pending delivery, node open count drops by 1
                assert_eq!(fs_open_count_after, fs_open_count_before - 1);
            }
        }

        // Boolean checks
        assert!(report.namespace_unbound);
        assert_eq!(report.security_unbound, expects_unbound);
    }

    #[test]
    fn test_phase4ia5_cleanup_pending_copy_ignores_current_context_state() {
        // source unbound
        subcase_cleanup_ignores_ctx(
            |srv, src_pid, _| {
                let _ = srv.process_security_mut().unbind(src_pid);
                false
            },
            CleanupRole::Source,
        );

        // source context removed
        subcase_cleanup_ignores_ctx(
            |srv, src_pid, _| {
                let (ctx, _) = srv.resolve_security_context(src_pid).unwrap();
                let _ = srv
                    .process_security_mut()
                    .context_table_mut()
                    .remove_context_unchecked(ctx);
                true
            },
            CleanupRole::Source,
        );

        // source epoch altered
        subcase_cleanup_ignores_ctx(
            |srv, src_pid, _| {
                let (ctx, _) = srv.resolve_security_context(src_pid).unwrap();
                srv.process_security_mut()
                    .context_table_mut()
                    .bump_epoch(ctx)
                    .unwrap();
                true
            },
            CleanupRole::Source,
        );

        // target unbound
        subcase_cleanup_ignores_ctx(
            |srv, _, tgt_pid| {
                let _ = srv.process_security_mut().unbind(tgt_pid);
                false
            },
            CleanupRole::Target,
        );

        // target context removed
        subcase_cleanup_ignores_ctx(
            |srv, _, tgt_pid| {
                let (ctx, _) = srv.resolve_security_context(tgt_pid).unwrap();
                let _ = srv
                    .process_security_mut()
                    .context_table_mut()
                    .remove_context_unchecked(ctx);
                true
            },
            CleanupRole::Target,
        );

        // target epoch altered
        subcase_cleanup_ignores_ctx(
            |srv, _, tgt_pid| {
                let (ctx, _) = srv.resolve_security_context(tgt_pid).unwrap();
                srv.process_security_mut()
                    .context_table_mut()
                    .bump_epoch(ctx)
                    .unwrap();
                true
            },
            CleanupRole::Target,
        );

        // target rebound
        subcase_cleanup_ignores_ctx(
            |srv, _, tgt_pid| {
                let _ = srv.process_security_mut().unbind(tgt_pid);
                srv.process_security_mut()
                    .bind(
                        tgt_pid,
                        crate::security::VfsCredentials::new(
                            crate::security::SYSTEM_PRINCIPAL_ID,
                            crate::security::SYSTEM_GROUP_ID,
                            VfsRights::ALL,
                        ),
                    )
                    .unwrap();
                true
            },
            CleanupRole::Target,
        );
    }

    #[test]
    fn test_phase4ia5_cleanup_claimed_copy_source_uses_legacy_revocation() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);
        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();
        let tgt_handle = claimed.handle;

        let tgt_entry_before = *srv.open_files().get(tgt_handle).unwrap();
        let delegation_id = tgt_entry_before.delegation_id.unwrap();

        let report = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 0);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert_eq!(report.revoked_delegations, 1);
        assert_eq!(report.removed_delegations, 0);
        assert_eq!(report.closed_handles, 1);

        // source handle ausente
        assert!(srv.open_files().get(h).is_none());

        // target Active OpenFileEntry continua presente
        let tgt_entry_after = *srv.open_files().get(tgt_handle).unwrap();
        assert_eq!(tgt_entry_after, tgt_entry_before);

        // DelegationRecord continua presente e Revoked
        let delegation_record = *srv.delegation_table.resolve(delegation_id).unwrap();
        assert_eq!(
            delegation_record.state,
            crate::server::DelegationState::Revoked
        );

        // target operation -> Revoked
        let stat_rsp = srv.handle_stat(&make_stat_req(tgt_pid, 5, tgt_handle));
        assert_eq!(stat_rsp.header.result, VfsError::Revoked.to_result_code());
    }

    #[test]
    fn test_phase4ia5_cleanup_cancels_multiple_source_deliveries() {
        let (mut srv, src_pid, tgt_pid_1) = setup_offer_server();
        let tgt_pid_2 = ProcessId(tgt_pid_1.0 + 10);
        let tgt_pid_3 = ProcessId(tgt_pid_1.0 + 11);
        let ns_id = srv.process_namespaces().resolve_namespace(src_pid).unwrap();
        for &pid in &[tgt_pid_2, tgt_pid_3] {
            srv.bind_process_to_namespace(pid, ns_id).unwrap();
            srv.bind_process_credentials(
                pid,
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();
        }

        let h1 = open_file(
            &mut srv,
            src_pid,
            1,
            b"/a",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h2 = open_file(
            &mut srv,
            src_pid,
            2,
            b"/b",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h3 = open_file(
            &mut srv,
            src_pid,
            3,
            b"/c",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let id1 = offer_copy(&mut srv, src_pid, h1, tgt_pid_1, VfsRights::READ_DATA);
        let id2 = offer_copy(&mut srv, src_pid, h2, tgt_pid_2, VfsRights::READ_DATA);
        let id3 = offer_copy(&mut srv, src_pid, h3, tgt_pid_3, VfsRights::READ_DATA);

        let capture_pending = |srv: &VfsServer, id: crate::security::HandleDeliveryId| {
            let delivery = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == id).copied())
                .unwrap();
            let target_entry = *srv.open_files().get(delivery.target_handle).unwrap();
            let driver_state = *get_driver(srv).state(target_entry.driver_handle).unwrap();
            let open_count = srv
                .get_driver_and_fs(target_entry.driver_id)
                .unwrap()
                .1
                .get_node(driver_state.node_id)
                .unwrap()
                .open_count;
            (delivery, target_entry, driver_state, open_count)
        };
        let before1 = capture_pending(&srv, id1);
        let before2 = capture_pending(&srv, id2);
        let before3 = capture_pending(&srv, id3);

        let report = srv.cleanup_process(src_pid).unwrap();
        assert_eq!(report.cancelled_deliveries, 3);
        assert_eq!(report.failed_delivery_cancellations, 0);

        for (id, before) in &[(id1, before1), (id2, before2), (id3, before3)] {
            assert!(srv
                .delivery_table
                .records
                .iter()
                .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(*id)));
            assert!(srv.open_files().get(before.0.target_handle).is_none());
            assert!(srv
                .delegation_table
                .resolve(before.1.delegation_id.unwrap())
                .is_err());
            assert!(get_driver(&srv).state(before.1.driver_handle).is_none());

            let after_open_count = srv
                .get_driver_and_fs(before.1.driver_id)
                .unwrap()
                .1
                .get_node(before.2.node_id)
                .unwrap()
                .open_count;
            assert_eq!(after_open_count, before.3 - 2); // Drops by 2 because source is also closed
        }

        // Unrelated target resources intact (target binding etc)
        assert!(srv.resolve_security_context(tgt_pid_1).is_ok());
        assert!(srv.resolve_security_context(tgt_pid_2).is_ok());
        assert!(srv.resolve_security_context(tgt_pid_3).is_ok());
    }

    #[test]
    fn test_phase4ia5_cleanup_cancels_multiple_target_deliveries() {
        let (mut srv, src_pid_1, tgt_pid) = setup_offer_server();
        let src_pid_2 = ProcessId(src_pid_1.0 + 10);
        let src_pid_3 = ProcessId(src_pid_1.0 + 11);
        let ns_id = srv
            .process_namespaces()
            .resolve_namespace(src_pid_1)
            .unwrap();
        for &pid in &[src_pid_2, src_pid_3] {
            srv.bind_process_to_namespace(pid, ns_id).unwrap();
            srv.bind_process_credentials(
                pid,
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();
        }

        let h1 = open_file(
            &mut srv,
            src_pid_1,
            1,
            b"/a",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h2 = open_file(
            &mut srv,
            src_pid_2,
            2,
            b"/b",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h3 = open_file(
            &mut srv,
            src_pid_3,
            3,
            b"/c",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let id1 = offer_copy(&mut srv, src_pid_1, h1, tgt_pid, VfsRights::READ_DATA);
        let id2 = offer_copy(&mut srv, src_pid_2, h2, tgt_pid, VfsRights::READ_DATA);
        let id3 = offer_copy(&mut srv, src_pid_3, h3, tgt_pid, VfsRights::READ_DATA);

        let src1_entry = *srv.open_files().get(h1).unwrap();
        let src2_entry = *srv.open_files().get(h2).unwrap();
        let src3_entry = *srv.open_files().get(h3).unwrap();
        let src1_driver = *get_driver(&srv).state(src1_entry.driver_handle).unwrap();
        let src2_driver = *get_driver(&srv).state(src2_entry.driver_handle).unwrap();
        let src3_driver = *get_driver(&srv).state(src3_entry.driver_handle).unwrap();

        let report = srv.cleanup_process(tgt_pid).unwrap();
        assert_eq!(report.cancelled_deliveries, 3);
        assert_eq!(report.failed_delivery_cancellations, 0);

        // Sources equal
        assert_eq!(*srv.open_files().get(h1).unwrap(), src1_entry);
        assert_eq!(*srv.open_files().get(h2).unwrap(), src2_entry);
        assert_eq!(*srv.open_files().get(h3).unwrap(), src3_entry);
        assert_eq!(
            *get_driver(&srv).state(src1_entry.driver_handle).unwrap(),
            src1_driver
        );
        assert_eq!(
            *get_driver(&srv).state(src2_entry.driver_handle).unwrap(),
            src2_driver
        );
        assert_eq!(
            *get_driver(&srv).state(src3_entry.driver_handle).unwrap(),
            src3_driver
        );

        // Sources usable
        let mut buf = [0u8; 1];
        assert!(srv
            .handle_read(&make_read_req(src_pid_1, 10, h1, 0x2000, 1), &mut buf)
            .header
            .result
            .is_ok());
        assert!(srv
            .handle_read(&make_read_req(src_pid_2, 10, h2, 0x2000, 1), &mut buf)
            .header
            .result
            .is_ok());
        assert!(srv
            .handle_read(&make_read_req(src_pid_3, 10, h3, 0x2000, 1), &mut buf)
            .header
            .result
            .is_ok());

        // All duplicated absent
        for id in &[id1, id2, id3] {
            assert!(srv
                .delivery_table
                .records
                .iter()
                .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(*id)));
        }
    }

    #[test]
    fn test_phase4ia5_cleanup_cancels_mixed_source_and_target_roles_once() {
        let (mut srv, pid_a, pid_b) = setup_offer_server();

        let h_ab = open_file(
            &mut srv,
            pid_a,
            1,
            b"/a",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h_ba = open_file(
            &mut srv,
            pid_b,
            2,
            b"/b",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let id_ab = offer_copy(&mut srv, pid_a, h_ab, pid_b, VfsRights::READ_DATA);
        let id_ba = offer_copy(&mut srv, pid_b, h_ba, pid_a, VfsRights::READ_DATA);

        let get_target_info = |srv: &VfsServer, id| {
            let delivery = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == id).copied())
                .unwrap();
            let entry = *srv.open_files().get(delivery.target_handle).unwrap();
            (delivery, entry)
        };
        let (del_ab, entry_ab) = get_target_info(&srv, id_ab);
        let (del_ba, entry_ba) = get_target_info(&srv, id_ba);

        let report = srv.cleanup_process(pid_a).unwrap();
        assert_eq!(report.cancelled_deliveries, 2);

        for (del, entry) in &[(del_ab, entry_ab), (del_ba, entry_ba)] {
            assert!(srv
                .delivery_table
                .records
                .iter()
                .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(del.delivery_id)));
            assert!(srv.open_files().get(del.target_handle).is_none());
            assert!(srv
                .delegation_table
                .resolve(entry.delegation_id.unwrap())
                .is_err());
            assert!(get_driver(&srv).state(entry.driver_handle).is_none());
        }
    }

    #[test]
    fn test_phase4ia5_cleanup_delivery_failure_is_barrier_and_retry_safe() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery_record = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery_record.target_handle;
        let target_entry = *srv.open_files().get(target_handle).unwrap();
        let delegation_record = *srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .unwrap();
        let driver_state = *get_driver(&srv).state(target_entry.driver_handle).unwrap();
        let node_open_count = srv
            .get_driver_and_fs(target_entry.driver_id)
            .unwrap()
            .1
            .get_node(driver_state.node_id)
            .unwrap()
            .open_count;
        let source_entry = *srv.open_files().get(h).unwrap();
        let source_driver_state = *get_driver(&srv).state(source_entry.driver_handle).unwrap();

        let oft_occ = srv.open_files.occupancy_for_test();
        let oft_count = srv.open_files.open_count();
        let oft_next = srv.open_files.next_handle;
        let deliv_occ = srv.delivery_table.occupancy_for_test();
        let deliv_next = srv.delivery_table.next_id;
        let del_occ = srv.delegation_table.occupancy_for_test();
        let del_next = srv.delegation_table.next_id;
        let drv_occ = get_driver(&srv)
            .handles
            .iter()
            .filter(|s| s.is_some())
            .count();
        let drv_count = get_driver(&srv).open_count();
        let drv_next = get_driver(&srv).next_handle;

        let ns_binding = srv.process_namespaces().resolve_namespace(src_pid).unwrap();
        let (sec_ctx, sec_creds) = srv.resolve_security_context(src_pid).unwrap();

        // Corrupt target_entry to cause Unsupported/InternalError in cancellation
        {
            let (idx, _) = srv
                .open_files
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| e.as_ref().map(|x| x.handle) == Some(target_handle))
                .unwrap();
            srv.open_files.entries[idx].as_mut().unwrap().granted_rights = VfsRights::ALL;
        }

        let mut target_entry_corrupted = target_entry;
        target_entry_corrupted.granted_rights = VfsRights::ALL;

        let report1 = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(report1.cancelled_deliveries, 0);
        assert_eq!(report1.failed_delivery_cancellations, 1);
        assert_eq!(report1.closed_handles, 0);
        assert_eq!(report1.revoked_delegations, 0);
        assert_eq!(report1.removed_delegations, 0);
        assert!(!report1.namespace_unbound);
        assert!(!report1.security_unbound);

        assert_eq!(
            *srv.open_files().get(target_handle).unwrap(),
            target_entry_corrupted
        );
        assert_eq!(
            *srv.delegation_table
                .resolve(target_entry.delegation_id.unwrap())
                .unwrap(),
            delegation_record
        );
        assert_eq!(
            *get_driver(&srv).state(target_entry.driver_handle).unwrap(),
            driver_state
        );
        assert_eq!(
            srv.get_driver_and_fs(target_entry.driver_id)
                .unwrap()
                .1
                .get_node(driver_state.node_id)
                .unwrap()
                .open_count,
            node_open_count
        );
        assert_eq!(*srv.open_files().get(h).unwrap(), source_entry);
        assert_eq!(
            *get_driver(&srv).state(source_entry.driver_handle).unwrap(),
            source_driver_state
        );

        assert_eq!(
            srv.process_namespaces().resolve_namespace(src_pid).unwrap(),
            ns_binding
        );
        assert_eq!(
            srv.resolve_security_context(src_pid).unwrap(),
            (sec_ctx, sec_creds)
        );

        assert_eq!(srv.open_files.occupancy_for_test(), oft_occ);
        assert_eq!(srv.open_files.open_count(), oft_count);
        assert_eq!(srv.open_files.next_handle, oft_next);
        assert_eq!(srv.delivery_table.occupancy_for_test(), deliv_occ);
        assert_eq!(srv.delivery_table.next_id, deliv_next);
        assert_eq!(srv.delegation_table.occupancy_for_test(), del_occ);
        assert_eq!(srv.delegation_table.next_id, del_next);
        assert_eq!(
            get_driver(&srv)
                .handles
                .iter()
                .filter(|s| s.is_some())
                .count(),
            drv_occ
        );
        assert_eq!(get_driver(&srv).open_count(), drv_count);
        assert_eq!(get_driver(&srv).next_handle, drv_next);

        // Fix corruption
        {
            let (idx, _) = srv
                .open_files
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| e.as_ref().map(|x| x.handle) == Some(target_handle))
                .unwrap();
            srv.open_files.entries[idx].as_mut().unwrap().granted_rights = VfsRights::READ_DATA;
        }

        let report2 = srv.cleanup_process(src_pid).unwrap();
        assert_eq!(report2.cancelled_deliveries, 1);
        assert_eq!(report2.failed_delivery_cancellations, 0);
        assert_eq!(report2.closed_handles, 1); // Source is closed
        assert!(report2.namespace_unbound);
        assert!(report2.security_unbound);
    }

    #[test]
    fn test_phase4ia5_cleanup_mixed_valid_and_corrupt_deliveries_preserves_partial_progress() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h_a = open_file(
            &mut srv,
            src_pid,
            1,
            b"/a",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h_b = open_file(
            &mut srv,
            src_pid,
            2,
            b"/b",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let id_a = offer_copy(&mut srv, src_pid, h_a, tgt_pid, VfsRights::READ_DATA);
        let id_b = offer_copy(&mut srv, src_pid, h_b, tgt_pid, VfsRights::READ_DATA);

        let get_info = |srv: &VfsServer, id| {
            let delivery = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == id).copied())
                .unwrap();
            let entry = *srv.open_files().get(delivery.target_handle).unwrap();
            let delegation = *srv
                .delegation_table
                .resolve(entry.delegation_id.unwrap())
                .unwrap();
            let driver_state = *get_driver(srv).state(entry.driver_handle).unwrap();
            let node_open_count = srv
                .get_driver_and_fs(entry.driver_id)
                .unwrap()
                .1
                .get_node(driver_state.node_id)
                .unwrap()
                .open_count;
            (delivery, entry, delegation, driver_state, node_open_count)
        };
        let before_a = get_info(&srv, id_a);
        let mut before_b = get_info(&srv, id_b);

        let ns_binding = srv.process_namespaces().resolve_namespace(src_pid).unwrap();
        let (sec_ctx, sec_creds) = srv.resolve_security_context(src_pid).unwrap();

        let src_entry_a = *srv.open_files().get(h_a).unwrap();
        let src_entry_b = *srv.open_files().get(h_b).unwrap();

        // Corrupt B
        {
            let (idx, _) = srv
                .open_files
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| e.as_ref().map(|x| x.handle) == Some(before_b.1.handle))
                .unwrap();
            srv.open_files.entries[idx].as_mut().unwrap().granted_rights = VfsRights::ALL;
        }
        before_b.1.granted_rights = VfsRights::ALL;

        let report1 = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(report1.cancelled_deliveries, 1);
        assert_eq!(report1.failed_delivery_cancellations, 1);
        assert_eq!(report1.closed_handles, 0);
        assert_eq!(report1.revoked_delegations, 0);
        assert_eq!(report1.removed_delegations, 0);
        assert!(!report1.namespace_unbound);
        assert!(!report1.security_unbound);

        // A fully removed
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(id_a)));
        assert!(srv.open_files().get(before_a.1.handle).is_none());
        assert!(srv
            .delegation_table
            .resolve(before_a.2.delegation_id)
            .is_err());
        assert!(get_driver(&srv).state(before_a.1.driver_handle).is_none());

        // B intact as corrupted
        let current_b = get_info(&srv, id_b);
        assert_eq!(current_b.0, before_b.0);
        assert_eq!(current_b.1, before_b.1);
        assert_eq!(current_b.2, before_b.2);
        assert_eq!(current_b.3, before_b.3);
        assert_eq!(current_b.4, before_b.4); // node_open_count didn't drop for B

        // Active handles still open and identical
        assert_eq!(*srv.open_files().get(h_a).unwrap(), src_entry_a);
        assert_eq!(*srv.open_files().get(h_b).unwrap(), src_entry_b);

        // Bindings present
        assert_eq!(
            srv.process_namespaces().resolve_namespace(src_pid).unwrap(),
            ns_binding
        );
        assert_eq!(
            srv.resolve_security_context(src_pid).unwrap(),
            (sec_ctx, sec_creds)
        );

        // Fix B
        {
            let (idx, _) = srv
                .open_files
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| e.as_ref().map(|x| x.handle) == Some(before_b.1.handle))
                .unwrap();
            srv.open_files.entries[idx].as_mut().unwrap().granted_rights = VfsRights::READ_DATA;
        }

        let report2 = srv.cleanup_process(src_pid).unwrap();
        assert_eq!(report2.cancelled_deliveries, 1);
        assert_eq!(report2.failed_delivery_cancellations, 0);
        assert_eq!(report2.closed_handles, 2); // Both sources closed
        assert!(report2.namespace_unbound);
        assert!(report2.security_unbound);
    }

    #[test]
    fn test_phase4ia5_cleanup_source_then_target_has_no_stale_delivery_side_effects() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_handle = delivery.target_handle;
        let delegation_id = srv
            .open_files()
            .get(target_handle)
            .unwrap()
            .delegation_id
            .unwrap();
        let target_driver_handle = srv.open_files().get(target_handle).unwrap().driver_handle;

        let oft_next = srv.open_files.next_handle;
        let deliv_next = srv.delivery_table.next_id;
        let del_next = srv.delegation_table.next_id;
        let drv_next = get_driver(&srv).next_handle;

        let report1 = srv.cleanup_process(src_pid).unwrap();
        assert_eq!(report1.cancelled_deliveries, 1);

        // Assert all absent
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(target_driver_handle).is_none());

        let report2 = srv.cleanup_process(tgt_pid).unwrap();
        assert_eq!(report2.cancelled_deliveries, 0);
        assert_eq!(report2.failed_delivery_cancellations, 0);

        // Still absent, IDs don't retreat
        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(target_driver_handle).is_none());

        assert_eq!(srv.open_files.next_handle, oft_next);
        assert_eq!(srv.delivery_table.next_id, deliv_next);
        assert_eq!(srv.delegation_table.next_id, del_next);
        assert_eq!(get_driver(&srv).next_handle, drv_next);
    }

    #[test]
    fn test_phase4ia5_cleanup_source_cancels_pending_copy_before_handle_cleanup() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_entry = *srv.open_files().get(delivery.target_handle).unwrap();
        let _delegation = *srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .unwrap();
        let target_driver_state = *get_driver(&srv).state(target_entry.driver_handle).unwrap();
        let node_open_count = srv
            .get_driver_and_fs(target_entry.driver_id)
            .unwrap()
            .1
            .get_node(target_driver_state.node_id)
            .unwrap()
            .open_count;
        let source_entry = *srv.open_files().get(h).unwrap();
        let _source_driver_state = *get_driver(&srv).state(source_entry.driver_handle).unwrap();

        let report = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 1);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert_eq!(report.closed_handles, 1);

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_entry.handle).is_none());
        assert!(srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .is_err());
        assert!(get_driver(&srv).state(target_entry.driver_handle).is_none());
        assert!(srv.open_files().get(h).is_none());

        let after_open_count = srv
            .get_driver_and_fs(target_entry.driver_id)
            .unwrap()
            .1
            .get_node(target_driver_state.node_id)
            .unwrap()
            .open_count;
        assert_eq!(after_open_count, node_open_count - 2);

        assert!(report.namespace_unbound);
        assert!(report.security_unbound);
    }

    #[test]
    fn test_phase4ia5_cleanup_target_cancels_pending_copy_before_handle_cleanup() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let _h_tgt = open_file(
            &mut srv,
            tgt_pid,
            2,
            b"/tgt",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let source_entry = *srv.open_files().get(h).unwrap();
        let source_driver_state = *get_driver(&srv).state(source_entry.driver_handle).unwrap();

        let delivery = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_entry = *srv.open_files().get(delivery.target_handle).unwrap();

        let report = srv.cleanup_process(tgt_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 1);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert_eq!(report.closed_handles, 1);

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_entry.handle).is_none());
        assert!(srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .is_err());
        assert!(get_driver(&srv).state(target_entry.driver_handle).is_none());

        assert_eq!(*srv.open_files().get(h).unwrap(), source_entry);
        assert_eq!(
            *get_driver(&srv).state(source_entry.driver_handle).unwrap(),
            source_driver_state
        );

        let mut buf = [0u8; 1];
        assert!(srv
            .handle_read(&make_read_req(src_pid, 10, h, 0x2000, 1), &mut buf)
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_phase4ia5_cleanup_source_may_close_before_pending_cancel() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let delivery = srv
            .delivery_table
            .records
            .iter()
            .find_map(|r| {
                r.as_ref()
                    .filter(|rec| rec.delivery_id == delivery_id)
                    .copied()
            })
            .unwrap();
        let target_entry = *srv.open_files().get(delivery.target_handle).unwrap();
        let target_driver_state = *get_driver(&srv).state(target_entry.driver_handle).unwrap();

        srv.handle_close(&make_close_req(src_pid, 2, h));

        let node_open_count = srv
            .get_driver_and_fs(target_entry.driver_id)
            .unwrap()
            .1
            .get_node(target_driver_state.node_id)
            .unwrap()
            .open_count;

        let report = srv.cleanup_process(src_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 1);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert_eq!(report.closed_handles, 0);

        assert!(srv
            .delivery_table
            .records
            .iter()
            .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(delivery_id)));
        assert!(srv.open_files().get(target_entry.handle).is_none());
        assert!(srv
            .delegation_table
            .resolve(target_entry.delegation_id.unwrap())
            .is_err());
        assert!(get_driver(&srv).state(target_entry.driver_handle).is_none());

        let after_open_count = srv
            .get_driver_and_fs(target_entry.driver_id)
            .unwrap()
            .1
            .get_node(target_driver_state.node_id)
            .unwrap()
            .open_count;
        assert_eq!(after_open_count, node_open_count - 1);

        assert!(report.namespace_unbound);
        assert!(report.security_unbound);
    }

    #[test]
    fn test_phase4ia5_cleanup_report_separates_cancelled_deliveries_from_closed_handles() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h1 = open_file(
            &mut srv,
            src_pid,
            1,
            b"/d1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h2 = open_file(
            &mut srv,
            src_pid,
            2,
            b"/d2",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h3 = open_file(
            &mut srv,
            tgt_pid,
            3,
            b"/d3",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let h4 = open_file(
            &mut srv,
            tgt_pid,
            4,
            b"/d4",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );

        let d1 = offer_copy(&mut srv, src_pid, h1, tgt_pid, VfsRights::READ_DATA);
        let d2 = offer_copy(&mut srv, src_pid, h2, tgt_pid, VfsRights::READ_DATA);

        let get_target_info = |srv: &VfsServer, id| {
            let delivery = srv
                .delivery_table
                .records
                .iter()
                .find_map(|r| r.as_ref().filter(|rec| rec.delivery_id == id).copied())
                .unwrap();
            let entry = *srv.open_files().get(delivery.target_handle).unwrap();
            (delivery, entry)
        };
        let (del1, tgt1) = get_target_info(&srv, d1);
        let (del2, tgt2) = get_target_info(&srv, d2);

        let report = srv.cleanup_process(tgt_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 2);
        assert_eq!(report.closed_handles, 2);
        assert_eq!(report.failed_delivery_cancellations, 0);

        for h in &[h3, h4] {
            assert!(srv.open_files().get(*h).is_none());
        }
        for (del, tgt) in &[(del1, tgt1), (del2, tgt2)] {
            assert!(srv
                .delivery_table
                .records
                .iter()
                .all(|r| r.as_ref().map(|rec| rec.delivery_id) != Some(del.delivery_id)));
            assert!(srv.open_files().get(tgt.handle).is_none());
            assert!(srv
                .delegation_table
                .resolve(tgt.delegation_id.unwrap())
                .is_err());
            assert!(get_driver(&srv).state(tgt.driver_handle).is_none());
        }
    }

    #[test]
    fn test_phase4ia5_cleanup_claimed_copy_target_uses_legacy_removal() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let claimed = srv.claim_handle_delivery(tgt_pid, delivery_id).unwrap();
        let tgt_handle = claimed.handle;

        let source_entry = *srv.open_files().get(h).unwrap();
        let source_driver_state = *get_driver(&srv).state(source_entry.driver_handle).unwrap();

        let target_entry = *srv.open_files().get(tgt_handle).unwrap();
        let delegation_id = target_entry.delegation_id.unwrap();
        let _target_driver_state = *get_driver(&srv).state(target_entry.driver_handle).unwrap();

        let report = srv.cleanup_process(tgt_pid).unwrap();

        assert_eq!(report.cancelled_deliveries, 0);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert_eq!(report.revoked_delegations, 0);
        assert_eq!(report.removed_delegations, 1);
        assert_eq!(report.closed_handles, 1);

        assert!(srv.open_files().get(tgt_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(get_driver(&srv).state(target_entry.driver_handle).is_none());

        assert_eq!(*srv.open_files().get(h).unwrap(), source_entry);
        assert_eq!(
            *get_driver(&srv).state(source_entry.driver_handle).unwrap(),
            source_driver_state
        );

        let mut buf = [0u8; 1];
        assert!(srv
            .handle_read(&make_read_req(src_pid, 10, h, 0x2000, 1), &mut buf)
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_phase4ia5_cleanup_twice_after_pending_cancel_is_idempotent() {
        let (mut srv, src_pid, tgt_pid) = setup_offer_server();
        let h = open_file(
            &mut srv,
            src_pid,
            1,
            b"/data",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        offer_copy(&mut srv, src_pid, h, tgt_pid, VfsRights::READ_DATA);

        let report1 = srv.cleanup_process(src_pid).unwrap();
        assert!(report1.cancelled_deliveries >= 1);
        assert_eq!(report1.failed_delivery_cancellations, 0);

        let report2 = srv.cleanup_process(src_pid).unwrap();
        assert_eq!(report2.cancelled_deliveries, 0);
        assert_eq!(report2.failed_delivery_cancellations, 0);
        assert_eq!(report2.closed_handles, 0);
        assert_eq!(report2.revoked_delegations, 0);
        assert_eq!(report2.removed_delegations, 0);
        assert!(!report2.namespace_unbound);
        assert!(!report2.security_unbound);

        assert_eq!(
            srv.delivery_table
                .records
                .iter()
                .filter(|r| r.is_some())
                .count(),
            0
        );
        assert_eq!(
            srv.delegation_table
                .records
                .iter()
                .filter(|r| r.is_some())
                .count(),
            0
        );
    }

    fn phase4ic1_offer_move(
        srv: &mut VfsServer,
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
        rights: VfsRights,
    ) -> crate::security::HandleDeliveryId {
        srv.offer_moved_handle(source_pid, source_handle, target_pid, rights)
            .expect("move offer should succeed")
    }

    fn phase4ic1_fixture() -> (
        VfsServer,
        ProcessId,
        ProcessId,
        VfsHandle,
        crate::security::HandleDeliveryId,
    ) {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/phase4ic1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = phase4ic1_offer_move(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        (srv, source_pid, target_pid, source_handle, delivery_id)
    }

    fn phase4ic1_record(
        srv: &VfsServer,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> crate::security::HandleDeliveryRecord {
        *srv.delivery_table
            .resolve(delivery_id)
            .expect("delivery record")
    }

    fn phase4ic1_target(
        srv: &VfsServer,
        delivery_id: crate::security::HandleDeliveryId,
    ) -> VfsHandle {
        phase4ic1_record(srv, delivery_id).target_handle
    }

    fn phase4ic1_wire_offer(
        source_pid: ProcessId,
        source_handle: VfsHandle,
        target_pid: ProcessId,
    ) -> crate::ipc::OfferHandleRequest {
        crate::ipc::OfferHandleRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                10,
                source_pid,
                crate::ipc::OfferHandleRequest::payload_size(),
            ),
            source_handle,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        }
    }

    #[test]
    fn test_phase4ic1_offer_move_creates_pending_target() {
        let (srv, _, target_pid, _, delivery_id) = phase4ic1_fixture();
        let target = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap();
        assert_eq!(target.pid, target_pid);
        assert_eq!(
            target.activation_state,
            HandleActivationState::PendingDelivery
        );
        assert_eq!(target.delegation_id, None);
    }

    #[test]
    fn test_phase4ic1_offer_move_preserves_active_source() {
        let (srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let source = srv.open_files().get(source_handle).unwrap();
        assert_eq!(source.pid, source_pid);
        assert_eq!(source.activation_state, HandleActivationState::Active);
        assert_eq!(
            phase4ic1_record(&srv, delivery_id).mode,
            HandleDeliveryMode::Move
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_source_remains_readable_and_writable() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let write = srv.handle_write(
            &make_write_req(source_pid, 2, source_handle, 0x3000, 4),
            b"move",
        );
        assert!(write.header.result.is_ok());
        srv.handle_seek(&make_seek_req(
            source_pid,
            3,
            source_handle,
            0,
            SeekWhence::Set,
        ));
        let mut buf = [0; 4];
        let read = srv.handle_read(
            &make_read_req(source_pid, 4, source_handle, 0x2000, 4),
            &mut buf,
        );
        assert!(read.header.result.is_ok());
        assert_eq!(&buf, b"move");
        assert_eq!(
            phase4ic1_record(&srv, delivery_id).state,
            HandleDeliveryState::Pending
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_target_is_not_usable_before_claim() {
        let (mut srv, _, target_pid, _, delivery_id) = phase4ic1_fixture();
        let response = srv.handle_stat(&make_stat_req(
            target_pid,
            2,
            phase4ic1_target(&srv, delivery_id),
        ));
        assert_eq!(response.header.result, VfsError::BadHandle.to_result_code());
    }

    #[test]
    fn test_phase4ic1_offer_move_duplicates_driver_handle() {
        let (srv, _, _, source_handle, delivery_id) = phase4ic1_fixture();
        let source_driver = srv.open_files().get(source_handle).unwrap().driver_handle;
        let target_driver = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap()
            .driver_handle;
        assert_ne!(source_driver, target_driver);
        assert_eq!(
            srv.get_driver_and_fs(FsDriverId(10))
                .unwrap()
                .0
                .open_count(),
            2
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_snapshots_offset_flags_and_mode() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/snapshot",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        srv.handle_write(
            &make_write_req(source_pid, 2, source_handle, 0x3000, 5),
            b"abcde",
        );
        srv.handle_seek(&make_seek_req(
            source_pid,
            3,
            source_handle,
            2,
            SeekWhence::Set,
        ));
        let source_driver = srv.open_files().get(source_handle).unwrap().driver_handle;
        let source_state = *srv
            .get_driver_and_fs(FsDriverId(10))
            .unwrap()
            .0
            .state(source_driver)
            .unwrap();
        let delivery_id = phase4ic1_offer_move(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        let target_driver = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap()
            .driver_handle;
        let target_state = *srv
            .get_driver_and_fs(FsDriverId(10))
            .unwrap()
            .0
            .state(target_driver)
            .unwrap();
        assert_eq!(target_state.offset, source_state.offset);
        assert_eq!(target_state.flags, source_state.flags);
        assert_eq!(target_state.mode, source_state.mode);
    }

    #[test]
    fn test_phase4ic1_offer_move_allocates_no_delegation() {
        let (srv, _, _, _, _) = phase4ic1_fixture();
        assert_eq!(
            srv.delegation_table
                .occupancy_for_test()
                .iter()
                .filter(|b| **b)
                .count(),
            0
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_rights_are_narrowed() {
        let (srv, _, _, _, delivery_id) = phase4ic1_fixture();
        let rights = phase4ic1_record(&srv, delivery_id).granted_rights;
        assert_eq!(rights, VfsRights::READ_DATA);
        assert!(!rights.contains(VfsRights::WRITE_DATA));
    }

    #[test]
    fn test_phase4ic1_offer_move_duplicate_source_is_already_exists() {
        let (mut srv, source_pid, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        assert_eq!(
            srv.offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA),
            Err(VfsError::AlreadyExists)
        );
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_offer_move_duplicate_failure_is_non_consuming() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/duplicate-failure",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let before = *srv.open_files().get(source_handle).unwrap();
        srv.get_driver_and_fs_mut(FsDriverId(10))
            .unwrap()
            .0
            .fail_next_duplicate
            .set(true);
        assert!(srv
            .offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA)
            .is_err());
        assert_eq!(*srv.open_files().get(source_handle).unwrap(), before);
        assert_eq!(srv.delivery_table.active_count_for_test(), 0);
    }

    #[test]
    fn test_phase4ic1_offer_move_driver_duplicate_failure_rolls_back() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/duplicate-rollback",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let driver_count = srv
            .get_driver_and_fs(FsDriverId(10))
            .unwrap()
            .0
            .open_count();
        srv.get_driver_and_fs_mut(FsDriverId(10))
            .unwrap()
            .0
            .fail_next_duplicate
            .set(true);
        assert!(srv
            .offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA)
            .is_err());
        assert_eq!(
            srv.get_driver_and_fs(FsDriverId(10))
                .unwrap()
                .0
                .open_count(),
            driver_count
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_delivery_id_overflow_rolls_back() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/delivery-overflow",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        srv.delivery_table.set_next_id_for_test(u64::MAX);
        assert!(srv
            .offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA)
            .is_err());
        assert_eq!(srv.open_files().open_count(), 1);
        assert_eq!(
            srv.get_driver_and_fs(FsDriverId(10))
                .unwrap()
                .0
                .open_count(),
            1
        );
    }

    #[test]
    fn test_phase4ic1_offer_move_oft_capacity_failure_rolls_back() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/oft-capacity",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        srv.open_files_mut().fill_for_test();
        assert!(srv
            .offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA)
            .is_err());
        assert_eq!(srv.open_files().open_count(), VFS_MAX_OPEN_FILES);
    }

    #[test]
    fn test_phase4ic1_offer_move_delivery_capacity_failure_rolls_back() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/delivery-capacity",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        srv.delivery_table.fill_for_test();
        assert!(srv
            .offer_moved_handle(source_pid, source_handle, target_pid, VfsRights::READ_DATA)
            .is_err());
        assert_eq!(srv.open_files().open_count(), 1);
        assert_eq!(
            srv.get_driver_and_fs(FsDriverId(10))
                .unwrap()
                .0
                .open_count(),
            1
        );
    }

    #[test]
    fn test_phase4ic1_source_close_is_busy_while_move_pending() {
        let (mut srv, source_pid, target_pid, source_handle, _) = phase4ic1_fixture();
        let response = srv.handle_close(&make_close_req(source_pid, 2, source_handle));
        assert_eq!(response.header.result, VfsError::Busy.to_result_code());
        assert!(srv.open_files().get(source_handle).is_some());
        assert!(srv
            .delivery_table
            .has_pending_move_source(source_pid, source_handle));
        let _ = target_pid;
    }

    #[test]
    fn test_phase4ic1_source_close_busy_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let before = *srv.open_files().get(source_handle).unwrap();
        assert_eq!(
            srv.handle_close(&make_close_req(source_pid, 2, source_handle))
                .header
                .result,
            VfsError::Busy.to_result_code()
        );
        assert_eq!(*srv.open_files().get(source_handle).unwrap(), before);
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_copy_pending_does_not_make_source_close_busy() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/copy-close",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        offer_copy(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        assert!(srv
            .handle_close(&make_close_req(source_pid, 2, source_handle))
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_phase4ic1_claim_move_removes_source_and_activates_target() {
        let (mut srv, source_pid, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let target = phase4ic1_target(&srv, delivery_id);
        let info = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(info.handle, target);
        assert!(srv.open_files().get(source_handle).is_none());
        assert_eq!(
            srv.open_files().get(target).unwrap().activation_state,
            HandleActivationState::Active
        );
        let _ = source_pid;
    }

    #[test]
    fn test_phase4ic1_claim_move_closes_original_driver_handle() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let source_driver = srv.open_files().get(source_handle).unwrap().driver_handle;
        let target_driver = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap()
            .driver_handle;
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        let driver = srv.get_driver_and_fs(FsDriverId(10)).unwrap().0;
        assert!(driver.state(source_driver).is_none());
        assert!(driver.state(target_driver).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_preserves_target_snapshot_from_offer() {
        let (mut srv, _, target_pid, _, delivery_id) = phase4ic1_fixture();
        let target = phase4ic1_target(&srv, delivery_id);
        let before = *srv.open_files().get(target).unwrap();
        let info = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        let after = *srv.open_files().get(info.handle).unwrap();
        assert_eq!(before.flags, after.flags);
        assert_eq!(before.mode, after.mode);
        assert_eq!(before.granted_rights, after.granted_rights);
    }

    #[test]
    fn test_phase4ic1_claim_move_returns_exact_rights_flags_and_mode() {
        let (mut srv, _, target_pid, _, delivery_id) = phase4ic1_fixture();
        let expected = *srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap();
        let info = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(info.flags, expected.flags);
        assert_eq!(info.mode, expected.mode);
        assert_eq!(info.granted_rights, expected.granted_rights);
    }

    #[test]
    fn test_phase4ic1_claim_move_source_handle_becomes_bad_handle() {
        let (mut srv, source_pid, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(
            srv.handle_stat(&make_stat_req(source_pid, 2, source_handle))
                .header
                .result,
            VfsError::BadHandle.to_result_code()
        );
    }

    #[test]
    fn test_phase4ic1_claim_move_target_handle_is_usable() {
        let (mut srv, _, target_pid, _, delivery_id) = phase4ic1_fixture();
        let info = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        let mut buffer = [0; 1];
        assert!(srv
            .handle_read(
                &make_read_req(target_pid, 2, info.handle, 0x2000, 1),
                &mut buffer
            )
            .header
            .result
            .is_ok());
    }

    #[test]
    fn test_phase4ic1_claim_move_wrong_pid_is_non_consuming() {
        let (mut srv, _, _, source_handle, delivery_id) = phase4ic1_fixture();
        assert_eq!(
            srv.claim_handle_delivery(ProcessId::new(99), delivery_id),
            Err(VfsError::NotFound)
        );
        assert!(srv.open_files().get(source_handle).is_some());
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_source_epoch_revoked_is_non_consuming() {
        let (mut srv, source_pid, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let (context, _) = srv.resolve_security_context(source_pid).unwrap();
        srv.process_security_mut()
            .context_table_mut()
            .bump_epoch(context)
            .unwrap();
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::Revoked)
        );
        assert!(srv.open_files().get(source_handle).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_target_epoch_revoked_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let (context, _) = srv.resolve_security_context(target_pid).unwrap();
        srv.process_security_mut()
            .context_table_mut()
            .bump_epoch(context)
            .unwrap();
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::Revoked)
        );
        assert!(srv.open_files().get(source_handle).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_corrupt_source_cross_link_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        srv.delivery_table
            .resolve_mut_for_test(delivery_id)
            .source_handle = VfsHandle::new(9999);
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert!(srv.open_files().get(source_handle).is_some());
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_corrupt_target_cross_link_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        srv.delivery_table
            .resolve_mut_for_test(delivery_id)
            .target_handle = VfsHandle::new(9999);
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert!(srv.open_files().get(source_handle).is_some());
    }

    #[test]
    fn test_phase4ic1_claim_move_driver_prepare_close_failure_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let source_driver = srv.open_files().get(source_handle).unwrap().driver_handle;
        srv.get_driver_and_fs_mut(FsDriverId(10))
            .unwrap()
            .0
            .remove_for_test(source_driver);
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_cancel_move_preserves_source_exactly() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let before = *srv.open_files().get(source_handle).unwrap();
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        assert_eq!(*srv.open_files().get(source_handle).unwrap(), before);
    }

    #[test]
    fn test_phase4ic1_cancel_move_removes_pending_target_and_delivery() {
        let (mut srv, source_pid, _, _, delivery_id) = phase4ic1_fixture();
        let target = phase4ic1_target(&srv, delivery_id);
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        assert!(srv.open_files().get(target).is_none());
        assert_eq!(
            srv.delivery_table.resolve(delivery_id).unwrap().state,
            crate::security::HandleDeliveryState::Cancelled
        );
    }

    #[test]
    fn test_phase4ic1_cancel_move_closes_only_duplicate_driver_handle() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let source_driver = srv.open_files().get(source_handle).unwrap().driver_handle;
        let target_driver = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap()
            .driver_handle;
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        let driver = srv.get_driver_and_fs(FsDriverId(10)).unwrap().0;
        assert!(driver.state(source_driver).is_some());
        assert!(driver.state(target_driver).is_none());
    }

    #[test]
    fn test_phase4ic1_cancel_move_failure_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let target_driver = srv
            .open_files()
            .get(phase4ic1_target(&srv, delivery_id))
            .unwrap()
            .driver_handle;
        srv.get_driver_and_fs_mut(FsDriverId(10))
            .unwrap()
            .0
            .remove_for_test(target_driver);
        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert!(srv.open_files().get(source_handle).is_some());
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_cancel_move_corrupt_cross_link_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        srv.delivery_table
            .resolve_mut_for_test(delivery_id)
            .target_pid = ProcessId::new(99);
        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert!(srv.open_files().get(source_handle).is_some());
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic1_cleanup_source_cancels_move_then_closes_source() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let report = srv.cleanup_process(source_pid).unwrap();
        assert_eq!(report.cancelled_deliveries, 1);
        assert_eq!(report.failed_delivery_cancellations, 0);
        assert!(srv.open_files().get(source_handle).is_none());
        assert!(srv.delivery_table.resolve(delivery_id).is_none());
    }

    #[test]
    fn test_phase4ic1_cleanup_target_cancels_move_and_preserves_source() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let report = srv.cleanup_process(target_pid).unwrap();
        assert_eq!(report.cancelled_deliveries, 1);
        assert!(srv.open_files().get(source_handle).is_some());
        assert_eq!(
            srv.delivery_table.resolve(delivery_id).unwrap().state,
            crate::security::HandleDeliveryState::Cancelled
        );
    }

    #[test]
    fn test_phase4ic1_remove_context_is_busy_while_move_pending() {
        let (mut srv, source_pid, _, _, _) = phase4ic1_fixture();
        let (context, _) = srv.resolve_security_context(source_pid).unwrap();
        assert_eq!(srv.remove_security_context(context), Err(VfsError::Busy));
    }

    #[test]
    fn test_phase4ic1_wire_handler_dispatches_move() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/wire-move",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let response =
            srv.handle_offer_handle(&phase4ic1_wire_offer(source_pid, source_handle, target_pid));
        assert!(response.header.result.is_ok());
        let record = phase4ic1_record(
            &srv,
            crate::security::HandleDeliveryId::new(response.delivery_id),
        );
        assert_eq!(record.mode, HandleDeliveryMode::Move);
    }

    #[allow(clippy::too_many_arguments)]
    fn phase4ic1r1_assert_pending_failure_unchanged(
        srv: &VfsServer,
        delivery_id: crate::security::HandleDeliveryId,
        delivery_before: crate::security::HandleDeliveryRecord,
        source_handle: VfsHandle,
        source_before: OpenFileEntry,
        source_state_before: DriverHandleState,
        target_handle: VfsHandle,
        target_before: OpenFileEntry,
        target_driver_handle: DriverHandle,
        target_state_after: Option<DriverHandleState>,
    ) {
        assert_eq!(
            srv.delivery_table.resolve(delivery_id),
            Some(&delivery_before)
        );
        assert_eq!(
            srv.open_files().get(target_handle),
            Some(&target_before),
            "failed MOVE operation must preserve the pending target entry",
        );
        assert_eq!(
            srv.open_files().get(source_handle),
            Some(&source_before),
            "failed MOVE operation must preserve the source OFT entry",
        );
        assert_eq!(
            srv.get_driver_and_fs(source_before.driver_id)
                .unwrap()
                .0
                .state(source_before.driver_handle),
            Some(&source_state_before),
        );
        assert_eq!(
            srv.get_driver_and_fs(target_before.driver_id)
                .unwrap()
                .0
                .state(target_driver_handle),
            target_state_after.as_ref(),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_missing_target_driver_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();
        srv.get_driver_and_fs_mut(target_before.driver_id)
            .unwrap()
            .0
            .remove_for_test(target_before.driver_handle);

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_before.driver_handle,
            None,
        );
        assert_eq!(target_state_before.handle, target_before.driver_handle);
    }

    #[test]
    fn test_phase4ic1r1_claim_move_corrupt_target_driver_flags_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_driver = target_before.driver_handle;
        srv.get_driver_and_fs_mut(target_before.driver_id)
            .unwrap()
            .0
            .state_mut_for_test(target_driver)
            .flags = OpenFlags::RDONLY;
        let target_state_after = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_driver)
            .unwrap();

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_driver,
            Some(target_state_after),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_corrupt_target_driver_mode_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_driver = target_before.driver_handle;
        srv.get_driver_and_fs_mut(target_before.driver_id)
            .unwrap()
            .0
            .state_mut_for_test(target_driver)
            .mode = FileMode::new_regular(0o600);
        let target_state_after = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_driver)
            .unwrap();

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_driver,
            Some(target_state_after),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_corrupt_target_driver_rights_is_non_consuming() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_driver = target_before.driver_handle;
        srv.get_driver_and_fs_mut(target_before.driver_id)
            .unwrap()
            .0
            .state_mut_for_test(target_driver)
            .granted_rights = VfsRights::ALL;
        let target_state_after = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_driver)
            .unwrap();

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_driver,
            Some(target_state_after),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_target_driver_failure_preserves_source_and_delivery() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        srv.get_driver_and_fs_mut(target_before.driver_id)
            .unwrap()
            .0
            .remove_for_test(target_before.driver_handle);

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert_eq!(
            srv.delivery_table.resolve(delivery_id),
            Some(&delivery_before)
        );
        assert_eq!(srv.open_files().get(source_handle), Some(&source_before));
        assert_eq!(srv.open_files().get(target_handle), Some(&target_before));
        assert_eq!(
            srv.get_driver_and_fs(source_before.driver_id)
                .unwrap()
                .0
                .state(source_before.driver_handle),
            Some(&source_state_before),
        );
        assert!(srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .is_none());
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_missing_source_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();
        srv.open_files_mut().remove_for_test(source_handle);

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert_eq!(srv.open_files().get(source_handle), None);
        assert_eq!(
            srv.delivery_table.resolve(delivery_id),
            Some(&delivery_before)
        );
        assert_eq!(srv.open_files().get(target_handle), Some(&target_before));
        assert_eq!(
            srv.get_driver_and_fs(target_before.driver_id)
                .unwrap()
                .0
                .state(target_before.driver_handle),
            Some(&target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_source_pid_cross_link_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source = srv.open_files_mut().get_mut(source_handle).unwrap();
        source.pid = ProcessId::new(99);
        let source_before = *source;
        let source_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_before.driver_handle,
            Some(target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_source_context_cross_link_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source = srv.open_files_mut().get_mut(source_handle).unwrap();
        source.security_context_id = SecurityContextId::new(9999);
        let source_before = *source;
        let source_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_before.driver_handle,
            Some(target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_source_driver_mismatch_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let target_before = *srv.open_files().get(target_handle).unwrap();
        let source = srv.open_files_mut().get_mut(source_handle).unwrap();
        source.driver_id = FsDriverId(11);
        let source_before = *source;
        let source_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert_eq!(
            srv.delivery_table.resolve(delivery_id),
            Some(&delivery_before)
        );
        assert_eq!(srv.open_files().get(source_handle), Some(&source_before));
        assert_eq!(srv.open_files().get(target_handle), Some(&target_before));
        assert_eq!(
            srv.get_driver_and_fs(target_before.driver_id)
                .unwrap()
                .0
                .state(source_before.driver_handle),
            Some(&source_state_before),
        );
        assert_eq!(
            srv.get_driver_and_fs(target_before.driver_id)
                .unwrap()
                .0
                .state(target_before.driver_handle),
            Some(&target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_source_target_driver_alias_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target = srv.open_files_mut().get_mut(target_handle).unwrap();
        target.driver_handle = source_before.driver_handle;
        let target_before = *target;
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        assert_eq!(
            srv.delivery_table.resolve(delivery_id),
            Some(&delivery_before)
        );
        assert_eq!(srv.open_files().get(source_handle), Some(&source_before));
        assert_eq!(srv.open_files().get(target_handle), Some(&target_before));
        assert_eq!(
            srv.get_driver_and_fs(source_before.driver_id)
                .unwrap()
                .0
                .state(source_before.driver_handle),
            Some(&source_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_copy_shaped_target_is_internal_error() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target = srv.open_files_mut().get_mut(target_handle).unwrap();
        target.delegation_id = Some(DelegationId::new(9999));
        let target_before = *target;
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.cancel_handle_delivery(source_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_before.driver_handle,
            Some(target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_copy_shaped_target_is_internal_error() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let delivery_before = phase4ic1_record(&srv, delivery_id);
        let target_handle = delivery_before.target_handle;
        let source_before = *srv.open_files().get(source_handle).unwrap();
        let target = srv.open_files_mut().get_mut(target_handle).unwrap();
        target.delegation_id = Some(DelegationId::new(9999));
        let target_before = *target;
        let source_state_before = *srv
            .get_driver_and_fs(source_before.driver_id)
            .unwrap()
            .0
            .state(source_before.driver_handle)
            .unwrap();
        let target_state_before = *srv
            .get_driver_and_fs(target_before.driver_id)
            .unwrap()
            .0
            .state(target_before.driver_handle)
            .unwrap();

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic1r1_assert_pending_failure_unchanged(
            &srv,
            delivery_id,
            delivery_before,
            source_handle,
            source_before,
            source_state_before,
            target_handle,
            target_before,
            target_before.driver_handle,
            Some(target_state_before),
        );
    }

    #[test]
    fn test_phase4ic1r1_claim_move_valid_target_driver_still_succeeds() {
        let (mut srv, _, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        let target_handle = phase4ic1_target(&srv, delivery_id);
        let claimed = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(claimed.handle, target_handle);
        assert!(srv.open_files().get(source_handle).is_none());
        assert_eq!(
            srv.open_files()
                .get(target_handle)
                .unwrap()
                .activation_state,
            HandleActivationState::Active
        );
        assert_eq!(
            srv.delivery_table.resolve(delivery_id).unwrap().state,
            crate::security::HandleDeliveryState::Claimed
        );
    }

    #[test]
    fn test_phase4ic1r1_cancel_move_valid_source_cross_link_still_succeeds() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let target_handle = phase4ic1_target(&srv, delivery_id);
        let source_before = *srv.open_files().get(source_handle).unwrap();
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        assert_eq!(srv.open_files().get(source_handle), Some(&source_before));
        assert!(srv.open_files().get(target_handle).is_none());
        assert_eq!(
            srv.delivery_table.resolve(delivery_id).unwrap().state,
            crate::security::HandleDeliveryState::Cancelled
        );
    }

    #[test]
    fn test_phase4ic1_copy_offer_still_allocates_delegation() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/copy-offer",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        let target = phase4ic1_target(&srv, delivery_id);
        assert!(srv
            .open_files()
            .get(target)
            .unwrap()
            .delegation_id
            .is_some());
    }

    #[test]
    fn test_phase4ic1_copy_claim_still_preserves_source() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/copy-claim",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let before = *srv.open_files().get(source_handle).unwrap();
        let delivery_id = offer_copy(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(*srv.open_files().get(source_handle).unwrap(), before);
    }

    #[test]
    fn test_phase4ic1_copy_cancel_still_preserves_source() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/copy-cancel",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let before = *srv.open_files().get(source_handle).unwrap();
        let delivery_id = offer_copy(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA,
        );
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        assert_eq!(*srv.open_files().get(source_handle).unwrap(), before);
    }

    #[test]
    fn test_phase4ic2_observe_pending_move_is_read_only() {
        let (srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let source_before = *srv.open_files().get(source_handle).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, source_handle),
            Ok(HandleMoveObservation::Pending)
        );
        assert_eq!(srv.open_files().get(source_handle), Some(&source_before));
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic2_observe_wire_handler_returns_exact_pending_identity() {
        let (srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let req = crate::ipc::ObserveHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                8,
                source_pid,
                crate::ipc::ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: delivery_id.to_raw(),
            source_handle: source_handle.raw(),
        };
        let rsp = srv.handle_observe_handle_move(&req);
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.delivery_id, delivery_id.to_raw());
        assert_eq!(rsp.source_handle, source_handle.raw());
        assert_eq!(rsp.status, crate::ipc::VFS_HANDLE_MOVE_STATUS_PENDING);
    }

    #[test]
    fn test_phase4ic2_observe_after_claim_reports_claimed_without_tombstone() {
        let (mut srv, source_pid, target_pid, source_handle, delivery_id) = phase4ic1_fixture();
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, source_handle),
            Ok(HandleMoveObservation::Claimed)
        );
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, source_handle),
            Ok(HandleMoveObservation::Claimed)
        );
    }

    #[test]
    fn test_phase4ic2_observe_after_cancel_reports_cancelled_without_tombstone() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, delivery_id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, source_handle),
            Ok(HandleMoveObservation::Cancelled)
        );
    }

    #[test]
    fn test_phase4ic2_observe_rejects_wrong_source_pid() {
        let (srv, _, _, source_handle, delivery_id) = phase4ic1_fixture();
        assert_eq!(
            srv.observe_moved_handle(ProcessId::new(99), delivery_id, source_handle),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2_observe_rejects_mismatched_source_handle() {
        let (srv, source_pid, _, _, delivery_id) = phase4ic1_fixture();
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, VfsHandle::new(u64::MAX)),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2_observe_rejects_unissued_delivery_id() {
        let (srv, source_pid, _, source_handle, _) = phase4ic1_fixture();
        assert_eq!(
            srv.observe_moved_handle(
                source_pid,
                crate::security::HandleDeliveryId::new(999),
                source_handle,
            ),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2_observe_corrupt_pending_cross_link_is_non_consuming() {
        let (mut srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let before = phase4ic1_record(&srv, delivery_id);
        srv.open_files_mut()
            .get_mut(source_handle)
            .unwrap()
            .driver_id = FsDriverId(99);
        assert_eq!(
            srv.observe_moved_handle(source_pid, delivery_id, source_handle),
            Err(VfsError::InternalError)
        );
        assert_eq!(srv.delivery_table.resolve(delivery_id), Some(&before));
    }

    #[test]
    fn test_phase4ic2_observe_handler_rejects_invalid_request_without_mutation() {
        let (srv, source_pid, _, source_handle, delivery_id) = phase4ic1_fixture();
        let req = crate::ipc::ObserveHandleMoveRequest {
            header: crate::ipc::VfsMessageHeader::new(
                crate::ipc::VfsOpcode::ObserveHandleMove,
                1,
                source_pid,
                0,
            ),
            delivery_id: delivery_id.to_raw(),
            source_handle: source_handle.raw(),
        };
        let rsp = srv.handle_observe_handle_move(&req);
        assert_eq!(
            rsp.header.result,
            VfsError::InvalidMessageSize.to_result_code()
        );
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
    }

    #[test]
    fn test_phase4ic2r1_observe_terminal_rejects_copy_delivery_id() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            source_pid,
            1,
            b"/copy-r1",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let id = offer_copy(
            &mut srv,
            source_pid,
            source,
            target_pid,
            VfsRights::READ_DATA,
        );
        assert_eq!(
            srv.observe_moved_handle(source_pid, id, source),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2r1_observe_claimed_rejects_wrong_source_pid() {
        let (mut srv, source_pid, target_pid, source, id) = phase4ic1_fixture();
        srv.claim_handle_delivery(target_pid, id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(ProcessId::new(99), id, source),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            srv.observe_moved_handle(source_pid, id, source),
            Ok(HandleMoveObservation::Claimed)
        );
    }

    #[test]
    fn test_phase4ic2r1_observe_claimed_rejects_wrong_source_handle() {
        let (mut srv, source_pid, target_pid, _, id) = phase4ic1_fixture();
        srv.claim_handle_delivery(target_pid, id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, id, VfsHandle::new(999)),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2r1_observe_cancelled_rejects_wrong_source_pid() {
        let (mut srv, source_pid, _, source, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(ProcessId::new(99), id, source),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2r1_observe_cancelled_rejects_wrong_source_handle() {
        let (mut srv, source_pid, _, _, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, id, VfsHandle::new(999)),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2r1_claim_keeps_exact_terminal_receipt() {
        let (mut srv, _, target_pid, _, id) = phase4ic1_fixture();
        srv.claim_handle_delivery(target_pid, id).unwrap();
        assert_eq!(
            srv.delivery_table.resolve(id).unwrap().state,
            HandleDeliveryState::Claimed
        );
    }

    #[test]
    fn test_phase4ic2r1_cancel_keeps_exact_terminal_receipt() {
        let (mut srv, source_pid, _, _, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        assert_eq!(
            srv.delivery_table.resolve(id).unwrap().state,
            HandleDeliveryState::Cancelled
        );
    }

    #[test]
    fn test_phase4ic2r1_ack_removes_exact_terminal_receipt() {
        let (mut srv, source_pid, _, source, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        srv.acknowledge_moved_handle(
            source_pid,
            id,
            source,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED,
        )
        .unwrap();
        assert!(srv.delivery_table.resolve(id).is_none());
    }

    #[test]
    fn test_phase4ic2r1_ack_wrong_identity_is_non_consuming() {
        let (mut srv, source_pid, _, source, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        assert_eq!(
            srv.acknowledge_moved_handle(
                ProcessId::new(99),
                id,
                source,
                crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
            ),
            Err(VfsError::NotFound)
        );
        assert!(srv.delivery_table.resolve(id).is_some());
    }

    #[test]
    fn test_phase4ic2r1_ack_pending_is_busy() {
        let (mut srv, source_pid, _, source, id) = phase4ic1_fixture();
        assert_eq!(
            srv.acknowledge_moved_handle(
                source_pid,
                id,
                source,
                crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED
            ),
            Err(VfsError::Busy)
        );
    }

    #[test]
    fn test_phase4ic2r1_ack_retry_after_lost_response_is_idempotent() {
        let (mut srv, source_pid, _, source, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        srv.acknowledge_moved_handle(
            source_pid,
            id,
            source,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED,
        )
        .unwrap();
        assert_eq!(
            srv.acknowledge_moved_handle(
                source_pid,
                id,
                source,
                crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED
            ),
            Ok(())
        );
    }

    #[test]
    fn test_phase4ic2r1_source_cleanup_reclaims_terminal_receipts() {
        let (mut srv, source_pid, _, _, id) = phase4ic1_fixture();
        srv.cancel_handle_delivery(source_pid, id).unwrap();
        srv.cleanup_process(source_pid).unwrap();
        assert!(srv.delivery_table.resolve(id).is_none());
    }

    #[test]
    fn test_phase4ic2r1_cross_wired_terminal_delivery_and_source_are_rejected() {
        let (mut srv, source_pid, _, source, first) = phase4ic1_fixture();
        let second =
            srv.offer_moved_handle(source_pid, source, ProcessId::new(2), VfsRights::READ_DATA);
        assert_eq!(second, Err(VfsError::AlreadyExists));
        assert_eq!(
            srv.observe_moved_handle(source_pid, first, VfsHandle::new(999)),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic2r1_terminal_receipt_survives_target_close() {
        let (mut srv, source_pid, target_pid, source, id) = phase4ic1_fixture();
        let claimed = srv.claim_handle_delivery(target_pid, id).unwrap();
        let _ = srv.open_files.close(claimed.handle).unwrap();
        assert_eq!(
            srv.observe_moved_handle(source_pid, id, source),
            Ok(HandleMoveObservation::Claimed)
        );
    }

    #[test]
    fn test_phase4ic3_copy_claim_ack_wire_removes_exact_receipt() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            source_pid,
            1,
            b"/stage7f-copy",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery = offer_copy(
            &mut srv,
            source_pid,
            source,
            target_pid,
            VfsRights::READ_DATA,
        );
        let claimed = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        let request = crate::ipc::AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                crate::ipc::VfsOpcode::AcknowledgeHandleClaim,
                2,
                target_pid,
                crate::ipc::AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: delivery.to_raw(),
            target_handle: claimed.handle.raw(),
        };
        let response = srv.handle_acknowledge_handle_claim(&request);
        assert!(response.header.result.is_ok());
        assert!(srv.delivery_table.resolve(delivery).is_none());
    }

    #[test]
    fn test_phase4ic3_copy_claim_replay_returns_same_metadata_without_mutation() {
        let (mut srv, _, target_pid, _, delivery) = phase4ic1_fixture();
        let first = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        let next_handle = srv.open_files.next_handle;
        let next_delivery = srv.delivery_table.next_id;
        let replay = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        assert_eq!(replay, first);
        assert_eq!(srv.open_files.next_handle, next_handle);
        assert_eq!(srv.delivery_table.next_id, next_delivery);
        assert_eq!(
            srv.delivery_table.resolve(delivery).unwrap().state,
            HandleDeliveryState::Claimed
        );
    }

    #[test]
    fn test_phase4ic3_claim_replay_wrong_target_is_not_found() {
        let (mut srv, _, target_pid, _, delivery) = phase4ic1_fixture();
        let _ = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        assert_eq!(
            srv.claim_handle_delivery(ProcessId::new(99), delivery),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_phase4ic3_claim_replay_missing_target_is_internal_error() {
        let (mut srv, _, target_pid, _, delivery) = phase4ic1_fixture();
        let claimed = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        srv.open_files_mut().remove_for_test(claimed.handle);
        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery),
            Err(VfsError::InternalError)
        );
    }

    #[test]
    fn test_phase4ic3_move_target_ack_before_source_retains_receipt() {
        let (mut srv, source_pid, target_pid, source, delivery) = phase4ic1_fixture();
        let claimed = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        srv.acknowledge_handle_claim(target_pid, delivery, claimed.handle)
            .unwrap();
        assert!(srv.delivery_table.resolve(delivery).is_some());
        srv.acknowledge_moved_handle(
            source_pid,
            delivery,
            source,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
        )
        .unwrap();
        assert!(srv.delivery_table.resolve(delivery).is_none());
    }

    #[test]
    fn test_phase4ic3_move_source_ack_before_target_retains_receipt() {
        let (mut srv, source_pid, target_pid, source, delivery) = phase4ic1_fixture();
        let claimed = srv.claim_handle_delivery(target_pid, delivery).unwrap();
        srv.acknowledge_moved_handle(
            source_pid,
            delivery,
            source,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
        )
        .unwrap();
        assert!(srv.delivery_table.resolve(delivery).is_some());
        srv.acknowledge_handle_claim(target_pid, delivery, claimed.handle)
            .unwrap();
        assert!(srv.delivery_table.resolve(delivery).is_none());
    }

    #[test]
    fn test_phase4ic3_cancelled_move_target_ack_is_rejected_until_source_ack() {
        let (mut srv, source_pid, target_pid, source, delivery) = phase4ic1_fixture();
        let target_handle = phase4ic1_target(&srv, delivery);
        srv.cancel_handle_delivery(source_pid, delivery).unwrap();
        assert_eq!(
            srv.acknowledge_handle_claim(target_pid, delivery, target_handle),
            Err(VfsError::NotFound)
        );
        assert!(srv.delivery_table.resolve(delivery).is_some());
        srv.acknowledge_moved_handle(
            source_pid,
            delivery,
            source,
            crate::ipc::VFS_HANDLE_MOVE_STATUS_CANCELLED,
        )
        .unwrap();
        assert!(srv.delivery_table.resolve(delivery).is_none());
    }

    #[test]
    fn test_phase4ic3_copy_offer_replay_uses_source_and_request_identity() {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source = open_file(
            &mut srv,
            source_pid,
            1,
            b"/stage7f-replay",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let request = crate::ipc::OfferHandleRequest {
            header: VfsMessageHeader::new(
                crate::ipc::VfsOpcode::OfferHandle,
                41,
                source_pid,
                crate::ipc::OfferHandleRequest::payload_size(),
            ),
            source_handle: source,
            target_pid,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        let first = srv.handle_offer_handle(&request);
        let replay = srv.handle_offer_handle(&request);
        assert_eq!(first.delivery_id, replay.delivery_id);
        assert_eq!(
            srv.delivery_table
                .occupancy_for_test()
                .iter()
                .filter(|&&v| v)
                .count(),
            1
        );
        let mut mismatch = request;
        mismatch.source_handle = VfsHandle::new(999);
        let mismatch_response = srv.handle_offer_handle(&mismatch);
        assert_eq!(
            mismatch_response.header.result,
            VfsError::InternalError.to_result_code()
        );
    }

    fn phase4ic3r1_copy_claim_fixture() -> (
        VfsServer,
        ProcessId,
        ProcessId,
        VfsHandle,
        crate::security::HandleDeliveryId,
        VfsHandle,
        crate::security::DelegationId,
    ) {
        let (mut srv, source_pid, target_pid) = setup_offer_server();
        let source_handle = open_file(
            &mut srv,
            source_pid,
            1,
            b"/stage7f-r1-revoked",
            OpenFlags::RDWR | OpenFlags::CREATE,
        );
        let delivery_id = offer_copy(
            &mut srv,
            source_pid,
            source_handle,
            target_pid,
            VfsRights::READ_DATA | VfsRights::WRITE_DATA,
        );
        let claimed = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        let delegation_id = srv
            .open_files()
            .get(claimed.handle)
            .unwrap()
            .delegation_id
            .unwrap();
        (
            srv,
            source_pid,
            target_pid,
            source_handle,
            delivery_id,
            claimed.handle,
            delegation_id,
        )
    }

    fn phase4ic3r1_copy_snapshot(
        srv: &VfsServer,
        delivery_id: crate::security::HandleDeliveryId,
        target_handle: VfsHandle,
    ) -> (
        crate::security::HandleDeliveryId,
        VfsHandle,
        usize,
        usize,
        usize,
        usize,
        u64,
        u64,
        u64,
    ) {
        (
            srv.delivery_table.resolve(delivery_id).unwrap().delivery_id,
            srv.open_files().get(target_handle).unwrap().handle,
            get_driver(srv).open_count(),
            srv.open_files()
                .occupancy_for_test()
                .iter()
                .filter(|&&occupied| occupied)
                .count(),
            srv.delegation_table
                .records
                .iter()
                .filter(|record| record.is_some())
                .count(),
            srv.delivery_table.active_count_for_test(),
            srv.delivery_table.next_id,
            srv.open_files.next_handle,
            get_driver(srv).next_handle,
        )
    }

    #[test]
    fn test_phase4ic3r1_copy_claim_replay_accepts_revoked_delegation() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        srv.revoke_delegation(source_pid, delegation_id).unwrap();

        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        assert_eq!(replay.delivery_id, delivery_id);
        assert_eq!(replay.handle, target_handle);
        assert_eq!(
            srv.delegation_table.resolve(delegation_id).unwrap().state,
            DelegationState::Revoked
        );
    }

    #[test]
    fn test_phase4ic3r1_copy_claim_replay_revoked_returns_same_handle() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        srv.revoke_delegation(source_pid, delegation_id).unwrap();

        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        assert_eq!(replay.handle, target_handle);
        assert_eq!(replay.delivery_id, delivery_id);
    }

    #[test]
    fn test_phase4ic3r1_copy_claim_replay_revoked_allocates_no_resources() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        srv.revoke_delegation(source_pid, delegation_id).unwrap();
        let before = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);

        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        let after = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);

        assert_eq!(replay.handle, target_handle);
        assert_eq!(after, before);
    }

    #[test]
    fn test_phase4ic3r1_copy_claim_replay_revoked_preserves_receipt_until_ack() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        srv.revoke_delegation(source_pid, delegation_id).unwrap();
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        let receipt = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(receipt.target_handle, target_handle);
        assert!(receipt.source_terminal_acknowledged);
        assert!(!receipt.target_claim_acknowledged);
    }

    #[test]
    fn test_phase4ic3r1_copy_claim_replay_revoked_target_ack_removes_receipt() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        srv.revoke_delegation(source_pid, delegation_id).unwrap();
        srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        srv.acknowledge_handle_claim(target_pid, delivery_id, target_handle)
            .unwrap();

        assert!(srv.delivery_table.resolve(delivery_id).is_none());
        assert_eq!(
            srv.delegation_table.resolve(delegation_id).unwrap().state,
            DelegationState::Revoked
        );
    }

    #[test]
    fn test_phase4ic3r1_source_cleanup_preserves_copy_claim_for_target_replay() {
        let (
            mut srv,
            source_pid,
            target_pid,
            source_handle,
            delivery_id,
            target_handle,
            _delegation_id,
        ) = phase4ic3r1_copy_fixture_for_cleanup();
        let report = srv.cleanup_process(source_pid).unwrap();

        assert_eq!(report.closed_handles, 1);
        assert!(srv.open_files().get(source_handle).is_none());
        assert!(srv.open_files().get(target_handle).is_some());
        assert!(srv.delivery_table.resolve(delivery_id).is_some());
        assert!(srv.claim_handle_delivery(target_pid, delivery_id).is_ok());
    }

    #[test]
    fn test_phase4ic3r1_source_cleanup_revokes_but_does_not_remove_delegation() {
        let (
            mut srv,
            source_pid,
            _target_pid,
            _source_handle,
            delivery_id,
            _target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_fixture_for_cleanup();
        srv.cleanup_process(source_pid).unwrap();

        assert!(srv.delivery_table.resolve(delivery_id).is_some());
        assert_eq!(
            srv.delegation_table.resolve(delegation_id).unwrap().state,
            DelegationState::Revoked
        );
    }

    fn phase4ic3r1_copy_fixture_for_cleanup() -> (
        VfsServer,
        ProcessId,
        ProcessId,
        VfsHandle,
        crate::security::HandleDeliveryId,
        VfsHandle,
        crate::security::DelegationId,
    ) {
        phase4ic3r1_copy_claim_fixture()
    }

    #[test]
    fn test_phase4ic3r1_target_replays_copy_claim_after_source_cleanup() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            _delegation_id,
        ) = phase4ic3r1_copy_fixture_for_cleanup();
        let first = srv.delivery_table.resolve(delivery_id).unwrap().state;
        assert_eq!(first, HandleDeliveryState::Claimed);
        srv.cleanup_process(source_pid).unwrap();

        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        assert_eq!(replay.handle, target_handle);
        assert_eq!(replay.delivery_id, delivery_id);
    }

    #[test]
    fn test_phase4ic3r1_recovered_copy_fd_is_revoked_for_io() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            _delegation_id,
        ) = phase4ic3r1_copy_fixture_for_cleanup();
        srv.cleanup_process(source_pid).unwrap();
        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        srv.acknowledge_handle_claim(target_pid, delivery_id, replay.handle)
            .unwrap();

        let mut buffer = [0u8; 8];
        assert_eq!(
            srv.handle_read(
                &make_read_req(target_pid, 10, target_handle, 0x2000, 8),
                &mut buffer
            )
            .header
            .result,
            VfsError::Revoked.to_result_code()
        );
        assert_eq!(
            srv.handle_write(
                &make_write_req(target_pid, 11, target_handle, 0x3000, 4),
                b"data"
            )
            .header
            .result,
            VfsError::Revoked.to_result_code()
        );
        assert_eq!(
            srv.handle_stat(&make_stat_req(target_pid, 12, target_handle))
                .header
                .result,
            VfsError::Revoked.to_result_code()
        );
    }

    #[test]
    fn test_phase4ic3r1_recovered_revoked_copy_fd_can_close() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_fixture_for_cleanup();
        srv.cleanup_process(source_pid).unwrap();
        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();
        srv.acknowledge_handle_claim(target_pid, delivery_id, replay.handle)
            .unwrap();
        let target_driver_handle = srv.open_files().get(target_handle).unwrap().driver_handle;

        let close = srv.handle_close(&make_close_req(target_pid, 13, target_handle));

        assert!(close.header.result.is_ok());
        assert!(srv.delivery_table.resolve(delivery_id).is_none());
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
        assert!(!is_driver_handle_open(&srv, target_driver_handle));
    }

    #[test]
    fn test_phase4ic3r1_target_cleanup_reclaims_unacked_copy_claim() {
        let (
            mut srv,
            _source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        let report = srv.cleanup_process(target_pid).unwrap();

        assert_eq!(report.closed_handles, 1);
        assert_eq!(report.removed_delegations, 1);
        assert!(srv.delivery_table.resolve(delivery_id).is_none());
        assert!(srv.open_files().get(target_handle).is_none());
        assert!(srv.delegation_table.resolve(delegation_id).is_err());
    }

    fn phase4ic3r1a_assert_non_consuming_replay_failure(
        srv: &VfsServer,
        delivery_id: crate::security::HandleDeliveryId,
        target_handle: VfsHandle,
        before_snapshot: (
            crate::security::HandleDeliveryId,
            VfsHandle,
            usize,
            usize,
            usize,
            usize,
            u64,
            u64,
            u64,
        ),
        before_entry: OpenFileEntry,
        before_receipt: crate::security::HandleDeliveryRecord,
    ) {
        assert_eq!(
            phase4ic3r1_copy_snapshot(srv, delivery_id, target_handle),
            before_snapshot
        );
        assert_eq!(*srv.open_files().get(target_handle).unwrap(), before_entry);
        assert_eq!(
            *srv.delivery_table.resolve(delivery_id).unwrap(),
            before_receipt
        );
        let receipt = srv.delivery_table.resolve(delivery_id).unwrap();
        assert_eq!(receipt.state, HandleDeliveryState::Claimed);
        assert!(!receipt.target_claim_acknowledged);
    }

    #[test]
    fn test_phase4ic3r1a_copy_claim_replay_rejects_wrong_source_context() {
        let (
            mut srv,
            _source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        let before_snapshot = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);
        let before_entry = *srv.open_files().get(target_handle).unwrap();
        let before_receipt = *srv.delivery_table.resolve(delivery_id).unwrap();
        srv.delegation_table_mut()
            .resolve_mut(delegation_id)
            .unwrap()
            .source_context_id = SecurityContextId::new(999);

        let result = srv.claim_handle_delivery(target_pid, delivery_id);

        assert_eq!(result, Err(VfsError::InternalError));
        phase4ic3r1a_assert_non_consuming_replay_failure(
            &srv,
            delivery_id,
            target_handle,
            before_snapshot,
            before_entry,
            before_receipt,
        );
    }

    #[test]
    fn test_phase4ic3r1a_copy_claim_replay_rejects_wrong_source_epoch() {
        let (
            mut srv,
            _source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        let before_snapshot = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);
        let before_entry = *srv.open_files().get(target_handle).unwrap();
        let before_receipt = *srv.delivery_table.resolve(delivery_id).unwrap();
        let before_epoch = srv
            .delegation_table()
            .resolve(delegation_id)
            .unwrap()
            .source_context_epoch;
        srv.delegation_table_mut()
            .resolve_mut(delegation_id)
            .unwrap()
            .source_context_epoch = SecurityEpoch::new(before_epoch.to_raw() + 1);

        let result = srv.claim_handle_delivery(target_pid, delivery_id);

        assert_eq!(result, Err(VfsError::InternalError));
        phase4ic3r1a_assert_non_consuming_replay_failure(
            &srv,
            delivery_id,
            target_handle,
            before_snapshot,
            before_entry,
            before_receipt,
        );
    }

    #[test]
    fn test_phase4ic3r1a_copy_claim_replay_context_failure_is_non_consuming() {
        let (
            mut srv,
            _source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        let before_snapshot = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);
        let before_entry = *srv.open_files().get(target_handle).unwrap();
        let before_receipt = *srv.delivery_table.resolve(delivery_id).unwrap();
        srv.delegation_table_mut()
            .resolve_mut(delegation_id)
            .unwrap()
            .source_context_id = SecurityContextId::new(998);

        assert_eq!(
            srv.claim_handle_delivery(target_pid, delivery_id),
            Err(VfsError::InternalError)
        );
        phase4ic3r1a_assert_non_consuming_replay_failure(
            &srv,
            delivery_id,
            target_handle,
            before_snapshot,
            before_entry,
            before_receipt,
        );
    }

    #[test]
    fn test_phase4ic3r1a_revoked_copy_replay_with_exact_context_still_succeeds() {
        let (
            mut srv,
            source_pid,
            target_pid,
            _source_handle,
            delivery_id,
            target_handle,
            delegation_id,
        ) = phase4ic3r1_copy_claim_fixture();
        let before_snapshot = phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle);
        srv.revoke_delegation(source_pid, delegation_id).unwrap();
        let delivery = *srv.delivery_table.resolve(delivery_id).unwrap();
        let delegation = *srv.delegation_table.resolve(delegation_id).unwrap();
        assert_eq!(delegation.state, DelegationState::Revoked);
        assert_eq!(delegation.source_context_id, delivery.source_context_id);
        assert_eq!(delegation.source_context_epoch, delivery.source_epoch);

        let replay = srv.claim_handle_delivery(target_pid, delivery_id).unwrap();

        assert_eq!(replay.delivery_id, delivery_id);
        assert_eq!(replay.handle, target_handle);
        assert_eq!(
            phase4ic3r1_copy_snapshot(&srv, delivery_id, target_handle),
            before_snapshot
        );
    }

    // -- Wave-28 block flush rollback pin (client level) ----------------
    //
    // Full chain: VfsClient over InProcessVfsTransport over VfsServer
    // over a block-backed MockFsDriver (six seeded D1 files).
    // Contract under test: a mutating driver op whose flush refuses
    // typed Unsupported must leave the filesystem view equal to the
    // sector (driver) view. The refused seventh create must not
    // appear in readdir through pre-opened handles, must not poison
    // later opens, and must not let a later collateral flush persist
    // refused bytes. Written failing-pin-first against the
    // mutation-stays rule; production rollback follows in the driver
    // ops below.

    fn wave28_d1_image_six() -> D1SectorImage {
        // Independent fixture: literal D1 layout (512-byte sectors,
        // magic plus entry count in sector 0, 80-byte entries at
        // offset 16, name 64 bytes then LBA then length).
        let names: [&[u8]; 6] = [b"f0", b"f1", b"f2", b"f3", b"f4", b"f5"];
        let bodies: [&[u8]; 6] = [
            b"body-0", b"body-1", b"body-2", b"body-3", b"body-4", b"body-5",
        ];
        let mut sectors: D1SectorImage = std::vec![[0u8; 512]; 7];
        sectors[0][0..8].copy_from_slice(b"VRD1FS\0\0");
        sectors[0][8..12].copy_from_slice(&6u32.to_le_bytes());
        for index in 0..6 {
            let base = 16 + index * 80;
            sectors[0][base..base + names[index].len()].copy_from_slice(names[index]);
            let lba = (index + 1) as u64;
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80]
                .copy_from_slice(&(bodies[index].len() as u64).to_le_bytes());
            sectors[index + 1][..bodies[index].len()].copy_from_slice(bodies[index]);
        }
        sectors
    }

    fn wave28_block_client(
    ) -> crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport> {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_block_driver(FsDriverId(10), wave28_d1_image_six())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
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

    fn wave28_sector_image(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
    ) -> D1SectorImage {
        client
            .transport_mut()
            .server()
            .block_driver_image(FsDriverId(10))
            .unwrap()
            .clone()
    }

    #[test]
    fn test_wave28_block_flush_rollback_fs_view_eq_driver_view() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave28_block_client();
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

        // Seventh create refuses typed Unsupported with no ack and
        // no new client handle (pre-fix and post-fix identical).
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::Unsupported)
        );
        assert_eq!(client.open_fd_count(), 2);

        // Rollback: the pre-opened directory handle enumerates the
        // driver view (six seeded files), never the refused seventh.
        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(
            names,
            std::vec![
                b"f0".to_vec(),
                b"f1".to_vec(),
                b"f2".to_vec(),
                b"f3".to_vec(),
                b"f4".to_vec(),
                b"f5".to_vec()
            ]
        );

        // Rollback: the refusal does not poison later opens. A fresh
        // open of a seeded file succeeds, and the refused seventh
        // path is simply absent (NotFound, not a flush refusal).
        let probe = client
            .open(
                PathRef::new(0x1000, 3),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        client.close(probe).unwrap();
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );

        // Write through the pre-opened handle: filesystem and sectors
        // agree afterwards (the write lands coherently, never stuck
        // in the fs view alone waiting for a collateral flush).
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 2)), Ok(2));
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"XXdy-0");
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 6);
        assert_eq!(&sectors[1][..6], b"XXdy-0");

        // No collateral persistence of refused state: the seventh
        // file was rolled back, so unlinking it refuses NotFound
        // and touches no sector.
        assert_eq!(
            client.unlink(PathRef::new(0x1010, 3)),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            u32::from_le_bytes(
                wave28_sector_image(&mut client)[0][8..12]
                    .try_into()
                    .unwrap()
            ),
            6
        );

        // mkdir of an unrepresentable subdirectory also rolls back:
        // typed Unsupported, then fresh opens still succeed and the
        // directory view still lists exactly the six seeded files.
        assert_eq!(
            client.mkdir(PathRef::new(0x1030, 4), FileMode::new_directory(0o755)),
            Err(VfsError::Unsupported)
        );
        let dirfd2 = client
            .open(
                PathRef::new(0x1020, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let mut names2: std::vec::Vec<usize> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd2).unwrap() {
            names2.push(entry.name_len as usize);
        }
        assert_eq!(names2, std::vec![2, 2, 2, 2, 2, 2]);
        client.close(dirfd2).unwrap();
        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    // -- Wave-29 non-flush partial-mutation pins (client level) -------
    //
    // Wave-28 rollback covers flush refusal only. These pins cover
    // the non-flush residuals: driver create/open mutating the
    // filesystem and THEN failing handle allocation (full table,
    // exhausted counter) returned Err while the created or
    // truncated node stayed in the fs view with no flush, so
    // later operations served or persisted state that was never
    // acked. Contract: the typed refusal leaves no fs trace,
    // exactly like the flush path.

    fn wave29_force_next_handle(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
        value: u64,
    ) {
        client
            .transport_mut()
            .server_mut()
            .get_driver_and_fs_mut(FsDriverId(10))
            .unwrap()
            .0
            .next_handle = value;
    }

    #[test]
    fn test_wave29_client_create_full_table_leaves_no_phantom() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave28_block_client();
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

        // Fill every remaining driver handle slot directly (the
        // client fd table caps at 64, below the 128 driver slots).
        let mut first_filler: Option<DriverHandle> = None;
        {
            let srv = client.transport_mut().server_mut();
            let (drv, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            let filler = np("/f0");
            while drv.open_count() < VFS_MAX_DRIVER_HANDLES {
                let h = drv
                    .open(
                        &filler,
                        OpenFlags::RDONLY,
                        FileMode::empty(),
                        fs,
                        SYSTEM_PRINCIPAL_ID,
                        SYSTEM_GROUP_ID,
                        VfsRights::ALL,
                    )
                    .unwrap();
                if first_filler.is_none() {
                    first_filler = Some(h);
                }
            }
        }

        // Create against the full table refuses typed, no ack, no
        // new client handle (pre-fix and post-fix identical).
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::TooManyOpenFilesGlobal)
        );
        assert_eq!(client.open_fd_count(), 2);

        // No phantom: the directory view lists exactly the six
        // seeded files.
        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(
            names,
            std::vec![
                b"f0".to_vec(),
                b"f1".to_vec(),
                b"f2".to_vec(),
                b"f3".to_vec(),
                b"f4".to_vec(),
                b"f5".to_vec()
            ]
        );

        // Free one driver slot, then the refused path is simply
        // absent (NotFound; admission no longer masks the lookup).
        {
            let srv = client.transport_mut().server_mut();
            let (drv, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            drv.close(first_filler.unwrap(), fs).unwrap();
        }
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );

        // Collateral flush via a pre-opened handle lands coherently:
        // the acked write persists, sectors still hold six entries.
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 2)), Ok(2));
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 6);
        assert_eq!(&sectors[1][..6], b"XXdy-0");

        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    #[test]
    fn test_wave29_client_open_counter_exhausted_leaves_no_phantom_or_truncation() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave28_block_client();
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

        // Open-path analogue (slot insert is pre-checked in open;
        // the exhausted counter is the reachable late error):
        // force the driver counter to u64::MAX, then open-with-
        // create refuses typed InternalError with no ack.
        wave29_force_next_handle(&mut client, u64::MAX);
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 2);
        wave29_force_next_handle(&mut client, 1000);

        // No phantom create: directory view and sectors hold only
        // the six seeded files, and the refused path is absent.
        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(
            names,
            std::vec![
                b"f0".to_vec(),
                b"f1".to_vec(),
                b"f2".to_vec(),
                b"f3".to_vec(),
                b"f4".to_vec(),
                b"f5".to_vec()
            ]
        );
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            u32::from_le_bytes(wave28_sector_image(&mut client)[0][8..12].try_into().unwrap()),
            6
        );

        // Truncate leg: exhausted counter refuses before touching
        // the existing file; its contents survive in both views.
        wave29_force_next_handle(&mut client, u64::MAX);
        assert_eq!(
            client.open(
                PathRef::new(0x1000, 3),
                OpenFlags::RDWR | OpenFlags::TRUNC,
                FileMode::empty()
            ),
            Err(VfsError::InternalError)
        );
        wave29_force_next_handle(&mut client, 2000);
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"body-0");
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 6);
        assert_eq!(&sectors[1][..6], b"body-0");

        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    // -- Wave-30 handler OFT admission pins (client level) ----------
    //
    // Wave-29 covered driver-side admission (driver counter and
    // driver table refuse before mutation). The handler-level
    // residual: handle_open and handle_create allocate the
    // server open-file entry AFTER the driver open or create, so
    // an OFT refusal (full table or exhausted OFT counter, forced
    // here through the existing test-only set_next_handle seam)
    // closed only the driver handle and left the created or
    // truncated node in the fs view, flushed to sectors when
    // block-backed, after a typed refusal the client never acked.
    // Contract: OFT admission is pre-checked before the driver
    // call in both handlers, with the same typed errors allocate
    // returns today (full table TooManyOpenFilesGlobal, exhausted
    // counter InternalError), so a refused create or open leaves
    // no fs trace. Fixture uses two seeded files so a phantom
    // third file would be representable and would flush.

    fn wave30_d1_image_two() -> D1SectorImage {
        let names: [&[u8]; 2] = [b"f0", b"f1"];
        let bodies: [&[u8]; 2] = [b"body-0", b"body-1"];
        let mut sectors: D1SectorImage = std::vec![[0u8; 512]; 7];
        sectors[0][0..8].copy_from_slice(b"VRD1FS\0\0");
        sectors[0][8..12].copy_from_slice(&2u32.to_le_bytes());
        for index in 0..2 {
            let base = 16 + index * 80;
            sectors[0][base..base + names[index].len()].copy_from_slice(names[index]);
            let lba = (index + 1) as u64;
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80]
                .copy_from_slice(&(bodies[index].len() as u64).to_le_bytes());
            sectors[index + 1][..bodies[index].len()].copy_from_slice(bodies[index]);
        }
        sectors
    }

    fn wave30_block_client(
    ) -> crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport> {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_block_driver(FsDriverId(10), wave30_d1_image_two())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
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

    fn wave30_force_oft_next(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
        value: u64,
    ) {
        client
            .transport_mut()
            .server_mut()
            .open_files_mut()
            .set_next_handle(value);
    }

    fn wave30_oft_open_count(
        client: &mut crate::client::VfsClient<crate::inprocess_transport::InProcessVfsTransport>,
    ) -> usize {
        client.transport_mut().server().open_files().open_count()
    }

    #[test]
    fn test_wave30_client_create_oft_counter_exhausted_leaves_no_phantom() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave30_block_client();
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
        assert_eq!(wave30_oft_open_count(&mut client), 2);

        // Exhausted OFT counter: create refuses typed InternalError
        // with no ack and no OFT entry.
        wave30_force_oft_next(&mut client, u64::MAX);
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 2);
        assert_eq!(wave30_oft_open_count(&mut client), 2);
        wave30_force_oft_next(&mut client, 1000);

        // No phantom in either view: exactly the two seeded files.
        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(names, std::vec![b"f0".to_vec(), b"f1".to_vec()]);
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            u32::from_le_bytes(wave28_sector_image(&mut client)[0][8..12].try_into().unwrap()),
            2
        );

        // Zero counter leg: same clean refusal, no phantom and no
        // leaked OFT entry carrying the invalid handle.
        wave30_force_oft_next(&mut client, 0);
        assert_eq!(
            client.create(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 2);
        assert_eq!(wave30_oft_open_count(&mut client), 2);
        wave30_force_oft_next(&mut client, 2000);
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            u32::from_le_bytes(wave28_sector_image(&mut client)[0][8..12].try_into().unwrap()),
            2
        );

        // Acked write through the pre-opened handle still lands
        // coherently in both views.
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 2)), Ok(2));
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"XXdy-0");
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 2);
        assert_eq!(&sectors[1][..6], b"XXdy-0");

        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    #[test]
    fn test_wave30_client_open_oft_counter_exhausted_leaves_no_phantom_or_truncation() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave30_block_client();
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

        // Open-with-create leg: exhausted OFT counter refuses
        // typed InternalError before the driver creates anything.
        wave30_force_oft_next(&mut client, u64::MAX);
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 2);
        assert_eq!(wave30_oft_open_count(&mut client), 2);
        wave30_force_oft_next(&mut client, 1000);

        // No phantom in either view.
        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        assert_eq!(names, std::vec![b"f0".to_vec(), b"f1".to_vec()]);
        assert_eq!(
            client.open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            u32::from_le_bytes(wave28_sector_image(&mut client)[0][8..12].try_into().unwrap()),
            2
        );

        // Truncate leg: exhausted OFT counter refuses before the
        // driver truncates; contents survive in both views.
        wave30_force_oft_next(&mut client, u64::MAX);
        assert_eq!(
            client.open(
                PathRef::new(0x1000, 3),
                OpenFlags::RDWR | OpenFlags::TRUNC,
                FileMode::empty()
            ),
            Err(VfsError::InternalError)
        );
        assert_eq!(client.open_fd_count(), 2);
        wave30_force_oft_next(&mut client, 2000);
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"body-0");
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 2);
        assert_eq!(&sectors[1][..6], b"body-0");

        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }

    #[test]
    fn test_wave30_handler_oft_full_create_open_leave_no_phantom_or_truncation() {
        use crate::types::PathRef;
        let mut client = wave30_block_client();
        let pid = ProcessId::new(1);
        client
            .transport_mut()
            .server_mut()
            .open_files_mut()
            .fill_for_test();

        // Create leg: full OFT refuses TooManyOpenFilesGlobal
        // before the driver creates anything.
        let create_req = crate::ipc::CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                pid,
                crate::ipc::CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1010, 3),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        let rsp = client
            .transport_mut()
            .server_mut()
            .handle_create(&create_req, b"/f6");
        assert_eq!(
            rsp.header.result,
            VfsError::TooManyOpenFilesGlobal.to_result_code()
        );
        {
            let srv = client.transport_mut().server_mut();
            let (drv, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            assert!(!fs.exists(&np("/f6")));
            assert_eq!(drv.open_count(), 0);
        }
        assert_eq!(
            u32::from_le_bytes(wave28_sector_image(&mut client)[0][8..12].try_into().unwrap()),
            2
        );

        // Open-with-create leg: same refusal, no phantom.
        let open_req = make_open_req(
            pid,
            2,
            0x1010,
            3,
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        let rsp = client
            .transport_mut()
            .server_mut()
            .handle_open(&open_req, b"/f9");
        assert_eq!(
            rsp.header.result,
            VfsError::TooManyOpenFilesGlobal.to_result_code()
        );
        {
            let srv = client.transport_mut().server_mut();
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            assert!(!fs.exists(&np("/f9")));
        }

        // Truncate leg: full OFT refuses before the driver
        // truncates; fs view and sectors keep the seeded body.
        let trunc_req = make_open_req(
            pid,
            3,
            0x1000,
            3,
            OpenFlags::RDWR | OpenFlags::TRUNC,
            FileMode::empty(),
        );
        let rsp = client
            .transport_mut()
            .server_mut()
            .handle_open(&trunc_req, b"/f0");
        assert_eq!(
            rsp.header.result,
            VfsError::TooManyOpenFilesGlobal.to_result_code()
        );
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 2);
        assert_eq!(&sectors[1][..6], b"body-0");
        {
            let srv = client.transport_mut().server_mut();
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            let node_id = fs.lookup(&np("/f0")).unwrap();
            assert_eq!(fs.file_size(node_id).unwrap(), 6);
        }
    }

    // -- Wave-31 post-mutation open legs (INFO closure) --------------
    //
    // Residual after wave-29 and wave-30 admission: in driver
    // open, the snapshot is taken, then truncate or
    // create-as-open mutates, then open_node, a second
    // get_node, and file_size on the append path run as bare
    // question-mark legs before flush_or_rollback. If any could
    // fail for the just-resolved id, the mutation would stay in
    // the fs view unflushed and a later collateral flush could
    // persist a refused open. Verdict from the fs_mock bodies:
    // every leg is unreachable. get_node and get_node_mut fail
    // only on an id at or past the node cap or an absent slot;
    // lookup and create_file return present ids below the cap
    // and nothing in this single-threaded call removes the
    // node in between. open_node has no count error: it
    // saturating-increments. file_size runs only when the
    // just-read kind is not a directory, and the kind enum has
    // exactly file and directory, so its not-file leg cannot
    // fire. truncate fails only before zeroing (missing node
    // or not a file), impossible after the same id just passed
    // get_node as a file. create_file checks parent room
    // before allocating and linking, and open passes empty
    // initial data, so no data-slot leg exists on this path;
    // its only post-assignment step, add_child, is guaranteed
    // a free slot by the room check plus the invariant that
    // children_len counts occupied slots (incremented on add,
    // decremented on remove). The flush leg already restores
    // the snapshot. No production fix: pins only.

    #[test]
    fn test_wave31_driver_open_post_mutation_legs_unreachable_for_resolved_ids() {
        let (mut drv, mut fs) = make_drv_and_fs();
        let victim = np("/victim");
        let vid = fs
            .create_file(
                &victim,
                FileMode::new_regular(0o644),
                b"precious",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.file_size(vid).unwrap(), 8);

        // open_node leg: saturate the count. The increment is
        // saturating, so even a maxed count succeeds and stays
        // maxed rather than wrapping or refusing.
        fs.get_node_mut(vid).unwrap().open_count = u16::MAX;
        // Append leg: the second get_node and file_size run on
        // the just-resolved file id; the write must land at the
        // old end (offset 8), proving file_size returned 8.
        let h_append = drv
            .open(
                &victim,
                OpenFlags::RDWR | OpenFlags::APPEND,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(fs.get_node(vid).unwrap().open_count, u16::MAX);
        assert_eq!(drv.write(h_append, b"XX", &mut fs).unwrap(), 2);
        assert_eq!(fs.file_size(vid).unwrap(), 10);
        drv.close(h_append, &mut fs).unwrap();
        assert_eq!(fs.get_node(vid).unwrap().open_count, u16::MAX - 1);

        // Truncate leg: truncate a just-resolved file, then the
        // append file_size sees 0 and the write lands at 0.
        let h_trunc = drv
            .open(
                &victim,
                OpenFlags::RDWR | OpenFlags::TRUNC | OpenFlags::APPEND,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        assert_eq!(fs.file_size(vid).unwrap(), 0);
        assert_eq!(drv.write(h_trunc, b"Y", &mut fs).unwrap(), 1);
        assert_eq!(fs.file_size(vid).unwrap(), 1);
        drv.close(h_trunc, &mut fs).unwrap();

        // Directory append leg: file_size is guarded off for a
        // directory, so APPEND on a directory open succeeds
        // instead of failing with IsDirectory.
        let h_dir = drv
            .open(
                &np("/"),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY | OpenFlags::APPEND,
                FileMode::empty(),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        drv.close(h_dir, &mut fs).unwrap();

        // Create-as-open leg: a fresh path runs create_file,
        // open_node, get_node, and file_size (0 for the new
        // empty file) with no failure and no phantom on success.
        let fresh = np("/fresh31");
        let h_new = drv
            .open(
                &fresh,
                OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::APPEND,
                FileMode::new_regular(0o644),
                &mut fs,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            )
            .unwrap();
        let nid = fs.lookup(&fresh).unwrap();
        assert_eq!(fs.file_size(nid).unwrap(), 0);
        assert_eq!(drv.write(h_new, b"Z", &mut fs).unwrap(), 1);
        assert_eq!(fs.file_size(nid).unwrap(), 1);
        drv.close(h_new, &mut fs).unwrap();
    }

    #[test]
    fn test_wave31_driver_open_create_full_dir_refuses_before_mutation() {
        let (mut drv, mut fs) = make_drv_and_fs();
        // Root holds at most 8 entries. Fill it exactly.
        let names = ["/d0", "/d1", "/d2", "/d3", "/d4", "/d5", "/d6", "/d7"];
        for name in names {
            fs.create_file(
                &np(name),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        // Invariant behind the add_child guarantee: the stored
        // length counts occupied slots, so a passing room check
        // always leaves a free slot for add_child to fill.
        let root = fs.get_node(MockNodeId::new(1)).unwrap();
        assert_eq!(root.children_len, 8);
        assert_eq!(root.children.iter().filter(|c| c.is_some()).count(), 8);
        assert_eq!(fs.len(), 9);

        // The ninth create-as-open refuses NoSpace from the
        // room check, before alloc_node and before any node is
        // stored or linked: no orphan node, no open count.
        let result = drv.open(
            &np("/d8"),
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
            &mut fs,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
            VfsRights::ALL,
        );
        assert_eq!(result, Err(VfsError::NoSpace));
        assert_eq!(fs.len(), 9);
        assert!(!fs.exists(&np("/d8")));
        assert_eq!(drv.open_count(), 0);
    }

    #[test]
    fn test_wave31_client_open_post_mutation_legs_coherent() {
        use crate::types::{BufferRef, PathRef};
        let mut client = wave30_block_client();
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

        // Append leg through the block driver: file_size sizes
        // the just-resolved id, write lands at the old end,
        // and both views agree after the flush.
        let afd = client
            .open(
                PathRef::new(0x1000, 3),
                OpenFlags::RDWR | OpenFlags::APPEND,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(client.write(afd, BufferRef::new(0x3000, 2)), Ok(2));
        client.close(afd).unwrap();
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"body-0XX");

        // Directory append leg: succeeds because the
        // file_size call is guarded off, offset untouched.
        let d2 = client
            .open(
                PathRef::new(0x1020, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY | OpenFlags::APPEND,
                FileMode::empty(),
            )
            .unwrap();
        client.close(d2).unwrap();

        // Truncate plus append leg: truncate zeroes, the
        // append size is then 0, and the write lands at 0.
        let tfd = client
            .open(
                PathRef::new(0x1000, 3),
                OpenFlags::RDWR | OpenFlags::TRUNC | OpenFlags::APPEND,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(client.write(tfd, BufferRef::new(0x3000, 2)), Ok(2));
        client.close(tfd).unwrap();

        // Create-as-open leg: the new file is created, its
        // append size is 0, and the write persists beside the
        // two seeded files.
        let cfd = client
            .open(
                PathRef::new(0x1010, 3),
                OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::APPEND,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.write(cfd, BufferRef::new(0x3000, 2)), Ok(2));
        client.close(cfd).unwrap();

        // The pre-opened handle reads back the truncated body.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        let readback = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(readback, b"XX");

        let mut names: std::vec::Vec<std::vec::Vec<u8>> = std::vec::Vec::new();
        while let Some(entry) = client.readdir(dirfd).unwrap() {
            names.push(entry.name[..entry.name_len as usize].to_vec());
        }
        names.sort();
        assert_eq!(
            names,
            std::vec![b"f0".to_vec(), b"f1".to_vec(), b"f6".to_vec()]
        );

        // Sectors agree with the fs view: three entries, the
        // truncated f0 body is exactly the acked write, and no
        // refused state was left for a collateral flush.
        let sectors = wave28_sector_image(&mut client);
        assert_eq!(u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()), 3);
        assert_eq!(&sectors[1][..2], b"XX");

        client.close(fd).unwrap();
        client.close(dirfd).unwrap();
    }
}
