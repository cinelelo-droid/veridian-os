//! In-memory mock filesystem for testing VFS operations.
//!
//! Provides a fixed-size tree of directories and files with real data
//! storage, path resolution, CREATE/TRUNCATE/APPEND semantics, and
//! permission checks.  Designed for `#![no_std]` — no heap, no `Vec`,
//! no `String`, no `unsafe`.
//!
//! # Limits
//!
//! Note: data buffers live in a separate pool so the per-node struct
//! stays small (~100 B).  Up to `VFS_MOCK_MAX_FILE_DATA` files can
//! have non‑empty content simultaneously.
//!
//! | Constant                     | Value  |
//! |------------------------------|--------|
//! | `VFS_MOCK_MAX_NODES`         | 16     |
//! | `VFS_MOCK_MAX_FILE_DATA`     | 8      |
//! | `VFS_MOCK_MAX_OPEN_FILES`    | 128    |
//! | `VFS_MOCK_MAX_FILE_SIZE`     | 4096   |
//! | `VFS_MOCK_MAX_NAME_LEN`      | 64     |
//! | `VFS_MOCK_MAX_DIR_ENTRIES`   | 8      |

use crate::error::{VfsError, VfsResult};
use crate::path::NormalizedPath;
use crate::security::{GroupId, PrincipalId, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
use crate::types::{FileMode, FileType};

#[cfg(test)]
extern crate std;

// ===========================================================================
// Constants
// ===========================================================================

/// Maximum number of nodes (directories + files) in the mock filesystem.
pub const VFS_MOCK_MAX_NODES: usize = 16;

/// Maximum number of file data slots (files that can hold content).
pub const VFS_MOCK_MAX_FILE_DATA: usize = 8;

/// Maximum number of open file handles per driver.
pub const VFS_MOCK_MAX_OPEN_FILES: usize = 128;

/// Maximum file data size (bytes).
///
/// Coherent bound for every data path that carries file contents:
/// aliased to the mock-memory region cap ([`crate::memory::VFS_MAX_MOCK_REGION_SIZE`]),
/// hence equal to the wire data-plane cap (`WIRE_DATA_MAX_LEN`, 4096;
/// encoded form 8256 bytes). A D1 image with at least 9 sectors
/// holds a file of this size (8 data sectors plus the superblock),
/// so D1 seeding, the write path, and wire chunking all lift to
/// this value together. Larger inputs fail with
/// [`VfsError::FileTooLarge`] — never truncated.
///
/// # Layering at the cap (wave 15)
///
/// The three 4096 bounds refuse at different layers, by design:
///
/// * Mock-memory region validation refuses buffers no single
///   region contains with [`VfsError::InvalidBuffer`] (and
///   registration refuses oversize regions with
///   [`VfsError::InvalidInput`]).  Under `cfg(test)` only, region
///   backing storage is enlarged so tests can stage a well-formed
///   oversize buffer; production registration is unchanged.
/// * Wire staging refuses a well-formed write buffer over
///   `WIRE_DATA_MAX_LEN` with [`VfsError::FileTooLarge`] before
///   dispatch — the typed public refusal for oversize writes
///   through client -> wire.  Codec framing refusals stay
///   `InvalidMessageSize`.
/// * This filesystem refuses any write whose end offset passes
///   the cap with [`VfsError::FileTooLarge`], leaving bytes and
///   offsets unchanged — including in-region crossing writes
///   (offset + length over the cap, each side within it).
///
/// Reads never refuse oversize buffers that validate: they
/// short-read at the cap.
pub const VFS_MOCK_MAX_FILE_SIZE: usize = crate::memory::VFS_MAX_MOCK_REGION_SIZE;

/// Maximum length of a file or directory name.
///
/// Names over this limit refuse with [`VfsError::PathTooLong`] —
/// never silently truncated to a 64-byte alias.
pub const VFS_MOCK_MAX_NAME_LEN: usize = 64;

/// Maximum number of child entries in a directory.
pub const VFS_MOCK_MAX_DIR_ENTRIES: usize = 8;

// Sentinel value: no data slot allocated.
const NO_DATA_SLOT: u16 = VFS_MOCK_MAX_FILE_DATA as u16;

// ===========================================================================
// MockNodeId
// ===========================================================================

/// Identifier for a node in the mock filesystem tree.
///
/// `INVALID` (0) is reserved; valid IDs start at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MockNodeId(pub u16);

impl MockNodeId {
    pub const INVALID: Self = Self(0);

    pub const fn new(raw: u16) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u16 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

impl From<MockNodeId> for usize {
    fn from(id: MockNodeId) -> Self {
        id.0 as usize
    }
}

// ===========================================================================
// MockNodeKind
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockNodeKind {
    Directory,
    File,
}

// ===========================================================================
// MockFsNode (metadata-only — no inline data buffer)
// ===========================================================================

/// A single node in the mock filesystem tree (metadata only).
///
/// File content lives in a separate [`DataSlot`] pool to keep this
/// struct small (~100 B).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MockFsNode {
    pub id: MockNodeId,
    pub parent_id: MockNodeId,
    pub kind: MockNodeKind,
    pub name: [u8; VFS_MOCK_MAX_NAME_LEN],
    pub name_len: u16,
    pub file_type: FileType,
    pub mode: FileMode,
    pub size: u32,
    /// Index into the data pool, or `NO_DATA_SLOT` if none.
    pub data_idx: u16,
    pub children: [Option<MockNodeId>; VFS_MOCK_MAX_DIR_ENTRIES],
    pub children_len: u16,
    /// Number of directory entries pointing to this node.
    pub link_count: u16,
    /// Number of open handles on this node.
    pub open_count: u16,
    /// Owner principal for DAC checks.
    pub owner: PrincipalId,
    /// Group for DAC checks.
    pub group: GroupId,
}

impl Default for MockFsNode {
    fn default() -> Self {
        Self {
            id: MockNodeId::INVALID,
            parent_id: MockNodeId::INVALID,
            kind: MockNodeKind::File,
            name: [0u8; VFS_MOCK_MAX_NAME_LEN],
            name_len: 0,
            file_type: FileType::Unknown,
            mode: FileMode::empty(),
            size: 0,
            data_idx: NO_DATA_SLOT,
            children: [None; VFS_MOCK_MAX_DIR_ENTRIES],
            children_len: 0,
            link_count: 0,
            open_count: 0,
            owner: SYSTEM_PRINCIPAL_ID,
            group: SYSTEM_GROUP_ID,
        }
    }
}

impl MockFsNode {
    fn make_root() -> Self {
        let mut node = Self {
            id: MockNodeId::new(1),
            parent_id: MockNodeId::new(1),
            kind: MockNodeKind::Directory,
            file_type: FileType::Dir,
            mode: FileMode::new_directory(0o755),
            link_count: 1,
            open_count: 0,
            owner: SYSTEM_PRINCIPAL_ID,
            group: SYSTEM_GROUP_ID,
            ..Default::default()
        };
        node.name[0] = b'/';
        node.name_len = 1;
        node
    }

    fn make_dir(
        parent: MockNodeId,
        name: &[u8],
        mode: FileMode,
        owner: PrincipalId,
        group: GroupId,
    ) -> VfsResult<Self> {
        if name.len() > VFS_MOCK_MAX_NAME_LEN {
            return Err(VfsError::PathTooLong);
        }
        let mut node = Self {
            parent_id: parent,
            kind: MockNodeKind::Directory,
            file_type: FileType::Dir,
            mode,
            link_count: 1,
            owner,
            group,
            ..Default::default()
        };
        node.name[..name.len()].copy_from_slice(name);
        node.name_len = name.len() as u16;
        Ok(node)
    }

    fn make_file(
        parent: MockNodeId,
        name: &[u8],
        mode: FileMode,
        owner: PrincipalId,
        group: GroupId,
    ) -> VfsResult<Self> {
        if name.len() > VFS_MOCK_MAX_NAME_LEN {
            return Err(VfsError::PathTooLong);
        }
        let mut node = Self {
            parent_id: parent,
            kind: MockNodeKind::File,
            file_type: FileType::File,
            mode,
            link_count: 1,
            owner,
            group,
            ..Default::default()
        };
        node.name[..name.len()].copy_from_slice(name);
        node.name_len = name.len() as u16;
        Ok(node)
    }

    // Stored-length sweep (wave-24/25): every `.name[` slice and
    // `name_len` use in this file, with its bounding guard:
    // - `make_root`: literal index/`1`. `- `make_dir`/`make_file`:
    //   caller length refused when `> VFS_MOCK_MAX_NAME_LEN`.
    // - `name_as_bytes` (here): `.get(..)` Option. `- `find_child`:
    //   compares `Some(name)` only. `- `read_dir_entry`: refuses
    //   `> VFS_DIRENT_NAME_MAX` typed before the copy (both 64).
    // - `rename` copy: `find_parent_and_name` refused `> 64` first.
    //
    // Threat model for a stored `name_len` corrupted through the
    // public `get_node_mut` (wave-25 residuum, pinned below):
    // - Upward corruption (`name_len` past the 64-byte storage) is
    //   refused/no-match: `.get(..)` yields `None`, so `find_child`
    //   misses (wave-23) and `read_dir_entry` refuses typed
    //   `InvalidInput` before copying (wave-22). Never a panic,
    //   never a truncate-compare alias.
    // - Downward corruption (`name_len` shrunk below the true name)
    //   aliases: `.get(..)` yields the stored prefix, so the true
    //   full name misses, the shrunk prefix matches this node, and
    //   `read_dir_entry` returns the shortened name, while stat/open
    //   by id are unaffected. This is inside the trusted-holder
    //   model, not a production-writer defect: node fields are
    //   `pub` and `get_node_mut` is public precisely so trusted
    //   holders — notably the server corruption-simulation tests
    //   (`server.rs` sets `name_len` to 65 and to 0 via
    //   `get_node_mut`) — can forge adversarial internal state.
    //   Any such holder can rewrite name bytes and every other
    //   field too; a shrunk length is indistinguishable from a
    //   legitimately shorter name because the node carries no
    //   second authoritative length to compare against. The alias
    //   is a consequence of that model.
    // - Non-holder production writers of `name_len` in this file
    //   (grep census: `Default`, `make_root`, `make_dir`,
    //   `make_file`, `rename`): none can shrink a stored length
    //   incoherently. Constructors copy the name bytes and then set
    //   `name_len = name.len()` (refusing `> 64` typed); `rename`
    //   is the only shrink-capable writer, and it rewrites the
    //   name bytes before setting `name_len = new_name.len()`, so
    //   `(name, name_len)` stays coherent. See the wave-25 census
    //   comment on the downward-alias pin tests.
    fn name_as_bytes(&self) -> Option<&[u8]> {
        // Fields are reachable via public `get_node_mut`, so a stored
        // `name_len` past the 64-byte storage must not panic on slice
        // or truncate-compare (which could alias-match a real name).
        // `None` is a no-match; `read_dir_entry` refuses typed instead.
        self.name.get(..self.name_len as usize)
    }

    pub(crate) fn is_directory(&self) -> bool {
        self.kind == MockNodeKind::Directory
    }

    pub(crate) fn is_file(&self) -> bool {
        self.kind == MockNodeKind::File
    }
}

// ===========================================================================
// DataSlot — file content
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DataSlot {
    pub _owner: MockNodeId,
    pub data: [u8; VFS_MOCK_MAX_FILE_SIZE],
    pub size: u32,
}

impl DataSlot {
    fn new(owner: MockNodeId) -> Self {
        Self {
            _owner: owner,
            data: [0u8; VFS_MOCK_MAX_FILE_SIZE],
            size: 0,
        }
    }
}

// ===========================================================================
// InMemoryMockFs
// ===========================================================================

/// Fixed-size in-memory filesystem tree.
///
/// Root (`/`) always exists as node 1.  File content is stored in a
/// separate data‑pool (up to [`VFS_MOCK_MAX_FILE_DATA`] slots) to keep
/// the per‑node struct small.
#[derive(Clone, Debug, PartialEq)]
pub struct InMemoryMockFs {
    nodes: [Option<MockFsNode>; VFS_MOCK_MAX_NODES],
    data_slots: [Option<DataSlot>; VFS_MOCK_MAX_FILE_DATA],
}

impl InMemoryMockFs {
    /// Create a new filesystem with an empty root directory.
    pub fn new() -> Self {
        let mut fs = Self {
            nodes: [None; VFS_MOCK_MAX_NODES],
            data_slots: [None; VFS_MOCK_MAX_FILE_DATA],
        };
        fs.nodes[1] = Some(MockFsNode::make_root());
        fs
    }

    /// Overwrite this tree with `source` by copying each array in place.
    ///
    /// Derived [`Clone`] returns a fresh [`InMemoryMockFs`] by value,
    /// so the caller reserves the whole tree on the stack. Rollback
    /// uses this instead of assigning or swapping the struct.
    pub(crate) fn copy_from(&mut self, source: &Self) {
        self.nodes.copy_from_slice(&source.nodes);
        self.data_slots.copy_from_slice(&source.data_slots);
    }

    /// Return the number of nodes in the tree (including root).
    pub fn len(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    /// Return `true` if the tree is empty (should not happen with root).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrow a node by id.
    pub fn get_node(&self, id: MockNodeId) -> VfsResult<&MockFsNode> {
        let idx = id.0 as usize;
        if idx >= VFS_MOCK_MAX_NODES {
            return Err(VfsError::InvalidInput);
        }
        self.nodes[idx].as_ref().ok_or(VfsError::NotFound)
    }

    /// Borrow a node by id (mutable).
    pub fn get_node_mut(&mut self, id: MockNodeId) -> VfsResult<&mut MockFsNode> {
        let idx = id.0 as usize;
        if idx >= VFS_MOCK_MAX_NODES {
            return Err(VfsError::InvalidInput);
        }
        self.nodes[idx].as_mut().ok_or(VfsError::NotFound)
    }

    /// Return `true` if a node exists at `id`.
    pub fn node_exists(&self, id: MockNodeId) -> bool {
        if !id.is_valid() {
            return false;
        }
        let idx = id.0 as usize;
        idx < VFS_MOCK_MAX_NODES && self.nodes[idx].is_some()
    }

    // ===================================================================
    // Path resolution
    // ===================================================================

    /// Walk the absolute path and return the node id, or an error.
    pub fn lookup(&self, path: &NormalizedPath) -> VfsResult<MockNodeId> {
        let mut current = MockNodeId::new(1); // start at root
                                              // If the path is absolute, skip the root component (first "/").
                                              // If relative, components are walked directly.
        for comp in path.components() {
            let name = comp.as_bytes();
            if name.is_empty() {
                continue;
            }
            // Get parent node info needed for traversal, then drop the reference
            // before calling find_child to avoid borrow checker issues.
            let (is_dir, children_len) = {
                let node = self.get_node(current)?;
                (node.is_directory(), node.children_len)
            };
            if !is_dir {
                return Err(VfsError::NotDirectory);
            }
            if children_len == 0 {
                return Err(VfsError::NotFound);
            }
            let child = self.find_child(current, name).ok_or(VfsError::NotFound)?;
            current = child;
        }
        Ok(current)
    }

    /// Walk the path and check TRAVERSE capability on every parent directory.
    pub fn lookup_authorized(
        &self,
        path: &NormalizedPath,
        credentials: &crate::security::VfsCredentials,
    ) -> crate::error::VfsResult<MockNodeId> {
        let mut current = MockNodeId::new(1);
        let mut comps: [&[u8]; 128] = [&[]; 128];
        let mut comp_count = 0usize;
        for comp in path.components() {
            let name = comp.as_bytes();
            if !name.is_empty() {
                comps[comp_count] = name;
                comp_count += 1;
            }
        }
        let root_sec = self.get_node_security(current)?;
        crate::security::check_access(
            credentials,
            &root_sec,
            crate::security::AccessOperation::Traverse,
        )?;
        for (i, &name) in comps.iter().enumerate().take(comp_count) {
            let child = self
                .find_child(current, name)
                .ok_or(crate::error::VfsError::NotFound)?;
            if i < comp_count.saturating_sub(1) {
                let child_sec = self.get_node_security(child)?;
                crate::security::check_access(
                    credentials,
                    &child_sec,
                    crate::security::AccessOperation::Traverse,
                )?;
            }
            current = child;
        }
        Ok(current)
    }

    /// Return the security metadata for a node.
    pub fn get_node_security(
        &self,
        id: MockNodeId,
    ) -> crate::error::VfsResult<crate::security::NodeSecurityMetadata> {
        let node = self.get_node(id)?;
        Ok(crate::security::NodeSecurityMetadata::new(
            node.owner, node.group, node.mode,
        ))
    }

    /// Return `true` if `path` exists in the tree.
    pub fn exists(&self, path: &NormalizedPath) -> bool {
        self.lookup(path).is_ok()
    }

    /// Return [`FileStat`] for the node at `path`.
    pub fn stat_node(&self, id: MockNodeId) -> VfsResult<crate::types::FileStat> {
        let node = self.get_node(id)?;
        let file_type = node.file_type;
        // Read actual size from the data slot if allocated.
        let size = if node.data_idx < NO_DATA_SLOT {
            if let Some(slot) = self.data_slots[node.data_idx as usize].as_ref() {
                slot.size as u64
            } else {
                node.size as u64
            }
        } else {
            node.size as u64
        };
        let link_count = node.link_count as u32;
        Ok(crate::types::FileStat::new(
            file_type, size, node.mode, link_count,
        ))
    }

    // ===================================================================
    // Tree manipulation
    // ===================================================================

    /// Create a directory at the given absolute `path`.
    pub fn create_dir(
        &mut self,
        path: &NormalizedPath,
        mode: FileMode,
        owner: PrincipalId,
        group: GroupId,
    ) -> VfsResult<MockNodeId> {
        if path.is_empty() {
            return Err(VfsError::InvalidPath);
        }
        if self.lookup(path).is_ok() {
            return Err(VfsError::AlreadyExists);
        }
        let (parent_id, name) = self.find_parent_and_name(path)?;
        self.check_dir_has_room(parent_id)?;
        let id = self.alloc_node()?;
        let mut node = MockFsNode::make_dir(parent_id, name, mode, owner, group)?;
        node.id = id;
        self.nodes[id.0 as usize] = Some(node);
        self.add_child(parent_id, id)?;
        Ok(id)
    }

    /// Create a file at the given absolute `path`.
    pub fn create_file(
        &mut self,
        path: &NormalizedPath,
        mode: FileMode,
        initial_data: &[u8],
        owner: PrincipalId,
        group: GroupId,
    ) -> VfsResult<MockNodeId> {
        if path.is_empty() {
            return Err(VfsError::InvalidPath);
        }
        if self.lookup(path).is_ok() {
            return Err(VfsError::AlreadyExists);
        }
        if initial_data.len() > VFS_MOCK_MAX_FILE_SIZE {
            return Err(VfsError::FileTooLarge);
        }
        let (parent_id, name) = self.find_parent_and_name(path)?;
        self.check_dir_has_room(parent_id)?;
        let id = self.alloc_node()?;
        let mut node = MockFsNode::make_file(parent_id, name, mode, owner, group)?;
        node.id = id;
        // Allocate data slot if initial_data is non-empty.
        if !initial_data.is_empty() {
            let slot_idx = self.alloc_data_slot(id)?;
            node.data_idx = slot_idx;
            if let Some(slot) = self.data_slots[slot_idx as usize].as_mut() {
                // Exact copy: the `FileTooLarge` guard above has
                // already refused `initial_data` over the cap.
                slot.data[..initial_data.len()].copy_from_slice(initial_data);
                slot.size = initial_data.len() as u32;
            }
            node.size = initial_data.len() as u32;
        }
        self.nodes[id.0 as usize] = Some(node);
        self.add_child(parent_id, id)?;
        Ok(id)
    }

    /// Remove a node by id (cleanup helper).
    pub fn remove_node(&mut self, id: MockNodeId) -> VfsResult<()> {
        let parent_id = self.get_node(id)?.parent_id;
        if let Ok(parent) = self.get_node_mut(parent_id) {
            for child in parent.children.iter_mut() {
                if *child == Some(id) {
                    *child = None;
                    parent.children_len = parent.children_len.saturating_sub(1);
                    break;
                }
            }
        }
        // Free data slot.
        let data_idx = self.get_node(id)?.data_idx;
        if data_idx < NO_DATA_SLOT {
            self.data_slots[data_idx as usize] = None;
        }
        self.nodes[id.0 as usize] = None;
        Ok(())
    }

    /// Truncate the file at `id` to zero length.
    pub fn truncate(&mut self, id: MockNodeId) -> VfsResult<()> {
        let data_idx = {
            let node = self.get_node(id)?;
            if !node.is_file() {
                return Err(VfsError::IsDirectory);
            }
            node.data_idx
        };
        if data_idx < NO_DATA_SLOT {
            if let Some(slot) = self.data_slots[data_idx as usize].as_mut() {
                slot.data = [0u8; VFS_MOCK_MAX_FILE_SIZE];
                slot.size = 0;
            }
        }
        if let Ok(node) = self.get_node_mut(id) {
            node.size = 0;
        }
        Ok(())
    }

    /// Return the file size of the node.
    pub fn file_size(&self, id: MockNodeId) -> VfsResult<u64> {
        let node = self.get_node(id)?;
        if !node.is_file() {
            return Err(VfsError::IsDirectory);
        }
        let size = if node.data_idx < NO_DATA_SLOT {
            if let Some(slot) = self.data_slots[node.data_idx as usize].as_ref() {
                slot.size as u64
            } else {
                node.size as u64
            }
        } else {
            node.size as u64
        };
        Ok(size)
    }

    /// Return the `index`-th child entry of directory `id`.
    ///
    /// Returns `Ok(None)` at EOF (no more children).  Returns
    /// `NotDirectory` if `id` is not a directory.
    pub fn read_dir_entry(
        &self,
        id: MockNodeId,
        index: u32,
    ) -> VfsResult<Option<crate::ipc::VfsDirEntry>> {
        let node = self.get_node(id)?;
        if !node.is_directory() {
            return Err(VfsError::NotDirectory);
        }
        if (index as usize) >= node.children_len as usize {
            return Ok(None);
        }
        // `index` counts present children, not slots: unlink/rmdir leave
        // holes in `children` (slot cleared, `children_len` decremented),
        // so slot-indexing would surface a hole as `NotFound` mid-enumeration.
        let mut seen = 0u32;
        let mut found = None;
        for slot in &node.children {
            if let Some(child_id) = *slot {
                if seen == index {
                    found = Some(child_id);
                    break;
                }
                seen += 1;
            }
        }
        let Some(child_id) = found else {
            return Ok(None);
        };
        let child = self.get_node(child_id)?;
        // The storage constructors and `rename` refuse names over
        // `VFS_MOCK_MAX_NAME_LEN`, so a stored `name_len` normally
        // fits the dirent bound. Node fields are reachable through
        // the public `get_node_mut`, though, so refuse an oversized
        // stored length typed here (matching `VfsDirEntry::validate`)
        // instead of silently truncating the copy while keeping the
        // oversized `name_len` in the returned entry.
        let name_len = child.name_len as usize;
        if name_len > crate::ipc::VFS_DIRENT_NAME_MAX {
            return Err(VfsError::InvalidInput);
        }
        let mut name = [0u8; crate::ipc::VFS_DIRENT_NAME_MAX];
        name[..name_len].copy_from_slice(&child.name[..name_len]);
        Ok(Some(crate::ipc::VfsDirEntry {
            file_type: child.file_type,
            name_len: child.name_len,
            reserved: 0,
            size: child.size as u64,
            name,
        }))
    }

    /// Read data from a file into `dest`, starting at `offset`.
    pub fn read_data(&self, id: MockNodeId, offset: u64, dest: &mut [u8]) -> VfsResult<u64> {
        let node = self.get_node(id)?;
        if !node.is_file() {
            return Err(VfsError::IsDirectory);
        }
        // Use node.size as the authoritative size for read (avoids borrow issues).
        let file_size = node.size as u64;
        if offset >= file_size || node.data_idx >= NO_DATA_SLOT {
            return Ok(0);
        }
        let Some(slot) = self.data_slots[node.data_idx as usize].as_ref() else {
            return Ok(0);
        };
        let slot_size = slot.size as u64;
        let effective_size = core::cmp::min(file_size, slot_size);
        if offset >= effective_size {
            return Ok(0);
        }
        let available = effective_size.saturating_sub(offset);
        let to_read = core::cmp::min(available, dest.len() as u64);
        let start = offset as usize;
        let end = start + to_read as usize;
        dest[..to_read as usize].copy_from_slice(&slot.data[start..end]);
        Ok(to_read)
    }

    /// Write data from `src` to a file starting at `offset`.
    pub fn write_data(&mut self, id: MockNodeId, offset: u64, src: &[u8]) -> VfsResult<u64> {
        if src.is_empty() {
            return Ok(0);
        }
        // First get node info, operating on indices to avoid borrow conflicts.
        let needs_alloc = {
            let node = self.get_node(id)?;
            if !node.is_file() {
                return Err(VfsError::IsDirectory);
            }
            node.data_idx >= NO_DATA_SLOT
        };

        // Enforce the cap before allocating a data slot, so a
        // rejected write neither truncates nor consumes a slot.
        let end = offset.saturating_add(src.len() as u64);
        if end > VFS_MOCK_MAX_FILE_SIZE as u64 {
            return Err(VfsError::FileTooLarge);
        }

        // Allocate a data slot if needed.
        if needs_alloc {
            let slot_idx = self.alloc_data_slot(id)?;
            if let Ok(node) = self.get_node_mut(id) {
                node.data_idx = slot_idx;
            }
        }

        let data_idx = self.get_node(id)?.data_idx;
        if data_idx >= NO_DATA_SLOT {
            return Err(VfsError::NoSpace);
        }
        let Some(slot) = self.data_slots[data_idx as usize].as_mut() else {
            return Err(VfsError::InternalError);
        };
        let start = offset as usize;
        let end_offset = start + src.len();
        slot.data[start..end_offset].copy_from_slice(src);
        if end_offset > slot.size as usize {
            slot.size = end_offset as u32;
        }
        // Update node metadata size.
        if let Ok(node) = self.get_node_mut(id) {
            if end > node.size as u64 {
                node.size = end as u32;
            }
        }
        Ok(src.len() as u64)
    }

    /// Append data to the end of the file.
    pub fn append_data(&mut self, id: MockNodeId, src: &[u8]) -> VfsResult<u64> {
        let size = self.file_size(id)?;
        self.write_data(id, size, src)
    }

    /// Remove (unlink) a file node.
    ///
    /// The directory entry is removed immediately.  If the file has open
    /// handles, the node and data remain alive until the last handle is
    /// closed (deferred reclaim).  If there are no open handles, the node
    /// and data are reclaimed immediately.
    ///
    /// # Errors
    ///
    /// * `InvalidPath` if the path is root `/`.
    /// * `IsDirectory` if the target is a directory.
    /// * `NotFound` if the path does not exist.
    pub fn unlink(&mut self, path: &NormalizedPath) -> VfsResult<()> {
        if path.is_root() {
            return Err(VfsError::InvalidPath);
        }
        let id = self.lookup(path)?;
        let node = self.get_node(id)?;
        if node.is_directory() {
            return Err(VfsError::IsDirectory);
        }
        // Remove from parent's children list.
        let parent_id = node.parent_id;
        if let Ok(parent) = self.get_node_mut(parent_id) {
            for child in parent.children.iter_mut() {
                if *child == Some(id) {
                    *child = None;
                    parent.children_len = parent.children_len.saturating_sub(1);
                    break;
                }
            }
        }
        // Decrement link count.
        let node = self.get_node_mut(id)?;
        node.link_count = node.link_count.saturating_sub(1);

        // If no open handles, reclaim immediately.
        if node.open_count == 0 {
            self.reclaim_node(id)?;
        }
        Ok(())
    }

    /// Remove an empty directory.
    ///
    /// The directory entry is removed immediately. If the directory has open
    /// handles, the node remains alive until the last handle is closed
    /// (deferred reclaim). If there are no open handles, the node is
    /// reclaimed immediately.
    ///
    /// # Errors
    ///
    /// * `InvalidPath` if the path is root `/`.
    /// * `NotDirectory` if the target is not a directory.
    /// * `NotFound` if the path does not exist.
    pub fn rmdir(&mut self, path: &NormalizedPath) -> VfsResult<()> {
        if path.is_root() {
            return Err(VfsError::InvalidPath);
        }
        let id = self.lookup(path)?;
        let node = self.get_node(id)?;
        if !node.is_directory() {
            return Err(VfsError::NotDirectory);
        }
        // Check if directory is empty.
        if node.children_len > 0 {
            return Err(VfsError::DirectoryNotEmpty);
        }
        // Remove from parent's children list.
        let parent_id = node.parent_id;
        if let Ok(parent) = self.get_node_mut(parent_id) {
            for child in parent.children.iter_mut() {
                if *child == Some(id) {
                    *child = None;
                    parent.children_len = parent.children_len.saturating_sub(1);
                    break;
                }
            }
        }
        // Decrement link count.
        let node = self.get_node_mut(id)?;
        node.link_count = node.link_count.saturating_sub(1);

        // If no open handles, reclaim immediately.
        if node.open_count == 0 {
            self.reclaim_node(id)?;
        }
        Ok(())
    }

    /// Rename (move) a node from `old_path` to `new_path`.
    ///
    /// Both paths must be in the same filesystem (this is enforced by the
    /// caller — the driver/server ensures they resolve to the same mount).
    ///
    /// # Errors
    ///
    /// * `InvalidPath` if either path is root.
    /// * `NotFound` if `old_path` does not exist or `new_path`'s parent does not exist.
    /// * `AlreadyExists` if `new_path` already exists.
    /// * `NotDirectory` if the new parent is not a directory.
    /// * `PathTooLong` if the target name exceeds `VFS_MOCK_MAX_NAME_LEN`.
    /// * `InvalidPath` if trying to rename a directory into itself.
    pub fn rename(
        &mut self,
        old_path: &NormalizedPath,
        new_path: &NormalizedPath,
    ) -> VfsResult<()> {
        if old_path.is_root() || new_path.is_root() {
            return Err(VfsError::InvalidPath);
        }

        let old_id = self.lookup(old_path)?;

        // Same-path rename is a no-op.
        if old_path == new_path {
            return Ok(());
        }

        // Forbid renaming a directory into itself or below itself.
        {
            let old_node = self.get_node(old_id)?;
            if old_node.is_directory() && new_path.starts_with(old_path) {
                return Err(VfsError::InvalidPath);
            }
        }

        // Target must not already exist.
        if self.lookup(new_path).is_ok() {
            return Err(VfsError::AlreadyExists);
        }

        // Find new parent and name.
        let (new_parent_id, new_name) = self.find_parent_and_name(new_path)?;

        // Atomicity: validate new parent capacity BEFORE removing from old parent.
        self.check_dir_has_room(new_parent_id)?;

        // Record old parent id before mutating.
        let old_parent_id = {
            let old_node = self.get_node(old_id)?;
            old_node.parent_id
        };

        // Remove from old parent's children.
        if let Ok(old_parent) = self.get_node_mut(old_parent_id) {
            Self::remove_child(old_parent, old_id);
        }

        // Update node's name and parent. `find_parent_and_name` above
        // already refused a >64-byte target name with `PathTooLong`
        // before any mutation, so this copy is exact — never truncated.
        {
            let node = self.get_node_mut(old_id)?;
            node.parent_id = new_parent_id;
            node.name[..new_name.len()].copy_from_slice(new_name);
            node.name_len = new_name.len() as u16;
        }

        // Add to new parent's children.
        self.add_child(new_parent_id, old_id)?;

        Ok(())
    }

    // ===================================================================
    // Helpers
    // ===================================================================

    fn alloc_node(&mut self) -> VfsResult<MockNodeId> {
        // Scan for the first free slot (skip 0 = INVALID, 1 = root).
        for slot in 2..VFS_MOCK_MAX_NODES {
            if self.nodes[slot].is_none() {
                return Ok(MockNodeId::new(slot as u16));
            }
        }
        Err(VfsError::NoSpace)
    }

    fn alloc_data_slot(&mut self, owner: MockNodeId) -> VfsResult<u16> {
        for (i, slot) in self.data_slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(DataSlot::new(owner));
                return Ok(i as u16);
            }
        }
        Err(VfsError::NoSpace)
    }

    pub(crate) fn find_child(&self, parent_id: MockNodeId, name: &[u8]) -> Option<MockNodeId> {
        let parent = self.get_node(parent_id).ok()?;
        for child_opt in &parent.children {
            if let Some(child_id) = *child_opt {
                if let Ok(child) = self.get_node(child_id) {
                    if child.name_as_bytes() == Some(name) {
                        return Some(child_id);
                    }
                }
            }
        }
        None
    }

    fn add_child(&mut self, parent_id: MockNodeId, child_id: MockNodeId) -> VfsResult<()> {
        let parent = self.get_node_mut(parent_id)?;
        for slot in parent.children.iter_mut() {
            if slot.is_none() {
                *slot = Some(child_id);
                parent.children_len += 1;
                return Ok(());
            }
        }
        Err(VfsError::NoSpace)
    }

    fn find_parent_and_name<'a>(
        &self,
        path: &'a NormalizedPath,
    ) -> VfsResult<(MockNodeId, &'a [u8])> {
        let mut comps: [&[u8]; 128] = [&[]; 128];
        let mut comp_count = 0usize;
        for comp in path.components() {
            let name = comp.as_bytes();
            if !name.is_empty() {
                comps[comp_count] = name;
                comp_count += 1;
            }
        }
        if comp_count == 0 {
            return Err(VfsError::InvalidPath);
        }
        let parent_id = if comp_count == 1 {
            MockNodeId::new(1)
        } else {
            let mut current = MockNodeId::new(1);
            for name in comps.iter().take(comp_count - 1) {
                match self.find_child(current, name) {
                    Some(id) => current = id,
                    None => return Err(VfsError::NotFound),
                }
            }
            current
        };
        let parent = self.get_node(parent_id)?;
        if !parent.is_directory() {
            return Err(VfsError::NotDirectory);
        }
        let name = comps[comp_count - 1];
        if name.len() > VFS_MOCK_MAX_NAME_LEN {
            return Err(VfsError::PathTooLong);
        }
        Ok((parent_id, name))
    }

    fn check_dir_has_room(&self, dir_id: MockNodeId) -> VfsResult<()> {
        let dir = self.get_node(dir_id)?;
        if dir.children_len as usize >= VFS_MOCK_MAX_DIR_ENTRIES {
            return Err(VfsError::NoSpace);
        }
        Ok(())
    }

    /// Remove `child_id` from `parent_id`'s children list.
    fn remove_child(parent: &mut MockFsNode, child_id: MockNodeId) {
        for slot in parent.children.iter_mut() {
            if *slot == Some(child_id) {
                *slot = None;
                parent.children_len = parent.children_len.saturating_sub(1);
                return;
            }
        }
    }

    /// Increment open_count on a node.
    pub fn open_node(&mut self, id: MockNodeId) -> VfsResult<()> {
        let node = self.get_node_mut(id)?;
        node.open_count = node.open_count.saturating_add(1);
        Ok(())
    }

    /// Decrement open_count on a node.
    ///
    /// If both `open_count` and `link_count` are zero, the node and its
    /// data slot are reclaimed immediately.
    pub fn close_node(&mut self, id: MockNodeId) -> VfsResult<()> {
        let should_reclaim = {
            let node = self.get_node_mut(id)?;
            node.open_count = node.open_count.saturating_sub(1);
            node.open_count == 0 && node.link_count == 0
        };
        if should_reclaim {
            self.reclaim_node(id)?;
        }
        Ok(())
    }

    /// Reclaim a node and its data slot.
    fn reclaim_node(&mut self, id: MockNodeId) -> VfsResult<()> {
        if let Ok(node) = self.get_node(id) {
            let data_idx = node.data_idx;
            if data_idx < NO_DATA_SLOT {
                self.data_slots[data_idx as usize] = None;
            }
        }
        self.nodes[id.0 as usize] = None;
        Ok(())
    }
}

impl Default for InMemoryMockFs {
    fn default() -> Self {
        Self::new()
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::normalize_path_bytes;

    fn np(path: &str) -> NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    // -- creation / basics ---------------------------------------------------

    #[test]
    fn test_root_exists() {
        let fs = InMemoryMockFs::new();
        assert_eq!(fs.len(), 1);
        assert!(fs.exists(&np("/")));
    }

    #[test]
    fn test_create_dir_at_root() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_dir(
                &np("/etc"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(id.is_valid());
        assert_eq!(fs.len(), 2);
        assert!(fs.exists(&np("/etc")));
    }

    #[test]
    fn test_create_nested_dir() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/usr"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs
            .create_dir(
                &np("/usr/bin"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(id.is_valid());
        assert!(fs.exists(&np("/usr/bin")));
    }

    #[test]
    fn test_create_file() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/config"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(id.is_valid());
        assert!(fs.exists(&np("/config")));
        let node = fs.get_node(id).unwrap();
        assert_eq!(node.size, 4);
    }

    #[test]
    fn test_create_file_with_data() {
        let mut fs = InMemoryMockFs::new();
        let data = b"hello world";
        let id = fs
            .create_file(
                &np("/greeting"),
                FileMode::new_regular(0o644),
                data,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let node = fs.get_node(id).unwrap();
        assert_eq!(node.size, 11);
        let mut buf = [0u8; 11];
        fs.read_data(id, 0, &mut buf).unwrap();
        assert_eq!(&buf, data);
    }

    #[test]
    fn test_duplicate_create_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/data"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let result = fs.create_dir(
            &np("/data"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_create_in_nonexistent_parent_fails() {
        let mut fs = InMemoryMockFs::new();
        let result = fs.create_dir(
            &np("/a/b/c"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::NotFound));
    }

    #[test]
    fn test_create_inside_file_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let result = fs.create_dir(
            &np("/f/sub"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::NotDirectory));
    }

    #[test]
    fn test_lookup_root() {
        let fs = InMemoryMockFs::new();
        assert_eq!(fs.lookup(&np("/")).unwrap(), MockNodeId::new(1));
    }

    #[test]
    fn test_lookup_file() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/etc"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/etc/passwd"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/etc/passwd")).unwrap();
        assert!(id.is_valid());
    }

    #[test]
    fn test_lookup_nonexistent_fails() {
        let fs = InMemoryMockFs::new();
        assert_eq!(fs.lookup(&np("/nonexistent")), Err(VfsError::NotFound));
    }

    #[test]
    fn test_stat_directory() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/var"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/var")).unwrap();
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.file_type, FileType::Dir);
    }

    #[test]
    fn test_stat_file() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/file.txt"),
            FileMode::new_regular(0o644),
            b"hello",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/file.txt")).unwrap();
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 5);
    }

    #[test]
    fn test_file_too_large_fails() {
        let mut fs = InMemoryMockFs::new();
        let big = [0u8; VFS_MOCK_MAX_FILE_SIZE + 1];
        let result = fs.create_file(
            &np("/big"),
            FileMode::new_regular(0o644),
            &big,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::FileTooLarge));
    }

    #[test]
    fn test_file_sizes_300_1000_4096_round_trip_at_cap() {
        // The lifted cap is the coherent wire/memory bound.
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        assert_eq!(
            VFS_MOCK_MAX_FILE_SIZE,
            crate::memory::VFS_MAX_MOCK_REGION_SIZE
        );
        assert_eq!(
            VFS_MOCK_MAX_FILE_SIZE,
            crate::wire_transport::WIRE_DATA_MAX_LEN
        );

        let mut fs = InMemoryMockFs::new();
        for size in [300usize, 1000, 4096] {
            let data: std::vec::Vec<u8> =
                (0..size).map(|i| ((i * 31 + size) % 256) as u8).collect();
            let path = np(&std::format!("/f{size}"));
            fs.create_file(
                &path,
                FileMode::new_regular(0o644),
                &data,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
            let id = fs.lookup(&path).unwrap();
            assert_eq!(fs.file_size(id).unwrap(), size as u64);
            let mut buf = std::vec![0u8; size];
            assert_eq!(fs.read_data(id, 0, &mut buf).unwrap(), size as u64);
            assert_eq!(buf, data);
        }

        // A write crossing the lifted cap fails typed and leaves
        // the file byte-identical.
        let id = fs.lookup(&np("/f4096")).unwrap();
        assert_eq!(fs.write_data(id, 4096, b"x"), Err(VfsError::FileTooLarge));
        assert_eq!(fs.file_size(id).unwrap(), 4096);
    }

    #[test]
    fn test_rejected_oversize_write_does_not_consume_data_slot() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/empty"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/empty")).unwrap();
        let big = std::vec![0u8; VFS_MOCK_MAX_FILE_SIZE + 1];
        assert_eq!(fs.write_data(id, 0, &big), Err(VfsError::FileTooLarge));
        // No slot was allocated for the rejected write.
        assert_eq!(fs.get_node(id).unwrap().data_idx, NO_DATA_SLOT);
        assert_eq!(fs.file_size(id).unwrap(), 0);
        // A refused write past the cap offset consumes no slot either.
        assert_eq!(fs.write_data(id, 5000, b"x"), Err(VfsError::FileTooLarge));
        assert_eq!(fs.get_node(id).unwrap().data_idx, NO_DATA_SLOT);
        assert_eq!(fs.file_size(id).unwrap(), 0);
    }

    #[test]
    fn test_cap_boundary_crossing_write_refused_unchanged() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/full"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/full")).unwrap();
        // Exactly at the cap: accepted, byte-identical.
        let pattern: std::vec::Vec<u8> = (0..4096).map(|i| (i % 251) as u8).collect();
        assert_eq!(fs.write_data(id, 0, &pattern).unwrap(), 4096);
        let mut readback = std::vec![0u8; 4096];
        assert_eq!(fs.read_data(id, 0, &mut readback).unwrap(), 4096);
        assert_eq!(readback, pattern);

        // Crossing by one (offset 4095, len 2): typed refusal, no
        // partial write and no truncate-copy; bytes unchanged.
        assert_eq!(fs.write_data(id, 4095, b"XY"), Err(VfsError::FileTooLarge));
        assert_eq!(fs.file_size(id).unwrap(), 4096);
        let mut readback = std::vec![0u8; 4096];
        assert_eq!(fs.read_data(id, 0, &mut readback).unwrap(), 4096);
        assert_eq!(readback, pattern);

        // One byte over the cap from offset 0: same refusal.
        assert_eq!(
            fs.write_data(id, 0, &std::vec![0u8; 4097]),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(fs.file_size(id).unwrap(), 4096);

        // An offset beyond the cap refuses any write.
        assert_eq!(fs.write_data(id, 5000, b"x"), Err(VfsError::FileTooLarge));
        assert_eq!(fs.file_size(id).unwrap(), 4096);
        let mut readback = std::vec![0u8; 4096];
        assert_eq!(fs.read_data(id, 0, &mut readback).unwrap(), 4096);
        assert_eq!(readback, pattern);

        // Reads at and past EOF return zero bytes.
        let mut buf = [0u8; 16];
        assert_eq!(fs.read_data(id, 4096, &mut buf).unwrap(), 0);
        assert_eq!(fs.read_data(id, 9999, &mut buf).unwrap(), 0);
    }

    // -- read / write / truncate -------------------------------------------

    #[test]
    fn test_read_file_data() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"0123456789",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let mut buf = [0u8; 10];
        let n = fs.read_data(id, 0, &mut buf).unwrap();
        assert_eq!(n, 10);
        assert_eq!(&buf, b"0123456789");
    }

    #[test]
    fn test_read_partial() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"0123456789",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let mut buf = [0u8; 5];
        let n = fs.read_data(id, 2, &mut buf).unwrap();
        assert_eq!(n, 5);
        assert_eq!(&buf, b"23456");
    }

    #[test]
    fn test_read_eof_returns_zero() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"abc",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let mut buf = [0u8; 10];
        let n = fs.read_data(id, 10, &mut buf).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn test_write_increases_size() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let n = fs.write_data(id, 0, b"hello").unwrap();
        assert_eq!(n, 5);
        assert_eq!(fs.file_size(id).unwrap(), 5);
    }

    #[test]
    fn test_write_at_offset() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"0123456789",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        fs.write_data(id, 5, b"ABCDE").unwrap();
        let mut buf = [0u8; 10];
        fs.read_data(id, 0, &mut buf).unwrap();
        assert_eq!(&buf, b"01234ABCDE");
    }

    #[test]
    fn test_write_beyond_max_size_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let big = [0u8; VFS_MOCK_MAX_FILE_SIZE + 1];
        let result = fs.write_data(id, 0, &big);
        assert_eq!(result, Err(VfsError::FileTooLarge));
    }

    #[test]
    fn test_write_beyond_max_size_after_offset_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        let big = [0u8; VFS_MOCK_MAX_FILE_SIZE];
        // Write at offset 1 should exceed max size.
        let result = fs.write_data(id, 1, &big);
        assert_eq!(result, Err(VfsError::FileTooLarge));
    }

    // -- mount-related tests ------------------------------------------------

    #[test]
    fn test_lookup_relative_path_via_mount() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/home"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/home/user.txt"),
            FileMode::new_regular(0o644),
            b"data",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert!(fs.exists(&np("/home/user.txt")));
    }

    #[test]
    fn test_create_dir_limits() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/a"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert!(fs.exists(&np("/a")));
    }

    // -- deep path ---------------------------------------------------------

    #[test]
    fn test_deep_path() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/a"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_dir(
            &np("/a/b"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_dir(
            &np("/a/b/c"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/a/b/c/d"),
            FileMode::new_regular(0o644),
            b"deep",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/a/b/c/d")).unwrap();
        assert!(id.is_valid());
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.size, 4);
    }

    // -- read_dir_entry ----------------------------------------------------

    #[test]
    fn test_read_dir_entry_root_empty() {
        let fs = InMemoryMockFs::new();
        let root = fs.lookup(&np("/")).unwrap();
        assert!(fs.read_dir_entry(root, 0).unwrap().is_none());
    }

    #[test]
    fn test_read_dir_entry_root_entries() {
        let mut fs = InMemoryMockFs::new();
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
        fs.create_dir(
            &np("/sub"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let root = fs.lookup(&np("/")).unwrap();

        let e0 = fs.read_dir_entry(root, 0).unwrap().unwrap();
        assert_eq!(e0.name_len, 1);
        assert_eq!(&e0.name[..1], b"a");
        assert_eq!(e0.file_type, FileType::File);

        let e1 = fs.read_dir_entry(root, 1).unwrap().unwrap();
        assert_eq!(&e1.name[..1], b"b");
        assert_eq!(e1.file_type, FileType::File);

        let e2 = fs.read_dir_entry(root, 2).unwrap().unwrap();
        assert_eq!(&e2.name[..3], b"sub");
        assert_eq!(e2.file_type, FileType::Dir);

        assert!(fs.read_dir_entry(root, 3).unwrap().is_none());
    }

    #[test]
    fn test_read_dir_entry_nonexistent_node_fails() {
        let fs = InMemoryMockFs::new();
        let bad = MockNodeId::new(999);
        assert_eq!(fs.read_dir_entry(bad, 0), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_read_dir_entry_on_file_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/f")).unwrap();
        assert_eq!(fs.read_dir_entry(id, 0), Err(VfsError::NotDirectory));
    }

    #[test]
    fn test_read_dir_entry_subdir() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/sub"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/sub/x"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let sub = fs.lookup(&np("/sub")).unwrap();
        let e0 = fs.read_dir_entry(sub, 0).unwrap().unwrap();
        assert_eq!(&e0.name[..1], b"x");
        assert!(fs.read_dir_entry(sub, 1).unwrap().is_none());
    }

    // =====================================================================
    //  Fase 4C — Mutable directory operations
    // =====================================================================

    // -- unlink -----------------------------------------------------------

    #[test]
    fn test_unlink_file() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"data",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert!(fs.exists(&np("/f")));
        fs.unlink(&np("/f")).unwrap();
        assert!(!fs.exists(&np("/f")));
        assert_eq!(fs.len(), 1); // only root remains
    }

    #[test]
    fn test_unlink_nonexistent_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(fs.unlink(&np("/nonexistent")), Err(VfsError::NotFound));
    }

    #[test]
    fn test_unlink_root_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(fs.unlink(&np("/")), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_unlink_directory_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/d"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(fs.unlink(&np("/d")), Err(VfsError::IsDirectory));
    }

    // -- rename -----------------------------------------------------------

    #[test]
    fn test_rename_file() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/old"),
            FileMode::new_regular(0o644),
            b"data",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.rename(&np("/old"), &np("/new")).unwrap();
        assert!(!fs.exists(&np("/old")));
        assert!(fs.exists(&np("/new")));
        let id = fs.lookup(&np("/new")).unwrap();
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.size, 4);
    }

    #[test]
    fn test_rename_directory_keeps_children() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/olddir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/olddir/child"),
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.rename(&np("/olddir"), &np("/newdir")).unwrap();
        assert!(!fs.exists(&np("/olddir")));
        assert!(fs.exists(&np("/newdir")));
        assert!(fs.exists(&np("/newdir/child")));
    }

    #[test]
    fn test_rename_to_existing_fails() {
        let mut fs = InMemoryMockFs::new();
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
        assert_eq!(
            fs.rename(&np("/a"), &np("/b")),
            Err(VfsError::AlreadyExists)
        );
    }

    #[test]
    fn test_rename_nonexistent_old_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(
            fs.rename(&np("/nonexistent"), &np("/new")),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_rename_nonexistent_parent_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/a"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(
            fs.rename(&np("/a"), &np("/nonexistent/b")),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_rename_root_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(fs.rename(&np("/"), &np("/new")), Err(VfsError::InvalidPath));
        assert_eq!(fs.rename(&np("/a"), &np("/")), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_rename_directory_into_self_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(
            fs.rename(&np("/dir"), &np("/dir/sub")),
            Err(VfsError::InvalidPath)
        );
    }

    #[test]
    fn test_open_close_node_tracking() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 0);

        fs.open_node(id).unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 1);

        fs.open_node(id).unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 2);

        fs.close_node(id).unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 1);

        fs.close_node(id).unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 0);
    }

    #[test]
    fn test_unlink_deferred_reclaim() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(fs.node_exists(id));

        // Unlink while open → node stays alive.
        fs.open_node(id).unwrap();
        fs.unlink(&np("/f")).unwrap();
        assert!(fs.node_exists(id));

        // Close → both counts zero, node reclaimed.
        fs.close_node(id).unwrap();
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_unlink_immediate_reclaim() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(fs.node_exists(id));

        // Unlink while closed → node reclaimed immediately.
        fs.unlink(&np("/f")).unwrap();
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_reclaim_frees_data_slot() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"some data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        // Check data slot is occupied.
        let data_idx = fs.get_node(id).unwrap().data_idx;
        assert!(data_idx < crate::fs_mock::NO_DATA_SLOT);

        // Unlink while closed → reclaim frees data slot.
        fs.unlink(&np("/f")).unwrap();
        assert!(!fs.node_exists(id));

        // Data slot should now be free.
        assert!(fs.data_slots[data_idx as usize].is_none());
    }

    #[test]
    fn test_rename_same_path_noop() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        // Same path rename should succeed without errors.
        fs.rename(&np("/f"), &np("/f")).unwrap();
        assert!(fs.node_exists(fs.lookup(&np("/f")).unwrap()));
    }

    #[test]
    fn test_alloc_node_reuses_freed_slots() {
        let mut fs = InMemoryMockFs::new();
        let id1 = fs
            .create_file(
                &np("/a"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let id2 = fs
            .create_file(
                &np("/b"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_ne!(id1.0, id2.0);

        // Unlink /a (reclaims the slot).
        fs.unlink(&np("/a")).unwrap();
        assert!(!fs.node_exists(id1));

        // Create /c → should reuse slot 2 (or whichever /a used).
        let id3 = fs
            .create_file(
                &np("/c"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(id3.0, id1.0);
    }

    #[test]
    fn test_recreate_same_path_while_old_open() {
        let mut fs = InMemoryMockFs::new();
        let id1 = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"old",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        // Keep old file open
        fs.open_node(id1).unwrap();

        // Unlink
        fs.unlink(&np("/f")).unwrap();

        // Recreate same path - should get a NEW node
        let id2 = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"new",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        // Open the NEW file so it stays alive on unlink
        fs.open_node(id2).unwrap();

        assert_ne!(id1.0, id2.0); // Different node IDs
        assert!(fs.node_exists(id1)); // Old node still alive (open)
        assert!(fs.node_exists(id2)); // New node exists

        // Read via old node should return old data
        let mut buf = [0u8; 16];
        let n = fs.read_data(id1, 0, &mut buf).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3], b"old");

        // Read via new node should return new data
        let n = fs.read_data(id2, 0, &mut buf).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf[..3], b"new");

        // Close old handle - old node should be reclaimed
        fs.close_node(id1).unwrap();
        assert!(!fs.node_exists(id1));

        // New node should still exist (link_count = 1, open_count = 1)
        assert!(fs.node_exists(id2));

        // Unlink new file - should keep node alive (open_count = 1)
        fs.unlink(&np("/f")).unwrap();
        assert!(fs.node_exists(id2));

        // Close new handle - should be reclaimed
        fs.close_node(id2).unwrap();
        assert!(!fs.node_exists(id2));
    }

    #[test]
    fn test_rename_open_file_preserves_handle() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/old"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        // Open the file
        fs.open_node(id).unwrap();

        // Rename
        fs.rename(&np("/old"), &np("/new")).unwrap();

        // Old path should not exist
        assert!(!fs.exists(&np("/old")));
        // New path should exist and point to same node
        assert_eq!(fs.lookup(&np("/new")).unwrap(), id);

        // Handle should still work
        let mut buf = [0u8; 16];
        let n = fs.read_data(id, 0, &mut buf).unwrap();
        assert_eq!(n, 4);
        assert_eq!(&buf[..4], b"data");

        // Stat via handle should work
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.size, 4);
        assert_eq!(st.link_count, 1);

        // Close handle
        fs.close_node(id).unwrap();
    }

    #[test]
    fn test_rename_open_directory_preserves_handle_and_readdir() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir/child"),
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let dir_id = fs.lookup(&np("/dir")).unwrap();

        // Open directory
        fs.open_node(dir_id).unwrap();

        // Rename directory
        fs.rename(&np("/dir"), &np("/renamed")).unwrap();

        // Old path gone, new path exists
        assert!(!fs.exists(&np("/dir")));
        assert!(fs.exists(&np("/renamed")));
        assert!(fs.exists(&np("/renamed/child")));

        // Handle still valid - can read dir entries
        let entry = fs.read_dir_entry(dir_id, 0).unwrap().unwrap();
        assert_eq!(entry.file_type, FileType::File);
        assert_eq!(&entry.name[..1], b"c"); // "child"

        // Close handle
        fs.close_node(dir_id).unwrap();
    }

    #[test]
    fn test_failed_rename_does_not_change_tree() {
        let mut fs = InMemoryMockFs::new();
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

        let nodes_before = fs.len();

        // Try to rename to existing target - should fail
        assert_eq!(
            fs.rename(&np("/a"), &np("/b")),
            Err(VfsError::AlreadyExists)
        );

        // Tree should be unchanged
        assert!(fs.exists(&np("/a")));
        assert!(fs.exists(&np("/b")));
        assert_eq!(fs.len(), nodes_before);

        // Try to rename to nonexistent parent - should fail
        assert_eq!(
            fs.rename(&np("/a"), &np("/nonexistent/c")),
            Err(VfsError::NotFound)
        );

        // Tree unchanged
        assert!(fs.exists(&np("/a")));
        assert!(fs.exists(&np("/b")));
        assert_eq!(fs.len(), nodes_before);

        // Try to rename directory into itself
        fs.create_dir(
            &np("/d"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(
            fs.rename(&np("/d"), &np("/d/sub")),
            Err(VfsError::InvalidPath)
        );
        assert!(fs.exists(&np("/d")));
        assert!(!fs.exists(&np("/d/sub")));
    }

    #[test]
    fn test_link_count_zero_after_unlink_open() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        // Open the file
        fs.open_node(id).unwrap();

        // Unlink while open
        fs.unlink(&np("/f")).unwrap();

        // link_count should be 0 (unlinked), but node still exists (open)
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.link_count, 0);

        // Close - node should be reclaimed
        fs.close_node(id).unwrap();
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_rename_preserves_node_and_data_slot_count() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/a"),
            FileMode::new_regular(0o644),
            b"data",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let nodes_before = fs.len();
        let data_slots_before = fs.data_slots.iter().filter(|s| s.is_some()).count();

        // Rename
        fs.rename(&np("/a"), &np("/b")).unwrap();

        // Counts unchanged
        assert_eq!(fs.len(), nodes_before);
        let data_slots_after = fs.data_slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(data_slots_after, data_slots_before);
    }

    #[test]
    fn test_exhaustion_and_recovery_nodes() {
        let mut fs = InMemoryMockFs::new();

        // Fill all node slots in root directory (root uses slot 1, alloc_node scans 2..VFS_MOCK_MAX_NODES)
        // But root directory only has VFS_MOCK_MAX_DIR_ENTRIES = 8 entries
        let max_nodes = VFS_MOCK_MAX_DIR_ENTRIES; // 8 entries in root
        let mut ids = [MockNodeId::INVALID; 16];
        let names = ["/f0", "/f1", "/f2", "/f3", "/f4", "/f5", "/f6", "/f7"];
        for (i, name) in names.iter().enumerate() {
            let id = fs
                .create_file(
                    &np(name),
                    FileMode::new_regular(0o644),
                    b"",
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            ids[i] = id;
        }
        assert_eq!(fs.len(), max_nodes + 1); // +1 for root

        // Next create should fail
        assert_eq!(
            fs.create_file(
                &np("/full"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID
            ),
            Err(VfsError::NoSpace)
        );

        // Unlink one - should reclaim slot
        fs.unlink(&np("/f0")).unwrap();
        assert_eq!(fs.len(), max_nodes);

        // Now create should succeed and reuse slot
        let id = fs
            .create_file(
                &np("/new"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.len(), max_nodes + 1);
        // Should have reused the freed slot
        assert_eq!(id.0, ids[0].0);
    }

    #[test]
    fn test_exhaustion_and_recovery_data_slots() {
        let mut fs = InMemoryMockFs::new();

        // Fill all data slots (VFS_MOCK_MAX_FILE_DATA = 8)
        let mut ids = [MockNodeId::INVALID; 8];
        let names = ["/f0", "/f1", "/f2", "/f3", "/f4", "/f5", "/f6", "/f7"];
        for (i, name) in names.iter().enumerate() {
            let id = fs
                .create_file(
                    &np(name),
                    FileMode::new_regular(0o644),
                    b"data",
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            ids[i] = id;
        }

        // Next create with data should fail
        assert_eq!(
            fs.create_file(
                &np("/full"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID
            ),
            Err(VfsError::NoSpace)
        );

        // Unlink one - data slot reclaimed
        fs.unlink(&np("/f0")).unwrap();

        // Create with data should succeed and reuse slot
        let id = fs
            .create_file(
                &np("/new"),
                FileMode::new_regular(0o644),
                b"x",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert!(fs.node_exists(id));
    }

    #[test]
    fn test_unlink_open_then_close_recovers_capacity() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        let nodes_before = fs.len();

        // Open and unlink - node stays
        fs.open_node(id).unwrap();
        fs.unlink(&np("/f")).unwrap();
        assert_eq!(fs.len(), nodes_before); // Still counted

        // Close - node reclaimed
        fs.close_node(id).unwrap();
        assert_eq!(fs.len(), nodes_before - 1);
    }

    #[test]
    fn test_double_close_does_not_undercount() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        fs.open_node(id).unwrap();
        fs.open_node(id).unwrap(); // open_count = 2

        fs.close_node(id).unwrap(); // open_count = 1
        fs.close_node(id).unwrap(); // open_count = 0, but link_count = 1, so not reclaimed
        assert!(fs.node_exists(id));

        // Double close should fail or be no-op (saturating_sub prevents underflow)
        // Our close_node returns Ok(()) even if already closed (saturating_sub)
        fs.close_node(id).unwrap(); // Should not panic, open_count stays 0
        assert!(fs.node_exists(id)); // Still exists because link_count = 1
    }

    #[test]
    fn test_stat_after_unlink_open_shows_zero_links() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        fs.open_node(id).unwrap();
        fs.unlink(&np("/f")).unwrap();

        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.link_count, 0);
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 4);
    }

    #[test]
    fn test_write_seek_after_unlink_open() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"old",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();

        fs.open_node(id).unwrap();
        fs.unlink(&np("/f")).unwrap();

        // Write via node ID (simulating handle write)
        fs.write_data(id, 0, b"newdata").unwrap();
        assert_eq!(fs.file_size(id).unwrap(), 7);

        // Seek and read back
        let mut buf = [0u8; 16];
        fs.read_data(id, 0, &mut buf).unwrap();
        assert_eq!(&buf[..7], b"newdata");
    }

    #[test]
    fn test_rename_open_directory_preserves_handle() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir/child"),
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let dir_id = fs.lookup(&np("/dir")).unwrap();
        fs.open_node(dir_id).unwrap();

        // Rename while directory is open
        fs.rename(&np("/dir"), &np("/renamed")).unwrap();

        // Old path gone, new path exists
        assert!(!fs.exists(&np("/dir")));
        assert!(fs.exists(&np("/renamed")));
        let new_dir_id = fs.lookup(&np("/renamed")).unwrap();
        assert_eq!(dir_id.0, new_dir_id.0);

        // Child still accessible via new path
        assert!(fs.exists(&np("/renamed/child")));

        // Directory entry reading still works via node ID
        let entry = fs.read_dir_entry(dir_id, 0).unwrap();
        assert!(entry.is_some());
        let e = entry.unwrap();
        assert_eq!(&e.name[..e.name_len as usize], b"child");

        fs.close_node(dir_id).unwrap();
        // Directory still linked (link_count = 1), so not reclaimed
        assert!(fs.node_exists(dir_id));
    }

    #[test]
    fn test_failed_rename_does_not_mutate_tree() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir1"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir1/a"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_dir(
            &np("/dir2"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir2/b"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let nodes_before = fs.len();

        // Try to rename into existing target - should fail
        let result = fs.rename(&np("/dir1/a"), &np("/dir2/b"));
        assert_eq!(result, Err(VfsError::AlreadyExists));

        // Tree should be unchanged
        assert_eq!(fs.len(), nodes_before);
        assert!(fs.exists(&np("/dir1/a")));
        assert!(fs.exists(&np("/dir2/b")));
        assert!(!fs.exists(&np("/dir2/a"))); // New name should not exist

        // Try to rename directory into itself - should fail
        let result = fs.rename(&np("/dir1"), &np("/dir1/sub"));
        assert_eq!(result, Err(VfsError::InvalidPath));

        // Tree unchanged
        assert_eq!(fs.len(), nodes_before);
        assert!(fs.exists(&np("/dir1")));
        assert!(fs.exists(&np("/dir1/a")));
    }

    #[test]
    fn test_rename_does_not_change_node_or_slot_count() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir/f1"),
            FileMode::new_regular(0o644),
            b"data1",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir/f2"),
            FileMode::new_regular(0o644),
            b"data2",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();

        let nodes_before = fs.len();
        let data_slots_before = fs.data_slots.iter().filter(|s| s.is_some()).count();

        // Rename file
        fs.rename(&np("/dir/f1"), &np("/dir/f1_renamed")).unwrap();

        assert_eq!(fs.len(), nodes_before);
        let data_slots_after = fs.data_slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(data_slots_after, data_slots_before);

        // Rename directory
        fs.rename(&np("/dir"), &np("/dir_renamed")).unwrap();

        assert_eq!(fs.len(), nodes_before);
        let data_slots_after2 = fs.data_slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(data_slots_after2, data_slots_before);

        // Both files should still be accessible
        assert!(fs.exists(&np("/dir_renamed/f1_renamed")));
        assert!(fs.exists(&np("/dir_renamed/f2")));
    }

    #[test]
    fn test_alloc_node_reuses_freed_slot_after_unlink_open_close() {
        let mut fs = InMemoryMockFs::new();
        let id1 = fs
            .create_file(
                &np("/f"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        fs.open_node(id1).unwrap();
        fs.unlink(&np("/f")).unwrap(); // link_count=0, open_count=1
        fs.close_node(id1).unwrap(); // both zero -> reclaim
        assert!(!fs.node_exists(id1));
        let id2 = fs
            .create_file(
                &np("/g"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        // Should reuse the freed slot
        assert_eq!(id2.0, id1.0);
    }

    // ========================================================================
    // Fase 4E: rmdir tests
    // ========================================================================

    #[test]
    fn test_rmdir_empty_dir_works() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/empty"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.rmdir(&np("/empty")).unwrap();
        assert!(!fs.exists(&np("/empty")));
    }

    #[test]
    fn test_rmdir_root_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(fs.rmdir(&np("/")), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_rmdir_file_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/f"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(fs.rmdir(&np("/f")), Err(VfsError::NotDirectory));
    }

    #[test]
    fn test_rmdir_nonexistent_fails() {
        let mut fs = InMemoryMockFs::new();
        assert_eq!(fs.rmdir(&np("/nonexistent")), Err(VfsError::NotFound));
    }

    #[test]
    fn test_rmdir_not_empty_fails() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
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
        assert_eq!(fs.rmdir(&np("/dir")), Err(VfsError::DirectoryNotEmpty));
    }

    #[test]
    fn test_rmdir_not_empty_does_not_mutate_tree() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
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
        let nodes_before = fs.len();
        let result = fs.rmdir(&np("/dir"));
        assert_eq!(result, Err(VfsError::DirectoryNotEmpty));
        assert!(fs.exists(&np("/dir")));
        assert!(fs.exists(&np("/dir/file")));
        assert_eq!(fs.len(), nodes_before);
    }

    #[test]
    fn test_rmdir_closed_dir_reclaims_immediately() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/dir")).unwrap();
        assert!(fs.node_exists(id));
        fs.rmdir(&np("/dir")).unwrap();
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_rmdir_open_dir_deferred_reclaim() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/dir")).unwrap();
        assert!(fs.node_exists(id));
        fs.open_node(id).unwrap();
        fs.rmdir(&np("/dir")).unwrap();
        // Node still exists because open_count > 0
        assert!(fs.node_exists(id));
        // link_count should be 0
        assert_eq!(fs.get_node(id).unwrap().link_count, 0);
        // After close, node should be reclaimed
        fs.close_node(id).unwrap();
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_rmdir_open_dir_stat_shows_zero_links() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/dir")).unwrap();
        fs.open_node(id).unwrap();
        fs.rmdir(&np("/dir")).unwrap();
        let st = fs.stat_node(id).unwrap();
        assert_eq!(st.link_count, 0);
        assert_eq!(st.file_type, FileType::Dir);
    }

    #[test]
    fn test_rmdir_open_dir_readdir_returns_eof() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/dir")).unwrap();
        fs.open_node(id).unwrap();
        fs.rmdir(&np("/dir")).unwrap();
        // readdir should return EOF
        let entry = fs.read_dir_entry(id, 0).unwrap();
        assert!(entry.is_none());
    }

    #[test]
    fn test_rmdir_recreate_same_path_while_old_open() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id1 = fs.lookup(&np("/dir")).unwrap();
        fs.open_node(id1).unwrap();
        fs.rmdir(&np("/dir")).unwrap();
        // Recreate same path
        let id2 = fs
            .create_dir(
                &np("/dir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_ne!(id1.0, id2.0); // Different node IDs
        assert!(fs.node_exists(id1)); // Old node still alive (open)
        assert!(fs.node_exists(id2)); // New node exists
                                      // Close old handle
        fs.close_node(id1).unwrap();
        assert!(!fs.node_exists(id1)); // Old node reclaimed
                                       // New dir should still exist
        assert!(fs.node_exists(id2));
        fs.rmdir(&np("/dir")).unwrap();
    }

    #[test]
    fn test_rmdir_double_close_no_undercount() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/dir")).unwrap();
        fs.open_node(id).unwrap();
        fs.open_node(id).unwrap(); // open_count = 2
        fs.close_node(id).unwrap(); // open_count = 1
        fs.close_node(id).unwrap(); // open_count = 0
                                    // Double close should not underflow or panic
        fs.close_node(id).unwrap(); // Should be no-op due to saturating_sub
        assert!(fs.node_exists(id)); // Still exists because link_count = 1
    }

    #[test]
    fn test_rmdir_sibling_unaffected() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir1"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_dir(
            &np("/dir2"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert!(fs.exists(&np("/dir1")));
        assert!(fs.exists(&np("/dir2")));
        fs.rmdir(&np("/dir1")).unwrap();
        assert!(!fs.exists(&np("/dir1")));
        assert!(fs.exists(&np("/dir2")));
    }

    #[test]
    fn test_rmdir_exhaustion_recovery() {
        let mut fs = InMemoryMockFs::new();
        // Create directories until we hit the limit (VFS_MOCK_MAX_DIR_ENTRIES = 8)
        let names = ["/d0", "/d1", "/d2", "/d3", "/d4", "/d5", "/d6", "/d7"];
        for name in names.iter() {
            fs.create_dir(
                &np(name),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        assert_eq!(fs.len(), 9); // 8 dirs + root
                                 // Next create should fail
        assert_eq!(
            fs.create_dir(
                &np("/fail"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID
            ),
            Err(VfsError::NoSpace)
        );
        // Remove one
        fs.rmdir(&np("/d0")).unwrap();
        assert_eq!(fs.len(), 8);
        // Now create should succeed and reuse slot
        let _id = fs
            .create_dir(
                &np("/new"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.len(), 9);
    }

    #[test]
    fn test_rename_then_rmdir_preserves_invariants() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/old"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&np("/old")).unwrap();
        // Rename
        fs.rename(&np("/old"), &np("/new")).unwrap();
        assert!(!fs.exists(&np("/old")));
        assert!(fs.exists(&np("/new")));
        // Rmdir new
        fs.rmdir(&np("/new")).unwrap();
        assert!(!fs.exists(&np("/new")));
        assert!(!fs.node_exists(id));
    }

    #[test]
    fn test_rmdir_after_failed_rename_unchanged() {
        let mut fs = InMemoryMockFs::new();
        fs.create_dir(
            &np("/dir1"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir1/file"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_dir(
            &np("/dir2"),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.create_file(
            &np("/dir2/file"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let nodes_before = fs.len();
        // Try to rename dir1/file to dir2/file (already exists)
        assert_eq!(
            fs.rename(&np("/dir1/file"), &np("/dir2/file")),
            Err(VfsError::AlreadyExists)
        );
        // Tree unchanged
        assert_eq!(fs.len(), nodes_before);
        assert!(fs.exists(&np("/dir1/file")));
        assert!(fs.exists(&np("/dir2/file")));
    }

    // -- >64-byte name refusal pins (wave-20 flag) --------------------------
    //
    // A mock-fs name over `VFS_MOCK_MAX_NAME_LEN` (64) must refuse
    // typed with `PathTooLong` and create no node (in particular no
    // silently truncated 64-byte alias); exactly 64 bytes works.

    #[test]
    fn test_create_file_65char_name_refused_typed_no_node_no_alias() {
        let mut fs = InMemoryMockFs::new();
        // 64 x 'a' + 'b': a truncated copy would alias the 64-'a' name.
        let name65 = std::format!("{}b", "a".repeat(64));
        assert_eq!(name65.len(), 65);
        let result = fs.create_file(
            &np(&std::format!("/{name65}")),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::PathTooLong));
        assert_eq!(fs.len(), 1);
        assert!(fs.lookup(&np(&std::format!("/{name65}"))).is_err());
        assert!(fs
            .lookup(&np(&std::format!("/{}", "a".repeat(64))))
            .is_err());
        assert_eq!(fs.read_dir_entry(MockNodeId::new(1), 0).unwrap(), None);
    }

    #[test]
    fn test_create_dir_65char_name_refused_typed_no_node_no_alias() {
        let mut fs = InMemoryMockFs::new();
        let name65 = std::format!("{}b", "a".repeat(64));
        let result = fs.create_dir(
            &np(&std::format!("/{name65}")),
            FileMode::new_directory(0o755),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        );
        assert_eq!(result, Err(VfsError::PathTooLong));
        assert_eq!(fs.len(), 1);
        assert!(fs.lookup(&np(&std::format!("/{name65}"))).is_err());
        assert!(fs
            .lookup(&np(&std::format!("/{}", "a".repeat(64))))
            .is_err());
    }

    #[test]
    fn test_rename_to_65char_name_refused_typed_unchanged() {
        let mut fs = InMemoryMockFs::new();
        fs.create_file(
            &np("/old"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let name65 = std::format!("{}b", "a".repeat(64));
        assert_eq!(
            fs.rename(&np("/old"), &np(&std::format!("/{name65}"))),
            Err(VfsError::PathTooLong)
        );
        assert!(fs.exists(&np("/old")));
        assert!(fs.lookup(&np(&std::format!("/{name65}"))).is_err());
        assert!(fs
            .lookup(&np(&std::format!("/{}", "a".repeat(64))))
            .is_err());
        assert_eq!(fs.len(), 2);
    }

    #[test]
    fn test_make_constructors_refuse_65char_name_typed() {
        // The flagged constructors themselves refuse typed (defence in
        // depth behind `find_parent_and_name`): no truncated node.
        let name65 = [b'a'; 65];
        assert_eq!(
            MockFsNode::make_file(
                MockNodeId::new(1),
                &name65,
                FileMode::new_regular(0o644),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::PathTooLong)
        );
        assert_eq!(
            MockFsNode::make_dir(
                MockNodeId::new(1),
                &name65,
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::PathTooLong)
        );
        // Exactly 64 bytes constructs whole, byte-identical.
        let name64 = [b'a'; 64];
        let f = MockFsNode::make_file(
            MockNodeId::new(1),
            &name64,
            FileMode::new_regular(0o644),
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        assert_eq!(f.name_len, 64);
        assert_eq!(f.name_as_bytes(), Some(&name64[..]));
    }

    #[test]
    fn test_name_exactly_64chars_created_and_found_whole() {
        let mut fs = InMemoryMockFs::new();
        let name64 = "a".repeat(64);
        let id = fs
            .create_file(
                &np(&std::format!("/{name64}")),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.lookup(&np(&std::format!("/{name64}"))).unwrap(), id);
        let node = fs.get_node(id).unwrap();
        assert_eq!(node.name_len, 64);
        assert_eq!(node.name_as_bytes(), Some(name64.as_bytes()));
        let entry = fs.read_dir_entry(MockNodeId::new(1), 0).unwrap().unwrap();
        assert_eq!(entry.name_len, 64);
        assert_eq!(&entry.name[..64], name64.as_bytes());
    }

    // -- corrupt stored name_len refusal pin (wave-22 audit) -------------
    //
    // Storage constructors refuse >64-byte names and `rename` is
    // guarded, but `MockFsNode` fields are reachable through the
    // public `get_node_mut` (the server tests corrupt `name_len`
    // this way), so a stored `name_len` over `VFS_DIRENT_NAME_MAX`
    // must refuse typed at the copy site — never a silently
    // truncated 64-byte copy carrying the oversized `name_len`.
    // `InvalidInput` matches `VfsDirEntry::validate` and the server
    // `handle_readdir` contract for this corruption.

    #[test]
    fn test_read_dir_entry_oversized_stored_name_len_refused_typed() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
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
        // One past the bound, then far past storage: both refuse typed.
        for corrupt in [(crate::ipc::VFS_DIRENT_NAME_MAX + 1) as u16, u16::MAX] {
            fs.get_node_mut(id).unwrap().name_len = corrupt;
            assert_eq!(
                fs.read_dir_entry(MockNodeId::new(1), 0),
                Err(VfsError::InvalidInput)
            );
            // Refusal is per-entry: the valid sibling still enumerates.
            let sibling = fs.read_dir_entry(MockNodeId::new(1), 1).unwrap().unwrap();
            assert_eq!(sibling.name_len, 1);
            assert_eq!(&sibling.name[..1], b"b");
        }
    }

    // -- corrupt stored name_len lookup pin (wave-23 audit) --------------
    //
    // `read_dir_entry` refuses an oversized stored `name_len` typed,
    // but the lookup/comparison path (`find_child`, behind `lookup`,
    // `lookup_authorized`, `exists`, and `find_parent_and_name`)
    // sliced `&name[..name_len]` unchecked, so corrupting `name_len`
    // through the public `get_node_mut` panicked any lookup. An
    // oversized stored name must be a typed miss (`NotFound`/`None`)
    // and must never truncate-compare: a corrupted 64-byte name
    // must not alias-match the real 64-byte query.

    #[test]
    fn test_lookup_oversized_stored_name_len_is_miss_never_panic_never_alias() {
        let mut fs = InMemoryMockFs::new();
        let name64 = "a".repeat(64);
        let id = fs
            .create_file(
                &np(&std::format!("/{name64}")),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        assert_eq!(fs.lookup(&np(&std::format!("/{name64}"))).unwrap(), id);
        // One past storage, then far past storage: both must miss.
        for corrupt in [(VFS_MOCK_MAX_NAME_LEN + 1) as u16, u16::MAX] {
            fs.get_node_mut(id).unwrap().name_len = corrupt;
            assert_eq!(fs.find_child(MockNodeId::new(1), name64.as_bytes()), None);
            assert_eq!(
                fs.lookup(&np(&std::format!("/{name64}"))),
                Err(VfsError::NotFound)
            );
            assert!(!fs.exists(&np(&std::format!("/{name64}"))));
            assert_eq!(
                fs.lookup_authorized(
                    &np(&std::format!("/{name64}")),
                    &crate::security::VfsCredentials::new(
                        SYSTEM_PRINCIPAL_ID,
                        SYSTEM_GROUP_ID,
                        crate::security::VfsRights::ALL,
                    ),
                ),
                Err(VfsError::NotFound)
            );
        }
    }

    #[test]
    fn test_lookup_oversized_stored_name_len_on_parent_is_miss_never_panic() {
        let mut fs = InMemoryMockFs::new();
        let dir = fs
            .create_dir(
                &np("/dir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        fs.create_file(
            &np("/dir/child"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        fs.get_node_mut(dir).unwrap().name_len = u16::MAX;
        // Intermediate-component miss (find_parent_and_name path too).
        assert_eq!(fs.lookup(&np("/dir/child")), Err(VfsError::NotFound));
        assert!(!fs.exists(&np("/dir/child")));
        assert_eq!(
            fs.lookup_authorized(
                &np("/dir/child"),
                &crate::security::VfsCredentials::new(
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                    crate::security::VfsRights::ALL,
                ),
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            fs.rename(&np("/dir/child"), &np("/moved")),
            Err(VfsError::NotFound)
        );
    }

    #[test]
    fn test_lookup_oversized_stored_name_len_rename_create_under_corrupt_parent_is_miss() {
        let mut fs = InMemoryMockFs::new();
        let target = fs
            .create_dir(
                &np("/target"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let src = fs
            .create_file(
                &np("/srcfile"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        fs.get_node_mut(target).unwrap().name_len = u16::MAX;
        // New-parent intermediate misses via find_child, before mutation.
        assert_eq!(
            fs.rename(&np("/srcfile"), &np("/target/moved")),
            Err(VfsError::NotFound)
        );
        assert_eq!(fs.lookup(&np("/srcfile")), Ok(src));
        assert_eq!(
            fs.create_file(
                &np("/target/newfile"),
                FileMode::new_regular(0o644),
                b"",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            fs.create_dir(
                &np("/target/newdir"),
                FileMode::new_directory(0o755),
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            ),
            Err(VfsError::NotFound)
        );
    }

    // -- downward stored name_len corruption alias pin (wave-25) -------
    //
    // Wave-24 noted the residuum unfixed: shrinking a stored
    // `name_len` below the true name through the public
    // `get_node_mut` is not refused. Characterization (see the
    // threat-model block on `name_as_bytes`): the shrunk length is
    // indistinguishable from a legitimately shorter name, so it
    // aliases the stored prefix. This is inside the trusted
    // `get_node_mut` holder model (the server corruption-
    // simulation tests in `server.rs` depend on the `pub` fields
    // to forge `name_len` = 65 / 0), so no production fix is made.
    //
    // Writer census pinning the boundary (grep `name_len =` /
    // `name_len:` over production code in this file; test-only
    // `get_node_mut` writes excluded): `Default` (`0`, zeroed fresh
    // node), `make_root` (`1` after `name[0] = b'/'`), `make_dir`
    // and `make_file` (copy name bytes, then `name_len =
    // name.len()`, `> 64` refused `PathTooLong` — pinned by
    // `test_make_constructors_refuse_65char_name_typed`), and
    // `rename` (copy `new_name` bytes, then `name_len =
    // new_name.len()`, `> 64` refused by `find_parent_and_name` —
    // pinned by `test_rename_to_65char_name_refused_typed_unchanged`).
    // `read_dir_entry`'s `name_len:` constructs a `VfsDirEntry`
    // from the child; it does not write a node. No non-holder
    // writer can shrink a stored length except `rename`, which
    // rewrites the name bytes too (second pin below).

    #[test]
    fn test_lookup_shrunk_stored_name_len_misses_full_aliases_prefix() {
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/abcdef"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        let root = MockNodeId::new(1);
        let stat_before = fs.stat_node(id).unwrap();
        assert_eq!(fs.lookup(&np("/abcdef")), Ok(id));
        let entry_before = fs.read_dir_entry(root, 0).unwrap().unwrap();
        assert_eq!(entry_before.name_len, 6);
        assert_eq!(&entry_before.name[..6], b"abcdef");

        // Trusted-holder corruption: shrink length only, bytes stay.
        fs.get_node_mut(id).unwrap().name_len = 3;
        let node = fs.get_node(id).unwrap();
        assert_eq!(node.name_len, 3);
        assert_eq!(&node.name[..6], b"abcdef");
        assert_eq!(node.name_as_bytes(), Some(&b"abc"[..]));

        // (a) The true full name now misses on every lookup path.
        assert_eq!(fs.find_child(root, b"abcdef"), None);
        assert_eq!(fs.lookup(&np("/abcdef")), Err(VfsError::NotFound));
        assert!(!fs.exists(&np("/abcdef")));

        // (b) The shrunk prefix aliases the corrupted node: it
        // matches even though no node was ever created as "/abc".
        assert_eq!(fs.find_child(root, b"abc"), Some(id));
        assert_eq!(fs.lookup(&np("/abc")), Ok(id));
        assert!(fs.exists(&np("/abc")));

        // (c) Directory enumeration returns the shortened name.
        let entry = fs.read_dir_entry(root, 0).unwrap().unwrap();
        assert_eq!(entry.name_len, 3);
        assert_eq!(&entry.name[..3], b"abc");

        // (d) By-id access is unaffected: stat is identical, and
        // open/read by id work exactly as before the shrink.
        assert_eq!(fs.stat_node(id).unwrap(), stat_before);
        assert_eq!(fs.get_node(id).unwrap().open_count, 0);
        fs.open_node(id).unwrap();
        assert_eq!(fs.get_node(id).unwrap().open_count, 1);
        let mut buf = [0u8; 4];
        assert_eq!(fs.read_data(id, 0, &mut buf), Ok(4));
        assert_eq!(&buf, b"data");
    }

    #[test]
    fn test_rename_shorter_name_len_lookup_readdir_coherent() {
        // The one legitimate shrink-capable production writer:
        // rename to a shorter name rewrites the name bytes along
        // with `name_len`, so the stored pair stays coherent —
        // lookup/readdir show exactly the new name, never a
        // stale-length alias of the old one.
        let mut fs = InMemoryMockFs::new();
        let id = fs
            .create_file(
                &np("/abcdef"),
                FileMode::new_regular(0o644),
                b"data",
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        fs.rename(&np("/abcdef"), &np("/abc")).unwrap();
        let node = fs.get_node(id).unwrap();
        assert_eq!(node.name_len, 3);
        assert_eq!(&node.name[..3], b"abc");
        assert_eq!(node.name_as_bytes(), Some(&b"abc"[..]));
        assert_eq!(fs.lookup(&np("/abc")), Ok(id));
        assert_eq!(fs.lookup(&np("/abcdef")), Err(VfsError::NotFound));
        let entry = fs.read_dir_entry(MockNodeId::new(1), 0).unwrap().unwrap();
        assert_eq!(entry.name_len, 3);
        assert_eq!(&entry.name[..3], b"abc");
        assert_eq!(fs.stat_node(id).unwrap().size, 4);
    }
}
