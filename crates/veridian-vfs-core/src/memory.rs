//! Mock user memory for simulating process address space in tests.
//!
//! [`MockUserMemory`] stores read-only and writable regions keyed by a mock
//! pointer value.  The pointer is **never dereferenced** — it is used as a
//! lookup key.  This allows the VFS transport to simulate safe memory access
//! without actual IPC, shared memory, or a real process.
//!
//! # no_std
//!
//! All storage is fixed-size arrays.  No heap, no `Vec`, no `String`, no
//! `unsafe`.
//!
//! # Why not dereference `ptr`?
//!
//! In a real system, `PathRef.ptr` and `BufferRef.ptr` are user-space
//! virtual addresses that only the kernel can translate.  This mock never
//! touches real addresses — it matches on the numeric value of `ptr`
//! as a key.  Future IPC layers (shared memory, ring buffers, syscalls)
//! will provide their own mechanisms for safe access.

use crate::error::{VfsError, VfsResult};
use crate::path::{normalize_path_bytes, NormalizedPath};
use crate::types::{BufferRef, PathRef};

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum number of mock memory regions.
pub const VFS_MAX_MOCK_MEMORY_REGIONS: usize = 32;

/// Maximum size of a single mock memory region (production bound).
///
/// This is the production semantics of the mock address space:
/// registration refuses larger regions and buffer validation
/// refuses buffers no single region contains.  It is also the
/// value the file cap
/// ([`crate::fs_mock::VFS_MOCK_MAX_FILE_SIZE`]) and the wire
/// data-plane cap (`WIRE_DATA_MAX_LEN`) alias, so all three
/// production bounds stay at 4096 together.
///
/// Layering note (wave 15): the region cap is a storage bound of
/// this host-test harness, not a property of real caller address
/// spaces (pointers are never dereferenced; see the module doc).
/// Only the backing storage is enlarged under `cfg(test)` (see
/// `MOCK_REGION_STORAGE_SIZE`), so tests can stage a well-formed
/// oversize buffer and pin the production refusals downstream of
/// region validation: wire staging refuses it with
/// `FileTooLarge`, and the server filesystem refuses cap-crossing
/// writes with `FileTooLarge`.  Production registration and
/// validation behaviour is unchanged.
pub const VFS_MAX_MOCK_REGION_SIZE: usize = 4096;

/// Backing storage size of one mock region.
///
/// Production (`not(test)`): equal to
/// [`VFS_MAX_MOCK_REGION_SIZE`].  Unit tests: 8192, so a test can
/// register a single region larger than the 4096 production data
/// plane and prove the literal client -> wire -> server chain
/// refuses the oversize write at wire staging with `FileTooLarge`
/// (never `InvalidBuffer`, never a silently truncated write).
/// The public caps that alias
/// [`VFS_MAX_MOCK_REGION_SIZE`] are untouched in both builds.
#[cfg(test)]
const MOCK_REGION_STORAGE_SIZE: usize = 8192;
#[cfg(not(test))]
const MOCK_REGION_STORAGE_SIZE: usize = VFS_MAX_MOCK_REGION_SIZE;

// ---------------------------------------------------------------------------
// RegionKind
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegionKind {
    /// Read-only region (source for write operations).
    ReadOnly,
    /// Writable region (destination for read operations).
    Writable,
}

// ---------------------------------------------------------------------------
// Region
// ---------------------------------------------------------------------------

/// A single mock memory region.
#[derive(Debug, Clone, Copy)]
struct Region {
    ptr: u64,
    kind: RegionKind,
    len: u32,
    data: [u8; MOCK_REGION_STORAGE_SIZE],
}

impl Region {
    fn new_from_slice(ptr: u64, bytes: &[u8]) -> Self {
        let mut data = [0u8; MOCK_REGION_STORAGE_SIZE];
        let copy_len = bytes.len().min(MOCK_REGION_STORAGE_SIZE);
        data[..copy_len].copy_from_slice(&bytes[..copy_len]);
        Self {
            ptr,
            kind: RegionKind::ReadOnly,
            len: copy_len as u32,
            data,
        }
    }

    fn new_writable(ptr: u64, size: u32) -> Self {
        Self {
            ptr,
            kind: RegionKind::Writable,
            len: size,
            data: [0u8; MOCK_REGION_STORAGE_SIZE],
        }
    }

    fn contains(&self, addr: u64, size: u32) -> bool {
        if size == 0 {
            return false;
        }
        let end = addr.wrapping_add(size as u64);
        let region_end = self.ptr.wrapping_add(self.len as u64);
        addr >= self.ptr && end <= region_end
    }
}

// ---------------------------------------------------------------------------
// MockUserMemory
// ---------------------------------------------------------------------------

/// Fixed-size simulation of a process address space.
///
/// Regions are registered by `ptr` (a mock address).  The pointer value is
/// never dereferenced — it serves as a lookup key for tests.
///
/// The region array (128 KiB production, 256 KiB under
/// `cfg(test)` storage; see `MOCK_REGION_STORAGE_SIZE`) lives on
/// the heap so that moving a [`MockUserMemory`] by value copies a
/// pointer, not the whole table.  All accessors behave exactly as
/// before.
#[derive(Debug, Clone)]
pub struct MockUserMemory {
    regions: alloc::boxed::Box<[Option<Region>; VFS_MAX_MOCK_MEMORY_REGIONS]>,
}

impl Default for MockUserMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl MockUserMemory {
    /// Create an empty memory space.
    pub fn new() -> Self {
        const NONE: Option<Region> = None;
        Self {
            regions: alloc::boxed::Box::new([NONE; VFS_MAX_MOCK_MEMORY_REGIONS]),
        }
    }

    /// Return the number of registered regions.
    pub fn len(&self) -> usize {
        self.regions.iter().filter(|r| r.is_some()).count()
    }

    /// Return `true` when no regions are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Register a read-only region containing `bytes` at mock address `ptr`.
    ///
    /// The region can be used as a source for write operations (the server
    /// reads from it).
    pub fn register_readonly(&mut self, ptr: u64, bytes: &[u8]) -> VfsResult<()> {
        if bytes.is_empty() || bytes.len() > MOCK_REGION_STORAGE_SIZE {
            return Err(VfsError::InvalidInput);
        }
        let slot = self
            .regions
            .iter_mut()
            .find(|r| r.is_none())
            .ok_or(VfsError::InternalError)?;
        *slot = Some(Region::new_from_slice(ptr, bytes));
        Ok(())
    }

    /// Register a writable region of `size` bytes at mock address `ptr`.
    ///
    /// The region can be used as a destination for read operations (the
    /// server writes to it).
    pub fn register_writable(&mut self, ptr: u64, size: u32) -> VfsResult<()> {
        if size == 0 || size as usize > MOCK_REGION_STORAGE_SIZE {
            return Err(VfsError::InvalidInput);
        }
        let slot = self
            .regions
            .iter_mut()
            .find(|r| r.is_none())
            .ok_or(VfsError::InternalError)?;
        *slot = Some(Region::new_writable(ptr, size));
        Ok(())
    }

    /// Return `true` if a region exists at `ptr`.
    pub fn contains_region(&self, ptr: u64) -> bool {
        self.regions
            .iter()
            .any(|r| r.is_some_and(|reg| reg.ptr == ptr))
    }

    /// Read path bytes from mock memory at the address given by `path`,
    /// then normalise and return a [`NormalizedPath`].
    ///
    /// # Errors
    ///
    /// * `InvalidPath` if `path` is zero-length, null, or has mismatched
    ///   `ptr`/`len`.
    /// * `InvalidPath` if the mock pointer does not point to any region or
    ///   extends beyond the region boundary.
    /// * `InvalidPath` if the raw bytes contain a NUL character.
    /// * Propagates errors from [`normalize_path_bytes`].
    pub fn read_path(&self, path: PathRef) -> VfsResult<NormalizedPath> {
        path.validate()?;
        if !path.is_valid() {
            return Err(VfsError::InvalidPath);
        }

        let region = self
            .find_region(path.ptr, path.len)
            .ok_or(VfsError::InvalidPath)?;
        let offset = (path.ptr - region.ptr) as usize;
        let raw = &region.data[offset..offset + path.len as usize];

        if raw.contains(&0) {
            return Err(VfsError::InvalidPath);
        }

        normalize_path_bytes(raw)
    }

    /// Validate that a buffer described by `buffer` is accessible for a
    /// given access type.
    ///
    /// * `write = true` — the server will write data into this buffer
    ///   (e.g. a read operation).  The region must be `Writable`.
    /// * `write = false` — the server will read data from this buffer
    ///   (e.g. a write operation).  The region must be `ReadOnly`.
    ///
    /// Zero-length buffers are always valid since no memory access occurs.
    pub fn validate_buffer_access(&self, buffer: BufferRef, write: bool) -> VfsResult<()> {
        buffer.validate()?;
        if buffer.is_empty() {
            return Ok(());
        }
        if !buffer.is_valid() {
            return Err(VfsError::InvalidBuffer);
        }

        let region = self
            .find_region(buffer.ptr, buffer.len)
            .ok_or(VfsError::InvalidBuffer)?;
        match (region.kind, write) {
            (RegionKind::Writable, true) => Ok(()),
            (RegionKind::ReadOnly, false) => Ok(()),
            _ => Err(VfsError::InvalidBuffer),
        }
    }

    /// Copy data from a readonly region into `dest`.
    ///
    /// Reads from the region that contains `addr`, starting at offset
    /// `(addr - region.ptr)` within the region, for `dest.len()` bytes
    /// (capped by the region boundary).
    ///
    /// # Errors
    ///
    /// * `InvalidBuffer` if no region contains `addr`.
    /// * `InvalidBuffer` if the region is not `ReadOnly`.
    pub fn read_bytes(&self, addr: u64, len: u32, dest: &mut [u8]) -> VfsResult<()> {
        if len == 0 || dest.is_empty() {
            return Ok(());
        }
        let region = self.find_region(addr, len).ok_or(VfsError::InvalidBuffer)?;
        if region.kind != RegionKind::ReadOnly {
            return Err(VfsError::InvalidBuffer);
        }
        let offset = (addr - region.ptr) as usize;
        let copy_len = core::cmp::min(len as usize, dest.len())
            .min((region.len as usize).saturating_sub(offset));
        dest[..copy_len].copy_from_slice(&region.data[offset..offset + copy_len]);
        Ok(())
    }

    /// Copy data from `src` into a writable region.
    ///
    /// # Errors
    ///
    /// * `InvalidBuffer` if no region contains `addr`.
    /// * `InvalidBuffer` if the region is not `Writable`.
    pub fn write_bytes(&mut self, addr: u64, len: u32, src: &[u8]) -> VfsResult<()> {
        if len == 0 || src.is_empty() {
            return Ok(());
        }
        let region = self
            .find_region_mut(addr, len)
            .ok_or(VfsError::InvalidBuffer)?;
        if region.kind != RegionKind::Writable {
            return Err(VfsError::InvalidBuffer);
        }
        let offset = (addr - region.ptr) as usize;
        let copy_len = core::cmp::min(len as usize, src.len())
            .min((region.len as usize).saturating_sub(offset));
        region.data[offset..offset + copy_len].copy_from_slice(&src[..copy_len]);
        Ok(())
    }

    // -- internal helpers ---------------------------------------------------

    fn find_region(&self, addr: u64, size: u32) -> Option<&Region> {
        self.regions.iter().find_map(|r| {
            r.as_ref()
                .and_then(|reg| reg.contains(addr, size).then_some(reg))
        })
    }

    fn find_region_mut(&mut self, addr: u64, size: u32) -> Option<&mut Region> {
        self.regions.iter_mut().find_map(|r| {
            r.as_mut()
                .and_then(|reg| reg.contains(addr, size).then_some(reg))
        })
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // -- basic operations ---------------------------------------------------

    #[test]
    fn test_empty() {
        let mem = MockUserMemory::new();
        assert!(mem.is_empty());
        assert_eq!(mem.len(), 0);
    }

    #[test]
    fn test_register_readonly() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        assert_eq!(mem.len(), 1);
        assert!(mem.contains_region(0x1000));
    }

    #[test]
    fn test_register_writable() {
        let mut mem = MockUserMemory::new();
        mem.register_writable(0x2000, 128).unwrap();
        assert_eq!(mem.len(), 1);
        assert!(mem.contains_region(0x2000));
    }

    // -- read_path ----------------------------------------------------------

    #[test]
    fn test_read_path_ok() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        let path = PathRef::new(0x1000, 5);
        let np = mem.read_path(path).unwrap();
        assert_eq!(np.as_bytes(), b"/file");
    }

    #[test]
    fn test_read_path_nonexistent_ptr_fails() {
        let mem = MockUserMemory::new();
        let path = PathRef::new(0x9999, 5);
        assert_eq!(mem.read_path(path), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_read_path_len_exceeds_region_fails() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        // Region has 5 bytes, request 10.
        let path = PathRef::new(0x1000, 10);
        assert_eq!(mem.read_path(path), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_read_path_invalid_path_fails() {
        let mem = MockUserMemory::new();
        // Null ptr with non-zero len.
        let path = PathRef::new(0, 5);
        assert_eq!(mem.read_path(path), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_read_path_zero_len_fails() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        let path = PathRef::new(0x1000, 0);
        assert_eq!(mem.read_path(path), Err(VfsError::InvalidPath));
    }

    // -- validate_buffer_access ---------------------------------------------

    #[test]
    fn test_validate_read_buffer_ok() {
        let mut mem = MockUserMemory::new();
        mem.register_writable(0x2000, 128).unwrap();
        // write=true (server writes = read operation) on writable region.
        assert!(mem
            .validate_buffer_access(BufferRef::new(0x2000, 64), true)
            .is_ok());
    }

    #[test]
    fn test_validate_write_buffer_ok() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"hello").unwrap();
        // write=false (server reads = write operation) on readonly region.
        assert!(mem
            .validate_buffer_access(BufferRef::new(0x1000, 5), false)
            .is_ok());
    }

    #[test]
    fn test_validate_read_buffer_readonly_fails() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"hello").unwrap();
        // Trying to use a readonly region as a read destination (server write).
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0x1000, 5), true),
            Err(VfsError::InvalidBuffer)
        );
    }

    #[test]
    fn test_validate_write_buffer_writable_fails() {
        let mut mem = MockUserMemory::new();
        mem.register_writable(0x2000, 128).unwrap();
        // Trying to use a writable region as a write source (server read).
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0x2000, 64), false),
            Err(VfsError::InvalidBuffer)
        );
    }

    #[test]
    fn test_validate_buffer_nonexistent_fails() {
        let mem = MockUserMemory::new();
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0x9999, 64), true),
            Err(VfsError::InvalidBuffer)
        );
    }

    #[test]
    fn test_validate_zero_length_buffer_always_ok() {
        let mem = MockUserMemory::new();
        // Zero-length buffer is always valid even with no regions.
        assert!(mem
            .validate_buffer_access(BufferRef::new(0, 0), true)
            .is_ok());
        assert!(mem
            .validate_buffer_access(BufferRef::new(0, 0), false)
            .is_ok());
    }

    #[test]
    fn test_validate_null_ptr_nonzero_len_fails() {
        let mem = MockUserMemory::new();
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0, 100), true),
            Err(VfsError::InvalidBuffer)
        );
    }

    // -- contains_region ----------------------------------------------------

    #[test]
    fn test_contains_region() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"data").unwrap();
        assert!(mem.contains_region(0x1000));
        assert!(!mem.contains_region(0x2000));
    }

    // -- full table ---------------------------------------------------------

    #[test]
    fn test_full_table_returns_error() {
        let mut mem = MockUserMemory::new();
        for i in 0..VFS_MAX_MOCK_MEMORY_REGIONS {
            let ptr = 0x1000 + (i as u64 * 0x1000);
            mem.register_readonly(ptr, b"x").unwrap();
        }
        // Next registration should fail.
        let result = mem.register_readonly(0xFFFF, b"y");
        assert_eq!(result, Err(VfsError::InternalError));
    }

    // -- region boundary checks ---------------------------------------------

    #[test]
    fn test_read_path_partial_region_access() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/home/user/file").unwrap();
        // Access only the first 5 bytes.
        let path = PathRef::new(0x1000, 5);
        let np = mem.read_path(path).unwrap();
        assert_eq!(np.as_bytes(), b"/home");
    }

    #[test]
    fn test_read_path_offset_within_region() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/home/user/file").unwrap();
        // Start at offset 5 ("/user").
        let path = PathRef::new(0x1005, 5);
        let np = mem.read_path(path).unwrap();
        assert_eq!(np.as_bytes(), b"/user");
    }

    #[test]
    fn test_read_path_offset_exceeds_region_fails() {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        // Start at 0x1008 — beyond the 5-byte region.
        let path = PathRef::new(0x1008, 1);
        assert_eq!(mem.read_path(path), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_register_empty_bytes_fails() {
        let mut mem = MockUserMemory::new();
        assert_eq!(
            mem.register_readonly(0x1000, b""),
            Err(VfsError::InvalidInput)
        );
    }

    #[test]
    fn test_register_writable_zero_size_fails() {
        let mut mem = MockUserMemory::new();
        assert_eq!(
            mem.register_writable(0x2000, 0),
            Err(VfsError::InvalidInput)
        );
    }

    // -- test-storage oversize staging (wave 15) ----------------------------
    //
    // Under `cfg(test)` the backing storage (8192) exceeds the
    // production region/data-plane cap (4096), so a well-formed
    // oversize buffer can be staged and the downstream production
    // refusals pinned through the literal chain.  The production
    // registration bound is the same code path with
    // `MOCK_REGION_STORAGE_SIZE == VFS_MAX_MOCK_REGION_SIZE`.
    // These tests live in this module, so they always run with the
    // enlarged test storage.

    #[test]
    fn test_register_oversize_readonly_ok_and_validates() {
        assert_eq!(VFS_MAX_MOCK_REGION_SIZE, 4096);
        assert_eq!(MOCK_REGION_STORAGE_SIZE, 8192);
        let mut mem = MockUserMemory::new();
        let big = [b'x'; 4097];
        mem.register_readonly(0x8000, &big).unwrap();
        assert!(mem
            .validate_buffer_access(BufferRef::new(0x8000, 4097), false)
            .is_ok());
        // One byte past the staged region is still uncontained.
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0x8000, 4098), false),
            Err(VfsError::InvalidBuffer)
        );
    }

    #[test]
    fn test_register_oversize_writable_ok() {
        let mut mem = MockUserMemory::new();
        mem.register_writable(0x9000, 8192).unwrap();
        assert!(mem
            .validate_buffer_access(BufferRef::new(0x9000, 4097), true)
            .is_ok());
    }

    #[test]
    fn test_register_beyond_test_storage_fails() {
        let mut mem = MockUserMemory::new();
        let too_big = [b'x'; 8193];
        assert_eq!(
            mem.register_readonly(0x8000, &too_big),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(
            mem.register_writable(0x9000, 8193),
            Err(VfsError::InvalidInput)
        );
    }

    #[test]
    fn test_validate_oversize_against_cap_sized_region_fails() {
        // A 4096-byte region does not contain a 4097-byte buffer:
        // region validation keeps reporting InvalidBuffer for
        // genuinely uncontained buffers.
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x3000, &[b'x'; 4096]).unwrap();
        assert_eq!(
            mem.validate_buffer_access(BufferRef::new(0x3000, 4097), false),
            Err(VfsError::InvalidBuffer)
        );
    }
}
