use core::fmt;

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// VfsResultCode
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VfsResultCode(pub i32);

impl VfsResultCode {
    pub const SUCCESS: Self = Self(0);

    pub const fn new(raw: i32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    pub const fn is_ok(self) -> bool {
        self.0 >= 0
    }

    pub const fn is_err(self) -> bool {
        self.0 < 0
    }
}

impl From<i32> for VfsResultCode {
    fn from(v: i32) -> Self {
        Self(v)
    }
}

impl From<VfsResultCode> for i32 {
    fn from(code: VfsResultCode) -> Self {
        code.0
    }
}

impl fmt::Display for VfsResultCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 == 0 {
            write!(f, "Ok")
        } else {
            write!(f, "Err({})", self.0)
        }
    }
}

// ---------------------------------------------------------------------------
// VfsError
// ---------------------------------------------------------------------------

/// Error codes used in VFS IPC replies.
///
/// Every variant is backed by a stable negative `VfsResultCode` so the
/// wire protocol is language-agnostic.  The numeric layout follows the
/// POSIX errno convention where zero means success and negative values
/// signal specific error conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VfsError {
    /// The requested path or handle does not exist.
    NotFound = -1,
    /// The operation is not permitted for the caller.
    PermissionDenied = -2,
    /// The target already exists (e.g. `O_CREAT | O_EXCL`).
    AlreadyExists = -3,
    /// A component of the path prefix is not a directory.
    NotDirectory = -4,
    /// The object is a directory but a non-directory operation was attempted.
    IsDirectory = -5,
    /// One of the call arguments is invalid.
    InvalidInput = -6,
    /// A low-level I/O error occurred in the storage layer.
    IoError = -7,
    /// The requested operation is not supported by the underlying object.
    Unsupported = -8,
    /// The file exceeds the maximum allowed size.
    FileTooLarge = -9,
    /// No space left on the storage device.
    NoSpace = -10,
    /// The filesystem was mounted read-only.
    ReadOnly = -11,
    /// The pipe or socket peer has closed the connection.
    BrokenPipe = -12,
    /// The operation was interrupted before completion.
    Interrupted = -13,
    /// The operation would block; try again later.
    WouldBlock = -14,
    /// The file descriptor is not open or is out of range.
    InvalidFd = -15,
    /// The process has exhausted its file descriptor table.
    TooManyOpenFiles = -16,
    /// The VFS handle does not refer to an open object.
    BadHandle = -17,
    /// The path reference is malformed or points to inaccessible memory.
    InvalidPath = -18,
    /// The buffer reference is malformed or points to inaccessible memory.
    InvalidBuffer = -19,
    /// The opcode in the header does not match the expected message type.
    InvalidOpcode = -20,
    /// The payload_size field in the header differs from the expected value.
    InvalidMessageSize = -21,
    /// The ABI version in the header is not supported or invalid.
    InvalidAbiVersion = -22,
    /// The result code in a reply header is not a recognised value.
    InvalidResultCode = -23,
    /// A reserved field in a header or struct is non-zero.
    InvalidReservedField = -24,
    /// An unknown or invalid flag was set in a header.
    InvalidFlags = -25,
    /// The mount table is full.
    TooManyMounts = -30,
    /// The requested mount was not found.
    MountNotFound = -31,
    /// An invalid mount operation was attempted.
    InvalidMount = -32,
    /// The namespace table is full.
    TooManyNamespaces = -33,
    /// The requested namespace was not found.
    NamespaceNotFound = -34,
    /// An invalid namespace operation was attempted.
    InvalidNamespace = -35,
    /// The driver registry is full.
    TooManyDrivers = -36,
    /// The requested driver was not found.
    DriverNotFound = -37,
    /// The server-side open file table is full.
    TooManyOpenFilesGlobal = -38,
    /// The process is not bound to a namespace.
    ProcessNotBound = -39,
    /// Cross-device link or rename across different mounted filesystems.
    CrossDevice = -40,
    /// The directory is not empty (contains child entries).
    DirectoryNotEmpty = -41,
    /// The resource is busy (e.g. mount point in use).
    Busy = -42,
    /// The handle's security epoch has been revoked.
    Revoked = -43,
    /// A path-resolution fault: the path is empty or normalises to empty
    /// (e.g. `""`, `"."`, `"a/.."`). Additive (Lane 2 Wave-7).
    EmptyPath = -44,
    /// A path-resolution fault: the path exceeds a length limit — total
    /// bytes over `VFS_MAX_PATH_LEN`, a component over
    /// `VFS_MAX_COMPONENT_LEN`, or more than `VFS_MAX_PATH_COMPONENTS`
    /// components. Additive (Lane 2 Wave-7).
    PathTooLong = -45,
    /// A path-resolution fault: the path contains an embedded NUL byte.
    /// Additive (Lane 2 Wave-7).
    NulInPath = -46,
    /// A path-resolution fault: a relative path climbs above its base
    /// with `..` (absolute paths clamp at `/` instead and never escape).
    /// Additive (Lane 2 Wave-7).
    PathEscapesRoot = -47,
    /// A path-resolution fault: the path contains an ASCII control
    /// character (`< 0x20`, excluding the NUL case above). Additive
    /// (Lane 2 Wave-7 follow-up): the resolve view previously folded
    /// this fault into the generic `InvalidPath`; the legacy
    /// `normalize_path_bytes` view still reports `InvalidPath`.
    ControlInPath = -48,
    /// An internal or unexpected error occurred.
    InternalError = -99,
}

impl VfsError {
    pub const fn to_result_code(self) -> VfsResultCode {
        VfsResultCode(self as i32)
    }

    #[inline(always)]
    pub const fn from_result_code(code: VfsResultCode) -> Option<Self> {
        match code.0 {
            -1 => Some(Self::NotFound),
            -2 => Some(Self::PermissionDenied),
            -3 => Some(Self::AlreadyExists),
            -4 => Some(Self::NotDirectory),
            -5 => Some(Self::IsDirectory),
            -6 => Some(Self::InvalidInput),
            -7 => Some(Self::IoError),
            -8 => Some(Self::Unsupported),
            -9 => Some(Self::FileTooLarge),
            -10 => Some(Self::NoSpace),
            -11 => Some(Self::ReadOnly),
            -12 => Some(Self::BrokenPipe),
            -13 => Some(Self::Interrupted),
            -14 => Some(Self::WouldBlock),
            -15 => Some(Self::InvalidFd),
            -16 => Some(Self::TooManyOpenFiles),
            -17 => Some(Self::BadHandle),
            -18 => Some(Self::InvalidPath),
            -19 => Some(Self::InvalidBuffer),
            -20 => Some(Self::InvalidOpcode),
            -21 => Some(Self::InvalidMessageSize),
            -22 => Some(Self::InvalidAbiVersion),
            -23 => Some(Self::InvalidResultCode),
            -24 => Some(Self::InvalidReservedField),
            -25 => Some(Self::InvalidFlags),
            -30 => Some(Self::TooManyMounts),
            -31 => Some(Self::MountNotFound),
            -32 => Some(Self::InvalidMount),
            -33 => Some(Self::TooManyNamespaces),
            -34 => Some(Self::NamespaceNotFound),
            -35 => Some(Self::InvalidNamespace),
            -36 => Some(Self::TooManyDrivers),
            -37 => Some(Self::DriverNotFound),
            -38 => Some(Self::TooManyOpenFilesGlobal),
            -39 => Some(Self::ProcessNotBound),
            -40 => Some(Self::CrossDevice),
            -41 => Some(Self::DirectoryNotEmpty),
            -42 => Some(Self::Busy),
            -43 => Some(Self::Revoked),
            -44 => Some(Self::EmptyPath),
            -45 => Some(Self::PathTooLong),
            -46 => Some(Self::NulInPath),
            -47 => Some(Self::PathEscapesRoot),
            -48 => Some(Self::ControlInPath),
            -99 => Some(Self::InternalError),
            _ => None,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::NotFound => "resource not found",
            Self::PermissionDenied => "permission denied",
            Self::AlreadyExists => "resource already exists",
            Self::NotDirectory => "not a directory",
            Self::IsDirectory => "is a directory",
            Self::InvalidInput => "invalid argument",
            Self::IoError => "I/O error",
            Self::Unsupported => "operation not supported",
            Self::FileTooLarge => "file too large",
            Self::NoSpace => "no space left",
            Self::ReadOnly => "read-only filesystem",
            Self::BrokenPipe => "broken pipe",
            Self::Interrupted => "interrupted",
            Self::WouldBlock => "operation would block",
            Self::InvalidFd => "invalid file descriptor",
            Self::TooManyOpenFiles => "too many open files",
            Self::BadHandle => "bad VFS handle",
            Self::InvalidPath => "invalid path reference",
            Self::InvalidBuffer => "invalid buffer reference",
            Self::InvalidOpcode => "invalid opcode for message type",
            Self::InvalidMessageSize => "payload size mismatch",
            Self::InvalidAbiVersion => "unsupported ABI version",
            Self::InvalidResultCode => "unknown result code",
            Self::InvalidReservedField => "reserved field is non-zero",
            Self::InvalidFlags => "invalid or unknown flags",
            Self::TooManyMounts => "mount table is full",
            Self::MountNotFound => "mount not found",
            Self::InvalidMount => "invalid mount operation",
            Self::TooManyNamespaces => "namespace table is full",
            Self::NamespaceNotFound => "namespace not found",
            Self::InvalidNamespace => "invalid namespace operation",
            Self::TooManyDrivers => "driver registry is full",
            Self::DriverNotFound => "driver not found",
            Self::TooManyOpenFilesGlobal => "server open file table is full",
            Self::ProcessNotBound => "process is not bound to a namespace",
            Self::CrossDevice => "cross-device link or rename",
            Self::DirectoryNotEmpty => "directory is not empty",
            Self::Busy => "resource is busy",
            Self::Revoked => "security epoch revoked",
            Self::EmptyPath => "empty path",
            Self::PathTooLong => "path too long",
            Self::NulInPath => "NUL byte in path",
            Self::PathEscapesRoot => "path escapes root",
            Self::ControlInPath => "control character in path",
            Self::InternalError => "internal error",
        }
    }
}

impl fmt::Display for VfsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VfsError::{} ({})",
            self.description(),
            self.to_result_code().raw()
        )
    }
}

// ---------------------------------------------------------------------------
// VfsResult
// ---------------------------------------------------------------------------

pub type VfsResult<T> = Result<T, VfsError>;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vfs_result_code() {
        assert!(VfsResultCode::SUCCESS.is_ok());
        assert!(!VfsResultCode::SUCCESS.is_err());

        let err_code = VfsResultCode::new(-1);
        assert!(err_code.is_err());
        assert!(!err_code.is_ok());

        assert_eq!(VfsResultCode::SUCCESS.raw(), 0);
    }

    #[test]
    fn test_vfs_error_to_result_code() {
        assert_eq!(VfsError::NotFound.to_result_code(), VfsResultCode(-1));
        assert_eq!(
            VfsError::PermissionDenied.to_result_code(),
            VfsResultCode(-2)
        );
        assert_eq!(VfsError::InternalError.to_result_code(), VfsResultCode(-99));

        assert!(VfsError::NotFound.to_result_code().is_err());
        assert!(VfsError::InternalError.to_result_code().is_err());
    }

    #[test]
    fn test_vfs_error_from_result_code() {
        assert_eq!(
            VfsError::from_result_code(VfsResultCode(-1)),
            Some(VfsError::NotFound)
        );
        assert_eq!(
            VfsError::from_result_code(VfsResultCode(-15)),
            Some(VfsError::InvalidFd)
        );
        assert_eq!(
            VfsError::from_result_code(VfsResultCode(-99)),
            Some(VfsError::InternalError)
        );
        assert_eq!(VfsError::from_result_code(VfsResultCode(0)), None);
        assert_eq!(VfsError::from_result_code(VfsResultCode(42)), None);
        assert_eq!(VfsError::from_result_code(VfsResultCode(-999)), None);
    }

    #[test]
    fn test_vfs_error_round_trip() {
        let variants = [
            VfsError::NotFound,
            VfsError::PermissionDenied,
            VfsError::AlreadyExists,
            VfsError::NotDirectory,
            VfsError::IsDirectory,
            VfsError::InvalidInput,
            VfsError::IoError,
            VfsError::Unsupported,
            VfsError::FileTooLarge,
            VfsError::NoSpace,
            VfsError::ReadOnly,
            VfsError::BrokenPipe,
            VfsError::Interrupted,
            VfsError::WouldBlock,
            VfsError::InvalidFd,
            VfsError::TooManyOpenFiles,
            VfsError::BadHandle,
            VfsError::InvalidPath,
            VfsError::InvalidBuffer,
            VfsError::InvalidOpcode,
            VfsError::InvalidMessageSize,
            VfsError::InvalidAbiVersion,
            VfsError::InvalidResultCode,
            VfsError::InvalidReservedField,
            VfsError::InvalidFlags,
            VfsError::TooManyMounts,
            VfsError::MountNotFound,
            VfsError::InvalidMount,
            VfsError::TooManyNamespaces,
            VfsError::NamespaceNotFound,
            VfsError::InvalidNamespace,
            VfsError::TooManyDrivers,
            VfsError::DriverNotFound,
            VfsError::TooManyOpenFilesGlobal,
            VfsError::ProcessNotBound,
            VfsError::CrossDevice,
            VfsError::DirectoryNotEmpty,
            VfsError::Busy,
            VfsError::Revoked,
            VfsError::EmptyPath,
            VfsError::PathTooLong,
            VfsError::NulInPath,
            VfsError::PathEscapesRoot,
            VfsError::ControlInPath,
            VfsError::InternalError,
        ];
        for err in &variants {
            let code = err.to_result_code();
            let back = VfsError::from_result_code(code);
            assert_eq!(back, Some(*err));
        }
    }

    #[test]
    fn test_vfs_error_descriptions() {
        assert_eq!(VfsError::NotFound.description(), "resource not found");
        assert_eq!(VfsError::InvalidFd.description(), "invalid file descriptor");
        assert_eq!(
            VfsError::TooManyOpenFiles.description(),
            "too many open files"
        );
        assert_eq!(VfsError::InternalError.description(), "internal error");
        assert_eq!(
            VfsError::InvalidReservedField.description(),
            "reserved field is non-zero"
        );
        assert_eq!(
            VfsError::InvalidFlags.description(),
            "invalid or unknown flags"
        );
        assert_eq!(VfsError::TooManyMounts.description(), "mount table is full");
        assert_eq!(VfsError::MountNotFound.description(), "mount not found");
        assert_eq!(
            VfsError::InvalidMount.description(),
            "invalid mount operation"
        );
        assert_eq!(
            VfsError::TooManyNamespaces.description(),
            "namespace table is full"
        );
        assert_eq!(
            VfsError::NamespaceNotFound.description(),
            "namespace not found"
        );
        assert_eq!(
            VfsError::InvalidNamespace.description(),
            "invalid namespace operation"
        );
        assert_eq!(
            VfsError::TooManyDrivers.description(),
            "driver registry is full"
        );
        assert_eq!(VfsError::DriverNotFound.description(), "driver not found");
        assert_eq!(
            VfsError::TooManyOpenFilesGlobal.description(),
            "server open file table is full"
        );
        assert_eq!(
            VfsError::ProcessNotBound.description(),
            "process is not bound to a namespace"
        );
        assert_eq!(
            VfsError::CrossDevice.description(),
            "cross-device link or rename"
        );
        assert_eq!(
            VfsError::DirectoryNotEmpty.description(),
            "directory is not empty"
        );
        assert_eq!(VfsError::Busy.description(), "resource is busy");
        assert_eq!(VfsError::Revoked.description(), "security epoch revoked");
        assert_eq!(VfsError::EmptyPath.description(), "empty path");
        assert_eq!(VfsError::PathTooLong.description(), "path too long");
        assert_eq!(VfsError::NulInPath.description(), "NUL byte in path");
        assert_eq!(
            VfsError::PathEscapesRoot.description(),
            "path escapes root"
        );
        assert_eq!(
            VfsError::ControlInPath.description(),
            "control character in path"
        );
        assert_eq!(VfsError::ControlInPath.to_result_code(), VfsResultCode(-48));
    }

    #[test]
    fn test_vfs_result_code_sizes() {
        assert_eq!(core::mem::size_of::<VfsResultCode>(), 4);
        assert_eq!(core::mem::size_of::<VfsError>(), 1);
    }
}
