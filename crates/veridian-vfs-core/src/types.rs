use core::fmt;
use core::ops::{BitAnd, BitOr, BitOrAssign, Not};

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// ProcessId
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct ProcessId(pub u64);

impl ProcessId {
    pub const INVALID: Self = Self(0);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }
}

impl From<u64> for ProcessId {
    fn from(v: u64) -> Self {
        Self(v)
    }
}

impl From<ProcessId> for u64 {
    fn from(pid: ProcessId) -> Self {
        pid.0
    }
}

impl fmt::Display for ProcessId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProcessId({})", self.0)
    }
}

// ---------------------------------------------------------------------------
// FileDescriptor
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileDescriptor(pub i32);

impl FileDescriptor {
    pub const INVALID: Self = Self(-1);
    pub const STDIN: Self = Self(0);
    pub const STDOUT: Self = Self(1);
    pub const STDERR: Self = Self(2);

    pub const fn new(raw: i32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 >= 0
    }
}

impl From<i32> for FileDescriptor {
    fn from(v: i32) -> Self {
        Self(v)
    }
}

impl From<FileDescriptor> for i32 {
    fn from(fd: FileDescriptor) -> Self {
        fd.0
    }
}

impl fmt::Display for FileDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FD({})", self.0)
    }
}

// ---------------------------------------------------------------------------
// VfsHandle
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct VfsHandle(pub u64);

impl VfsHandle {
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

impl From<u64> for VfsHandle {
    fn from(v: u64) -> Self {
        Self(v)
    }
}

impl From<VfsHandle> for u64 {
    fn from(h: VfsHandle) -> Self {
        h.0
    }
}

impl fmt::Display for VfsHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle({:#x})", self.0)
    }
}

// ---------------------------------------------------------------------------
// PathRef
// ---------------------------------------------------------------------------

/// Reference to a path string in the caller's address space.
///
/// Carried inside `OpenRequest` to describe where the path bytes live.
/// The VFS server reads the path by copying from `ptr` (a user-space
/// virtual address) for at most `len` bytes.
///
/// # Invariants
///
/// - `ptr == 0 && len > 0` → invalid (would access null).
/// - `len == 0` → empty path, which is invalid for `OP_OPEN`.
/// - `flags` is reserved and must be zero in the current protocol revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct PathRef {
    pub ptr: u64,
    pub len: u32,
    pub flags: u32,
}

impl PathRef {
    pub const INVALID: Self = Self {
        ptr: 0,
        len: 0,
        flags: 0,
    };

    pub const fn new(ptr: u64, len: u32) -> Self {
        Self { ptr, len, flags: 0 }
    }

    /// Returns `true` when the descriptor points to a valid non-empty path.
    pub const fn is_valid(self) -> bool {
        self.ptr != 0 && self.len > 0
    }

    /// Returns `true` when `len == 0`.
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Validate reserved fields (`flags` must be zero).
    pub fn validate(&self) -> crate::error::VfsResult<()> {
        if self.flags != 0 {
            return Err(crate::error::VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

impl fmt::Display for PathRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PathRef(ptr={:#x}, len={})", self.ptr, self.len)
    }
}

// ---------------------------------------------------------------------------
// BufferRef
// ---------------------------------------------------------------------------

/// Reference to a data buffer in the caller's address space.
///
/// Used in `ReadRequest` (destination) and `WriteRequest` (source).
/// The actual data transfer happens by the VFS server reading from or
/// writing to the memory at `ptr`.
///
/// # Invariants
///
/// - `ptr == 0 && len > 0` → invalid.
/// - `len == 0` is **allowed** — signals a zero-length read/write.
/// - `flags` is reserved and must be zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct BufferRef {
    pub ptr: u64,
    pub len: u32,
    pub flags: u32,
}

impl BufferRef {
    pub const INVALID: Self = Self {
        ptr: 0,
        len: 0,
        flags: 0,
    };
    pub const EMPTY: Self = Self {
        ptr: 0,
        len: 0,
        flags: 0,
    };

    pub const fn new(ptr: u64, len: u32) -> Self {
        Self { ptr, len, flags: 0 }
    }

    /// Returns `true` when the descriptor can be used safely.
    ///
    /// A zero-length buffer is always valid; a non-zero-length buffer
    /// must have a non-null pointer.
    pub const fn is_valid(self) -> bool {
        if self.len == 0 {
            return true;
        }
        self.ptr != 0
    }

    /// Returns `true` when `len == 0`.
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Validate reserved fields (`flags` must be zero).
    pub fn validate(&self) -> crate::error::VfsResult<()> {
        if self.flags != 0 {
            return Err(crate::error::VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

impl fmt::Display for BufferRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BufferRef(ptr={:#x}, len={})", self.ptr, self.len)
    }
}

// ---------------------------------------------------------------------------
// OpenFlags
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpenFlags(u32);

#[allow(non_upper_case_globals)]
impl OpenFlags {
    pub const READ: Self = Self(0x0001);
    pub const WRITE: Self = Self(0x0002);
    pub const CREATE: Self = Self(0x0004);
    pub const EXCL: Self = Self(0x0008);
    pub const TRUNC: Self = Self(0x0010);
    pub const APPEND: Self = Self(0x0020);
    pub const SYNC: Self = Self(0x0040);
    pub const DIRECT: Self = Self(0x0080);
    pub const NONBLOCK: Self = Self(0x0100);
    pub const CLOEXEC: Self = Self(0x0200);
    pub const DIRECTORY: Self = Self(0x0400);

    pub const NONE: Self = Self(0x0000);

    pub const RDONLY: Self = Self(0x0001);
    pub const WRONLY: Self = Self(0x0002);
    pub const RDWR: Self = Self(0x0003);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn is_readable(self) -> bool {
        self.0 & Self::READ.0 != 0
    }
    pub const fn can_read(self) -> bool {
        self.is_readable()
    }

    pub const fn is_writable(self) -> bool {
        self.0 & Self::WRITE.0 != 0
    }
    pub const fn can_write(self) -> bool {
        self.is_writable()
    }

    pub const fn is_append(self) -> bool {
        self.0 & Self::APPEND.0 != 0
    }

    pub const fn is_create(self) -> bool {
        self.0 & Self::CREATE.0 != 0
    }

    pub const fn is_truncate(self) -> bool {
        self.0 & Self::TRUNC.0 != 0
    }

    pub const fn is_directory(self) -> bool {
        self.0 & Self::DIRECTORY.0 != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl From<u32> for OpenFlags {
    fn from(v: u32) -> Self {
        Self(v & 0x07FF)
    }
}

impl From<OpenFlags> for u32 {
    fn from(f: OpenFlags) -> Self {
        f.0
    }
}

impl BitAnd for OpenFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitOr for OpenFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl Not for OpenFlags {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0 & 0x07FF)
    }
}

impl fmt::Display for OpenFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OpenFlags({:#06x})", self.0)
    }
}

// ---------------------------------------------------------------------------
// FileMode
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileMode(u16);

#[allow(non_upper_case_globals)]
impl FileMode {
    pub const TYPE_MASK: Self = Self(0xF000);
    pub const TYPE_REG: Self = Self(0x8000);
    pub const TYPE_DIR: Self = Self(0x4000);
    pub const TYPE_LNK: Self = Self(0xA000);
    pub const TYPE_CHR: Self = Self(0x2000);
    pub const TYPE_BLK: Self = Self(0x6000);
    pub const TYPE_FIFO: Self = Self(0x1000);
    pub const TYPE_SOCK: Self = Self(0xC000);

    pub const S_IRUSR: Self = Self(0o400);
    pub const S_IWUSR: Self = Self(0o200);
    pub const S_IXUSR: Self = Self(0o100);
    pub const S_IRWXU: Self = Self(0o700);
    pub const S_IRGRP: Self = Self(0o040);
    pub const S_IWGRP: Self = Self(0o020);
    pub const S_IXGRP: Self = Self(0o010);
    pub const S_IRWXG: Self = Self(0o070);
    pub const S_IROTH: Self = Self(0o004);
    pub const S_IWOTH: Self = Self(0o002);
    pub const S_IXOTH: Self = Self(0o001);
    pub const S_IRWXO: Self = Self(0o007);

    pub const S_ISUID: Self = Self(0o4000);
    pub const S_ISGID: Self = Self(0o2000);
    pub const S_ISVTX: Self = Self(0o1000);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn raw(self) -> u16 {
        self.0
    }

    pub const fn file_type(self) -> Self {
        Self(self.0 & 0xF000)
    }

    pub const fn permissions(self) -> Self {
        Self(self.0 & 0x0FFF)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub const fn new_regular(perm_mask: u16) -> Self {
        Self(0x8000 | (perm_mask & 0x0FFF))
    }

    pub const fn new_directory(perm_mask: u16) -> Self {
        Self(0x4000 | (perm_mask & 0x0FFF))
    }

    pub const fn from_raw(raw: u16) -> Self {
        Self(raw)
    }
}

impl BitOrAssign for FileMode {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl From<u16> for FileMode {
    fn from(v: u16) -> Self {
        Self(v)
    }
}

impl From<FileMode> for u16 {
    fn from(m: FileMode) -> Self {
        m.0
    }
}

impl BitOr for FileMode {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for FileMode {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl Not for FileMode {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0)
    }
}

impl fmt::Display for FileMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileMode({:#06o})", self.0)
    }
}

// ---------------------------------------------------------------------------
// SeekWhence
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SeekWhence {
    Set = 0,
    Cur = 1,
    End = 2,
}

impl SeekWhence {
    pub const fn from_raw(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Set),
            1 => Some(Self::Cur),
            2 => Some(Self::End),
            _ => None,
        }
    }

    pub const fn raw(self) -> i32 {
        self as i32
    }
}

impl fmt::Display for SeekWhence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Set => write!(f, "SEEK_SET"),
            Self::Cur => write!(f, "SEEK_CUR"),
            Self::End => write!(f, "SEEK_END"),
        }
    }
}

// ---------------------------------------------------------------------------
// FileType
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FileType {
    Unknown = 0,
    File = 1,
    Dir = 2,
    Symlink = 3,
    CharDevice = 4,
    BlockDevice = 5,
    NamedPipe = 6,
    Socket = 7,
}

impl FileType {
    pub const fn from_raw(v: u8) -> Self {
        match v {
            1 => Self::File,
            2 => Self::Dir,
            3 => Self::Symlink,
            4 => Self::CharDevice,
            5 => Self::BlockDevice,
            6 => Self::NamedPipe,
            7 => Self::Socket,
            _ => Self::Unknown,
        }
    }

    pub const fn raw(self) -> u8 {
        self as u8
    }

    pub const fn from_mode(mode: FileMode) -> Self {
        let t = mode.file_type().raw();
        match t {
            0x8000 => Self::File,
            0x4000 => Self::Dir,
            0xA000 => Self::Symlink,
            0x2000 => Self::CharDevice,
            0x6000 => Self::BlockDevice,
            0x1000 => Self::NamedPipe,
            0xC000 => Self::Socket,
            _ => Self::Unknown,
        }
    }
}

impl fmt::Display for FileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => write!(f, "unknown"),
            Self::File => write!(f, "file"),
            Self::Dir => write!(f, "directory"),
            Self::Symlink => write!(f, "symlink"),
            Self::CharDevice => write!(f, "char-device"),
            Self::BlockDevice => write!(f, "block-device"),
            Self::NamedPipe => write!(f, "named-pipe"),
            Self::Socket => write!(f, "socket"),
        }
    }
}

// ---------------------------------------------------------------------------
// FileStat
// ---------------------------------------------------------------------------

/// Metadata returned by the `Stat` IPC operation.
///
/// All fields are plain integer types so the struct is `repr(C)`-compatible
/// and can be embedded in `StatResponse` without serialisation.
///
/// # Layout
///
/// | Offset | Size | Field        |
/// |--------|------|--------------|
/// | 0      | 1    | `file_type`  |
/// | 1      | 7    | (padding)    |
/// | 8      | 8    | `size`       |
/// | 16     | 2    | `mode`       |
/// | 18     | 2    | (padding)    |
/// | 20     | 4    | `link_count` |
/// | 24     | 4    | `reserved`   |
/// | 28     | 4    | (padding)    |
/// | **32** |      | **total**    |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct FileStat {
    pub file_type: FileType,
    pub _pad: [u8; 7],
    pub size: u64,
    pub mode: FileMode,
    pub link_count: u32,
    pub reserved: u32,
}

impl FileStat {
    pub const fn new(file_type: FileType, size: u64, mode: FileMode, link_count: u32) -> Self {
        Self {
            file_type,
            _pad: [0; 7],
            size,
            mode,
            link_count,
            reserved: 0,
        }
    }
}

impl FileStat {
    /// Validate reserved fields (`reserved` and `_pad` must be zero).
    pub fn validate(&self) -> crate::error::VfsResult<()> {
        if self._pad != [0; 7] {
            return Err(crate::error::VfsError::InvalidReservedField);
        }
        if self.reserved != 0 {
            return Err(crate::error::VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

impl fmt::Display for FileStat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FileStat(type={}, size={}, mode={}, links={})",
            self.file_type, self.size, self.mode, self.link_count
        )
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // -- size assertions ---------------------------------------------------
    #[test]
    fn test_type_sizes() {
        assert_eq!(core::mem::size_of::<ProcessId>(), 8);
        assert_eq!(core::mem::size_of::<FileDescriptor>(), 4);
        assert_eq!(core::mem::size_of::<VfsHandle>(), 8);
        assert_eq!(core::mem::size_of::<PathRef>(), 16);
        assert_eq!(core::mem::size_of::<BufferRef>(), 16);
        assert_eq!(core::mem::size_of::<OpenFlags>(), 4);
        assert_eq!(core::mem::size_of::<FileMode>(), 2);
        assert_eq!(core::mem::size_of::<SeekWhence>(), 1);
        assert_eq!(core::mem::size_of::<FileType>(), 1);
        assert_eq!(core::mem::size_of::<FileStat>(), 32);
    }

    // -- ProcessId ---------------------------------------------------------
    #[test]
    fn test_process_id() {
        let pid = ProcessId::new(42);
        assert_eq!(pid.raw(), 42);
        assert_eq!(u64::from(pid), 42);
        assert_eq!(ProcessId::from(99u64).raw(), 99);
        assert_eq!(ProcessId::INVALID, ProcessId(0));
    }

    // -- FileDescriptor ----------------------------------------------------
    #[test]
    fn test_file_descriptor() {
        let fd = FileDescriptor::new(3);
        assert_eq!(fd.raw(), 3);
        assert!(fd.is_valid());
        assert!(!FileDescriptor::INVALID.is_valid());
        assert_eq!(FileDescriptor::STDIN, FileDescriptor(0));
        assert_eq!(FileDescriptor::STDOUT, FileDescriptor(1));
        assert_eq!(FileDescriptor::STDERR, FileDescriptor(2));
        assert_eq!(i32::from(FileDescriptor::new(7)), 7);
    }

    // -- VfsHandle ---------------------------------------------------------
    #[test]
    fn test_vfs_handle() {
        let h = VfsHandle::new(0xABCD);
        assert_eq!(h.raw(), 0xABCD);
        assert!(h.is_valid());
        assert!(!VfsHandle::INVALID.is_valid());
        assert_eq!(u64::from(VfsHandle::new(0x42)), 0x42);
    }

    // -- PathRef -----------------------------------------------------------
    #[test]
    fn test_path_ref_valid() {
        let p = PathRef::new(0x7f00_1000, 12);
        assert!(p.is_valid());
        assert!(!p.is_empty());
        assert_eq!(p.ptr, 0x7f00_1000);
        assert_eq!(p.len, 12);
    }

    #[test]
    fn test_path_ref_invalid_null_ptr() {
        let p = PathRef::new(0, 12);
        assert!(!p.is_valid());
        assert!(!p.is_empty());
    }

    #[test]
    fn test_path_ref_empty_path() {
        let p = PathRef::new(0x7f00_1000, 0);
        assert!(!p.is_valid());
        assert!(p.is_empty());
    }

    #[test]
    fn test_path_ref_invalid_constant() {
        assert!(!PathRef::INVALID.is_valid());
        assert!(PathRef::INVALID.is_empty());
    }

    #[test]
    fn test_path_ref_repr_c() {
        assert_eq!(core::mem::size_of::<PathRef>(), 16);
    }

    // -- BufferRef ---------------------------------------------------------
    #[test]
    fn test_buffer_ref_valid() {
        let b = BufferRef::new(0x7f00_2000, 4096);
        assert!(b.is_valid());
        assert!(!b.is_empty());
    }

    #[test]
    fn test_buffer_ref_zero_length_allowed() {
        let b = BufferRef::new(0, 0);
        assert!(b.is_valid());
        assert!(b.is_empty());
    }

    #[test]
    fn test_buffer_ref_null_ptr_with_len_is_invalid() {
        let b = BufferRef::new(0, 100);
        assert!(!b.is_valid());
    }

    #[test]
    fn test_buffer_ref_invalid_constant() {
        // INVALID/EMPTY is (ptr=0, len=0); zero-length is always valid.
        assert!(BufferRef::INVALID.is_valid());
        assert!(BufferRef::INVALID.is_empty());
        assert_eq!(BufferRef::INVALID, BufferRef::EMPTY);
    }

    // -- OpenFlags ---------------------------------------------------------
    #[test]
    fn test_open_flags_basic() {
        assert!(OpenFlags::NONE.is_empty());
        assert!(!OpenFlags::RDONLY.is_empty());

        let rw = OpenFlags::READ | OpenFlags::WRITE;
        assert!(rw.contains(OpenFlags::READ));
        assert!(rw.contains(OpenFlags::WRITE));
        assert!(!rw.contains(OpenFlags::CREATE));

        assert_eq!(OpenFlags::RDWR, rw);
        assert_eq!(OpenFlags::RDWR.raw(), 3);
    }

    #[test]
    fn test_open_flags_read_write() {
        assert!(OpenFlags::RDONLY.is_readable());
        assert!(!OpenFlags::RDONLY.is_writable());
        assert!(!OpenFlags::WRONLY.is_readable());
        assert!(OpenFlags::WRONLY.is_writable());
        assert!(OpenFlags::RDWR.is_readable());
        assert!(OpenFlags::RDWR.is_writable());
    }

    #[test]
    fn test_open_flags_bit_ops() {
        let flags = OpenFlags::READ | OpenFlags::WRITE | OpenFlags::CREATE;
        assert_eq!(flags.raw(), 0x0007);

        let masked = flags.intersect(OpenFlags::READ | OpenFlags::EXCL);
        assert_eq!(masked, OpenFlags::READ);

        let not_flags = !flags;
        assert_eq!(not_flags, OpenFlags(!0x0007 & 0x07FF));
    }

    #[test]
    fn test_open_flags_mutate() {
        let mut flags = OpenFlags::READ;
        flags.insert(OpenFlags::WRITE);
        assert_eq!(flags, OpenFlags::RDWR);
        flags.remove(OpenFlags::READ);
        assert_eq!(flags, OpenFlags::WRONLY);
    }

    #[test]
    fn test_open_flags_from_u32() {
        let f = OpenFlags::from(0x0003u32);
        assert_eq!(f, OpenFlags::RDWR);
        let f2 = OpenFlags::from(0xFFFFu32);
        assert_eq!(f2.raw(), 0x07FF);
    }

    // -- FileMode ----------------------------------------------------------
    #[test]
    fn test_file_mode_types() {
        let reg = FileMode::new_regular(0o644);
        assert_eq!(reg.file_type(), FileMode::TYPE_REG);
        assert!(!reg.permissions().is_empty());

        let dir = FileMode::new_directory(0o755);
        assert_eq!(dir.file_type(), FileMode::TYPE_DIR);
        assert_eq!(dir.permissions(), FileMode(0o755));
        assert!(!dir.permissions().is_empty());

        let chr = FileMode::TYPE_CHR;
        assert_eq!(FileType::from_mode(chr), FileType::CharDevice);
        assert_eq!(
            FileType::from_mode(FileMode::new_regular(0)),
            FileType::File
        );
        assert_eq!(FileType::from_mode(dir), FileType::Dir);
    }

    #[test]
    fn test_file_mode_permissions() {
        let mode = FileMode::S_IRWXU | FileMode::S_IRGRP | FileMode::S_IROTH;
        assert!(mode.contains(FileMode::S_IRUSR));
        assert!(mode.contains(FileMode::S_IWUSR));
        assert!(mode.contains(FileMode::S_IXUSR));
        assert!(mode.contains(FileMode::S_IRGRP));
        assert!(mode.contains(FileMode::S_IROTH));
        assert!(!mode.contains(FileMode::S_IWGRP));

        assert_eq!(mode.permissions(), mode);
    }

    #[test]
    fn test_file_mode_sizes() {
        let mode = FileMode::TYPE_REG | FileMode::S_IRWXU;
        let raw: u16 = mode.raw();
        assert_eq!(raw, 0x81C0);
    }

    #[test]
    fn test_file_mode_union() {
        let a = FileMode::S_IRUSR | FileMode::S_IWUSR;
        let b = FileMode::S_IXUSR;
        assert_eq!(a.union(b), FileMode::S_IRWXU);
    }

    // -- SeekWhence --------------------------------------------------------
    #[test]
    fn test_seek_whence() {
        assert_eq!(SeekWhence::Set as i32, 0);
        assert_eq!(SeekWhence::Cur as i32, 1);
        assert_eq!(SeekWhence::End as i32, 2);

        assert_eq!(SeekWhence::from_raw(0), Some(SeekWhence::Set));
        assert_eq!(SeekWhence::from_raw(1), Some(SeekWhence::Cur));
        assert_eq!(SeekWhence::from_raw(2), Some(SeekWhence::End));
        assert_eq!(SeekWhence::from_raw(3), None);
        assert_eq!(SeekWhence::from_raw(-1), None);

        assert_eq!(SeekWhence::Set.raw(), 0);
        assert_eq!(SeekWhence::Cur.raw(), 1);
        assert_eq!(SeekWhence::End.raw(), 2);
    }

    // -- FileType ----------------------------------------------------------
    #[test]
    fn test_file_type_values() {
        assert_eq!(FileType::from_raw(0), FileType::Unknown);
        assert_eq!(FileType::from_raw(1), FileType::File);
        assert_eq!(FileType::from_raw(2), FileType::Dir);
        assert_eq!(FileType::from_raw(7), FileType::Socket);
        assert_eq!(FileType::from_raw(99), FileType::Unknown);

        assert_eq!(FileType::File.raw(), 1);
        assert_eq!(FileType::Dir.raw(), 2);
    }

    #[test]
    fn test_file_type_from_mode() {
        let reg = FileMode::TYPE_REG;
        let dir = FileMode::TYPE_DIR;
        let lnk = FileMode::TYPE_LNK;
        assert_eq!(FileType::from_mode(reg), FileType::File);
        assert_eq!(FileType::from_mode(dir), FileType::Dir);
        assert_eq!(FileType::from_mode(lnk), FileType::Symlink);
    }

    // -- FileStat ----------------------------------------------------------
    #[test]
    fn test_file_stat_new() {
        let st = FileStat::new(FileType::File, 4096, FileMode::new_regular(0o644), 1);
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 4096);
        assert_eq!(st.mode, FileMode::new_regular(0o644));
        assert_eq!(st.link_count, 1);
    }

    #[test]
    fn test_file_stat_layout() {
        assert_eq!(core::mem::size_of::<FileStat>(), 32);
        let st = FileStat::new(FileType::Dir, 0, FileMode::new_directory(0o755), 2);
        assert_eq!(st.file_type, FileType::Dir);
    }

    // -- Display impls -----------------------------------------------------
    #[test]
    fn test_display() {
        assert_eq!(std::format!("{}", ProcessId::new(7)), "ProcessId(7)");
        assert_eq!(std::format!("{}", FileDescriptor::STDOUT), "FD(1)");
        assert!(std::format!("{}", VfsHandle::new(0x42)).contains("0x42"));
        assert_eq!(std::format!("{}", SeekWhence::Set), "SEEK_SET");
        assert_eq!(std::format!("{}", SeekWhence::Cur), "SEEK_CUR");
        assert_eq!(std::format!("{}", FileType::Symlink), "symlink");
        assert_eq!(std::format!("{}", FileType::Dir), "directory");
    }
}
