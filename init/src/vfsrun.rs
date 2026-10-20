//! Pure decode/bounds helpers for the spawn-srv `run` VFS leg (lane-20).
//!
//! `run` historically resolved names only in the initramfs registry; the
//! VFS leg (this module's caller in `main.rs`) makes `run <vfs:NAME>` --
//! and the plain-name miss fallback -- execute images stored on the
//! mounted VRD1FS volume. Everything here is data-in/data-out: no
//! syscalls, no `unsafe`, no allocation, so the host test crate
//! (`init/tests/exec-loader-host`) can exercise the exact code that runs
//! at ring 3.
//!
//! Audited wire bounds (the crux the lane-20 work order flags):
//! - **Single-reply READ bound** -- the `vfs_server` D3 handler clamps a
//!   `D3_VFS_READ` request's `len` to its 2048-byte `FILE_BUF` (exactly
//!   `d3::D3_VFS_STAGE_BYTES`), so one request can never stream more than
//!   2048 payload bytes; the chunk stream then carries them as
//!   `D3_OP_CHUNK` messages whose byte offsets restart at 0 per reply.
//! - **Multi-request transfers** -- the D3 handle offset advances by every
//!   served read (`vfs-core` driver `read`), so sequential `D3_VFS_READ`
//!   requests on one handle walk the file with no offset wire field. The
//!   loop therefore reads `ceil(declared / D3_VFS_STAGE_BYTES)` requests
//!   into the staging buffer, each bounded by [`next_read_len`], and the
//!   whole transfer is bounded by the pinned image cap before the first
//!   request is sent (never truncated mid-stream).
//! - **Whole-image staging** -- honest limitation: the image is staged in
//!   full into a static buffer before `spawn_component` parses it. There
//!   is no paging-in and no cache; the cap is the bound.

use veridian_shared::d3_contract as d3;

/// Pinned staging cap for a `run`-from-VFS image: a full 256 KiB image
/// (64 pages) is accepted, one byte more is refused whole. VRD1FS
/// entries are declared fixed-length, so the declared size is known
/// before the first READ -- the gate is honest, not a silent clamp.
/// ELF images on this volume are expected far smaller (the disk format's
/// created-entry ceiling is 2 KiB; host-authored entries can exceed it,
/// which is exactly what this cap bounds).
pub const VFS_RUN_IMAGE_CAP: usize = 256 * 1024;

/// The explicit volume-source prefix on the shell's `run` first word:
/// `run vfs:NAME` resolves NAME on the mounted volume only (never the
/// initramfs registry). Lowercase `vfs:` exactly -- anything else is an
/// ordinary registry name.
pub const VFS_PREFIX: &[u8] = b"vfs:";

/// Wire VFS name bound -- the D3 ServiceName shape is 32 bytes
/// (`libveridian::ipc::ServiceName(pub [u8; 32])`; main.rs's
/// `VFS_NAME_MAX` mirrors this -- the host test pins the two together).
pub const VFS_NAME_WIRE_MAX: usize = 32;

/// `Some(rest)` when `name` carries the leading `vfs:` prefix, `None`
/// otherwise. The prefix is stripped before any validation so the
/// remaining bytes must independently pass [`vfs_name_ok`].
pub fn strip_vfs_prefix(name: &[u8]) -> Option<&[u8]> {
    if name.len() >= VFS_PREFIX.len() && &name[..VFS_PREFIX.len()] == VFS_PREFIX {
        Some(&name[VFS_PREFIX.len()..])
    } else {
        None
    }
}

/// VFS component-name validation, identical rules to the initramfs name
/// scan: non-empty, at most `max` bytes, no leading dot, and only the
/// printable component charset `A-Z a-z 0-9 _ . -` (no separators, no
/// spaces -- the shell splits the argument tail at the first space
/// upstream). `max` is the caller's wire bound (32 for the D3
/// ServiceName shape).
pub fn vfs_name_ok(name: &[u8], max: usize) -> bool {
    if name.is_empty() || name.len() > max || name[0] == b'.' {
        return false;
    }
    name.iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// Length of the next `D3_VFS_READ` request when `remaining` bytes are
/// still needed: bounded by the server's single-reply FILE_BUF
/// ([`d3::D3_VFS_STAGE_BYTES`], the audited max single-reply size) and
/// never zero for a nonzero remainder. The caller stops on a short
/// served read -- a file that ends before its declared length is a torn
/// image, refused whole.
pub fn next_read_len(remaining: usize) -> usize {
    core::cmp::min(remaining, d3::D3_VFS_STAGE_BYTES)
}

/// Declared-image size gate: `1..=VFS_RUN_IMAGE_CAP`. Zero-length
/// entries cannot be images; anything past the cap is refused before
/// the OPEN, so the volume never sees a doomed multi-request transfer.
pub fn image_cap_ok(declared: u64) -> bool {
    declared >= 1 && (declared as usize) <= VFS_RUN_IMAGE_CAP
}

/// Cheap pre-parse ELF gate -- the same 4-byte magic check the
/// initramfs `run` path applies before allocating a dynamic row. Full
/// validation stays in `elfplan::ElfImage::parse` inside
/// `spawn_component`; this only makes the typed NOT_ELF refusal fire
/// before any row/capacity is burned on a non-image file.
pub fn elf_magic_ok(image: &[u8]) -> bool {
    image.len() >= 4
        && image[0] == 0x7F
        && image[1] == b'E'
        && image[2] == b'L'
        && image[3] == b'F'
}