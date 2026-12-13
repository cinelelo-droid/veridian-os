//! # Veridian VFS Protocol — Foundation
//!
//! This crate defines the **userland Virtual File System protocol** for
//! VeridianOS.  It is the contract between every userland process and
//! the VFS server: the types, error codes, IPC messages, and the client
//! library that ties them together.
//!
//! ## Design principles
//!
//! - **no_std first** — no heap allocation, no `String`, no `Vec`,
//!   no `PathBuf`.  The crate works in a freestanding environment.
//! - **All types are small (`Copy`, `Clone`, `repr(C)` where needed)**
//!   so they can be passed in registers, embedded in IPC messages,
//!   or stored in fixed-size kernel tables.
//! - **Explicit over clever** — every field, variant, and constant
//!   is named and documented.  No magic numbers.
//! - **Portable to libveridian** — the same types will appear in
//!   the C/C++ side of the VFS server with identical layout.
//!
//! ## Module layout
//!
//! | Module             | Contents                                                 |
//! |--------------------|----------------------------------------------------------|
//! | `types`            | Base types, `PathRef`, `BufferRef`, `FileStat`           |
//! | `error`            | `VfsError`, `VfsResultCode`, `VfsResult<T>`              |
//! | `ipc`              | Request/reply message structs, `VfsOpcode`, `PathId`     |
//! | `fd_table`         | `FdEntry`, `FileDescriptorTable` (fixed-size, no alloc)  |
//! | `mock_transport`   | `VfsTransport` trait, `MockVfsTransport`                 |
//! | `client`           | `VfsClient<T>` — userland VFS API                        |
//! | `mount`            | `MountTable`, `MountRegistry`, `MountId`, `FsDriverId`   |
//! | `namespace`        | `NamespaceTable`, `NamespaceView`, `NamespaceId`         |
//! | `path`             | `NormalizedPath`, `normalize_path_bytes`, path validation|
//! | `resolve`          | `resolve_path_bytes`, distinct-error path gate for `open` |
//! | `server`           | `VfsServer`, `ProcessNamespaceMap`, `DriverRegistry`,    |
//! |                    | `MockFsDriver`, `OpenFileTable` (Fase 3D skeleton)       |
//! | `memory`           | `MockUserMemory` (mock process memory, Fase 3F)          |
//! | `inprocess_transport`| `InProcessVfsTransport` (in-process transport, Fase 3F)  |
//! | `block_transport`  | `BlockVfsTransport` — read-only D1 transport;            |
//! |                    | `D1BlockDriver` — writable D1 driver seeded/flushed       |
//! |                    | through `VfsServer::register_block_driver`                |
//! | `walk`             | `d1_walk` — host-testable D1 storage walk with distinct  |
//! |                    | `vfs-walk-*` fail markers shared with the blk driver      |
//! | `wire_codec`       | Pure encode/decode of VFS requests as <=8-word frames    |
//! |                    | (chunked path bytes, handle/opcode scalars); no syscall, |
//! |                    | no transport — B2 guest-transport groundwork             |
//! | `wire_transport`   | Host-side loopback `VfsTransport`: codec+word frames   |
//! |                    | around typed dispatch, reply framing + chunked data    |
//! |                    | plane defined here; no syscall, no guest path — B2 s3  |
//!
//! ## Status
//!
//! - Phase 0: crate skeleton, build system, documentation ✓
//! - Phase 1: base types, error codes, IPC messages, FD table ✓
//! - Phase 2A: wire-level consolidation — `PathRef`, `BufferRef`,
//!   `FileStat`, all request/response structs, hardened errors ✓
//! - Phase 2B: client library — `VfsClient`, `VfsTransport` trait,
//!   `MockVfsTransport` for testing ✓
//! - Phase 2C: contract hardening — introspection, local permissions,
//!   seek-negative validation, transport_mut gating ✓
//! - Phase 2D: ABI versioning + message envelope — `VfsMessageHeader`,
//!   `VfsReplyHeader`, request_id generation, reply validation ✓
//! - Phase 2E: payload validation — `payload_size` checks, per-struct
//!   `validate()`, result code hardening, `InvalidResponseKind` mock injectors ✓
//! - Phase 2F: ABI compatibility — `is_supported_abi_version`, reserved field
//!   checks, flags validation, opcode 0 hardening, request ID overflow policy,
//!   layout stability tests, `InvalidReservedField` / `InvalidFlags` errors ✓
//! - Phase 3A: path normalisation — `NormalizedPath`, `normalize_path_bytes`,
//!   `validate_path_ref_meta`, fixed-buffer path normalisation without
//!   filesystem, mount table, or symlinks ✓
//! - Phase 3B: mount table mock — `MountTable`, `MountEntry`, longest-prefix
//!   path resolution, `MountId`, `FsDriverId`, `MountFlags` ✓
//! - Phase 3C: namespace view mock — `NamespaceTable`, `NamespaceView`,
//!   `NamespaceId`, `NamespaceFlags`, namespace isolation ✓
//! - Phase 3C.1: memory footprint hardening — `MountRegistry` introduced,
//!   `NamespaceView` uses lightweight `[Option<MountId>; 32]`, footprint
//!   reduced from ~2.1 MB to ~72 KB ✓
//! - Phase 3D: VFS server skeleton mock — `VfsServer`, `ProcessNamespaceMap`,
//!   `DriverRegistry`, `MockFsDriver`, `OpenFileTable` ✓
//! - Phase 3F: in-process transport + mock user memory — `MockUserMemory`,
//!   `InProcessVfsTransport`, end-to-end client → transport → server flow,
//!   memory validation tests ✓
//!
//! ## Usage
//!
//! ```rust
//! use veridian_vfs_proto::types::*;
//! use veridian_vfs_proto::error::*;
//!
//! let pid = ProcessId::new(1);
//! let flags = OpenFlags::RDWR | OpenFlags::CREATE;
//! assert!(flags.contains(OpenFlags::READ));
//! ```

#![no_std]

// Heap fallback for the largest fixed-size tables only (the big arrays
// inside `FsPool`, `MountRegistry`, `MockUserMemory` and the large
// `VfsServer` member tables). The crate stays `no_std`: `alloc` is
// provided by `build-std` for freestanding targets and by `std` for
// host tests. Moves of these types then copy pointers instead of
// hundreds of KiB, so construction and by-value transfer fit comfortably
// on default test-thread stacks.
extern crate alloc;

pub mod block_transport;
pub mod client;
pub mod error;
pub mod fd_table;
pub mod fs_mock;
pub mod inprocess_transport;
pub mod ipc;
pub mod memory;
pub mod mock_transport;
pub mod mount;
pub mod namespace;
pub mod path;
pub mod resolve;
pub mod security;
pub use security::{
    DelegationId, HandleDeliveryId, SecurityContextId, SecurityEpoch, VfsRights,
    VFS_MAX_DELEGATIONS,
};
pub mod server;
pub mod types;
pub mod walk;
pub mod wire_codec;
pub mod wire_transport;

#[cfg(test)]
mod boot_txt_read;

// ---------------------------------------------------------------------------
// Re-exports for convenience
// ---------------------------------------------------------------------------

pub use block_transport::{
    BlockVfsTransport, D1BlockDriver, D1SectorImage, D1_MAX_ENTRIES, D1_MAX_OPEN_HANDLES,
    D1_SECTOR_SIZE,
};
pub use client::{ClaimedFileDescriptor, HandleMoveStatus, PendingHandleMove, VfsClient};
pub use error::{VfsError, VfsResult, VfsResultCode};
pub use fd_table::FdEntry;
pub use fs_mock::{
    InMemoryMockFs, MockNodeId, MockNodeKind, VFS_MOCK_MAX_DIR_ENTRIES, VFS_MOCK_MAX_FILE_DATA,
    VFS_MOCK_MAX_FILE_SIZE, VFS_MOCK_MAX_NAME_LEN, VFS_MOCK_MAX_NODES, VFS_MOCK_MAX_OPEN_FILES,
};
pub use inprocess_transport::InProcessVfsTransport;
pub use ipc::{
    AcknowledgeHandleClaimRequest, AcknowledgeHandleClaimResponse, AcknowledgeHandleMoveRequest,
    AcknowledgeHandleMoveResponse, CancelHandleRequest, CancelHandleResponse, ClaimHandleRequest,
    ClaimHandleResponse, CreateRequest, CreateResponse, MkdirRequest, MkdirResponse,
    ObserveHandleMoveRequest, ObserveHandleMoveResponse, OfferHandleRequest, OfferHandleResponse,
    ReadDirRequest, ReadDirResponse, RenameRequest, RenameResponse, UnlinkRequest, UnlinkResponse,
    VfsDirEntry, VFS_DIRENT_NAME_MAX, VFS_HANDLE_DELIVERY_MODE_COPY, VFS_HANDLE_DELIVERY_MODE_MOVE,
    VFS_HANDLE_MOVE_STATUS_CANCELLED, VFS_HANDLE_MOVE_STATUS_CLAIMED,
    VFS_HANDLE_MOVE_STATUS_PENDING,
};
pub use memory::{MockUserMemory, VFS_MAX_MOCK_MEMORY_REGIONS, VFS_MAX_MOCK_REGION_SIZE};
pub use mock_transport::{MockVfsTransport, VfsTransport};
pub use mount::{FsDriverId, MountFlags, MountId, MountRegistry, MountTable};
pub use namespace::{
    NamespaceFlags, NamespaceId, NamespaceResolution, NamespaceTable, NamespaceView,
    VFS_MAX_NAMESPACES, VFS_MAX_NAMESPACE_MOUNTS,
};
pub use path::{normalize_path_bytes, validate_path_ref_meta, NormalizedPath};
pub use resolve::resolve_path_bytes;
pub use server::{
    CleanupReport, DelegatedHandleInfo, DelegationRecord, DelegationState, DelegationTable,
    DriverHandle, DriverRegistry, MockFsDriver, OpenFileEntry, OpenFileTable, ProcessNamespaceMap,
    VfsServer, VFS_MAX_DRIVERS, VFS_MAX_DRIVER_HANDLES, VFS_MAX_OPEN_FILES,
    VFS_MAX_PROCESS_NAMESPACES,
};
pub use types::{
    BufferRef, FileDescriptor, FileMode, FileStat, FileType, OpenFlags, PathRef, ProcessId,
    SeekWhence, VfsHandle,
};
pub use walk::{d1_walk, walk_fail_line, WalkFail, D1_WALK_CHUNK, WALK_FAIL_LINE_MAX};
pub use wire_codec::{
    decode_request, encode_request, encode_request_two_path, encoded_len,
    encoded_len_two_path, frame_count_for_path_len, frame_count_for_two_path, frame_to_words,
    second_path_encoded_len, words_to_frame, DecodedWireRequest, WireRequest,
    WIRE_FRAME_BYTES, WIRE_FRAME_WORDS, WIRE_MAGIC, WIRE_MAX_PATH_LEN, WIRE_SECOND_PATH_MAGIC,
};
pub use wire_transport::{
    data_encoded_len, decode_data, decode_reply, encode_data, encode_reply, reply_encoded_len,
    DecodedWireReply, WireDataFault, WireFault, WireLoopbackTransport, WIRE_DATA_BUF_BYTES,
    WIRE_DATA_CHUNK_PAYLOAD_MAX, WIRE_DATA_MAGIC, WIRE_DATA_MAX_LEN, WIRE_REPLY_BUF_BYTES,
    WIRE_REPLY_MAGIC, WIRE_REPLY_MAX_PAYLOAD, WIRE_REQUEST_BUF_BYTES,
};
