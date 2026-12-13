//! Path normalisation and validation for the VFS protocol.
//!
//! This module provides fixed-buffer path normalisation for `no_std`
//! environments.  It collapses repeated slashes, resolves `.` and `..`,
//! rejects NUL bytes, control characters, and paths that exceed the
//! configured limits — all without heap allocation.
//!
//! No filesystem, mount table, namespace, or symlink resolution is
//! performed; this is purely a syntactic normalisation layer that
//! prepares paths for the VFS server in future phases.

use core::fmt;

#[cfg(test)]
extern crate std;

use crate::error::{VfsError, VfsResult};
use crate::types::PathRef;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum length of a path in bytes (including the trailing NUL that
/// real IPC would add — here we just use the byte slice length).
pub const VFS_MAX_PATH_LEN: usize = 4096;

/// Maximum number of path components (directory/file segments).
pub const VFS_MAX_PATH_COMPONENTS: usize = 128;

/// Maximum length of a single path component in bytes.
pub const VFS_MAX_COMPONENT_LEN: usize = 255;

// ---------------------------------------------------------------------------
// PathKind
// ---------------------------------------------------------------------------

/// Whether a path is absolute (starts with `/`) or relative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Absolute,
    Relative,
}

// ---------------------------------------------------------------------------
// PathComponent
// ---------------------------------------------------------------------------

/// A single component (segment) of a normalised path.
///
/// Returned by [`PathComponents`] iterator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathComponent<'a> {
    bytes: &'a [u8],
}

impl<'a> PathComponent<'a> {
    pub const fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub const fn len(&self) -> usize {
        self.bytes.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

// ---------------------------------------------------------------------------
// PathComponents iterator
// ---------------------------------------------------------------------------

/// Iterator over the components of a [`NormalizedPath`].
pub struct PathComponents<'a> {
    path: &'a NormalizedPath,
    offset: usize,
}

impl<'a> Iterator for PathComponents<'a> {
    type Item = PathComponent<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.path.as_bytes();
        if self.offset >= bytes.len() {
            return None;
        }
        // Skip the leading slash for absolute paths.
        let start = if self.offset == 0 && bytes[0] == b'/' {
            self.offset = 1;
            if 1 >= bytes.len() {
                return None;
            }
            1
        } else {
            self.offset
        };

        // Find the next slash or end of path.
        let end = match bytes[start..].iter().position(|&b| b == b'/') {
            Some(pos) => start + pos,
            None => bytes.len(),
        };

        let component = &bytes[start..end];
        self.offset = end + 1; // skip the trailing slash for next iteration
        Some(PathComponent { bytes: component })
    }
}

// ---------------------------------------------------------------------------
// NormalizedPath
// ---------------------------------------------------------------------------

/// A normalised, absolute or relative path stored in a fixed-size buffer.
///
/// Created by [`normalize_path_bytes`].
#[derive(Clone, PartialEq, Eq)]
pub struct NormalizedPath {
    len: u16,
    buf: [u8; VFS_MAX_PATH_LEN],
}

impl fmt::Debug for NormalizedPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NormalizedPath")
            .field("len", &self.len)
            .field("bytes", &self.as_bytes())
            .finish()
    }
}

impl NormalizedPath {
    /// An empty path (len = 0).  Used as a sentinel for relative paths
    /// that exactly match the mount point.
    pub const EMPTY: Self = NormalizedPath {
        len: 0,
        buf: [0u8; VFS_MAX_PATH_LEN],
    };

    /// Return the path contents as a byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len as usize]
    }

    /// Return the length in bytes.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Return `true` when the path is empty (should not happen after
    /// successful normalisation).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return whether the path is absolute (starts with `/`) or relative.
    pub fn kind(&self) -> PathKind {
        if self.len > 0 && self.buf[0] == b'/' {
            PathKind::Absolute
        } else {
            PathKind::Relative
        }
    }

    /// Return `true` when the path is absolute.
    pub fn is_absolute(&self) -> bool {
        self.kind() == PathKind::Absolute
    }

    /// Return `true` when the path is exactly the root `/`.
    pub fn is_root(&self) -> bool {
        self.len == 1 && self.buf[0] == b'/'
    }

    /// Return an iterator over the components of this path.
    pub fn components(&self) -> PathComponents<'_> {
        PathComponents {
            path: self,
            offset: 0,
        }
    }

    /// Return the parent path of this path.
    ///
    /// For `/a/b/c`, returns `/a/b`. For `/a`, returns `/`.
    /// For `/` or empty, returns empty path.
    pub fn parent(&self) -> Option<NormalizedPath> {
        if self.is_empty() || self.is_root() {
            return None;
        }

        // Collect all components except the last.
        let mut comps: [&[u8]; VFS_MAX_PATH_COMPONENTS] = [&[]; VFS_MAX_PATH_COMPONENTS];
        let mut comp_count = 0usize;
        for comp in self.components() {
            let name = comp.as_bytes();
            if !name.is_empty() {
                comps[comp_count] = name;
                comp_count += 1;
            }
        }

        if comp_count == 0 {
            return None;
        }

        // Build parent path from all but the last component.
        let mut parent = NormalizedPath::EMPTY;
        if self.is_absolute() {
            parent.buf[0] = b'/';
            parent.len = 1;
        }

        for &name in comps.iter().take(comp_count.saturating_sub(1)) {
            let name_len = name.len() as u16;
            if parent.len + name_len + 1 > VFS_MAX_PATH_LEN as u16 {
                return None;
            }
            if parent.len > 1 || (parent.len == 1 && parent.buf[0] != b'/') {
                parent.buf[parent.len as usize] = b'/';
                parent.len += 1;
            }
            let copy_len = name.len().min(VFS_MAX_COMPONENT_LEN);
            parent.buf[parent.len as usize..parent.len as usize + copy_len]
                .copy_from_slice(&name[..copy_len]);
            parent.len += copy_len as u16;
        }

        Some(parent)
    }

    /// Return `true` when `self` starts with `prefix` at the component level.
    ///
    /// `/home/user/file` starts with `/home` but not `/homepage`.
    pub fn starts_with(&self, prefix: &NormalizedPath) -> bool {
        let mut self_comps = self.components();
        let mut prefix_comps = prefix.components();
        loop {
            match (self_comps.next(), prefix_comps.next()) {
                (Some(sc), Some(pc)) => {
                    if sc.as_bytes() != pc.as_bytes() {
                        return false;
                    }
                }
                (_, None) => return true,        // prefix exhausted → match
                (None, Some(_)) => return false, // self shorter than prefix
            }
        }
    }

    /// Overwrite `self` with a byte-for-byte copy of `src`.
    ///
    /// Copies into the existing buffer. Does not build a second path.
    pub(crate) fn copy_from(&mut self, src: &NormalizedPath) {
        self.len = src.len;
        self.buf.copy_from_slice(&src.buf);
    }

    /// Reset `self` to [`NormalizedPath::EMPTY`] in place.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.buf.fill(0);
    }

    /// Return the suffix of `self` after stripping `prefix`.
    ///
    /// If `prefix` equals `self`, the result is [`NormalizedPath::EMPTY`].
    pub fn strip_prefix(&self, prefix: &NormalizedPath) -> VfsResult<NormalizedPath> {
        let mut out = NormalizedPath::EMPTY;
        self.strip_prefix_into(prefix, &mut out)?;
        Ok(out)
    }

    /// Write the suffix of `self` after `prefix` into `out`.
    ///
    /// Same result as [`Self::strip_prefix`]. `out` is not a second
    /// temporary: the caller supplies the only path buffer. On
    /// `InvalidPath`, `out` is left untouched.
    pub(crate) fn strip_prefix_into(
        &self,
        prefix: &NormalizedPath,
        out: &mut NormalizedPath,
    ) -> VfsResult<()> {
        if !self.starts_with(prefix) {
            return Err(VfsError::InvalidPath);
        }
        let suffix = &self.as_bytes()[prefix.len()..];
        if suffix.is_empty() {
            out.clear();
            return Ok(());
        }
        // Remove leading slash to get a relative path.
        let suffix = if suffix.first() == Some(&b'/') {
            &suffix[1..]
        } else {
            suffix
        };
        if suffix.is_empty() {
            out.clear();
            return Ok(());
        }
        normalize_into(suffix, out).map_err(|fault| fault.to_legacy_error())
    }
}

// ===========================================================================
// Public API
// ===========================================================================

/// Validate the metadata of a [`PathRef`] without dereferencing the pointer.
///
/// Checks:
/// - `ptr == 0 && len > 0` → invalid
/// - `len == 0` → invalid
/// - `len > VFS_MAX_PATH_LEN` → too long
/// - `flags != 0` → invalid (reserved bits set)
pub fn validate_path_ref_meta(path: PathRef) -> VfsResult<()> {
    if path.ptr == 0 && path.len > 0 {
        return Err(VfsError::InvalidPath);
    }
    if path.len == 0 {
        return Err(VfsError::InvalidPath);
    }
    if path.len as usize > VFS_MAX_PATH_LEN {
        return Err(VfsError::InvalidPath);
    }
    if path.flags != 0 {
        return Err(VfsError::InvalidFlags);
    }
    Ok(())
}

/// Fine-grained reason a path failed normalisation.
///
/// The legacy [`normalize_path_bytes`] maps every variant to
/// [`VfsError::InvalidPath`]; [`crate::resolve::resolve_path_bytes`] maps
/// each variant to its own distinct [`VfsError`] so host tests can pin
/// one error per fault class (Lane 2 Wave-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathFault {
    /// Input is empty or normalises to empty (`""`, `"."`, `"a/.."`).
    Empty,
    /// A length limit was exceeded: total bytes, one component, or the
    /// component count.
    TooLong,
    /// The input contains an embedded NUL byte.
    Nul,
    /// The input contains an ASCII control character (`< 0x20`).
    Control,
    /// A relative path climbs above its base with `..`.
    EscapesRoot,
}

impl PathFault {
    /// Legacy mapping: every fault is a generic invalid path.
    pub(crate) const fn to_legacy_error(self) -> VfsError {
        let _ = self;
        VfsError::InvalidPath
    }

    /// Wave-7 mapping: one distinct error per fault class.
    pub(crate) const fn to_resolve_error(self) -> VfsError {
        match self {
            PathFault::Empty => VfsError::EmptyPath,
            PathFault::TooLong => VfsError::PathTooLong,
            PathFault::Nul => VfsError::NulInPath,
            PathFault::Control => VfsError::ControlInPath,
            PathFault::EscapesRoot => VfsError::PathEscapesRoot,
        }
    }
}

/// Normalise a raw path byte slice into a [`NormalizedPath`].
///
/// This function is intended for testing and for the future VFS server;
/// real IPC would copy bytes from the caller's address space first.
///
/// # Rules (Lane 2 Wave-7 contract)
///
/// - Consecutive slashes are collapsed (`/a//b` → `/a/b`).
/// - `.` components are removed (`/a/./b` → `/a/b`); a trailing `/.`
///   resolves to the parent (`/a/b/.` → `/a/b`, `/.` → `/`).
/// - `..` removes the preceding component (`/a/b/../c` → `/a/c`).
/// - `..` above the root stays at the root and never escapes: absolute
///   paths clamp (`/..` → `/`, `/../a` → `/a`, `/a/../../b` → `/b`).
/// - Leading `..` in a relative path (`../a`) is rejected: with no root
///   to clamp to, the path would escape its base.
/// - Trailing slashes are removed (`/a/b/` → `/a/b`).
/// - Root `/` is preserved.
/// - Empty paths (or paths normalising to empty) are rejected.
/// - NUL bytes and ASCII control characters (`< 0x20`) are rejected.
/// - Components longer than `VFS_MAX_COMPONENT_LEN` are rejected.
/// - Total length exceeding `VFS_MAX_PATH_LEN` is rejected.
/// - Component count exceeding `VFS_MAX_PATH_COMPONENTS` is rejected.
///
/// All failures report [`VfsError::InvalidPath`]; callers that need one
/// distinct error per fault class must use
/// [`crate::resolve::resolve_path_bytes`].
pub fn normalize_path_bytes(input: &[u8]) -> VfsResult<NormalizedPath> {
    normalize_inner(input).map_err(|fault| fault.to_legacy_error())
}

/// Shared normalisation engine behind [`normalize_path_bytes`] and
/// [`crate::resolve::resolve_path_bytes`]: one algorithm, two error views.
///
/// Pure, panic-free, heap-free. The only path-sized buffer is the
/// returned value; normalisation writes straight into it.
pub(crate) fn normalize_inner(input: &[u8]) -> Result<NormalizedPath, PathFault> {
    let mut out = NormalizedPath::EMPTY;
    normalize_into(input, &mut out)?;
    Ok(out)
}

/// Write a normalised path into `out`.
///
/// Same rules as [`normalize_inner`]. `out` is the output buffer, so
/// callers do not also allocate a `[u8; VFS_MAX_PATH_LEN]` scratch on
/// the stack. On failure `out` is left unspecified. `input` must not
/// alias `out`.
pub(crate) fn normalize_into(input: &[u8], out: &mut NormalizedPath) -> Result<(), PathFault> {
    if input.is_empty() {
        return Err(PathFault::Empty);
    }
    if input.len() > VFS_MAX_PATH_LEN {
        return Err(PathFault::TooLong);
    }

    // Reject NUL bytes and ASCII control characters.
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b == 0 {
            return Err(PathFault::Nul);
        }
        if b < 0x20 {
            return Err(PathFault::Control);
        }
        i += 1;
    }

    let is_absolute = input.first() == Some(&b'/');

    // Reuse the caller buffer. Component starts are a few hundred
    // bytes, not another path.
    out.buf.fill(0);
    out.len = 0;
    let mut out_pos: u16 = 0;
    let mut comp_starts = [0u16; VFS_MAX_PATH_COMPONENTS];
    let mut comp_count: u16 = 0;

    if is_absolute {
        out.buf[0] = b'/';
        out_pos = 1;
    }

    let mut read_pos = if is_absolute { 1 } else { 0 };

    while read_pos < input.len() {
        // Skip consecutive slashes.
        while read_pos < input.len() && input[read_pos] == b'/' {
            read_pos += 1;
        }
        if read_pos >= input.len() {
            break;
        }

        // Find the end of this component.
        let start = read_pos;
        while read_pos < input.len() && input[read_pos] != b'/' {
            read_pos += 1;
        }
        let component = &input[start..read_pos];

        if component == b"." {
            continue;
        }

        if component == b".." {
            if comp_count == 0 {
                if is_absolute {
                    // Clamp at the root: `..` above `/` stays at `/`
                    // and never escapes.
                    continue;
                }
                return Err(PathFault::EscapesRoot);
            }
            comp_count -= 1;
            out_pos = comp_starts[comp_count as usize];
            continue;
        }

        if component.len() > VFS_MAX_COMPONENT_LEN {
            return Err(PathFault::TooLong);
        }

        if comp_count >= VFS_MAX_PATH_COMPONENTS as u16 {
            return Err(PathFault::TooLong);
        }

        // Check available space in output buffer.
        let need_sep = comp_count > 0;
        let needed = if need_sep {
            1 + component.len()
        } else {
            component.len()
        };
        if (out_pos as usize) + needed > VFS_MAX_PATH_LEN {
            return Err(PathFault::TooLong);
        }

        comp_starts[comp_count as usize] = out_pos;

        if need_sep {
            out.buf[out_pos as usize] = b'/';
            out_pos += 1;
        }

        out.buf[out_pos as usize..(out_pos as usize + component.len())].copy_from_slice(component);
        out_pos += component.len() as u16;
        comp_count += 1;
    }

    // Empty path is invalid (`.` with nothing else, or everything
    // cancelled out, e.g. `a/..`).  Note an absolute input always leaves
    // at least the leading `/`, so this only fires for relative inputs.
    if out_pos == 0 {
        return Err(PathFault::Empty);
    }

    out.len = out_pos;
    Ok(())
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    // -- helpers -----------------------------------------------------------

    fn n(input: &[u8]) -> NormalizedPath {
        normalize_path_bytes(input).unwrap()
    }

    fn e(input: &[u8]) -> VfsError {
        normalize_path_bytes(input).unwrap_err()
    }

    // =====================================================================
    //  Valid paths
    // =====================================================================

    #[test]
    fn test_root() {
        let p = n(b"/");
        assert!(p.is_absolute());
        assert!(p.is_root());
        assert_eq!(p.as_bytes(), b"/");
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn test_simple_absolute() {
        let p = n(b"/a/b/c");
        assert!(p.is_absolute());
        assert_eq!(p.as_bytes(), b"/a/b/c");
    }

    #[test]
    fn test_collapse_slashes() {
        let p = n(b"/a//b///c");
        assert_eq!(p.as_bytes(), b"/a/b/c");
    }

    #[test]
    fn test_remove_dot() {
        let p = n(b"/a/./b");
        assert_eq!(p.as_bytes(), b"/a/b");
    }

    #[test]
    fn test_resolve_dotdot() {
        let p = n(b"/a/b/../c");
        assert_eq!(p.as_bytes(), b"/a/c");
    }

    #[test]
    fn test_remove_trailing_slash() {
        let p = n(b"/a/b/");
        assert_eq!(p.as_bytes(), b"/a/b");
    }

    #[test]
    fn test_relative_path() {
        let p = n(b"a/b/c");
        assert!(!p.is_absolute());
        assert_eq!(p.as_bytes(), b"a/b/c");
    }

    #[test]
    fn test_dot_slash_relative() {
        let p = n(b"./a/b");
        assert!(!p.is_absolute());
        assert_eq!(p.as_bytes(), b"a/b");
    }

    #[test]
    fn test_double_dot_at_end_removes_component() {
        let p = n(b"a/b/..");
        // `a/b/..` -> `a/` -> trailing slash removed? Actually `a/..` -> empty
        // Wait: the algorithm: "a" pushed, "b" pushed, ".." pops "b" → out_pos
        // back to after "a". So result is "a".
        // Actually, "a/b/..": a→ push, b→ push, .. → pop b, result: "a"
        assert_eq!(p.as_bytes(), b"a");
    }

    #[test]
    fn test_multiple_dotdot_relative() {
        let p = n(b"a/b/c/../../d");
        assert_eq!(p.as_bytes(), b"a/d");
    }

    #[test]
    fn test_leading_dotdot_in_relative_fails() {
        assert_eq!(e(b"../a"), VfsError::InvalidPath);
    }

    #[test]
    fn test_dotdot_above_root_absolute_clamps() {
        // Wave-7 contract: `..` above the root stays at the root.
        let p = n(b"/../a");
        assert_eq!(p.as_bytes(), b"/a");
    }

    // =====================================================================
    //  Invalid paths
    // =====================================================================

    #[test]
    fn test_empty_path() {
        assert_eq!(e(b""), VfsError::InvalidPath);
    }

    #[test]
    fn test_path_with_nul_byte() {
        assert_eq!(e(b"/a/\0/b"), VfsError::InvalidPath);
    }

    #[test]
    fn test_path_with_control_char() {
        assert_eq!(e(b"/a/\x01/b"), VfsError::InvalidPath);
    }

    #[test]
    fn test_component_too_long() {
        let long_comp = &[b'a'; VFS_MAX_COMPONENT_LEN + 1];
        let mut path = Vec::with_capacity(1 + long_comp.len());
        path.push(b'/');
        path.extend_from_slice(long_comp);
        assert_eq!(e(&path), VfsError::InvalidPath);
    }

    #[test]
    fn test_path_too_long() {
        let long = &[b'a'; VFS_MAX_PATH_LEN + 1];
        assert_eq!(e(long), VfsError::InvalidPath);
    }

    #[test]
    fn test_too_many_components() {
        // Build a path with VFS_MAX_PATH_COMPONENTS + 1 single-char components.
        let mut path = Vec::with_capacity(VFS_MAX_PATH_COMPONENTS + 1);
        path.push(b'/');
        for _ in 0..VFS_MAX_PATH_COMPONENTS + 1 {
            path.push(b'a');
            path.push(b'/');
        }
        // Remove the trailing '/' for safety.
        assert_eq!(e(&path), VfsError::InvalidPath);
    }

    // =====================================================================
    //  PathRef metadata validation
    // =====================================================================

    #[test]
    fn test_path_ref_valid() {
        let p = PathRef::new(0x1000, 10);
        assert!(validate_path_ref_meta(p).is_ok());
    }

    #[test]
    fn test_path_ref_null_ptr_with_len() {
        let p = PathRef::new(0, 10);
        assert_eq!(validate_path_ref_meta(p), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_path_ref_zero_len() {
        let p = PathRef::new(0x1000, 0);
        assert_eq!(validate_path_ref_meta(p), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_path_ref_len_exceeds_max() {
        let p = PathRef::new(0x1000, (VFS_MAX_PATH_LEN + 1) as u32);
        assert_eq!(validate_path_ref_meta(p), Err(VfsError::InvalidPath));
    }

    #[test]
    fn test_path_ref_flags_nonzero() {
        let p = PathRef {
            ptr: 0x1000,
            len: 10,
            flags: 1,
        };
        assert_eq!(validate_path_ref_meta(p), Err(VfsError::InvalidFlags));
    }

    // =====================================================================
    //  Component iteration
    // =====================================================================

    #[test]
    fn test_components_absolute() {
        let p = n(b"/a/b/c");
        let comps: Vec<&[u8]> = p.components().map(|c| c.as_bytes()).collect();
        assert_eq!(comps, [b"a", b"b", b"c"]);
    }

    #[test]
    fn test_components_relative() {
        let p = n(b"foo/bar");
        let comps: Vec<&[u8]> = p.components().map(|c| c.as_bytes()).collect();
        assert_eq!(comps, [b"foo", b"bar"]);
    }

    #[test]
    fn test_components_root() {
        let p = n(b"/");
        let comps: Vec<&[u8]> = p.components().map(|c| c.as_bytes()).collect();
        assert_eq!(comps.len(), 0);
    }

    // =====================================================================
    //  Edge cases
    // =====================================================================

    #[test]
    fn test_single_component_relative() {
        let p = n(b"hello");
        assert_eq!(p.as_bytes(), b"hello");
        assert_eq!(p.kind(), PathKind::Relative);
    }

    #[test]
    fn test_single_component_absolute() {
        let p = n(b"/hello");
        assert_eq!(p.as_bytes(), b"/hello");
        assert_eq!(p.kind(), PathKind::Absolute);
    }

    #[test]
    fn test_just_dot() {
        assert_eq!(e(b"."), VfsError::InvalidPath);
    }

    #[test]
    fn test_just_dotdot() {
        assert_eq!(e(b".."), VfsError::InvalidPath);
    }

    #[test]
    fn test_dotdot_removes_to_empty() {
        assert_eq!(e(b"a/.."), VfsError::InvalidPath);
    }

    #[test]
    fn test_many_slashes_root() {
        let p = n(b"/////");
        assert!(p.is_root());
        assert_eq!(p.as_bytes(), b"/");
    }

    #[test]
    fn test_dot_after_slash() {
        let p = n(b"/./");
        assert!(p.is_root());
    }

    #[test]
    fn test_dotdot_after_slash() {
        // /.. clamps to the root (Wave-7 contract: never escapes).
        let p = n(b"/..");
        assert!(p.is_root());
    }
}
