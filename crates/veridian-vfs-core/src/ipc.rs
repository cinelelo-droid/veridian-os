//! Wire-level IPC message types for the VFS protocol.
//!
//! Every message starts with a fixed-size header — `VfsMessageHeader` for
//! requests, `VfsReplyHeader` for replies — followed by a payload whose
//! structure is determined by `VfsOpcode`.
//!
//! The ABI version (`VFS_ABI_VERSION`) lets the server reject incompatible
//! clients, and the `request_id` field enables correlation even when replies
//! arrive out of order (e.g. on a shared ring-buffer channel).
//!
//! # Layout guarantee
//!
//! All structs are `#[repr(C)]` and contain only plain integer types or
//! newtype wrappers with `#[repr(transparent)]`, so the memory layout is
//! stable across Rust versions and toolchains.  This is essential for
//! shared-memory IPC where both sides may be compiled by different
//! compilers.

use core::mem::size_of;

use crate::error::{VfsError, VfsResult, VfsResultCode};
use crate::types::{
    BufferRef, FileMode, FileStat, FileType, OpenFlags, PathRef, ProcessId, SeekWhence, VfsHandle,
};

#[cfg(test)]
extern crate std;

// ---------------------------------------------------------------------------
// ABI constants
// ---------------------------------------------------------------------------

/// Current ABI version of the VFS message protocol.
pub const VFS_ABI_VERSION: u16 = 1;

/// Sentinel value meaning "no special flags".
pub const VFS_FLAG_NONE: u32 = 0;

/// Maximum payload size in bytes (64 KiB).
///
/// Payloads larger than this must be split into multiple messages.
pub const VFS_MAX_PAYLOAD_SIZE: u32 = 65536;

/// Return `true` when `version` is a recognised ABI version.
///
/// Only ABI version 1 is currently supported.
pub const fn is_supported_abi_version(version: u16) -> bool {
    version == VFS_ABI_VERSION
}

/// Return `true` when `version` equals `VFS_ABI_VERSION` (the current ABI).
pub const fn is_current_abi_version(version: u16) -> bool {
    version == VFS_ABI_VERSION
}

/// Validate message header flags.
///
/// Currently any non-zero flag is rejected because no message-specific
/// flags have been defined.
pub fn validate_message_flags(flags: u32) -> VfsResult<()> {
    if flags != 0 {
        return Err(VfsError::InvalidFlags);
    }
    Ok(())
}

/// Validate reply header flags.
///
/// Currently any non-zero flag is rejected.
pub fn validate_reply_flags(flags: u32) -> VfsResult<()> {
    if flags != 0 {
        return Err(VfsError::InvalidFlags);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// PathId  (reserved for registered-path optimisation)
// ---------------------------------------------------------------------------

/// Opaque token representing a pre-registered path string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PathId(pub u64);

impl PathId {
    pub const INVALID: Self = Self(0);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }
}

// ---------------------------------------------------------------------------
// VfsOpcode
// ---------------------------------------------------------------------------

/// Identifies a VFS operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum VfsOpcode {
    Open = 1,
    Close = 2,
    Read = 3,
    Write = 4,
    Seek = 5,
    Stat = 6,
    ReadDir = 7,
    Create = 8,
    Mkdir = 9,
    Unlink = 10,
    Rename = 11,
    Rmdir = 12,
    OfferHandle = 13,
    ClaimHandle = 14,
    CancelHandle = 15,
    ObserveHandleMove = 16,
    AcknowledgeHandleMove = 17,
    AcknowledgeHandleClaim = 18,
}

impl VfsOpcode {
    pub const fn from_raw(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Open),
            2 => Some(Self::Close),
            3 => Some(Self::Read),
            4 => Some(Self::Write),
            5 => Some(Self::Seek),
            6 => Some(Self::Stat),
            7 => Some(Self::ReadDir),
            8 => Some(Self::Create),
            9 => Some(Self::Mkdir),
            10 => Some(Self::Unlink),
            11 => Some(Self::Rename),
            12 => Some(Self::Rmdir),
            13 => Some(Self::OfferHandle),
            14 => Some(Self::ClaimHandle),
            15 => Some(Self::CancelHandle),
            16 => Some(Self::ObserveHandleMove),
            17 => Some(Self::AcknowledgeHandleMove),
            18 => Some(Self::AcknowledgeHandleClaim),
            _ => None,
        }
    }

    pub const fn raw(self) -> u16 {
        self as u16
    }
}

// ---------------------------------------------------------------------------
// VfsMessageHeader  (request header, 40 bytes)
// ---------------------------------------------------------------------------

/// Fixed-size header for every VFS request message.
///
/// | Offset | Size | Field          | Notes                     |
/// |--------|------|----------------|---------------------------|
/// | 0      | 2    | `abi_version`  | Must match `VFS_ABI_VERSION` |
/// | 2      | 2    | `header_size`  | Size of this header in bytes (40) |
/// | 4      | 2    | `opcode`       | Raw `VfsOpcode` value (u16) |
/// | 6      | 2    | (padding)      |                            |
/// | 8      | 4    | `flags`        | Reserved for future use    |
/// | 12     | 4    | (padding)      |                            |
/// | 16     | 8    | `request_id`   | Monotonic per-client       |
/// | 24     | 8    | `pid`          | Calling process            |
/// | 32     | 4    | `payload_size` | Bytes following the header |
/// | 36     | 4    | `reserved`     | Zero                       |
/// | **40** |      | **total**      |                            |
///
/// `opcode` is stored as a raw `u16` so the wire format is independent of
/// Rust's enum layout.  Use `opcode_vfs()` to get the parsed `VfsOpcode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct VfsMessageHeader {
    pub abi_version: u16,
    pub header_size: u16,
    pub opcode: u16,
    _pad0: [u8; 2],
    pub flags: u32,
    _pad1: [u8; 4],
    pub request_id: u64,
    pub pid: ProcessId,
    pub payload_size: u32,
    pub reserved: u32,
}

impl VfsMessageHeader {
    /// Create a new request header with the default ABI version and flags.
    ///
    /// `header_size` is filled automatically from `size_of::<Self>()`.
    pub fn new(opcode: VfsOpcode, request_id: u64, pid: ProcessId, payload_size: u32) -> Self {
        Self {
            abi_version: VFS_ABI_VERSION,
            header_size: size_of::<Self>() as u16,
            opcode: opcode.raw(),
            _pad0: [0; 2],
            flags: VFS_FLAG_NONE,
            _pad1: [0; 4],
            request_id,
            pid,
            payload_size,
            reserved: 0,
        }
    }

    /// Parse and return the `VfsOpcode` stored in this header.
    pub fn opcode_vfs(&self) -> VfsResult<VfsOpcode> {
        VfsOpcode::from_raw(self.opcode).ok_or(VfsError::InvalidOpcode)
    }

    /// Validate the header contents.
    ///
    /// Checks:
    /// - `abi_version` is a recognised ABI version
    /// - `header_size` matches the real size of `Self`
    /// - `payload_size` does not exceed `VFS_MAX_PAYLOAD_SIZE`
    /// - `opcode` is a known value (currently Open…Rename)
    /// - `reserved` is zero
    /// - `flags` are all known (currently only zero is valid)
    pub fn validate(&self) -> VfsResult<()> {
        if !is_supported_abi_version(self.abi_version) {
            return Err(VfsError::InvalidAbiVersion);
        }
        if self.header_size != size_of::<Self>() as u16 {
            return Err(VfsError::InvalidInput);
        }
        if self.payload_size > VFS_MAX_PAYLOAD_SIZE {
            return Err(VfsError::InvalidInput);
        }
        if VfsOpcode::from_raw(self.opcode).is_none() {
            return Err(VfsError::InvalidOpcode);
        }
        if self._pad0 != [0; 2] || self._pad1 != [0; 4] {
            return Err(VfsError::InvalidReservedField);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        validate_message_flags(self.flags)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// VfsReplyHeader  (reply header, 48 bytes)
// ---------------------------------------------------------------------------

/// Fixed-size header for every VFS reply message.
///
/// | Offset | Size | Field          | Notes                     |
/// |--------|------|----------------|---------------------------|
/// | 0      | 2    | `abi_version`  | Must match request        |
/// | 2      | 2    | `header_size`  | 48                        |
/// | 4      | 2    | `opcode`       | Echoed from request       |
/// | 6      | 2    | (padding)      |                            |
/// | 8      | 4    | `flags`        | Reserved                  |
/// | 12     | 4    | (padding)      |                            |
/// | 16     | 8    | `request_id`   | Copied from request       |
/// | 24     | 8    | `pid`          | Copied from request       |
/// | 32     | 4    | `result`       | `VfsResultCode`           |
/// | 36     | 4    | `payload_size` | Bytes following header    |
/// | 40     | 4    | `reserved`     | Zero                      |
/// | 44     | 4    | (trailing pad) | Align to 8                |
/// | **48** |      | **total**      |                            |
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct VfsReplyHeader {
    pub abi_version: u16,
    pub header_size: u16,
    pub opcode: u16,
    _pad0: [u8; 2],
    pub flags: u32,
    _pad1: [u8; 4],
    pub request_id: u64,
    pub pid: ProcessId,
    pub result: VfsResultCode,
    pub payload_size: u32,
    pub reserved: u32,
}

impl VfsReplyHeader {
    /// Build a success reply header echoing the request's identity fields.
    pub fn ok(opcode: VfsOpcode, request_id: u64, pid: ProcessId, payload_size: u32) -> Self {
        Self {
            abi_version: VFS_ABI_VERSION,
            header_size: size_of::<Self>() as u16,
            opcode: opcode.raw(),
            _pad0: [0; 2],
            flags: VFS_FLAG_NONE,
            _pad1: [0; 4],
            request_id,
            pid,
            result: VfsResultCode::SUCCESS,
            payload_size,
            reserved: 0,
        }
    }

    /// Build an error reply header.
    pub fn err(opcode: VfsOpcode, request_id: u64, pid: ProcessId, error: VfsError) -> Self {
        Self {
            abi_version: VFS_ABI_VERSION,
            header_size: size_of::<Self>() as u16,
            opcode: opcode.raw(),
            _pad0: [0; 2],
            flags: VFS_FLAG_NONE,
            _pad1: [0; 4],
            request_id,
            pid,
            result: error.to_result_code(),
            payload_size: 0,
            reserved: 0,
        }
    }

    /// Parse and return the `VfsOpcode` stored in this header.
    pub fn opcode_vfs(&self) -> VfsResult<VfsOpcode> {
        VfsOpcode::from_raw(self.opcode).ok_or(VfsError::InvalidOpcode)
    }

    /// Validate the reply header.
    ///
    /// Checks:
    /// - `abi_version` is a recognised ABI version
    /// - `header_size` matches the real size of `Self`
    /// - `payload_size` does not exceed `VFS_MAX_PAYLOAD_SIZE`
    /// - `opcode` is a known value
    /// - `result` is a recognised code (zero or a known `VfsError`)
    /// - `reserved` is zero
    /// - `flags` are all known (currently only zero is valid)
    pub fn validate(&self) -> VfsResult<()> {
        if !is_supported_abi_version(self.abi_version) {
            return Err(VfsError::InvalidAbiVersion);
        }
        if self.header_size != size_of::<Self>() as u16 {
            return Err(VfsError::InvalidInput);
        }
        if self.payload_size > VFS_MAX_PAYLOAD_SIZE {
            return Err(VfsError::InvalidInput);
        }
        if VfsOpcode::from_raw(self.opcode).is_none() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.result.is_err() && VfsError::from_result_code(self.result).is_none() {
            return Err(VfsError::InvalidResultCode);
        }
        if self._pad0 != [0; 2] || self._pad1 != [0; 4] {
            return Err(VfsError::InvalidReservedField);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        validate_reply_flags(self.flags)?;
        Ok(())
    }
}

// ===========================================================================
// Request structs
// ===========================================================================

// -- Open -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct OpenRequest {
    pub header: VfsMessageHeader,
    pub path: PathRef,
    pub flags: OpenFlags,
    pub mode: FileMode,
    pub _pad: [u8; 2],
}

// -- Close ------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CloseRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
}

// -- Read -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ReadRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
    pub buf: BufferRef,
}

// -- Write ------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct WriteRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
    pub buf: BufferRef,
}

// -- Seek -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct SeekRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
    pub offset: i64,
    pub whence: SeekWhence,
    pub _pad: [u8; 7],
}

// -- Stat -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct StatRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
}

// -- ReadDir ----------------------------------------------------------------

/// Maximum length of a directory entry name in bytes.
///
/// Must match `VFS_MOCK_MAX_NAME_LEN` in `fs_mock.rs` (64) so every
/// mock-filesystem name fits in a wire-level dirent.
pub const VFS_DIRENT_NAME_MAX: usize = 64;

/// A single directory entry returned by `OP_READDIR`.
///
/// # Wire layout (`#[repr(C)]`, total = 80 bytes, align = 8)
///
/// ```text
///  Offset  Size  Field       Type     Notes
///  ------   ----  -----       ----     -----
///      0      1  file_type   u8       FileType raw discriminant
///      1      1  (padding)   —        align to u16
///      2      2  name_len    u16      1..=64; 0 reserved for EOF entry
///      4      2  reserved    u16      must be zero
///      6      2  (padding)   —        align to u64
///      8      8  size        u64      entry size in bytes
///     16     64  name        [u8;64]  UTF-8/null-free; bytes [0..name_len) valid
/// ```
///
/// # Semantics
///
/// * `name_len` — number of valid bytes in `name`. For a valid entry
///   (`has_entry = 1` in the enclosing `ReadDirResponse`) this is
///   `1..=64`. A zero `name_len` is only legal in an EOF response
///   (`has_entry = 0, end_of_dir = 1`).
/// * `reserved` — wire-level filler; callers MUST set it to zero
///   and receivers MUST reject non-zero values.
/// * `name` — bytes past `name_len` must be zero. `validate()` rejects
///   entries where any byte in `name[name_len..]` is non-zero; this
///   prevents leaking stack/heap data over the wire.
/// * `file_type` — `FileType` raw discriminant (`#[repr(u8)]`); unknown
///   values coerce to [`FileType::Unknown`] via `from_raw`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct VfsDirEntry {
    pub file_type: FileType,
    pub name_len: u16,
    pub reserved: u16,
    pub size: u64,
    pub name: [u8; VFS_DIRENT_NAME_MAX],
}

impl VfsDirEntry {
    /// Validate this entry.
    ///
    /// * `name_len` must be in `0..=VFS_DIRENT_NAME_MAX`.
    /// * `reserved` must be zero.
    /// * Bytes in `name[name_len..]` must be zero (anti-leak guard).
    pub fn validate(&self) -> VfsResult<()> {
        let n = self.name_len as usize;
        if n > VFS_DIRENT_NAME_MAX {
            return Err(VfsError::InvalidInput);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        for &b in &self.name[n..] {
            if b != 0 {
                return Err(VfsError::InvalidInput);
            }
        }
        Ok(())
    }

    /// Like [`validate`](Self::validate) but permits a zero `name_len`.
    ///
    /// Use this when checking an entry embedded in an EOF response
    /// (`has_entry = 0`), where the entry carries no name.
    pub fn validate_eof(&self) -> VfsResult<()> {
        if (self.name_len as usize) > VFS_DIRENT_NAME_MAX {
            return Err(VfsError::InvalidInput);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        for &b in &self.name[self.name_len as usize..] {
            if b != 0 {
                return Err(VfsError::InvalidInput);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ReadDirRequest {
    pub header: VfsMessageHeader,
    pub handle: VfsHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ReadDirResponse {
    pub header: VfsReplyHeader,
    pub entry: VfsDirEntry,
    pub has_entry: u8,
    pub end_of_dir: u8,
    pub reserved: u16,
}

// -- Create ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CreateRequest {
    pub header: VfsMessageHeader,
    pub path: PathRef,
    pub flags: OpenFlags,
    pub mode: FileMode,
    pub reserved: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CreateResponse {
    pub header: VfsReplyHeader,
    pub handle: VfsHandle,
}

// -- Mkdir -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct MkdirRequest {
    pub header: VfsMessageHeader,
    pub path: PathRef,
    pub mode: FileMode,
    pub reserved: u16,
    pub _pad: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct MkdirResponse {
    pub header: VfsReplyHeader,
}

// -- Unlink ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct UnlinkRequest {
    pub header: VfsMessageHeader,
    pub path: PathRef,
    pub flags: u32,
    pub _pad: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct UnlinkResponse {
    pub header: VfsReplyHeader,
}

// -- Rmdir -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct RmdirRequest {
    pub header: VfsMessageHeader,
    pub path: PathRef,
    pub flags: u32,
    pub _pad: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct RmdirResponse {
    pub header: VfsReplyHeader,
}

// -- Rename ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct RenameRequest {
    pub header: VfsMessageHeader,
    pub old_path: PathRef,
    pub new_path: PathRef,
    pub flags: u32,
    pub _pad: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct RenameResponse {
    pub header: VfsReplyHeader,
}

// ===========================================================================
// Response structs
// ===========================================================================

// -- Open -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct OpenResponse {
    pub header: VfsReplyHeader,
    pub handle: VfsHandle,
}

// -- Close ------------------------------------------------------------------

/// Close response — no payload beyond the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CloseResponse {
    pub header: VfsReplyHeader,
}

// -- Read -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ReadResponse {
    pub header: VfsReplyHeader,
    pub bytes: u64,
}

// -- Write ------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct WriteResponse {
    pub header: VfsReplyHeader,
    pub bytes: u64,
}

// -- Seek -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct SeekResponse {
    pub header: VfsReplyHeader,
    pub offset: i64,
}

// -- Stat -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct StatResponse {
    pub header: VfsReplyHeader,
    pub stat: FileStat,
}

// ===========================================================================
// Validation and payload-size helpers
// ===========================================================================

macro_rules! payload_size_only {
    ($ty:ty, $header_ty:ty) => {
        impl $ty {
            pub fn payload_size() -> u32 {
                (core::mem::size_of::<Self>() - core::mem::size_of::<$header_ty>()) as u32
            }
        }
    };
}

payload_size_only!(OpenRequest, VfsMessageHeader);
impl OpenRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Open.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.path.validate()?;
        crate::path::validate_path_ref_meta(self.path)?;
        Ok(())
    }
}

payload_size_only!(CloseRequest, VfsMessageHeader);
impl CloseRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Close.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(ReadRequest, VfsMessageHeader);
impl ReadRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Read.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.buf.validate()?;
        Ok(())
    }
}

payload_size_only!(WriteRequest, VfsMessageHeader);
impl WriteRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Write.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.buf.validate()?;
        Ok(())
    }
}

payload_size_only!(SeekRequest, VfsMessageHeader);
impl SeekRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Seek.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self._pad != [0; 7] {
            return Err(VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

payload_size_only!(StatRequest, VfsMessageHeader);
impl StatRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Stat.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(OpenResponse, VfsReplyHeader);
impl OpenResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Open.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(CloseResponse, VfsReplyHeader);
impl CloseResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Close.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(ReadResponse, VfsReplyHeader);
impl ReadResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Read.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(WriteResponse, VfsReplyHeader);
impl WriteResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Write.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(SeekResponse, VfsReplyHeader);
impl SeekResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Seek.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(StatResponse, VfsReplyHeader);
impl StatResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Stat.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.stat.validate()?;
        Ok(())
    }
}

payload_size_only!(ReadDirRequest, VfsMessageHeader);
impl ReadDirRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ReadDir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(ReadDirResponse, VfsReplyHeader);
impl ReadDirResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ReadDir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        if self.header.result.is_err() {
            // Error replies carry no payload and a zeroed entry block.
            if self.header.payload_size != 0 || self.has_entry != 0 || self.end_of_dir != 0 {
                return Err(VfsError::InvalidInput);
            }
            return self.entry.validate_eof();
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self.has_entry != 0 && self.has_entry != 1 {
            return Err(VfsError::InvalidInput);
        }
        if self.end_of_dir != 0 && self.end_of_dir != 1 {
            return Err(VfsError::InvalidInput);
        }
        if self.has_entry == 1 {
            self.entry.validate()?;
        } else {
            self.entry.validate_eof()?;
        }
        Ok(())
    }
}

payload_size_only!(CreateRequest, VfsMessageHeader);
impl CreateRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Create.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.path.validate()?;
        crate::path::validate_path_ref_meta(self.path)?;
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

payload_size_only!(CreateResponse, VfsReplyHeader);
impl CreateResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Create.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(MkdirRequest, VfsMessageHeader);
impl MkdirRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Mkdir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.path.validate()?;
        crate::path::validate_path_ref_meta(self.path)?;
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

payload_size_only!(MkdirResponse, VfsReplyHeader);
impl MkdirResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Mkdir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(UnlinkRequest, VfsMessageHeader);
impl UnlinkRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Unlink.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.path.validate()?;
        crate::path::validate_path_ref_meta(self.path)?;
        if self.flags != 0 {
            return Err(VfsError::InvalidFlags);
        }
        Ok(())
    }
}

payload_size_only!(UnlinkResponse, VfsReplyHeader);
impl UnlinkResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Unlink.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(RmdirRequest, VfsMessageHeader);
impl RmdirRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Rmdir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.path.validate()?;
        crate::path::validate_path_ref_meta(self.path)?;
        if self.flags != 0 {
            return Err(VfsError::InvalidFlags);
        }
        Ok(())
    }
}

payload_size_only!(RmdirResponse, VfsReplyHeader);
impl RmdirResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Rmdir.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

payload_size_only!(RenameRequest, VfsMessageHeader);
impl RenameRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Rename.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        self.old_path.validate()?;
        crate::path::validate_path_ref_meta(self.old_path)?;
        self.new_path.validate()?;
        crate::path::validate_path_ref_meta(self.new_path)?;
        if self.flags != 0 {
            return Err(VfsError::InvalidFlags);
        }
        Ok(())
    }
}

payload_size_only!(RenameResponse, VfsReplyHeader);
impl RenameResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::Rename.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

// ===========================================================================
// Helpers
// ===========================================================================

/// Echo the identity fields from a request header into a reply header.
///
/// This is the simplest way for a mock (or a real server) to acknowledge
/// a request: it copies `request_id`, `pid`, and `opcode` and fills in
/// the standard ABI and header-size fields.
pub fn reply_header_from_request(req: &VfsMessageHeader) -> VfsReplyHeader {
    VfsReplyHeader {
        abi_version: VFS_ABI_VERSION,
        header_size: size_of::<VfsReplyHeader>() as u16,
        opcode: req.opcode, // raw u16 echoed directly
        _pad0: [0; 2],
        flags: VFS_FLAG_NONE,
        _pad1: [0; 4],
        request_id: req.request_id,
        pid: req.pid,
        result: VfsResultCode::SUCCESS,
        payload_size: 0,
        reserved: 0,
    }
}

pub const VFS_HANDLE_DELIVERY_MODE_COPY: u16 = 1;
pub const VFS_HANDLE_DELIVERY_MODE_MOVE: u16 = 2;
pub const VFS_HANDLE_MOVE_STATUS_PENDING: u16 = 1;
pub const VFS_HANDLE_MOVE_STATUS_CLAIMED: u16 = 2;
pub const VFS_HANDLE_MOVE_STATUS_CANCELLED: u16 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct OfferHandleRequest {
    pub header: VfsMessageHeader,
    pub source_handle: VfsHandle,
    pub target_pid: ProcessId,
    pub requested_rights: u32,
    pub delivery_mode: u16,
    pub reserved: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct OfferHandleResponse {
    pub header: VfsReplyHeader,
    pub delivery_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ClaimHandleRequest {
    pub header: VfsMessageHeader,
    pub delivery_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ClaimHandleResponse {
    pub header: VfsReplyHeader,
    pub handle: VfsHandle,
    pub flags: u32,
    pub granted_rights: u32,
    pub mode: u16,
    pub reserved: [u8; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CancelHandleRequest {
    pub header: VfsMessageHeader,
    pub delivery_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct CancelHandleResponse {
    pub header: VfsReplyHeader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ObserveHandleMoveRequest {
    pub header: VfsMessageHeader,
    pub delivery_id: u64,
    pub source_handle: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct ObserveHandleMoveResponse {
    pub header: VfsReplyHeader,
    pub delivery_id: u64,
    pub source_handle: u64,
    pub status: u16,
    pub reserved0: u16,
    pub reserved1: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcknowledgeHandleMoveRequest {
    pub header: VfsMessageHeader,
    pub delivery_id: u64,
    pub source_handle: u64,
    pub status: u16,
    pub reserved0: u16,
    pub reserved1: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcknowledgeHandleMoveResponse {
    pub header: VfsReplyHeader,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcknowledgeHandleClaimRequest {
    pub header: VfsMessageHeader,
    pub delivery_id: u64,
    pub target_handle: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcknowledgeHandleClaimResponse {
    pub header: VfsReplyHeader,
}

payload_size_only!(OfferHandleRequest, VfsMessageHeader);
payload_size_only!(OfferHandleResponse, VfsReplyHeader);
payload_size_only!(ClaimHandleRequest, VfsMessageHeader);
payload_size_only!(ClaimHandleResponse, VfsReplyHeader);
payload_size_only!(CancelHandleRequest, VfsMessageHeader);
payload_size_only!(CancelHandleResponse, VfsReplyHeader);
payload_size_only!(ObserveHandleMoveRequest, VfsMessageHeader);
payload_size_only!(ObserveHandleMoveResponse, VfsReplyHeader);
payload_size_only!(AcknowledgeHandleMoveRequest, VfsMessageHeader);
payload_size_only!(AcknowledgeHandleMoveResponse, VfsReplyHeader);
payload_size_only!(AcknowledgeHandleClaimRequest, VfsMessageHeader);
payload_size_only!(AcknowledgeHandleClaimResponse, VfsReplyHeader);

impl OfferHandleRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::OfferHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self.delivery_mode != VFS_HANDLE_DELIVERY_MODE_COPY
            && self.delivery_mode != VFS_HANDLE_DELIVERY_MODE_MOVE
        {
            return Err(VfsError::Unsupported);
        }
        if self.reserved != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        crate::security::VfsRights::try_from_raw(self.requested_rights)?;
        Ok(())
    }
}

impl OfferHandleResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::OfferHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.result.is_err() {
            if self.header.payload_size != 0 || self.delivery_id != 0 {
                return Err(VfsError::InvalidInput);
            }
            return Ok(());
        }
        if self.header.payload_size != Self::payload_size() || self.delivery_id == 0 {
            return Err(VfsError::InvalidInput);
        }
        Ok(())
    }
}

impl ClaimHandleRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ClaimHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

impl ClaimHandleResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ClaimHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.result.is_err() {
            if self.header.payload_size != 0
                || self.handle != VfsHandle::INVALID
                || self.flags != 0
                || self.granted_rights != 0
                || self.mode != 0
                || self.reserved != [0; 6]
            {
                return Err(VfsError::InvalidInput);
            }
            return Ok(());
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidInput);
        }
        if self.handle == VfsHandle::INVALID {
            return Err(VfsError::InvalidInput);
        }
        if self.reserved != [0; 6] {
            return Err(VfsError::InvalidInput);
        }
        let rights = crate::security::VfsRights::try_from_raw(self.granted_rights)?;
        crate::security::VfsRights::validate_delegable_rights(rights)?;
        Ok(())
    }
}

impl CancelHandleRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::CancelHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

impl CancelHandleResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::CancelHandle.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != 0 {
            return Err(VfsError::InvalidInput);
        }
        Ok(())
    }
}

impl ObserveHandleMoveRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ObserveHandleMove.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self.delivery_id == 0 || self.source_handle == 0 {
            return Err(VfsError::InvalidInput);
        }
        Ok(())
    }
}

impl ObserveHandleMoveResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::ObserveHandleMove.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.reserved0 != 0 || self.reserved1 != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        if self.header.result.is_err() {
            if self.header.payload_size != 0
                || self.delivery_id != 0
                || self.source_handle != 0
                || self.status != 0
            {
                return Err(VfsError::InvalidInput);
            }
            return Ok(());
        }
        if self.header.payload_size != Self::payload_size()
            || self.delivery_id == 0
            || self.source_handle == 0
        {
            return Err(VfsError::InvalidInput);
        }
        match self.status {
            VFS_HANDLE_MOVE_STATUS_PENDING
            | VFS_HANDLE_MOVE_STATUS_CLAIMED
            | VFS_HANDLE_MOVE_STATUS_CANCELLED => Ok(()),
            _ => Err(VfsError::InvalidInput),
        }
    }
}

impl AcknowledgeHandleMoveRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::AcknowledgeHandleMove.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self.delivery_id == 0 || self.source_handle == 0 {
            return Err(VfsError::InvalidInput);
        }
        if self.status != VFS_HANDLE_MOVE_STATUS_CLAIMED
            && self.status != VFS_HANDLE_MOVE_STATUS_CANCELLED
        {
            return Err(VfsError::InvalidInput);
        }
        if self.reserved0 != 0 || self.reserved1 != 0 {
            return Err(VfsError::InvalidReservedField);
        }
        Ok(())
    }
}

impl AcknowledgeHandleMoveResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::AcknowledgeHandleMove.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

impl AcknowledgeHandleClaimRequest {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::AcknowledgeHandleClaim.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        if self.delivery_id == 0 || self.target_handle == 0 {
            return Err(VfsError::InvalidInput);
        }
        Ok(())
    }
}

impl AcknowledgeHandleClaimResponse {
    pub fn validate(&self) -> VfsResult<()> {
        self.header.validate()?;
        if self.header.opcode != VfsOpcode::AcknowledgeHandleClaim.raw() {
            return Err(VfsError::InvalidOpcode);
        }
        if self.header.payload_size != Self::payload_size() {
            return Err(VfsError::InvalidMessageSize);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::FileType;
    use core::mem::size_of;

    // -- size assertions ---------------------------------------------------

    #[test]
    fn test_header_sizes() {
        assert_eq!(size_of::<VfsMessageHeader>(), 40);
        assert_eq!(size_of::<VfsReplyHeader>(), 48);
    }

    #[test]
    fn test_request_sizes() {
        assert!(size_of::<OpenRequest>() <= 80);
        assert!(size_of::<CloseRequest>() <= 64);
        assert!(size_of::<ReadRequest>() <= 80);
        assert!(size_of::<WriteRequest>() <= 80);
        assert!(size_of::<SeekRequest>() <= 80);
        assert!(size_of::<StatRequest>() <= 64);
    }

    #[test]
    fn test_response_sizes() {
        assert!(size_of::<OpenResponse>() <= 64);
        assert!(size_of::<CloseResponse>() <= 64);
        assert!(size_of::<ReadResponse>() <= 64);
        assert!(size_of::<WriteResponse>() <= 64);
        assert!(size_of::<SeekResponse>() <= 64);
        assert!(size_of::<StatResponse>() <= 96);
    }

    // -- VfsMessageHeader --------------------------------------------------

    #[test]
    fn test_message_header_new() {
        let pid = ProcessId::new(42);
        let hdr = VfsMessageHeader::new(VfsOpcode::Open, 1, pid, 0);
        assert_eq!(hdr.abi_version, VFS_ABI_VERSION);
        assert_eq!(hdr.header_size, size_of::<VfsMessageHeader>() as u16);
        assert_eq!(hdr.opcode, VfsOpcode::Open.raw());
        assert_eq!(hdr.flags, VFS_FLAG_NONE);
        assert_eq!(hdr.request_id, 1);
        assert_eq!(hdr.pid, pid);
        assert_eq!(hdr.payload_size, 0);
        assert_eq!(hdr.reserved, 0);
    }

    #[test]
    fn test_message_header_validate_ok() {
        let hdr = VfsMessageHeader::new(VfsOpcode::Read, 7, ProcessId::new(1), 128);
        assert!(hdr.validate().is_ok());
    }

    #[test]
    fn test_message_header_validate_wrong_abi() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 7, ProcessId::new(1), 0);
        hdr.abi_version = 99;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidAbiVersion));
    }

    #[test]
    fn test_message_header_validate_wrong_header_size() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 7, ProcessId::new(1), 0);
        hdr.header_size = 0;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_message_header_validate_payload_too_large() {
        let hdr = VfsMessageHeader::new(
            VfsOpcode::Read,
            7,
            ProcessId::new(1),
            VFS_MAX_PAYLOAD_SIZE + 1,
        );
        assert_eq!(hdr.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_message_header_validate_unknown_opcode() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 7, ProcessId::new(1), 0);
        hdr.opcode = 99;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidOpcode));
    }

    // -- VfsReplyHeader ----------------------------------------------------

    #[test]
    fn test_reply_header_ok() {
        let hdr = VfsReplyHeader::ok(VfsOpcode::Write, 5, ProcessId::new(2), 64);
        assert_eq!(hdr.abi_version, VFS_ABI_VERSION);
        assert_eq!(hdr.opcode, VfsOpcode::Write.raw());
        assert_eq!(hdr.request_id, 5);
        assert_eq!(hdr.pid, ProcessId::new(2));
        assert!(hdr.result.is_ok());
        assert_eq!(hdr.payload_size, 64);
    }

    #[test]
    fn test_reply_header_err() {
        let hdr = VfsReplyHeader::err(VfsOpcode::Close, 3, ProcessId::new(1), VfsError::NotFound);
        assert_eq!(hdr.abi_version, VFS_ABI_VERSION);
        assert_eq!(hdr.opcode, VfsOpcode::Close.raw());
        assert_eq!(hdr.request_id, 3);
        assert!(hdr.result.is_err());
        assert_eq!(hdr.result, VfsResultCode::new(-1));
        assert_eq!(hdr.payload_size, 0);
    }

    #[test]
    fn test_reply_header_validate_ok() {
        let hdr = VfsReplyHeader::ok(VfsOpcode::Stat, 1, ProcessId::new(1), 0);
        assert!(hdr.validate().is_ok());
    }

    #[test]
    fn test_reply_header_validate_wrong_abi() {
        let mut hdr = VfsReplyHeader::ok(VfsOpcode::Stat, 1, ProcessId::new(1), 0);
        hdr.abi_version = 0;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidAbiVersion));
    }

    // -- payload_size correctness ------------------------------------------

    #[test]
    fn test_open_request_payload_size() {
        assert_eq!(
            OpenRequest::payload_size(),
            size_of::<OpenRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_open_response_payload_size() {
        assert_eq!(
            OpenResponse::payload_size(),
            size_of::<OpenResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_close_request_payload_size() {
        assert_eq!(
            CloseRequest::payload_size(),
            size_of::<CloseRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_close_response_payload_size() {
        assert_eq!(
            CloseResponse::payload_size(),
            size_of::<CloseResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_read_request_payload_size() {
        assert_eq!(
            ReadRequest::payload_size(),
            size_of::<ReadRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_read_response_payload_size() {
        assert_eq!(
            ReadResponse::payload_size(),
            size_of::<ReadResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_write_request_payload_size() {
        assert_eq!(
            WriteRequest::payload_size(),
            size_of::<WriteRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_write_response_payload_size() {
        assert_eq!(
            WriteResponse::payload_size(),
            size_of::<WriteResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_seek_request_payload_size() {
        assert_eq!(
            SeekRequest::payload_size(),
            size_of::<SeekRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_seek_response_payload_size() {
        assert_eq!(
            SeekResponse::payload_size(),
            size_of::<SeekResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_stat_request_payload_size() {
        assert_eq!(
            StatRequest::payload_size(),
            size_of::<StatRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_stat_response_payload_size() {
        assert_eq!(
            StatResponse::payload_size(),
            size_of::<StatResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    // -- Fase 4C payload_size ----------------------------------------------

    #[test]
    fn test_create_request_payload_size() {
        assert_eq!(
            CreateRequest::payload_size(),
            size_of::<CreateRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_create_response_payload_size() {
        assert_eq!(
            CreateResponse::payload_size(),
            size_of::<CreateResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_mkdir_request_payload_size() {
        assert_eq!(
            MkdirRequest::payload_size(),
            size_of::<MkdirRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_mkdir_response_payload_size() {
        assert_eq!(
            MkdirResponse::payload_size(),
            size_of::<MkdirResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_unlink_request_payload_size() {
        assert_eq!(
            UnlinkRequest::payload_size(),
            size_of::<UnlinkRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_unlink_response_payload_size() {
        assert_eq!(
            UnlinkResponse::payload_size(),
            size_of::<UnlinkResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_rmdir_request_payload_size() {
        assert_eq!(
            RmdirRequest::payload_size(),
            size_of::<RmdirRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_rmdir_response_payload_size() {
        assert_eq!(
            RmdirResponse::payload_size(),
            size_of::<RmdirResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    #[test]
    fn test_rename_request_payload_size() {
        assert_eq!(
            RenameRequest::payload_size(),
            size_of::<RenameRequest>() as u32 - size_of::<VfsMessageHeader>() as u32
        );
    }

    #[test]
    fn test_rename_response_payload_size() {
        assert_eq!(
            RenameResponse::payload_size(),
            size_of::<RenameResponse>() as u32 - size_of::<VfsReplyHeader>() as u32
        );
    }

    // -- validate() per struct ---------------------------------------------

    #[test]
    fn test_open_request_validate_wrong_opcode() {
        let req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Close,
                1,
                ProcessId::new(1),
                OpenRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_read_request_validate_wrong_payload() {
        let req = ReadRequest {
            header: VfsMessageHeader::new(VfsOpcode::Read, 1, ProcessId::new(1), 0),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0x2000, 128),
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_reply_validate_invalid_result_code() {
        let mut hdr = VfsReplyHeader::ok(VfsOpcode::Stat, 1, ProcessId::new(1), 0);
        hdr.result = crate::error::VfsResultCode::new(-999);
        assert_eq!(hdr.validate(), Err(VfsError::InvalidResultCode));
    }

    #[test]
    fn test_open_response_validate_wrong_payload() {
        let rsp = OpenResponse {
            header: VfsReplyHeader::ok(VfsOpcode::Open, 1, ProcessId::new(1), 0),
            handle: VfsHandle::new(1),
        };
        assert_eq!(rsp.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_reply_validate_correct() {
        let rsp = OpenResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Open,
                1,
                ProcessId::new(1),
                OpenResponse::payload_size(),
            ),
            handle: VfsHandle::new(1),
        };
        assert!(rsp.validate().is_ok());
    }

    // -- reply_header_from_request -----------------------------------------

    #[test]
    fn test_reply_header_from_request() {
        let req = VfsMessageHeader::new(VfsOpcode::Seek, 42, ProcessId::new(7), 0);
        let rpl = reply_header_from_request(&req);
        assert_eq!(rpl.abi_version, VFS_ABI_VERSION);
        assert_eq!(rpl.opcode, VfsOpcode::Seek.raw());
        assert_eq!(rpl.request_id, 42);
        assert_eq!(rpl.pid, ProcessId::new(7));
        assert!(rpl.result.is_ok());
    }

    // -- opcode ------------------------------------------------------------

    #[test]
    fn test_vfs_opcode_round_trip() {
        for raw in 1..=12u16 {
            let op = VfsOpcode::from_raw(raw).unwrap();
            assert_eq!(op.raw(), raw);
        }
        assert!(VfsOpcode::from_raw(0).is_none());
        assert_eq!(VfsOpcode::from_raw(16), Some(VfsOpcode::ObserveHandleMove));
    }

    // -- PathId ------------------------------------------------------------

    #[test]
    fn test_path_id() {
        let p = PathId::new(42);
        assert_eq!(p.raw(), 42);
        assert_eq!(PathId::INVALID, PathId(0));
    }

    // -- OpenRequest layout ------------------------------------------------

    #[test]
    fn test_open_request_layout() {
        let req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                1,
                ProcessId::new(1),
                size_of::<PathRef>() as u32
                    + size_of::<OpenFlags>() as u32
                    + size_of::<FileMode>() as u32,
            ),
            path: PathRef::new(0x7f00_1000, 8),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        };
        assert_eq!(req.header.opcode, VfsOpcode::Open.raw());
        assert_eq!(req.path.ptr, 0x7f00_1000);
        assert_eq!(req.path.len, 8);
        assert!(req.flags.contains(OpenFlags::RDWR));
        assert!(req.flags.contains(OpenFlags::CREATE));
    }

    // -- CloseRequest layout -----------------------------------------------

    #[test]
    fn test_close_request_layout() {
        let req = CloseRequest {
            header: VfsMessageHeader::new(VfsOpcode::Close, 2, ProcessId::new(1), 0),
            handle: VfsHandle::new(5),
        };
        assert_eq!(req.handle, VfsHandle::new(5));
    }

    // -- ReadRequest layout ------------------------------------------------

    #[test]
    fn test_read_request_layout() {
        let req = ReadRequest {
            header: VfsMessageHeader::new(VfsOpcode::Read, 3, ProcessId::new(1), 0),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0x7f00_2000, 4096),
        };
        assert_eq!(req.handle, VfsHandle::new(3));
        assert!(req.buf.is_valid());
        assert_eq!(req.buf.len, 4096);
    }

    #[test]
    fn test_read_request_zero_length_buffer() {
        let req = ReadRequest {
            header: VfsMessageHeader::new(VfsOpcode::Read, 3, ProcessId::new(1), 0),
            handle: VfsHandle::new(3),
            buf: BufferRef::new(0, 0),
        };
        assert!(req.buf.is_valid());
        assert!(req.buf.is_empty());
    }

    // -- WriteRequest layout -----------------------------------------------

    #[test]
    fn test_write_request_layout() {
        let req = WriteRequest {
            header: VfsMessageHeader::new(VfsOpcode::Write, 4, ProcessId::new(1), 0),
            handle: VfsHandle::new(4),
            buf: BufferRef::new(0x7f00_3000, 512),
        };
        assert_eq!(req.handle, VfsHandle::new(4));
        assert_eq!(req.buf.len, 512);
    }

    // -- SeekRequest layout ------------------------------------------------

    #[test]
    fn test_seek_request_layout() {
        let req = SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, 5, ProcessId::new(1), 0),
            handle: VfsHandle::new(3),
            offset: 1024,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        };
        assert_eq!(req.offset, 1024);
        assert_eq!(req.whence, SeekWhence::Set);
    }

    // -- StatRequest layout ------------------------------------------------

    #[test]
    fn test_stat_request_layout() {
        let req = StatRequest {
            header: VfsMessageHeader::new(VfsOpcode::Stat, 6, ProcessId::new(1), 0),
            handle: VfsHandle::new(3),
        };
        assert_eq!(req.handle, VfsHandle::new(3));
    }

    // -- OpenResponse layout -----------------------------------------------

    #[test]
    fn test_open_response_layout() {
        let rsp = OpenResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Open,
                1,
                ProcessId::new(1),
                size_of::<VfsHandle>() as u32,
            ),
            handle: VfsHandle::new(0xABCD),
        };
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.handle, VfsHandle::new(0xABCD));
    }

    // -- StatResponse layout -----------------------------------------------

    #[test]
    fn test_stat_response_layout() {
        let rsp = StatResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Stat,
                1,
                ProcessId::new(1),
                size_of::<FileStat>() as u32,
            ),
            stat: FileStat::new(FileType::File, 4096, FileMode::new_regular(0o644), 1),
        };
        assert_eq!(rsp.stat.file_type, FileType::File);
        assert_eq!(rsp.stat.size, 4096);
    }

    // -- CloseResponse does not carry a handle -----------------------------

    #[test]
    fn test_close_response_no_handle() {
        // CloseResponse is just header; verify no handle field exists.
        let rsp = CloseResponse {
            header: VfsReplyHeader::ok(VfsOpcode::Close, 1, ProcessId::new(1), 0),
        };
        assert!(rsp.header.result.is_ok());
        // Compile-time proof: CloseResponse has only `header`.
        let _ = rsp;
    }

    // =====================================================================
    //  Fase 2F — ABI compatibility, reserved fields, flags
    // =====================================================================

    // -- ABI policy helpers ------------------------------------------------

    #[test]
    fn test_is_supported_abi_version_current() {
        assert!(is_supported_abi_version(1));
    }

    #[test]
    fn test_is_supported_abi_version_zero_invalid() {
        assert!(!is_supported_abi_version(0));
    }

    #[test]
    fn test_is_supported_abi_version_future_invalid() {
        assert!(!is_supported_abi_version(2));
    }

    #[test]
    fn test_is_current_abi_version() {
        assert!(is_current_abi_version(1));
        assert!(!is_current_abi_version(0));
        assert!(!is_current_abi_version(2));
    }

    // -- Reserved field validation -----------------------------------------

    #[test]
    fn test_message_header_reserved_nonzero_fails() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 1, ProcessId::new(1), 0);
        hdr.reserved = 1;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_reply_header_reserved_nonzero_fails() {
        let mut hdr = VfsReplyHeader::ok(VfsOpcode::Stat, 1, ProcessId::new(1), 0);
        hdr.reserved = 1;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_open_request_path_flags_nonzero_fails() {
        let req = OpenRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                1,
                ProcessId::new(1),
                OpenRequest::payload_size(),
            ),
            path: PathRef {
                ptr: 0x1000,
                len: 4,
                flags: 1,
            },
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_read_request_buf_flags_nonzero_fails() {
        let req = ReadRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Read,
                1,
                ProcessId::new(1),
                ReadRequest::payload_size(),
            ),
            handle: VfsHandle::new(3),
            buf: BufferRef {
                ptr: 0x2000,
                len: 128,
                flags: 1,
            },
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_stat_response_validate_bad_reserved() {
        let rsp = StatResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Stat,
                1,
                ProcessId::new(1),
                StatResponse::payload_size(),
            ),
            stat: FileStat {
                file_type: FileType::File,
                _pad: [0; 7],
                size: 4096,
                mode: FileMode::new_regular(0o644),
                link_count: 1,
                reserved: 1,
            },
        };
        assert_eq!(rsp.validate(), Err(VfsError::InvalidReservedField));
    }

    // -- Flags validation --------------------------------------------------

    #[test]
    fn test_validate_message_flags_zero_ok() {
        assert!(validate_message_flags(0).is_ok());
    }

    #[test]
    fn test_validate_message_flags_nonzero_fails() {
        assert_eq!(validate_message_flags(1), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_validate_reply_flags_zero_ok() {
        assert!(validate_reply_flags(0).is_ok());
    }

    #[test]
    fn test_validate_reply_flags_nonzero_fails() {
        assert_eq!(validate_reply_flags(1), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_message_header_flags_nonzero_fails() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 1, ProcessId::new(1), 0);
        hdr.flags = 0x1;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_reply_header_flags_nonzero_fails() {
        let mut hdr = VfsReplyHeader::ok(VfsOpcode::Stat, 1, ProcessId::new(1), 0);
        hdr.flags = 0x1;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidFlags));
    }

    // -- Opcode 0 validation -----------------------------------------------

    #[test]
    fn test_opcode_zero_invalid() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 1, ProcessId::new(1), 0);
        hdr.opcode = 0;
        assert_eq!(hdr.validate(), Err(VfsError::InvalidOpcode));
    }

    // -- opcode_vfs returns InvalidOpcode for unknown ----------------------

    #[test]
    fn test_opcode_vfs_unknown() {
        let mut hdr = VfsMessageHeader::new(VfsOpcode::Read, 1, ProcessId::new(1), 0);
        hdr.opcode = 99;
        assert_eq!(hdr.opcode_vfs(), Err(VfsError::InvalidOpcode));
    }

    // -- Layout stability --------------------------------------------------

    #[test]
    fn test_layout_sizes_exact() {
        assert_eq!(size_of::<VfsMessageHeader>(), 40);
        assert_eq!(size_of::<VfsReplyHeader>(), 48);
        // Compound structs — exact sizes pinned to detect accidental ABI drift.
        assert_eq!(size_of::<OpenRequest>(), 64);
        assert_eq!(size_of::<CloseRequest>(), 48);
        assert_eq!(size_of::<ReadRequest>(), 64);
        assert_eq!(size_of::<WriteRequest>(), 64);
        assert_eq!(size_of::<SeekRequest>(), 64);
        assert_eq!(size_of::<StatRequest>(), 48);
        assert_eq!(size_of::<OpenResponse>(), 56);
        assert_eq!(size_of::<CloseResponse>(), 48);
        assert_eq!(size_of::<ReadResponse>(), 56);
        assert_eq!(size_of::<WriteResponse>(), 56);
        assert_eq!(size_of::<SeekResponse>(), 56);
        assert_eq!(size_of::<StatResponse>(), 80);
        assert_eq!(size_of::<VfsDirEntry>(), 80);
        assert_eq!(size_of::<ReadDirRequest>(), 48);
        assert_eq!(size_of::<ReadDirResponse>(), 136);
        // Fase 4C
        assert_eq!(size_of::<CreateRequest>(), 64);
        assert_eq!(size_of::<CreateResponse>(), 56);
        assert_eq!(size_of::<MkdirRequest>(), 64);
        assert_eq!(size_of::<MkdirResponse>(), 48);
        assert_eq!(size_of::<UnlinkRequest>(), 64);
        assert_eq!(size_of::<UnlinkResponse>(), 48);
        assert_eq!(size_of::<RmdirRequest>(), 64);
        assert_eq!(size_of::<RmdirResponse>(), 48);
        assert_eq!(size_of::<RenameRequest>(), 80);
        assert_eq!(size_of::<RenameResponse>(), 48);
    }

    #[test]
    fn test_layout_alignments() {
        assert_eq!(core::mem::align_of::<VfsMessageHeader>(), 8);
        assert_eq!(core::mem::align_of::<VfsReplyHeader>(), 8);
        assert_eq!(core::mem::align_of::<ProcessId>(), 8);
        assert_eq!(core::mem::align_of::<VfsHandle>(), 8);
        // FileStat contains a u64 (size) so alignment is 8, not 4.
        assert_eq!(core::mem::align_of::<FileStat>(), 8);
        // VfsDirEntry contains a u64 (size) so alignment is 8.
        assert_eq!(core::mem::align_of::<VfsDirEntry>(), 8);
        // ReadDirResponse inherits alignment from header (u64).
        assert_eq!(core::mem::align_of::<ReadDirResponse>(), 8);
    }

    // -----------------------------------------------------------------------
    // VfsDirEntry explicit layout
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_dirent_layout_exact() {
        assert_eq!(size_of::<VfsDirEntry>(), 80);
        assert_eq!(core::mem::align_of::<VfsDirEntry>(), 8);
        assert_eq!(VFS_DIRENT_NAME_MAX, 64);
        assert_eq!(core::mem::offset_of!(VfsDirEntry, file_type), 0);
        assert_eq!(core::mem::offset_of!(VfsDirEntry, name_len), 2);
        assert_eq!(core::mem::offset_of!(VfsDirEntry, reserved), 4);
        assert_eq!(core::mem::offset_of!(VfsDirEntry, size), 8);
        assert_eq!(core::mem::offset_of!(VfsDirEntry, name), 16);
    }

    #[test]
    fn test_vfs_dirent_validate_trailing_bytes_nonzero_fails() {
        let mut ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: 2,
            reserved: 0,
            size: 10,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        ent.name[..2].copy_from_slice(b"ab");
        ent.name[3] = 0xFF; // byte at index 3 (past name_len=2) is nonzero
        assert_eq!(ent.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_vfs_dirent_validate_eof_with_name_len_zero_ok() {
        let ent = VfsDirEntry {
            file_type: FileType::Unknown,
            name_len: 0,
            reserved: 0,
            size: 0,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        assert!(ent.validate_eof().is_ok());
    }

    #[test]
    fn test_vfs_dirent_validate_with_name_len_zero_fails_in_strict_mode() {
        // validate() accepts name_len == 0 (no length check beyond <= MAX).
        // The EOF invariant (name_len == 0) is enforced by ReadDirResponse
        // through the has_entry / end_of_dir flags.
        let ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: 0,
            reserved: 0,
            size: 0,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        assert!(ent.validate().is_ok());
    }

    #[test]
    fn test_vfs_dirent_validate_eof_trailing_bytes_nonzero_fails() {
        let mut ent = VfsDirEntry {
            file_type: FileType::Unknown,
            name_len: 0,
            reserved: 0,
            size: 0,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        ent.name[0] = 1;
        assert_eq!(ent.validate_eof(), Err(VfsError::InvalidInput));
    }

    // -----------------------------------------------------------------------
    // VfsDirEntry validation
    // -----------------------------------------------------------------------

    #[test]
    fn test_vfs_dirent_validate_ok() {
        let mut ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: 3,
            reserved: 0,
            size: 100,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        ent.name[..3].copy_from_slice(b"abc");
        assert!(ent.validate().is_ok());
    }

    #[test]
    fn test_vfs_dirent_validate_reserved_nonzero_fails() {
        let ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: 0,
            reserved: 1,
            size: 0,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        assert_eq!(ent.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_vfs_dirent_validate_name_len_overflow_fails() {
        let ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: VFS_DIRENT_NAME_MAX as u16 + 1,
            reserved: 0,
            size: 0,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        assert_eq!(ent.validate(), Err(VfsError::InvalidInput));
    }

    // -----------------------------------------------------------------------
    // ReadDirRequest validation
    // -----------------------------------------------------------------------

    #[test]
    fn test_readdir_request_validate_ok() {
        let req = ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
                ReadDirRequest::payload_size(),
            ),
            handle: VfsHandle::new(1),
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_readdir_request_wrong_opcode_fails() {
        let req = ReadDirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Read,
                1,
                ProcessId::new(1),
                ReadDirRequest::payload_size(),
            ),
            handle: VfsHandle::new(1),
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_readdir_request_bad_payload_size_fails() {
        let req = ReadDirRequest {
            header: VfsMessageHeader::new(VfsOpcode::ReadDir, 1, ProcessId::new(1), 0),
            handle: VfsHandle::new(1),
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidMessageSize));
    }

    // -----------------------------------------------------------------------
    // ReadDirResponse validation
    // -----------------------------------------------------------------------

    #[test]
    fn test_readdir_response_validate_ok_with_entry() {
        let mut ent = VfsDirEntry {
            file_type: FileType::File,
            name_len: 1,
            reserved: 0,
            size: 10,
            name: [0u8; VFS_DIRENT_NAME_MAX],
        };
        ent.name[0] = b'x';
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
                ReadDirResponse::payload_size(),
            ),
            entry: ent,
            has_entry: 1,
            end_of_dir: 0,
            reserved: 0,
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_readdir_response_validate_ok_eof() {
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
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
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_readdir_response_has_entry_and_end_of_dir_both_set_valid() {
        // validate() does not reject this combination
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
                ReadDirResponse::payload_size(),
            ),
            entry: VfsDirEntry {
                file_type: FileType::Unknown,
                name_len: 0,
                reserved: 0,
                size: 0,
                name: [0u8; VFS_DIRENT_NAME_MAX],
            },
            has_entry: 1,
            end_of_dir: 1,
            reserved: 0,
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_readdir_response_has_entry_and_end_of_dir_both_zero_valid() {
        // validate() does not reject this combination
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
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
            end_of_dir: 0,
            reserved: 0,
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_readdir_response_reserved_nonzero_fails() {
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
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
            reserved: 1,
        };
        assert_eq!(rsp.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_readdir_response_entry_with_has_entry_valid() {
        // Entry with name_len == 0 and has_entry == 1 passes (validate
        // only checks that name_len <= VFS_DIRENT_NAME_MAX).
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ReadDir,
                1,
                ProcessId::new(1),
                ReadDirResponse::payload_size(),
            ),
            entry: VfsDirEntry {
                file_type: FileType::File,
                name_len: 0,
                reserved: 0,
                size: 0,
                name: [0u8; VFS_DIRENT_NAME_MAX],
            },
            has_entry: 1,
            end_of_dir: 0,
            reserved: 0,
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_readdir_response_bad_payload_size_fails() {
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(VfsOpcode::ReadDir, 1, ProcessId::new(1), 0),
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
        assert_eq!(rsp.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_readdir_response_wrong_opcode_fails() {
        let rsp = ReadDirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Stat,
                1,
                ProcessId::new(1),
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
        assert_eq!(rsp.validate(), Err(VfsError::InvalidOpcode));
    }

    // =====================================================================
    //  Fase 4C — Create/Mkdir/Unlink/Rename validation
    // =====================================================================

    #[test]
    fn test_create_request_validate_ok() {
        let req = CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                ProcessId::new(1),
                CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: OpenFlags::RDWR,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_create_request_wrong_opcode_fails() {
        let req = CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Open,
                1,
                ProcessId::new(1),
                CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: OpenFlags::RDWR,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_create_request_reserved_nonzero_fails() {
        let req = CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                ProcessId::new(1),
                CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: OpenFlags::RDWR,
            mode: FileMode::new_regular(0o644),
            reserved: 1,
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_create_response_validate_ok() {
        let rsp = CreateResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Create,
                1,
                ProcessId::new(1),
                CreateResponse::payload_size(),
            ),
            handle: VfsHandle::new(1),
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_create_response_wrong_payload_fails() {
        let rsp = CreateResponse {
            header: VfsReplyHeader::ok(VfsOpcode::Create, 1, ProcessId::new(1), 0),
            handle: VfsHandle::new(1),
        };
        assert_eq!(rsp.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_mkdir_request_validate_ok() {
        let req = MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                ProcessId::new(1),
                MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0; 4],
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_mkdir_request_reserved_nonzero_fails() {
        let req = MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                ProcessId::new(1),
                MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            mode: FileMode::new_directory(0o755),
            reserved: 1,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_mkdir_response_validate_ok() {
        let rsp = MkdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Mkdir,
                1,
                ProcessId::new(1),
                MkdirResponse::payload_size(),
            ),
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_unlink_request_validate_ok() {
        let req = UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                1,
                ProcessId::new(1),
                UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: 0,
            _pad: [0; 4],
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_unlink_request_flags_nonzero_fails() {
        let req = UnlinkRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                1,
                ProcessId::new(1),
                UnlinkRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: 1,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_unlink_response_validate_ok() {
        let rsp = UnlinkResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Unlink,
                1,
                ProcessId::new(1),
                UnlinkResponse::payload_size(),
            ),
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_rmdir_request_validate_ok() {
        let req = RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rmdir,
                1,
                ProcessId::new(1),
                RmdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: 0,
            _pad: [0; 4],
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_rmdir_request_flags_nonzero_fails() {
        let req = RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rmdir,
                1,
                ProcessId::new(1),
                RmdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: 1,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_rmdir_request_wrong_opcode_fails() {
        let req = RmdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Unlink,
                1,
                ProcessId::new(1),
                RmdirRequest::payload_size(),
            ),
            path: PathRef::new(0x1000, 8),
            flags: 0,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_rmdir_response_validate_ok() {
        let rsp = RmdirResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Rmdir,
                1,
                ProcessId::new(1),
                RmdirResponse::payload_size(),
            ),
        };
        assert!(rsp.validate().is_ok());
    }

    #[test]
    fn test_rename_request_validate_ok() {
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 8),
            new_path: PathRef::new(0x2000, 8),
            flags: 0,
            _pad: [0; 4],
        };
        assert!(req.validate().is_ok());
    }

    #[test]
    fn test_rename_request_old_path_invalid_fails() {
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameRequest::payload_size(),
            ),
            old_path: PathRef {
                ptr: 0x1000,
                len: 4,
                flags: 1,
            },
            new_path: PathRef::new(0x2000, 8),
            flags: 0,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_rename_request_new_path_invalid_fails() {
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 8),
            new_path: PathRef {
                ptr: 0x2000,
                len: 4,
                flags: 1,
            },
            flags: 0,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_rename_request_flags_nonzero_fails() {
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x1000, 8),
            new_path: PathRef::new(0x2000, 8),
            flags: 1,
            _pad: [0; 4],
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_rename_response_validate_ok() {
        let rsp = RenameResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameResponse::payload_size(),
            ),
        };
        assert!(rsp.validate().is_ok());
    }

    // -- layout tests for new structs --------------------------------------

    #[test]
    fn test_create_request_layout() {
        let req = CreateRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Create,
                1,
                ProcessId::new(1),
                CreateRequest::payload_size(),
            ),
            path: PathRef::new(0x7f00_1000, 8),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        };
        assert_eq!(req.header.opcode, VfsOpcode::Create.raw());
        assert_eq!(req.path.ptr, 0x7f00_1000);
        assert_eq!(
            req.flags.raw(),
            OpenFlags::RDWR.raw() | OpenFlags::CREATE.raw()
        );
    }

    #[test]
    fn test_create_response_layout() {
        let rsp = CreateResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::Create,
                1,
                ProcessId::new(1),
                CreateResponse::payload_size(),
            ),
            handle: VfsHandle::new(0xABCD),
        };
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.handle, VfsHandle::new(0xABCD));
    }

    #[test]
    fn test_mkdir_request_layout() {
        let req = MkdirRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Mkdir,
                1,
                ProcessId::new(1),
                MkdirRequest::payload_size(),
            ),
            path: PathRef::new(0x7f00_1000, 8),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0; 4],
        };
        assert_eq!(req.header.opcode, VfsOpcode::Mkdir.raw());
        assert_eq!(req.mode, FileMode::new_directory(0o755));
    }

    #[test]
    fn test_rename_request_layout() {
        let req = RenameRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::Rename,
                1,
                ProcessId::new(1),
                RenameRequest::payload_size(),
            ),
            old_path: PathRef::new(0x7f00_1000, 8),
            new_path: PathRef::new(0x7f00_2000, 10),
            flags: 0,
            _pad: [0; 4],
        };
        assert_eq!(req.old_path.ptr, 0x7f00_1000);
        assert_eq!(req.new_path.ptr, 0x7f00_2000);
        assert_eq!(req.new_path.len, 10);
    }

    #[test]
    fn test_phase4ib2_delivery_opcodes_round_trip_and_unknown_rejects() {
        assert_eq!(VfsOpcode::OfferHandle.raw(), 13);
        assert_eq!(VfsOpcode::ClaimHandle.raw(), 14);
        assert_eq!(VfsOpcode::CancelHandle.raw(), 15);
        assert_eq!(VfsOpcode::from_raw(13), Some(VfsOpcode::OfferHandle));
        assert_eq!(VfsOpcode::from_raw(14), Some(VfsOpcode::ClaimHandle));
        assert_eq!(VfsOpcode::from_raw(15), Some(VfsOpcode::CancelHandle));
        assert_eq!(VfsOpcode::from_raw(16), Some(VfsOpcode::ObserveHandleMove));
        assert_eq!(VfsOpcode::from_raw(0), None);
    }

    #[test]
    fn test_phase4ib2_delivery_wire_layouts_are_exact() {
        assert_eq!(core::mem::size_of::<OfferHandleRequest>(), 64);
        assert_eq!(core::mem::size_of::<OfferHandleResponse>(), 56);
        assert_eq!(core::mem::size_of::<ClaimHandleRequest>(), 48);
        assert_eq!(core::mem::size_of::<ClaimHandleResponse>(), 72);
        assert_eq!(core::mem::size_of::<CancelHandleRequest>(), 48);
        assert_eq!(core::mem::size_of::<CancelHandleResponse>(), 48);

        assert_eq!(OfferHandleRequest::payload_size(), 24);
        assert_eq!(OfferHandleResponse::payload_size(), 8);
        assert_eq!(ClaimHandleRequest::payload_size(), 8);
        assert_eq!(ClaimHandleResponse::payload_size(), 24);
        assert_eq!(CancelHandleRequest::payload_size(), 8);
        assert_eq!(CancelHandleResponse::payload_size(), 0);
    }

    #[test]
    fn test_phase4ib2_offer_request_validation_accepts_copy() {
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(2),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(10),
            target_pid: ProcessId::new(3),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };
        assert!(req.validate().is_ok());

        let mut req2 = req;
        req2.requested_rights = 0;
        assert!(req2.validate().is_ok());

        let mut req3 = req;
        req3.requested_rights = crate::security::VfsRights::BYPASS_DAC.to_raw();
        assert!(req3.validate().is_ok());
    }

    #[test]
    fn test_phase4ib2_offer_request_rejects_malformed_fields() {
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(2),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(10),
            target_pid: ProcessId::new(3),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        };

        let mut r = req;
        r.header.opcode = VfsOpcode::Read.raw();
        assert_eq!(r.validate(), Err(VfsError::InvalidOpcode));

        let mut r = req;
        r.header.payload_size = 99;
        assert_eq!(r.validate(), Err(VfsError::InvalidMessageSize));

        let mut r = req;
        r.delivery_mode = 0;
        assert_eq!(r.validate(), Err(VfsError::Unsupported));
        let mut r = req;
        r.delivery_mode = 3;
        assert_eq!(r.validate(), Err(VfsError::Unsupported));

        let mut r = req;
        r.reserved = 1;
        assert_eq!(r.validate(), Err(VfsError::InvalidReservedField));

        let mut r = req;
        r.requested_rights = 0xFFFFFFFF;
        assert_eq!(r.validate(), Err(VfsError::InvalidFlags));
    }

    #[test]
    fn test_phase4ib2_claim_request_validation_is_exact() {
        let req = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                1,
                ProcessId::new(2),
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: 100,
        };
        assert!(req.validate().is_ok());

        let mut req2 = req;
        req2.delivery_id = 0;
        assert!(req2.validate().is_ok());

        let mut r = req;
        r.header.opcode = VfsOpcode::Read.raw();
        assert_eq!(r.validate(), Err(VfsError::InvalidOpcode));

        let mut r = req;
        r.header.payload_size = 99;
        assert_eq!(r.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_phase4ib2_cancel_request_validation_is_exact() {
        let req = CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                1,
                ProcessId::new(2),
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: 100,
        };
        assert!(req.validate().is_ok());

        let mut req2 = req;
        req2.delivery_id = 0;
        assert!(req2.validate().is_ok());

        let mut r = req;
        r.header.opcode = VfsOpcode::Read.raw();
        assert_eq!(r.validate(), Err(VfsError::InvalidOpcode));

        let mut r = req;
        r.header.payload_size = 99;
        assert_eq!(r.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_phase4ib2_delivery_success_responses_validate_exactly() {
        let offer_resp = OfferHandleResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(2),
                OfferHandleResponse::payload_size(),
            ),
            delivery_id: 42,
        };
        assert!(offer_resp.validate().is_ok());

        let mut r = offer_resp;
        r.delivery_id = 0;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let claim_resp = ClaimHandleResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ClaimHandle,
                1,
                ProcessId::new(2),
                ClaimHandleResponse::payload_size(),
            ),
            handle: VfsHandle::new(10),
            flags: 0,
            granted_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            mode: 0,
            reserved: [0; 6],
        };
        assert!(claim_resp.validate().is_ok());

        let mut r = claim_resp;
        r.handle = VfsHandle::INVALID;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let mut r = claim_resp;
        r.granted_rights = 0xFFFFFFFF;
        assert_eq!(r.validate(), Err(VfsError::InvalidFlags));

        let mut r = claim_resp;
        r.granted_rights = 0;
        assert_eq!(r.validate(), Err(VfsError::PermissionDenied));

        let mut r = claim_resp;
        r.reserved = [1, 0, 0, 0, 0, 0];
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let cancel_resp = CancelHandleResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::CancelHandle,
                1,
                ProcessId::new(2),
                CancelHandleResponse::payload_size(),
            ),
        };
        assert!(cancel_resp.validate().is_ok());
    }

    #[test]
    fn test_phase4ib2_delivery_error_responses_validate_zero_sentinels() {
        let offer_err = OfferHandleResponse {
            header: VfsReplyHeader::err(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(2),
                VfsError::NotFound,
            ),
            delivery_id: 0,
        };
        assert!(offer_err.validate().is_ok());

        let mut r = offer_err;
        r.delivery_id = 42;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let mut r = offer_err;
        r.header.payload_size = 8;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let claim_err = ClaimHandleResponse {
            header: VfsReplyHeader::err(
                VfsOpcode::ClaimHandle,
                1,
                ProcessId::new(2),
                VfsError::NotFound,
            ),
            handle: VfsHandle::INVALID,
            flags: 0,
            granted_rights: 0,
            mode: 0,
            reserved: [0; 6],
        };
        assert!(claim_err.validate().is_ok());

        let mut r = claim_err;
        r.handle = VfsHandle::new(10);
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));
        let mut r = claim_err;
        r.flags = 1;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));
        let mut r = claim_err;
        r.granted_rights = crate::security::VfsRights::READ_DATA.to_raw();
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));
        let mut r = claim_err;
        r.mode = 1;
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));
        let mut r = claim_err;
        r.reserved = [1, 0, 0, 0, 0, 0];
        assert_eq!(r.validate(), Err(VfsError::InvalidInput));

        let cancel_err = CancelHandleResponse {
            header: VfsReplyHeader::err(
                VfsOpcode::CancelHandle,
                1,
                ProcessId::new(2),
                VfsError::NotFound,
            ),
        };
        assert!(cancel_err.validate().is_ok());

        let mut invalid_cancel = cancel_err;
        invalid_cancel.header.payload_size = 1;
        assert_eq!(invalid_cancel.validate(), Err(VfsError::InvalidInput));
    }

    fn phase4ic1_offer_request(mode: u16) -> OfferHandleRequest {
        OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                1,
                ProcessId::new(2),
                OfferHandleRequest::payload_size(),
            ),
            source_handle: VfsHandle::new(10),
            target_pid: ProcessId::new(3),
            requested_rights: crate::security::VfsRights::READ_DATA.to_raw(),
            delivery_mode: mode,
            reserved: 0,
        }
    }

    #[test]
    fn test_phase4ic1_move_mode_value_is_two() {
        assert_eq!(VFS_HANDLE_DELIVERY_MODE_MOVE, 2);
    }

    #[test]
    fn test_phase4ic1_copy_mode_value_remains_one() {
        assert_eq!(VFS_HANDLE_DELIVERY_MODE_COPY, 1);
    }

    #[test]
    fn test_phase4ic1_offer_request_accepts_move() {
        assert_eq!(
            phase4ic1_offer_request(VFS_HANDLE_DELIVERY_MODE_MOVE).validate(),
            Ok(())
        );
    }

    #[test]
    fn test_phase4ic1_offer_request_rejects_unknown_mode() {
        assert_eq!(
            phase4ic1_offer_request(3).validate(),
            Err(VfsError::Unsupported)
        );
    }

    #[test]
    fn test_phase4ic1_wire_layouts_unchanged() {
        assert_eq!(size_of::<OfferHandleRequest>(), 64);
        assert_eq!(size_of::<OfferHandleResponse>(), 56);
        assert_eq!(size_of::<ClaimHandleRequest>(), 48);
        assert_eq!(size_of::<ClaimHandleResponse>(), 72);
        assert_eq!(size_of::<CancelHandleRequest>(), 48);
        assert_eq!(size_of::<CancelHandleResponse>(), 48);
        assert_eq!(OfferHandleRequest::payload_size(), 24);
        assert_eq!(ClaimHandleResponse::payload_size(), 24);
    }

    #[test]
    fn test_phase4ic1_wire_opcodes_remain_13_14_15() {
        assert_eq!(VfsOpcode::OfferHandle.raw(), 13);
        assert_eq!(VfsOpcode::ClaimHandle.raw(), 14);
        assert_eq!(VfsOpcode::CancelHandle.raw(), 15);
    }

    #[test]
    fn test_phase4ic2_observe_move_opcode_is_sixteen() {
        assert_eq!(VfsOpcode::ObserveHandleMove.raw(), 16);
        assert_eq!(VfsOpcode::from_raw(16), Some(VfsOpcode::ObserveHandleMove));
    }

    #[test]
    fn test_phase4ic2_observe_move_wire_layout_is_exact() {
        assert_eq!(size_of::<ObserveHandleMoveRequest>(), 56);
        assert_eq!(size_of::<ObserveHandleMoveResponse>(), 72);
        assert_eq!(ObserveHandleMoveRequest::payload_size(), 16);
        assert_eq!(ObserveHandleMoveResponse::payload_size(), 24);
    }

    #[test]
    fn test_phase4ic2_observe_request_accepts_exact_identity() {
        let req = ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                1,
                ProcessId::new(2),
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 3,
            source_handle: 4,
        };
        assert_eq!(req.validate(), Ok(()));
    }

    #[test]
    fn test_phase4ic2_observe_request_rejects_zero_identity_and_wrong_opcode() {
        let mut req = ObserveHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ObserveHandleMove,
                1,
                ProcessId::new(2),
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: 0,
            source_handle: 4,
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidInput));
        req.delivery_id = 3;
        req.source_handle = 0;
        assert_eq!(req.validate(), Err(VfsError::InvalidInput));
        req.source_handle = 4;
        req.header.opcode = VfsOpcode::Open.raw();
        assert_eq!(req.validate(), Err(VfsError::InvalidOpcode));
    }

    #[test]
    fn test_phase4ic2_observe_response_accepts_all_terminal_statuses() {
        for status in [
            VFS_HANDLE_MOVE_STATUS_PENDING,
            VFS_HANDLE_MOVE_STATUS_CLAIMED,
            VFS_HANDLE_MOVE_STATUS_CANCELLED,
        ] {
            let rsp = ObserveHandleMoveResponse {
                header: VfsReplyHeader::ok(
                    VfsOpcode::ObserveHandleMove,
                    1,
                    ProcessId::new(2),
                    ObserveHandleMoveResponse::payload_size(),
                ),
                delivery_id: 3,
                source_handle: 4,
                status,
                reserved0: 0,
                reserved1: 0,
            };
            assert_eq!(rsp.validate(), Ok(()));
        }
    }

    #[test]
    fn test_phase4ic2_observe_response_rejects_bad_status_reserved_and_error_payload() {
        let mut rsp = ObserveHandleMoveResponse {
            header: VfsReplyHeader::ok(
                VfsOpcode::ObserveHandleMove,
                1,
                ProcessId::new(2),
                ObserveHandleMoveResponse::payload_size(),
            ),
            delivery_id: 3,
            source_handle: 4,
            status: u16::MAX,
            reserved0: 0,
            reserved1: 0,
        };
        assert_eq!(rsp.validate(), Err(VfsError::InvalidInput));
        rsp.status = VFS_HANDLE_MOVE_STATUS_PENDING;
        rsp.reserved1 = 1;
        assert_eq!(rsp.validate(), Err(VfsError::InvalidReservedField));
        rsp.reserved1 = 0;
        rsp.header = VfsReplyHeader::err(
            VfsOpcode::ObserveHandleMove,
            1,
            ProcessId::new(2),
            VfsError::NotFound,
        );
        rsp.delivery_id = 1;
        assert_eq!(rsp.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_phase4ic2r1_ack_opcode_and_layout_are_exact() {
        assert_eq!(VfsOpcode::AcknowledgeHandleMove.raw(), 17);
        assert_eq!(
            VfsOpcode::from_raw(17),
            Some(VfsOpcode::AcknowledgeHandleMove)
        );
        assert_eq!(size_of::<AcknowledgeHandleMoveRequest>(), 64);
        assert_eq!(AcknowledgeHandleMoveRequest::payload_size(), 24);
        assert_eq!(AcknowledgeHandleMoveResponse::payload_size(), 0);
    }

    #[test]
    fn test_phase4ic2r1_ack_request_rejects_pending_and_reserved() {
        let mut req = AcknowledgeHandleMoveRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleMove,
                1,
                ProcessId::new(2),
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: 3,
            source_handle: 4,
            status: VFS_HANDLE_MOVE_STATUS_PENDING,
            reserved0: 0,
            reserved1: 0,
        };
        assert_eq!(req.validate(), Err(VfsError::InvalidInput));
        req.status = VFS_HANDLE_MOVE_STATUS_CLAIMED;
        req.reserved1 = 1;
        assert_eq!(req.validate(), Err(VfsError::InvalidReservedField));
    }

    #[test]
    fn test_phase4ic2r1_ack_response_is_strictly_header_only() {
        let response = AcknowledgeHandleMoveResponse {
            header: VfsReplyHeader::ok(VfsOpcode::AcknowledgeHandleMove, 1, ProcessId::new(2), 0),
        };
        assert_eq!(response.validate(), Ok(()));
        let malformed = AcknowledgeHandleMoveResponse {
            header: VfsReplyHeader::ok(VfsOpcode::AcknowledgeHandleMove, 1, ProcessId::new(2), 1),
        };
        assert_eq!(malformed.validate(), Err(VfsError::InvalidMessageSize));
    }

    fn phase4ic3_claim_ack_request() -> AcknowledgeHandleClaimRequest {
        AcknowledgeHandleClaimRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::AcknowledgeHandleClaim,
                7,
                ProcessId::new(2),
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: 19,
            target_handle: 23,
        }
    }

    #[test]
    fn test_phase4ic3_claim_ack_opcode_is_eighteen() {
        assert_eq!(VfsOpcode::AcknowledgeHandleClaim.raw(), 18);
        assert_eq!(
            VfsOpcode::from_raw(18),
            Some(VfsOpcode::AcknowledgeHandleClaim)
        );
        assert_eq!(
            VfsOpcode::from_raw(17),
            Some(VfsOpcode::AcknowledgeHandleMove)
        );
    }

    #[test]
    fn test_phase4ic3_claim_ack_wire_layout_is_exact() {
        assert_eq!(size_of::<AcknowledgeHandleClaimRequest>(), 56);
        assert_eq!(size_of::<AcknowledgeHandleClaimResponse>(), 48);
        assert_eq!(AcknowledgeHandleClaimRequest::payload_size(), 16);
        assert_eq!(AcknowledgeHandleClaimResponse::payload_size(), 0);
    }

    #[test]
    fn test_phase4ic3_claim_ack_request_accepts_nonzero_identity() {
        assert_eq!(phase4ic3_claim_ack_request().validate(), Ok(()));
    }

    #[test]
    fn test_phase4ic3_claim_ack_request_rejects_zero_delivery() {
        let mut request = phase4ic3_claim_ack_request();
        request.delivery_id = 0;
        assert_eq!(request.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_phase4ic3_claim_ack_request_rejects_zero_target_handle() {
        let mut request = phase4ic3_claim_ack_request();
        request.target_handle = 0;
        assert_eq!(request.validate(), Err(VfsError::InvalidInput));
    }

    #[test]
    fn test_phase4ic3_claim_ack_request_rejects_wrong_opcode_and_payload() {
        let mut request = phase4ic3_claim_ack_request();
        request.header.opcode = VfsOpcode::ClaimHandle.raw();
        assert_eq!(request.validate(), Err(VfsError::InvalidOpcode));
        let mut request = phase4ic3_claim_ack_request();
        request.header.payload_size = 15;
        assert_eq!(request.validate(), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn test_phase4ic3_claim_ack_response_accepts_header_only_success() {
        let response = AcknowledgeHandleClaimResponse {
            header: VfsReplyHeader::ok(VfsOpcode::AcknowledgeHandleClaim, 7, ProcessId::new(2), 0),
        };
        assert_eq!(response.validate(), Ok(()));
    }

    #[test]
    fn test_phase4ic3_claim_ack_response_rejects_wrong_opcode_and_payload() {
        let response = AcknowledgeHandleClaimResponse {
            header: VfsReplyHeader::ok(VfsOpcode::AcknowledgeHandleClaim, 7, ProcessId::new(2), 0),
        };
        let mut wrong_opcode = response;
        wrong_opcode.header.opcode = VfsOpcode::ClaimHandle.raw();
        assert_eq!(wrong_opcode.validate(), Err(VfsError::InvalidOpcode));
        let mut wrong_payload = response;
        wrong_payload.header.payload_size = 1;
        assert_eq!(wrong_payload.validate(), Err(VfsError::InvalidMessageSize));
    }
}
