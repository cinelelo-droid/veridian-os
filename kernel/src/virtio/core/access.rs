//! Memory access permission kinds.

/// Requested access kind for a guest memory range validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum MemoryAccess {
    /// Device will only read the range (device-readable / guest-writable buffer).
    Read,
    /// Device will only write the range (device-writable / guest-readable buffer).
    Write,
    /// Device may both read and write the range.
    ReadWrite,
}

impl MemoryAccess {
    /// Whether this access requires read permission from the backend.
    #[inline]
    #[must_use]
    pub const fn needs_read(self) -> bool {
        matches!(self, Self::Read | Self::ReadWrite)
    }

    /// Whether this access requires write permission from the backend.
    #[inline]
    #[must_use]
    pub const fn needs_write(self) -> bool {
        matches!(self, Self::Write | Self::ReadWrite)
    }

    /// Combine two access needs (union of permissions).
    #[inline]
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        match (
            self.needs_read() || other.needs_read(),
            self.needs_write() || other.needs_write(),
        ) {
            (true, true) => Self::ReadWrite,
            (true, false) => Self::Read,
            (false, true) => Self::Write,
            (false, false) => Self::Read,
        }
    }
}

/// Backend-declared permissions for a region (what the map allows).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct RegionPermissions {
    readable: bool,
    writable: bool,
}

impl RegionPermissions {
    /// Create explicit region permissions.
    #[inline]
    #[must_use]
    pub const fn new(readable: bool, writable: bool) -> Self {
        Self { readable, writable }
    }

    /// Read-only region.
    #[inline]
    #[must_use]
    pub const fn read_only() -> Self {
        Self::new(true, false)
    }

    /// Write-only region (rare; supported for completeness).
    #[inline]
    #[must_use]
    pub const fn write_only() -> Self {
        Self::new(false, true)
    }

    /// Read-write region.
    #[inline]
    #[must_use]
    pub const fn read_write() -> Self {
        Self::new(true, true)
    }

    /// Whether the region allows reads.
    #[inline]
    #[must_use]
    pub const fn is_readable(self) -> bool {
        self.readable
    }

    /// Whether the region allows writes.
    #[inline]
    #[must_use]
    pub const fn is_writable(self) -> bool {
        self.writable
    }

    /// Check whether `access` is permitted by this region.
    #[inline]
    #[must_use]
    pub const fn allows(self, access: MemoryAccess) -> bool {
        (!access.needs_read() || self.readable) && (!access.needs_write() || self.writable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_matrix() {
        let ro = RegionPermissions::read_only();
        assert!(ro.allows(MemoryAccess::Read));
        assert!(!ro.allows(MemoryAccess::Write));
        assert!(!ro.allows(MemoryAccess::ReadWrite));

        let rw = RegionPermissions::read_write();
        assert!(rw.allows(MemoryAccess::ReadWrite));
    }

    #[test]
    fn access_union() {
        assert_eq!(
            MemoryAccess::Read.union(MemoryAccess::Write),
            MemoryAccess::ReadWrite
        );
    }
}
