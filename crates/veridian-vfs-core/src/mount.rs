//! Mount table — fixed-size registry of mounted filesystems.
//!
//! The [`MountTable`] is a fixed-capacity array (32 slots) indexed by
//! a slot number.  Path resolution uses longest-prefix matching on
//! normalised path components.

use crate::error::{VfsError, VfsResult};
use crate::path::NormalizedPath;
use core::fmt;
use core::ops::BitOr;

// ===========================================================================
// Constants
// ===========================================================================

/// Maximum number of mount slots supported by the protocol.
pub const VFS_MAX_MOUNTS: usize = 32;

/// Maximum number of global mount entries (shared across namespaces).
pub const VFS_MAX_GLOBAL_MOUNTS: usize = 64;

// ===========================================================================
// Identifier types
// ===========================================================================

/// Opaque identifier for a mount instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MountId(pub u64);

/// Opaque identifier for a filesystem driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FsDriverId(pub u64);

/// Flags that control mount behaviour.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MountFlags(pub u32);

impl MountFlags {
    /// Filesystem is mounted read-only.
    pub const READ_ONLY: Self = Self(0x0000_0001);
    /// Execution of binaries on this mount is forbidden.
    pub const NO_EXEC: Self = Self(0x0000_0002);
    /// Bind mount (re-mounts part of another hierarchy).
    pub const BIND: Self = Self(0x0000_0004);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(&self, flags: Self) -> bool {
        self.0 & flags.0 == flags.0
    }
}

impl fmt::Debug for MountFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MountFlags")
            .field(&format_args!("{:#010x}", self.0))
            .finish()
    }
}

impl BitOr for MountFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOr<&MountFlags> for MountFlags {
    type Output = MountFlags;

    fn bitor(self, rhs: &MountFlags) -> MountFlags {
        MountFlags(self.0 | rhs.0)
    }
}

// ===========================================================================
// MountEntry
// ===========================================================================

/// A single entry in the mount table.
#[derive(Debug, Clone, PartialEq)]
pub struct MountEntry {
    /// Normalised absolute path that is the mount point.
    pub mount_point: NormalizedPath,
    /// Opaque identifier assigned by the VFS server.
    pub mount_id: MountId,
    /// The driver that manages this mount.
    pub driver_id: FsDriverId,
    /// Behavioural flags.
    pub flags: MountFlags,
}

// ===========================================================================
// MountResolution
// ===========================================================================

/// The result of resolving a path against the mount table.
#[derive(Debug, Clone)]
pub struct MountResolution {
    /// The mount entry that matched.
    pub mount_id: MountId,
    /// The driver that manages the matching mount.
    pub driver_id: FsDriverId,
    /// Path suffix after the mount point (always relative or empty).
    pub suffix: NormalizedPath,
}

// ===========================================================================
// MountTable
// ===========================================================================

/// Fixed-capacity mount table backed by `[Option<MountEntry>; 32]`.
///
/// Slots are indexed `0 .. VFS_MAX_MOUNTS` (never sparsely allocated).
/// Path resolution performs a linear scan over occupied slots (O(n)
/// with n ≤ 32) selecting the mount whose normalised mount point is
/// the longest prefix of the target path (component-wise).
#[derive(Clone)]
pub struct MountTable {
    slots: [Option<MountEntry>; VFS_MAX_MOUNTS],
}

impl fmt::Debug for MountTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountTable")
            .field("len", &self.len())
            .field("slots", &self.slots)
            .finish()
    }
}

impl Default for MountTable {
    fn default() -> Self {
        Self::new()
    }
}

impl MountTable {
    /// Create an empty mount table with no mounts.
    pub const fn new() -> Self {
        const NONE: Option<MountEntry> = None;
        Self {
            slots: [NONE; VFS_MAX_MOUNTS],
        }
    }

    /// Return the number of occupied slots.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Return `true` when no mounts are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return the total number of slots (capacity).
    pub const fn slots(&self) -> usize {
        VFS_MAX_MOUNTS
    }

    /// Read the entry at `index`, or `None` if the slot is empty.
    pub fn get(&self, index: usize) -> Option<&MountEntry> {
        self.slots.get(index).and_then(|s| s.as_ref())
    }

    /// Install a mount at `index`.
    ///
    /// # Errors
    ///
    /// - `InvalidMount` if `mount_point` is not absolute.
    /// - `InvalidMount` if `index >= VFS_MAX_MOUNTS`.
    /// - `TooManyMounts` if the table is already full and `index` is empty.
    /// - `AlreadyExists` if the slot is already occupied.
    pub fn mount(
        &mut self,
        index: usize,
        mount_point: NormalizedPath,
        mount_id: MountId,
        driver_id: FsDriverId,
        flags: MountFlags,
    ) -> VfsResult<()> {
        if !mount_point.is_absolute() {
            return Err(VfsError::InvalidMount);
        }
        if index >= VFS_MAX_MOUNTS {
            return Err(VfsError::InvalidMount);
        }
        // Check if there is any free slot when this one is occupied.
        if self.slots[index].is_some() {
            return Err(VfsError::AlreadyExists);
        }
        self.slots[index] = Some(MountEntry {
            mount_point,
            mount_id,
            driver_id,
            flags,
        });
        Ok(())
    }

    /// Return the index of the first free slot, or `None` if the table is full.
    pub fn find_free_slot(&self) -> Option<usize> {
        self.slots.iter().position(|s| s.is_none())
    }

    /// Find a free slot and mount there, returning the slot index.
    ///
    /// # Errors
    ///
    /// - `InvalidMount` if `mount_point` is not absolute.
    /// - `TooManyMounts` if the table is full.
    pub fn mount_at_free_slot(
        &mut self,
        mount_point: NormalizedPath,
        mount_id: MountId,
        driver_id: FsDriverId,
        flags: MountFlags,
    ) -> VfsResult<usize> {
        if !mount_point.is_absolute() {
            return Err(VfsError::InvalidMount);
        }
        let index = self.find_free_slot().ok_or(VfsError::TooManyMounts)?;
        self.slots[index] = Some(MountEntry {
            mount_point,
            mount_id,
            driver_id,
            flags,
        });
        Ok(index)
    }

    /// Return the slot index of the mount with the given `mount_id`, or
    /// `None` if not found.
    pub fn find_by_mount_id(&self, mount_id: MountId) -> Option<usize> {
        self.slots.iter().position(|s| match s {
            Some(e) => e.mount_id == mount_id,
            None => false,
        })
    }

    /// Remove the mount identified by `mount_id`.
    ///
    /// Returns `MountNotFound` when no mount with that id exists.
    pub fn unmount_by_mount_id(&mut self, mount_id: MountId) -> VfsResult<MountEntry> {
        let idx = self
            .find_by_mount_id(mount_id)
            .ok_or(VfsError::MountNotFound)?;
        self.slots[idx].take().ok_or(VfsError::MountNotFound)
    }

    /// Remove the mount at `index`.
    ///
    /// Returns `MountNotFound` when the slot is empty.
    pub fn unmount(&mut self, index: usize) -> VfsResult<MountEntry> {
        self.slots
            .get_mut(index)
            .and_then(|s| s.take())
            .ok_or(VfsError::MountNotFound)
    }

    /// Resolve `path` against the mount table using longest-prefix matching.
    ///
    /// Scans all occupied slots and returns the entry whose normalised mount
    /// point is the longest prefix of `path` (compared component by component).
    ///
    /// Only absolute paths are resolved (mount points are always absolute).
    ///
    /// Returns `None` when the path is relative or no mount point matches.
    pub fn resolve(&self, path: &NormalizedPath) -> Option<MountResolution> {
        if !path.is_absolute() {
            return None;
        }

        let mut best_slot: Option<(usize, usize, &MountEntry)> = None;

        for (i, slot) in self.slots.iter().enumerate() {
            let entry = match slot {
                Some(e) => e,
                None => continue,
            };
            if !path.starts_with(&entry.mount_point) {
                continue;
            }
            let comp_count = entry.mount_point.components().count();
            match best_slot {
                Some((_, best_count, _)) if comp_count > best_count => {
                    best_slot = Some((i, comp_count, entry));
                }
                None => {
                    best_slot = Some((i, comp_count, entry));
                }
                _ => {}
            }
        }

        best_slot.map(|(_, _, entry)| {
            // One suffix buffer: the field of the returned resolution.
            let mut suffix = NormalizedPath::EMPTY;
            if path != &entry.mount_point {
                // strip_prefix is safe here because starts_with passed
                path.strip_prefix_into(&entry.mount_point, &mut suffix)
                    .expect("starts_with guarantee");
            }
            MountResolution {
                mount_id: entry.mount_id,
                driver_id: entry.driver_id,
                suffix,
            }
        })
    }
}

// ===========================================================================
// MountRegistry — global mount storage shared across namespaces
// ===========================================================================

/// A global registry of mount entries indexed by [`MountId`].
///
/// This replaces embedding a full [`MountTable`] inside each
/// [`NamespaceView`](crate::namespace::NamespaceView).  Namespaces
/// reference mounts by [`MountId`] through a lightweight visibility
/// array.
///
/// `VFS_MAX_GLOBAL_MOUNTS` is deliberately larger than `VFS_MAX_MOUNTS`
/// to allow multiple namespaces each to have their own mount entries
/// without quickly exhausting the pool.
///
/// The entry array (~258 KiB) lives on the heap so that moving a
/// [`MountRegistry`] by value copies a pointer, not the whole table.
/// All accessors behave exactly as before.
#[derive(Clone)]
pub struct MountRegistry {
    entries: alloc::boxed::Box<[Option<MountEntry>; VFS_MAX_GLOBAL_MOUNTS]>,
    next_id: u64,
}

impl fmt::Debug for MountRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountRegistry")
            .field("len", &self.len())
            .field("capacity", &VFS_MAX_GLOBAL_MOUNTS)
            .finish()
    }
}

impl Default for MountRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MountRegistry {
    /// Create an empty mount registry.
    pub fn new() -> Self {
        // Wave47: build the entries array in place on the heap;
        // Box::new([NONE; N]) puts the whole array on the stack.
        let mut entries =
            alloc::boxed::Box::<[Option<MountEntry>; VFS_MAX_GLOBAL_MOUNTS]>::new_uninit();
        let ptr = entries.as_mut_ptr();
        // SAFETY: every slot is written exactly once below before
        // assume_init; no slot is read or dropped while uninit.
        let entries = unsafe {
            for i in 0..VFS_MAX_GLOBAL_MOUNTS {
                core::ptr::write(core::ptr::addr_of_mut!((*ptr)[i]), None);
            }
            entries.assume_init()
        };
        Self {
            entries,
            next_id: 1,
        }
    }

    /// Return the number of occupied entries.
    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    /// Return `true` when no entries are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return the total capacity.
    pub const fn capacity(&self) -> usize {
        VFS_MAX_GLOBAL_MOUNTS
    }

    /// Allocate a new mount entry and return its [`MountId`].
    ///
    /// # Errors
    ///
    /// - `InvalidMount` if `mount_point` is not absolute.
    /// - `TooManyMounts` if the registry is full.
    pub fn allocate(
        &mut self,
        mount_point: NormalizedPath,
        driver_id: FsDriverId,
        flags: MountFlags,
    ) -> VfsResult<MountId> {
        if !mount_point.is_absolute() {
            return Err(VfsError::InvalidMount);
        }
        let idx = self
            .entries
            .iter()
            .position(|e| e.is_none())
            .ok_or(VfsError::TooManyMounts)?;

        let mount_id = MountId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);

        self.entries[idx] = Some(MountEntry {
            mount_point,
            mount_id,
            driver_id,
            flags,
        });
        Ok(mount_id)
    }

    /// Free the mount entry identified by `mount_id`.
    ///
    /// # Errors
    ///
    /// - `MountNotFound` if no entry with that id exists.
    pub fn free(&mut self, mount_id: MountId) -> VfsResult<()> {
        let idx = self
            .find_slot_by_mount_id(mount_id)
            .ok_or(VfsError::MountNotFound)?;
        self.entries[idx] = None;
        Ok(())
    }

    /// Look up a mount entry by id.
    pub fn lookup(&self, mount_id: MountId) -> Option<&MountEntry> {
        self.entries.iter().find_map(|e| {
            e.as_ref()
                .and_then(|m| (m.mount_id == mount_id).then_some(m))
        })
    }

    /// Mutably look up a mount entry by id.
    pub fn lookup_mut(&mut self, mount_id: MountId) -> Option<&mut MountEntry> {
        self.entries.iter_mut().find_map(|e| {
            e.as_mut()
                .and_then(|m| (m.mount_id == mount_id).then_some(m))
        })
    }

    /// Resolve `path` against the given subset of mount ids using
    /// longest-prefix matching.
    ///
    /// Only absolute paths are resolved.
    ///
    /// Returns `None` when the path is relative or no mount point matches.
    pub fn resolve_with(
        &self,
        path: &NormalizedPath,
        mount_ids: &[Option<MountId>],
    ) -> Option<MountResolution> {
        let mut suffix = NormalizedPath::EMPTY;
        let (mount_id, driver_id) = self.resolve_with_into(path, mount_ids, &mut suffix)?;
        Some(MountResolution {
            mount_id,
            driver_id,
            suffix,
        })
    }

    /// Longest-prefix match used by [`Self::resolve_with`].
    ///
    /// The relative suffix is written into `suffix_out` instead of
    /// returned by value, so the caller can place that buffer in the
    /// resolution it is already building. `suffix_out` is untouched
    /// when this returns `None`.
    pub(crate) fn resolve_with_into(
        &self,
        path: &NormalizedPath,
        mount_ids: &[Option<MountId>],
        suffix_out: &mut NormalizedPath,
    ) -> Option<(MountId, FsDriverId)> {
        if !path.is_absolute() {
            return None;
        }

        let mut best: Option<(usize, MountId)> = None;

        for candidate in mount_ids.iter().flatten() {
            let entry = match self.lookup(*candidate) {
                Some(e) => e,
                None => continue,
            };
            if !path.starts_with(&entry.mount_point) {
                continue;
            }
            let comp_count = entry.mount_point.components().count();
            let mount_id = entry.mount_id;
            match best {
                Some((best_count, _)) if comp_count > best_count => {
                    best = Some((comp_count, mount_id));
                }
                None => {
                    best = Some((comp_count, mount_id));
                }
                _ => {}
            }
        }

        let (_, mount_id) = best?;
        let entry = self.lookup(mount_id)?;
        let driver_id = entry.driver_id;
        if path == &entry.mount_point {
            suffix_out.clear();
        } else {
            path.strip_prefix_into(&entry.mount_point, suffix_out)
                .expect("starts_with guarantee");
        }
        Some((mount_id, driver_id))
    }

    /// Find the slot index of the given mount id.
    fn find_slot_by_mount_id(&self, mount_id: MountId) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.as_ref().is_some_and(|m| m.mount_id == mount_id))
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::path::normalize_path_bytes;

    fn np(path: &str) -> NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    #[test]
    fn test_empty_table() {
        let table = MountTable::new();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
        assert_eq!(table.slots(), VFS_MAX_MOUNTS);
    }

    #[test]
    fn test_mount_basic() {
        let mut table = MountTable::new();
        table
            .mount(
                0,
                np("/home"),
                MountId(1),
                FsDriverId(10),
                MountFlags::empty(),
            )
            .unwrap();
        assert_eq!(table.len(), 1);
        assert!(!table.is_empty());

        let entry = table.get(0).unwrap();
        assert_eq!(entry.mount_id, MountId(1));
        assert_eq!(entry.driver_id, FsDriverId(10));
    }

    #[test]
    fn test_mount_rejects_non_absolute() {
        let mut table = MountTable::new();
        let result = table.mount(
            0,
            np("relative/path"),
            MountId(1),
            FsDriverId(10),
            MountFlags::empty(),
        );
        assert_eq!(result, Err(VfsError::InvalidMount));
    }

    #[test]
    fn test_mount_rejects_oob_index() {
        let mut table = MountTable::new();
        let result = table.mount(
            VFS_MAX_MOUNTS,
            np("/"),
            MountId(1),
            FsDriverId(10),
            MountFlags::empty(),
        );
        assert_eq!(result, Err(VfsError::InvalidMount));
    }

    #[test]
    fn test_mount_rejects_duplicate_slot() {
        let mut table = MountTable::new();
        table
            .mount(0, np("/"), MountId(1), FsDriverId(10), MountFlags::empty())
            .unwrap();
        let result = table.mount(
            0,
            np("/home"),
            MountId(2),
            FsDriverId(20),
            MountFlags::empty(),
        );
        assert_eq!(result, Err(VfsError::AlreadyExists));
    }

    #[test]
    fn test_unmount() {
        let mut table = MountTable::new();
        table
            .mount(3, np("/"), MountId(1), FsDriverId(10), MountFlags::empty())
            .unwrap();
        let entry = table.unmount(3).unwrap();
        assert_eq!(entry.mount_id, MountId(1));
        assert!(table.is_empty());
    }

    #[test]
    fn test_unmount_empty_slot() {
        let mut table = MountTable::new();
        assert_eq!(table.unmount(0), Err(VfsError::MountNotFound));
    }

    #[test]
    fn test_resolve_exact_match() {
        let mut table = MountTable::new();
        table
            .mount(0, np("/"), MountId(1), FsDriverId(10), MountFlags::empty())
            .unwrap();
        let res = table.resolve(&np("/")).unwrap();
        assert_eq!(res.mount_id, MountId(1));
        assert_eq!(res.driver_id, FsDriverId(10));
        assert!(res.suffix.is_empty());
    }

    #[test]
    fn test_resolve_deeper() {
        let mut table = MountTable::new();
        table
            .mount(
                0,
                np("/home"),
                MountId(1),
                FsDriverId(10),
                MountFlags::empty(),
            )
            .unwrap();
        let res = table.resolve(&np("/home/user/doc.txt")).unwrap();
        assert_eq!(res.mount_id, MountId(1));
        assert_eq!(res.suffix, np("user/doc.txt"));
    }

    #[test]
    fn test_resolve_longest_prefix() {
        let mut table = MountTable::new();
        table
            .mount(0, np("/"), MountId(1), FsDriverId(10), MountFlags::empty())
            .unwrap();
        table
            .mount(
                1,
                np("/home"),
                MountId(2),
                FsDriverId(20),
                MountFlags::empty(),
            )
            .unwrap();
        table
            .mount(
                2,
                np("/home/user"),
                MountId(3),
                FsDriverId(30),
                MountFlags::empty(),
            )
            .unwrap();

        // /home/user/file → matches mount 3 (longest)
        let res = table.resolve(&np("/home/user/file")).unwrap();
        assert_eq!(res.mount_id, MountId(3));
        assert_eq!(res.suffix, np("file"));

        // /home/other → matches mount 2
        let res = table.resolve(&np("/home/other")).unwrap();
        assert_eq!(res.mount_id, MountId(2));
        assert_eq!(res.suffix, np("other"));

        // /other → matches mount 1 (root)
        let res = table.resolve(&np("/other")).unwrap();
        assert_eq!(res.mount_id, MountId(1));
        assert_eq!(res.suffix, np("other"));
    }

    #[test]
    fn test_resolve_no_match() {
        let mut table = MountTable::new();
        table
            .mount(
                0,
                np("/home"),
                MountId(1),
                FsDriverId(10),
                MountFlags::empty(),
            )
            .unwrap();
        assert!(table.resolve(&np("/etc/passwd")).is_none());
    }

    #[test]
    fn test_resolve_relative_path_not_found() {
        let mut table = MountTable::new();
        table
            .mount(
                0,
                np("/home"),
                MountId(1),
                FsDriverId(10),
                MountFlags::empty(),
            )
            .unwrap();
        // Relative paths do not match absolute mount points.
        assert!(table.resolve(&np("relative/path")).is_none());
    }

    #[test]
    fn test_mount_flags() {
        let flags = MountFlags::READ_ONLY | MountFlags::NO_EXEC;
        assert!(flags.contains(MountFlags::READ_ONLY));
        assert!(flags.contains(MountFlags::NO_EXEC));
        assert!(!flags.contains(MountFlags::BIND));
        assert_eq!(MountFlags::empty(), MountFlags(0));
    }

    // -----------------------------------------------------------------------
    // MountRegistry
    // -----------------------------------------------------------------------

    #[test]
    fn test_mount_registry_empty() {
        let reg = MountRegistry::new();
        assert!(reg.is_empty());
        assert_eq!(reg.len(), 0);
        assert_eq!(reg.capacity(), VFS_MAX_GLOBAL_MOUNTS);
    }

    #[test]
    fn test_mount_registry_allocate_lookup() {
        let mut reg = MountRegistry::new();
        let mid = reg
            .allocate(np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        assert_eq!(reg.len(), 1);

        let entry = reg.lookup(mid).unwrap();
        assert_eq!(entry.driver_id, FsDriverId(10));
        assert_eq!(entry.mount_id, mid);
    }

    #[test]
    fn test_mount_registry_free() {
        let mut reg = MountRegistry::new();
        let mid = reg
            .allocate(np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        assert_eq!(reg.len(), 1);
        reg.free(mid).unwrap();
        assert!(reg.is_empty());
        assert!(reg.lookup(mid).is_none());
    }

    #[test]
    fn test_mount_registry_resolve_with() {
        let mut reg = MountRegistry::new();
        let root = reg
            .allocate(np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        let home = reg
            .allocate(np("/home"), FsDriverId(20), MountFlags::empty())
            .unwrap();

        let visible = [Some(root), Some(home)];

        let res = reg.resolve_with(&np("/home/file"), &visible).unwrap();
        assert_eq!(res.mount_id, home);
        assert_eq!(res.driver_id, FsDriverId(20));
        assert_eq!(res.suffix, np("file"));

        let res = reg.resolve_with(&np("/other"), &visible).unwrap();
        assert_eq!(res.driver_id, FsDriverId(10));
    }

    #[test]
    fn test_mount_registry_resolve_with_empty_list() {
        let reg = MountRegistry::new();
        assert!(reg.resolve_with(&np("/"), &[]).is_none());
    }

    #[test]
    fn test_mount_registry_full() {
        let mut reg = MountRegistry::new();
        let paths: &[&str] = &[
            "/mnt0", "/mnt1", "/mnt2", "/mnt3", "/mnt4", "/mnt5", "/mnt6", "/mnt7", "/mnt8",
            "/mnt9", "/mnt10", "/mnt11", "/mnt12", "/mnt13", "/mnt14", "/mnt15", "/mnt16",
            "/mnt17", "/mnt18", "/mnt19", "/mnt20", "/mnt21", "/mnt22", "/mnt23", "/mnt24",
            "/mnt25", "/mnt26", "/mnt27", "/mnt28", "/mnt29", "/mnt30", "/mnt31", "/mnt32",
            "/mnt33", "/mnt34", "/mnt35", "/mnt36", "/mnt37", "/mnt38", "/mnt39", "/mnt40",
            "/mnt41", "/mnt42", "/mnt43", "/mnt44", "/mnt45", "/mnt46", "/mnt47", "/mnt48",
            "/mnt49", "/mnt50", "/mnt51", "/mnt52", "/mnt53", "/mnt54", "/mnt55", "/mnt56",
            "/mnt57", "/mnt58", "/mnt59", "/mnt60", "/mnt61", "/mnt62", "/mnt63",
        ];
        for (i, p) in paths.iter().enumerate() {
            reg.allocate(np(p), FsDriverId(i as u64), MountFlags::empty())
                .unwrap();
        }
        let result = reg.allocate(np("/extra"), FsDriverId(99), MountFlags::empty());
        assert_eq!(result, Err(VfsError::TooManyMounts));
    }
}
