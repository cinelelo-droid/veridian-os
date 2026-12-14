//! Namespace view mock — per-process VFS isolation.
//!
//! Each [`NamespaceView`] holds a lightweight visibility list of
//! [`MountId`]s instead of a full [`MountTable`].  Actual mount data
//! lives in a separate [`MountRegistry`].
//!
//! This decoupling shrinks [`NamespaceTable`] from ~2.1 MB to ~72 KB.

use crate::error::{VfsError, VfsResult};
use crate::mount::{FsDriverId, MountFlags, MountId, MountRegistry};
use crate::path::NormalizedPath;
use alloc::boxed::Box;
use core::fmt;

// ===========================================================================
// Constants
// ===========================================================================

/// Maximum number of namespaces supported by the protocol.
pub const VFS_MAX_NAMESPACES: usize = 16;

/// Maximum mount IDs visible in a single namespace.
pub const VFS_MAX_NAMESPACE_MOUNTS: usize = 32;

// ===========================================================================
// Identifier types
// ===========================================================================

/// Opaque identifier for a namespace instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NamespaceId(pub u64);

/// Flags that control namespace behaviour.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NamespaceFlags(pub u32);

impl NamespaceFlags {
    /// Default (no special behaviour).
    pub const NONE: Self = Self(0x0000_0000);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(&self, flags: Self) -> bool {
        self.0 & flags.0 == flags.0
    }
}

impl fmt::Debug for NamespaceFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("NamespaceFlags")
            .field(&format_args!("{:#010x}", self.0))
            .finish()
    }
}

// ===========================================================================
// NamespaceResolution
// ===========================================================================

/// The result of resolving a path within a namespace.
#[derive(Debug, Clone, PartialEq)]
pub struct NamespaceResolution {
    /// The namespace that performed the resolution.
    pub namespace_id: NamespaceId,
    /// The mount entry that matched.
    pub mount_id: MountId,
    /// The driver that manages the matching mount.
    pub driver_id: FsDriverId,
    /// The full absolute path that was resolved.
    pub namespace_path: NormalizedPath,
    /// The mount point that matched (a prefix of `namespace_path`).
    pub mount_path: NormalizedPath,
    /// Path suffix after the mount point (always relative or empty).
    ///
    /// `NormalizedPath::EMPTY` means the path matched the mount point
    /// exactly (not root `/`).
    pub relative_path: NormalizedPath,
}

// ===========================================================================
// NamespaceView
// ===========================================================================

/// An isolated view of the VFS mount tree.
///
/// Each view has:
/// - A unique [`NamespaceId`].
/// - A `root_path` (canonical root for relative path resolution).
/// - A lightweight visibility array of [`MountId`]s referencing entries
///   in a [`MountRegistry`].
///
/// The mount data itself is stored externally in [`MountRegistry`], not
/// duplicated inside this struct.
#[derive(Clone)]
pub struct NamespaceView {
    /// Opaque identifier assigned at creation.
    id: NamespaceId,
    /// The canonical root of this namespace (always absolute).
    root_path: NormalizedPath,
    /// Behavioural flags.
    flags: NamespaceFlags,
    /// Lightweight list of mount IDs visible in this namespace.
    visible_mounts: [Option<MountId>; VFS_MAX_NAMESPACE_MOUNTS],
}

impl fmt::Debug for NamespaceView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.visible_mounts.iter().filter(|m| m.is_some()).count();
        f.debug_struct("NamespaceView")
            .field("id", &self.id)
            .field("root_path", &self.root_path.as_bytes())
            .field("flags", &self.flags)
            .field("mount_count", &count)
            .finish()
    }
}

impl NamespaceView {
    /// Create a new namespace view with an empty mount visibility list.
    pub(crate) fn new(id: NamespaceId, root_path: NormalizedPath, flags: NamespaceFlags) -> Self {
        Self {
            id,
            root_path,
            flags,
            visible_mounts: [None; VFS_MAX_NAMESPACE_MOUNTS],
        }
    }

    /// Return the namespace identifier.
    pub fn id(&self) -> NamespaceId {
        self.id
    }

    /// Return the canonical root path of this namespace.
    pub fn root_path(&self) -> &NormalizedPath {
        &self.root_path
    }

    /// Return the namespace flags.
    pub fn flags(&self) -> NamespaceFlags {
        self.flags
    }

    /// Return the number of mounts visible in this namespace.
    pub fn mount_count(&self) -> usize {
        self.visible_mounts.iter().filter(|m| m.is_some()).count()
    }

    /// Return `true` if the namespace has exactly zero visible mounts.
    pub fn is_empty(&self) -> bool {
        self.mount_count() == 0
    }

    /// Install a new mount visible in this namespace.
    ///
    /// Allocates a new entry in `registry` and adds its [`MountId`] to
    /// the visibility list.
    ///
    /// # Errors
    ///
    /// - `InvalidMount` if `path` is not absolute.
    /// - `TooManyMounts` if the namespace visibility list is full.
    /// - `TooManyMounts` if the mount registry is full.
    pub fn mount(
        &mut self,
        path: NormalizedPath,
        driver_id: FsDriverId,
        flags: MountFlags,
        registry: &mut MountRegistry,
    ) -> VfsResult<MountId> {
        let mount_id = registry.allocate(path, driver_id, flags)?;

        // Add to visibility list.
        for slot in &mut self.visible_mounts {
            if slot.is_none() {
                *slot = Some(mount_id);
                return Ok(mount_id);
            }
        }

        // Visibility list full — rollback the registry allocation.
        let _ = registry.free(mount_id);
        Err(VfsError::TooManyMounts)
    }

    /// Remove a mount from this namespace's visibility.
    ///
    /// Also frees the entry in `registry`.
    ///
    /// # Errors
    ///
    /// - `MountNotFound` if the mount id is not visible.
    pub fn unmount(&mut self, mount_id: MountId, registry: &mut MountRegistry) -> VfsResult<()> {
        let idx = self
            .visible_mounts
            .iter()
            .position(|m| *m == Some(mount_id))
            .ok_or(VfsError::MountNotFound)?;
        self.visible_mounts[idx] = None;
        registry.free(mount_id)
    }

    /// Resolve `path` against the visible mounts in this namespace.
    ///
    /// - Absolute paths are resolved directly.
    /// - Relative paths are first joined with `root_path`.
    ///
    /// [`NamespaceResolution`] owns three [`NormalizedPath`] buffers.
    /// They are allocated once on the heap and filled in place. This
    /// frame does not hold a path by value: the input and the matched
    /// mount point are copied into that allocation, and the relative
    /// suffix is normalised into the allocation's own slot.
    ///
    /// # Errors
    ///
    /// - `NotFound` if no visible mount point matches the resolved path.
    pub fn resolve(
        &self,
        path: &NormalizedPath,
        registry: &MountRegistry,
    ) -> VfsResult<Box<NamespaceResolution>> {
        let mut out = boxed_empty_resolution();
        out.namespace_id = self.id;
        if path.is_absolute() {
            out.namespace_path.copy_from(path);
        } else {
            join_normalized_into(&self.root_path, path, &mut out.namespace_path)?;
        }

        let (mount_id, driver_id) = registry
            .resolve_with_into(
                &out.namespace_path,
                &self.visible_mounts,
                &mut out.relative_path,
            )
            .ok_or(VfsError::NotFound)?;
        out.mount_id = mount_id;
        out.driver_id = driver_id;
        if let Some(entry) = registry.lookup(mount_id) {
            out.mount_path.copy_from(&entry.mount_point);
        }

        Ok(out)
    }
}

/// Heap resolution whose three paths are zeroed ([`NormalizedPath::EMPTY`]).
///
/// Built in place so the 4 KiB buffers never pass through this frame.
fn boxed_empty_resolution() -> Box<NamespaceResolution> {
    let mut boxed = Box::<NamespaceResolution>::new_uninit();
    // SAFETY: `NamespaceResolution` is plain data (integer ids plus
    // fixed byte buffers). All-zero bytes are a valid value: id 0 and
    // three empty paths, the same bits as `NormalizedPath::EMPTY`.
    unsafe {
        core::ptr::write_bytes(boxed.as_mut_ptr(), 0, 1);
        boxed.assume_init()
    }
}

// ===========================================================================
// NamespaceTable
// ===========================================================================

/// Fixed-capacity namespace table backed by `[Option<NamespaceView>; 16]`.
///
/// **Stack footprint:** ~72 KB (down from ~2.1 MB in Fase 3C) because
/// [`NamespaceView`] no longer embeds a [`MountTable`].
#[derive(Clone)]
pub struct NamespaceTable {
    slots: [Option<NamespaceView>; VFS_MAX_NAMESPACES],
    next_namespace_id: u64,
}

impl fmt::Debug for NamespaceTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NamespaceTable")
            .field("len", &self.len())
            .field("next_id", &self.next_namespace_id)
            .finish()
    }
}

impl Default for NamespaceTable {
    fn default() -> Self {
        Self::new()
    }
}

impl NamespaceTable {
    /// Create an empty namespace table.
    pub const fn new() -> Self {
        const NONE: Option<NamespaceView> = None;
        Self {
            slots: [NONE; VFS_MAX_NAMESPACES],
            next_namespace_id: 1,
        }
    }

    /// Heap-construct in place (wave47): `Box::new(Self::new())`
    /// materialises the whole table as a stack temporary first,
    /// which overflowed init's stack in the TCG boot. Writing each
    /// field through the raw pointer keeps the table off the stack.
    pub fn new_boxed() -> alloc::boxed::Box<Self> {
        let mut boxed = alloc::boxed::Box::<Self>::new_uninit();
        let ptr = boxed.as_mut_ptr();
        // SAFETY: every field is written exactly once below before
        // assume_init; no field is read or dropped while uninit.
        unsafe {
            for i in 0..VFS_MAX_NAMESPACES {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr).slots[i]), None);
            }
            core::ptr::write(core::ptr::addr_of_mut!((*ptr).next_namespace_id), 1);
            boxed.assume_init()
        }
    }

    /// Return the number of occupied slots.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Return `true` when no namespaces are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return the total number of slots (capacity).
    pub const fn slots(&self) -> usize {
        VFS_MAX_NAMESPACES
    }

    /// Return `true` if the given namespace exists.
    pub fn contains(&self, namespace_id: NamespaceId) -> bool {
        self.slots
            .iter()
            .any(|s| s.as_ref().is_some_and(|v| v.id == namespace_id))
    }

    /// Borrow a namespace view by id.
    ///
    /// # Errors
    ///
    /// - `NamespaceNotFound` if the id is not registered.
    pub fn get(&self, namespace_id: NamespaceId) -> VfsResult<&NamespaceView> {
        self.slots
            .iter()
            .find_map(|s| s.as_ref().and_then(|v| (v.id == namespace_id).then_some(v)))
            .ok_or(VfsError::NamespaceNotFound)
    }

    /// Mutably borrow a namespace view by id.
    ///
    /// # Errors
    ///
    /// - `NamespaceNotFound` if the id is not registered.
    pub fn get_mut(&mut self, namespace_id: NamespaceId) -> VfsResult<&mut NamespaceView> {
        self.slots
            .iter_mut()
            .find_map(|s| s.as_mut().and_then(|v| (v.id == namespace_id).then_some(v)))
            .ok_or(VfsError::NamespaceNotFound)
    }

    /// Create a new namespace.
    ///
    /// `root_path` must be absolute and normalised.  A fresh
    /// [`NamespaceId`] is auto-assigned.
    ///
    /// # Errors
    ///
    /// - `InvalidNamespace` if `root_path` is not absolute.
    /// - `TooManyNamespaces` if the table is full.
    pub fn create_namespace(
        &mut self,
        root_path: NormalizedPath,
        flags: NamespaceFlags,
    ) -> VfsResult<NamespaceId> {
        if !root_path.is_absolute() {
            return Err(VfsError::InvalidNamespace);
        }

        let index = self.find_free_slot().ok_or(VfsError::TooManyNamespaces)?;

        let id = NamespaceId(self.next_namespace_id);
        self.next_namespace_id = self
            .next_namespace_id
            .checked_add(1)
            .unwrap_or(self.next_namespace_id);

        self.slots[index] = Some(NamespaceView::new(id, root_path, flags));
        Ok(id)
    }

    /// Remove the namespace identified by `namespace_id`.
    ///
    /// # Errors
    ///
    /// - `NamespaceNotFound` if the id is not registered.
    pub fn remove_namespace(&mut self, namespace_id: NamespaceId) -> VfsResult<()> {
        let idx = self
            .slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|v| v.id == namespace_id))
            .ok_or(VfsError::NamespaceNotFound)?;
        self.slots[idx] = None;
        Ok(())
    }

    /// Find the first free slot index.
    fn find_free_slot(&self) -> Option<usize> {
        self.slots.iter().position(|s| s.is_none())
    }
}

// ===========================================================================
// Internal helpers
// ===========================================================================

/// Join two normalised paths by concatenating with `/` and re-normalising.
///
/// `parent` must be absolute.  `child` may be any normalised path.
///
/// The returned path is the only path-sized value in this frame. The
/// concatenation scratch lives on the heap; [`join_normalized_into`]
/// writes the normalised bytes into the caller-supplied slot.
///
/// Test helper. [`NamespaceView::resolve`] calls [`join_normalized_into`]
/// so this by-value path is not part of the guest frame.
#[cfg(test)]
pub(crate) fn join_normalized(
    parent: &NormalizedPath,
    child: &NormalizedPath,
) -> VfsResult<NormalizedPath> {
    let mut out = NormalizedPath::EMPTY;
    join_normalized_into(parent, child, &mut out)?;
    Ok(out)
}

/// Write `parent` joined with `child` into `out`.
///
/// `out` is the only path buffer. The concatenated input is a heap
/// array, not a stack array.
pub(crate) fn join_normalized_into(
    parent: &NormalizedPath,
    child: &NormalizedPath,
    out: &mut NormalizedPath,
) -> VfsResult<()> {
    if child.is_absolute() {
        out.copy_from(child);
        return Ok(());
    }
    if child.is_empty() {
        out.copy_from(parent);
        return Ok(());
    }

    let parent_bytes = parent.as_bytes();
    let child_bytes = child.as_bytes();
    let mut combined = zeroed_join_buf();
    let mut pos = 0usize;

    for &b in parent_bytes {
        if pos >= combined.len() {
            return Err(VfsError::InvalidPath);
        }
        combined[pos] = b;
        pos += 1;
    }
    if parent_bytes.last() != Some(&b'/') {
        if pos >= combined.len() {
            return Err(VfsError::InvalidPath);
        }
        combined[pos] = b'/';
        pos += 1;
    }
    for &b in child_bytes {
        if pos >= combined.len() {
            return Err(VfsError::InvalidPath);
        }
        combined[pos] = b;
        pos += 1;
    }

    crate::path::normalize_into(&combined[..pos], out).map_err(|fault| fault.to_legacy_error())
}

/// 4 KiB scratch for [`join_normalized_into`], allocated already zeroed.
///
/// `Box::new([0u8; N])` would materialise the array on the stack first.
fn zeroed_join_buf() -> Box<[u8; crate::path::VFS_MAX_PATH_LEN]> {
    let buf = Box::<[u8; crate::path::VFS_MAX_PATH_LEN]>::new_zeroed();
    // SAFETY: the allocator zeroed every byte, and `0u8` is a valid
    // bit-pattern for the element type.
    unsafe { buf.assume_init() }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mount::{MountFlags, MountRegistry, VFS_MAX_GLOBAL_MOUNTS};
    use crate::path::normalize_path_bytes;
    use alloc::boxed::Box;

    fn np(path: &str) -> NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    /// Helper: create a new namespace table and a new mount registry.
    fn new_ns_table() -> NamespaceTable {
        NamespaceTable::new()
    }

    fn new_registry() -> MountRegistry {
        MountRegistry::new()
    }

    // -----------------------------------------------------------------------
    // Footprint
    // -----------------------------------------------------------------------

    #[test]
    fn test_namespace_table_footprint() {
        let size = core::mem::size_of::<NamespaceTable>();
        // Must be well under 512 KiB (and ideally under 256 KiB).
        assert!(
            size < 512 * 1024,
            "NamespaceTable is {} bytes (512 KiB limit)",
            size
        );
    }

    // -----------------------------------------------------------------------
    // NamespaceTable
    // -----------------------------------------------------------------------

    #[test]
    fn test_empty_table() {
        let table = new_ns_table();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn test_create_root_namespace() {
        let mut table = new_ns_table();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        assert_eq!(table.len(), 1);
        assert!(table.contains(id));
    }

    #[test]
    fn test_create_absolute_root() {
        let mut table = new_ns_table();
        let id = table
            .create_namespace(np("/home"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get(id).unwrap();
        assert_eq!(ns.root_path(), &np("/home"));
    }

    #[test]
    fn test_create_relative_root_fails() {
        let mut table = new_ns_table();
        let result = table.create_namespace(np("relative/path"), NamespaceFlags::NONE);
        assert_eq!(result, Err(VfsError::InvalidNamespace));
    }

    #[test]
    fn test_ids_increment() {
        let mut table = new_ns_table();
        let id1 = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let id2 = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        assert!(id2.0 > id1.0);
    }

    #[test]
    fn test_contains() {
        let mut table = new_ns_table();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        assert!(table.contains(id));
        assert!(!table.contains(NamespaceId(999)));
    }

    #[test]
    fn test_get_and_get_mut() {
        let mut table = new_ns_table();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        assert!(table.get(id).is_ok());
        assert!(table.get_mut(id).is_ok());
        assert_eq!(
            table.get(NamespaceId(999)).unwrap_err(),
            VfsError::NamespaceNotFound
        );
    }

    #[test]
    fn test_remove_namespace() {
        let mut table = new_ns_table();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        assert_eq!(table.len(), 1);
        table.remove_namespace(id).unwrap();
        assert_eq!(table.len(), 0);
        assert!(!table.contains(id));
    }

    #[test]
    fn test_remove_missing_fails() {
        let mut table = new_ns_table();
        assert_eq!(
            table.remove_namespace(NamespaceId(1)),
            Err(VfsError::NamespaceNotFound)
        );
    }

    #[test]
    fn test_resolve_no_root_mount_fails_for_absolute() {
        let mut table = new_ns_table();
        let reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get(id).unwrap();
        assert_eq!(
            ns.resolve(&np("/some/path"), &reg).unwrap_err(),
            VfsError::NotFound
        );
    }

    #[test]
    fn test_table_full() {
        let mut table = new_ns_table();
        for _ in 0..VFS_MAX_NAMESPACES {
            table
                .create_namespace(np("/"), NamespaceFlags::NONE)
                .unwrap();
        }
        let result = table.create_namespace(np("/"), NamespaceFlags::NONE);
        assert_eq!(result, Err(VfsError::TooManyNamespaces));
    }

    // -----------------------------------------------------------------------
    // NamespaceView mounts
    // -----------------------------------------------------------------------

    #[test]
    fn test_namespace_starts_empty() {
        let mut table = new_ns_table();
        let reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get(id).unwrap();
        assert!(ns.is_empty());
        assert_eq!(ns.mount_count(), 0);
        // No mounts allocated in registry either.
        assert!(reg.is_empty());
    }

    #[test]
    fn test_mount_root() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let mount_id = table
            .get_mut(id)
            .unwrap()
            .mount(np("/"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        assert_eq!(mount_id, MountId(1));
        assert_eq!(table.get(id).unwrap().mount_count(), 1);
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn test_mount_home() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        table
            .get_mut(id)
            .unwrap()
            .mount(np("/home"), FsDriverId(20), MountFlags::empty(), &mut reg)
            .unwrap();
        assert_eq!(table.get(id).unwrap().mount_count(), 1);
    }

    #[test]
    fn test_unmount() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();
        let mount_id = ns
            .mount(np("/"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        assert_eq!(ns.mount_count(), 1);
        assert_eq!(reg.len(), 1);
        ns.unmount(mount_id, &mut reg).unwrap();
        assert!(ns.is_empty());
        assert!(reg.is_empty());
    }

    #[test]
    fn test_mount_full_visibility() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();

        let paths: &[&str] = &[
            "/mnt0", "/mnt1", "/mnt2", "/mnt3", "/mnt4", "/mnt5", "/mnt6", "/mnt7", "/mnt8",
            "/mnt9", "/mnt10", "/mnt11", "/mnt12", "/mnt13", "/mnt14", "/mnt15", "/mnt16",
            "/mnt17", "/mnt18", "/mnt19", "/mnt20", "/mnt21", "/mnt22", "/mnt23", "/mnt24",
            "/mnt25", "/mnt26", "/mnt27", "/mnt28", "/mnt29", "/mnt30", "/mnt31",
        ];
        for (i, p) in paths.iter().enumerate() {
            ns.mount(np(p), FsDriverId(i as u64), MountFlags::empty(), &mut reg)
                .unwrap();
        }
        // Next mount should fail (visibility full).
        let result = ns.mount(np("/extra"), FsDriverId(99), MountFlags::empty(), &mut reg);
        assert_eq!(result, Err(VfsError::TooManyMounts));
    }

    #[test]
    fn test_mount_registry_full_still_allows_namespace_limit() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();

        // We have VFS_MAX_NAMESPACE_MOUNTS (32) visibility slots and
        // VFS_MAX_GLOBAL_MOUNTS (64) registry slots.
        let paths: &[&str] = &[
            "/mnt0", "/mnt1", "/mnt2", "/mnt3", "/mnt4", "/mnt5", "/mnt6", "/mnt7", "/mnt8",
            "/mnt9", "/mnt10", "/mnt11", "/mnt12", "/mnt13", "/mnt14", "/mnt15", "/mnt16",
            "/mnt17", "/mnt18", "/mnt19", "/mnt20", "/mnt21", "/mnt22", "/mnt23", "/mnt24",
            "/mnt25", "/mnt26", "/mnt27", "/mnt28", "/mnt29", "/mnt30", "/mnt31",
        ];
        for (i, p) in paths.iter().enumerate() {
            ns.mount(np(p), FsDriverId(i as u64), MountFlags::empty(), &mut reg)
                .unwrap();
        }
        assert_eq!(reg.len(), VFS_MAX_NAMESPACE_MOUNTS);
        assert!(reg.len() < VFS_MAX_GLOBAL_MOUNTS);
    }

    // -----------------------------------------------------------------------
    // Resolution
    // -----------------------------------------------------------------------

    #[test]
    fn test_resolve_root_mount() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        table
            .get_mut(id)
            .unwrap()
            .mount(np("/"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        let res = table.get(id).unwrap().resolve(&np("/"), &reg).unwrap();
        assert_eq!(res.namespace_id, id);
        assert_eq!(res.mount_id, MountId(1));
        assert_eq!(res.driver_id, FsDriverId(10));
        assert!(res.relative_path.is_empty());
    }

    #[test]
    fn test_resolve_home_user_file() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();
        ns.mount(np("/home"), FsDriverId(20), MountFlags::empty(), &mut reg)
            .unwrap();
        let res = ns.resolve(&np("/home/user/doc.txt"), &reg).unwrap();
        assert_eq!(res.driver_id, FsDriverId(20));
        assert_eq!(res.relative_path, np("user/doc.txt"));
    }

    #[test]
    fn test_resolve_longest_prefix() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();
        ns.mount(np("/"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        ns.mount(
            np("/dev/input"),
            FsDriverId(30),
            MountFlags::empty(),
            &mut reg,
        )
        .unwrap();

        let res = ns.resolve(&np("/dev/input/mouse0"), &reg).unwrap();
        assert_eq!(res.driver_id, FsDriverId(30));
        assert_eq!(res.relative_path, np("mouse0"));

        let res = ns.resolve(&np("/other"), &reg).unwrap();
        assert_eq!(res.driver_id, FsDriverId(10));
        assert_eq!(res.relative_path, np("other"));
    }

    #[test]
    fn test_resolve_relative_path() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/home/user"), NamespaceFlags::NONE)
            .unwrap();
        let ns = table.get_mut(id).unwrap();
        ns.mount(
            np("/home/user"),
            FsDriverId(10),
            MountFlags::empty(),
            &mut reg,
        )
        .unwrap();

        let res = ns.resolve(&np("doc/file"), &reg).unwrap();
        assert_eq!(res.driver_id, FsDriverId(10));
        assert_eq!(res.relative_path, np("doc/file"));
    }

    #[test]
    fn test_resolve_exact_mount_returns_empty() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        table
            .get_mut(id)
            .unwrap()
            .mount(np("/home"), FsDriverId(20), MountFlags::empty(), &mut reg)
            .unwrap();
        let res = table.get(id).unwrap().resolve(&np("/home"), &reg).unwrap();
        assert!(res.relative_path.is_empty());
    }

    /// Guest Open of `/boot.txt` reached `resolve` and probed 64 KiB,
    /// which is larger than the VFS server stack. Both the absolute
    /// path and the relative join must succeed on a stack of that size.
    #[test]
    fn test_resolve_boot_txt_on_small_stack() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        table
            .get_mut(id)
            .unwrap()
            .mount(np("/"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        let table = Box::new(table);
        let reg = Box::new(reg);
        let absolute = Box::new(np("/boot.txt"));
        let relative = Box::new(np("boot.txt"));

        let handle = std::thread::Builder::new()
            .stack_size(24 * 1024)
            .spawn(move || {
                let ns = table.get(id).unwrap();
                let abs = ns.resolve(absolute.as_ref(), reg.as_ref()).unwrap();
                assert_eq!(abs.namespace_path.as_bytes(), b"/boot.txt");
                assert_eq!(abs.mount_path.as_bytes(), b"/");
                assert_eq!(abs.relative_path.as_bytes(), b"boot.txt");
                assert_eq!(abs.driver_id, FsDriverId(10));
                assert_eq!(abs.mount_id, MountId(1));

                let rel = ns.resolve(relative.as_ref(), reg.as_ref()).unwrap();
                assert_eq!(rel.namespace_path.as_bytes(), b"/boot.txt");
                assert_eq!(rel.mount_path.as_bytes(), b"/");
                assert_eq!(rel.relative_path.as_bytes(), b"boot.txt");
            })
            .expect("spawn small-stack resolver");
        handle.join().expect("resolve on a 24 KiB stack");
    }

    // -----------------------------------------------------------------------
    // Isolation
    // -----------------------------------------------------------------------

    #[test]
    fn test_namespace_isolation() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id_a = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let id_b = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();

        table
            .get_mut(id_a)
            .unwrap()
            .mount(np("/home"), FsDriverId(1), MountFlags::empty(), &mut reg)
            .unwrap();
        table
            .get_mut(id_b)
            .unwrap()
            .mount(np("/home"), FsDriverId(2), MountFlags::empty(), &mut reg)
            .unwrap();

        let res_a = table
            .get(id_a)
            .unwrap()
            .resolve(&np("/home/file"), &reg)
            .unwrap();
        let res_b = table
            .get(id_b)
            .unwrap()
            .resolve(&np("/home/file"), &reg)
            .unwrap();

        assert_eq!(res_a.driver_id, FsDriverId(1));
        assert_eq!(res_b.driver_id, FsDriverId(2));
    }

    #[test]
    fn test_remove_namespace_does_not_affect_others() {
        let mut table = new_ns_table();
        let mut reg = new_registry();
        let id_a = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();
        let id_b = table
            .create_namespace(np("/"), NamespaceFlags::NONE)
            .unwrap();

        table
            .get_mut(id_a)
            .unwrap()
            .mount(np("/home"), FsDriverId(10), MountFlags::empty(), &mut reg)
            .unwrap();
        table
            .get_mut(id_b)
            .unwrap()
            .mount(np("/home"), FsDriverId(20), MountFlags::empty(), &mut reg)
            .unwrap();

        table.remove_namespace(id_a).unwrap();

        // id_b still works.
        let res_b = table
            .get(id_b)
            .unwrap()
            .resolve(&np("/home/file"), &reg)
            .unwrap();
        assert_eq!(res_b.driver_id, FsDriverId(20));

        // id_a is gone.
        assert_eq!(table.get(id_a).unwrap_err(), VfsError::NamespaceNotFound);
    }

    // -----------------------------------------------------------------------
    // join_normalized
    // -----------------------------------------------------------------------

    #[test]
    fn test_join_absolute_child() {
        let parent = np("/home/user");
        let child = np("/absolute/path");
        let joined = join_normalized(&parent, &child).unwrap();
        assert_eq!(joined, np("/absolute/path"));
    }

    #[test]
    fn test_join_empty_child() {
        let parent = np("/home/user");
        let child = NormalizedPath::EMPTY;
        let joined = join_normalized(&parent, &child).unwrap();
        assert_eq!(joined, parent);
    }

    #[test]
    fn test_join_relative_child() {
        let parent = np("/home/user");
        let child = np("doc/file.txt");
        let joined = join_normalized(&parent, &child).unwrap();
        assert_eq!(joined, np("/home/user/doc/file.txt"));
    }

    #[test]
    fn test_join_root_with_relative() {
        let parent = np("/");
        let child = np("some/path");
        let joined = join_normalized(&parent, &child).unwrap();
        assert_eq!(joined, np("/some/path"));
    }
}
