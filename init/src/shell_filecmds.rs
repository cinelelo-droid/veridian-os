//! Shell file commands (`ls` and `cat`): parsing, output shape, orchestration.
//!
//! Pure `core`-only logic with no guest dependencies so host tests can pin
//! it via `#[path]` import (same pattern as `kbd_map.rs` and
//! `shell_verify.rs`). Source of truth for the guest `ls`/`cat` dispatch in
//! `main.rs` (`execute_command`).
//!
//! The orchestration functions ([`run_ls`]/[`run_cat`]) drive only the
//! existing VFS client surface (`open`/`readdir`/`read`/`close`) through the
//! [`LsBackend`]/[`CatBackend`] traits. No new VFS APIs are required.
//!
//! Guest end-to-end stays CONDITIONAL: there is no VFS server task in boot
//! yet, so the guest shell parses these commands and reports that status
//! explicitly ([`write_conditional`]). Host regression tests bind the traits
//! to the real `VfsClient` over the writable in-process mock FS.
//!
//! The orchestration layer ([`LsBackend`], [`CatBackend`], [`run_ls`],
//! [`run_cat`]) is therefore exercised by the host tests and reserved for
//! the future guest transport binding — not yet referenced by guest code.
//! The allowance below covers exactly that pending binding.
//!
//! `#[inline(always)]` on the parse helpers is load-bearing: the guest
//! shell runs from a copied `.shell.text` payload in its own vspace, so
//! any call into init `.text` faults. Helpers the shell dispatch calls
//! must inline into the payload (observed: `ls` I-fetch #PF in parse_ls).
#![allow(dead_code)]

// Maximum entry-name bytes copied into a [`DirEntry`]. Matches the VFS
// directory-entry name capacity without depending on the VFS crate.
pub const MAX_ENTRY_NAME: usize = 64;

// Scratch buffer size for one `cat` chunk.
pub const CAT_CHUNK: usize = 128;

// Numeric bound on `cat` Read iterations (wave43 residual): the loop
// otherwise ends only on a short/zero read, so a dishonest server
// answering every Read with a full buffer would loop forever and the
// shell would never return to the prompt. 2048 reads is far above any
// honest file the current VFS can hold (mock cap 4096 bytes, one wire
// buffer), while still guaranteeing termination. Shared by the host
// orchestration below and the guest loop in `main.rs`.
pub const CAT_MAX_READS: usize = 2048;

// Numeric bound on `ls` entry iterations, the `run_ls` analogue of
// CAT_MAX_READS: the loop otherwise ends only on `Ok(None)`, so a
// dishonest server streaming entries forever would loop forever and
// the shell would never return to the prompt. 2048 iterations is far
// above any honest directory the current VFS can hold (D1 image cap
// is 6 entries), while still guaranteeing termination. The guest `ls`
// arm in `main.rs` issues a single ReadDir and prints at most one
// entry, so it has no loop to bound; this guards the host
// orchestration and any future guest streaming binding.
pub const LS_MAX_ENTRIES: usize = 2048;

// Help lines for the guest `help` output (lengths taken via `.len()`).
pub const HELP_LS: &[u8] = b"  ls [path]     List directory entries (VFS conditional)\r\n";
pub const HELP_CAT: &[u8] = b"  cat <path>    Show file contents (VFS conditional)\r\n";

/// Failure of an `ls`/`cat` invocation, from parsing or from the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCmdError {
    /// Wrong verb or wrong number of arguments.
    Usage,
    /// `cat` without a path argument.
    MissingPath,
    /// Path contains NUL/control bytes or is otherwise unusable.
    InvalidPath,
    /// No such file or directory.
    NotFound,
    /// `ls` target is not a directory (or `ls` on a plain file).
    NotDirectory,
    /// `cat` target is a directory.
    IsDirectory,
    /// Permission denied by client or server.
    Denied,
    /// Any other backend failure.
    Io,
}

/// One directory entry returned by an [`LsBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirEntry {
    pub name: [u8; MAX_ENTRY_NAME],
    pub name_len: u8,
    pub is_dir: bool,
}

impl DirEntry {
    pub fn name_bytes(&self) -> &[u8] {
        &self.name[..self.name_len as usize]
    }
}

/// Backend for [`run_ls`]: open a directory, stream entries, close.
pub trait LsBackend {
    fn open_dir(&mut self, path: &[u8]) -> Result<(), FileCmdError>;
    fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError>;
    fn close(&mut self);
}

/// Backend for [`run_cat`]: open a file, stream chunks, close.
pub trait CatBackend {
    fn open_file(&mut self, path: &[u8]) -> Result<(), FileCmdError>;
    /// Fill `buf`, returning `Some(n)` with `buf[..n]` valid, or `None` at
    /// EOF. `Some(0)` is also treated as EOF.
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError>;
    fn close(&mut self);
}

#[inline(always)]
fn split_args(line: &[u8]) -> Result<(&[u8], Option<&[u8]>), FileCmdError> {
    let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
    let verb = parts.next().unwrap_or(b"");
    let arg = parts.next();
    if parts.next().is_some() {
        return Err(FileCmdError::Usage);
    }
    Ok((verb, arg))
}

#[inline(always)]
fn check_path(path: &[u8]) -> Result<(), FileCmdError> {
    // Mirror the VFS server's path rule (normalize_inner rejects NUL
    // and every ASCII control byte < 0x20): a control-bearing path
    // refused here renders the distinct "Invalid path" line instead
    // of being sent, refused by the server, and collapsing into the
    // guest conditional notice. DEL/high bytes stay parseable, as
    // the server accepts them.
    if path.iter().any(|&b| b < 0x20) {
        return Err(FileCmdError::InvalidPath);
    }
    Ok(())
}

/// Parse a full `ls` command line. Bare `ls` lists `/`.
#[inline(always)]
pub fn parse_ls(line: &[u8]) -> Result<&[u8], FileCmdError> {
    let (verb, arg) = split_args(line)?;
    if verb != b"ls" {
        return Err(FileCmdError::Usage);
    }
    match arg {
        None => Ok(b"/"),
        Some(path) => {
            check_path(path)?;
            Ok(path)
        }
    }
}

/// Parse a full `cat` command line. The path argument is required.
#[inline(always)]
pub fn parse_cat(line: &[u8]) -> Result<&[u8], FileCmdError> {
    let (verb, arg) = split_args(line)?;
    if verb != b"cat" {
        return Err(FileCmdError::Usage);
    }
    match arg {
        None => Err(FileCmdError::MissingPath),
        Some(path) => {
            check_path(path)?;
            Ok(path)
        }
    }
}

pub fn usage_ls() -> &'static [u8] {
    b"Usage: ls [path]\r\n"
}

pub fn usage_cat() -> &'static [u8] {
    b"Usage: cat <path>\r\n"
}

/// Emit stored or typed bytes as display text inside a message line:
/// printable bytes (0x20..=0x7E) pass, every other byte renders as the
/// '?' placeholder, never a raw control. One byte in, one column out.
/// Message paths only (ls entry names, error cmd/path); file data
/// streamed by `run_cat` never goes through here.
fn emit_display(emit: &mut dyn FnMut(&[u8]), bytes: &[u8]) {
    for &b in bytes {
        if (0x20..=0x7E).contains(&b) {
            emit(&[b]);
        } else {
            emit(b"?");
        }
    }
}

/// Write one listing line: `name\r\n`, with a trailing `/` for directories.
/// The stored name is message text: non-printable bytes render as '?'
/// (see `emit_display`); the slash suffix and CRLF stay byte-exact.
pub fn write_ls_entry(emit: &mut dyn FnMut(&[u8]), name: &[u8], is_dir: bool) {
    emit_display(emit, name);
    if is_dir {
        emit(b"/");
    }
    emit(b"\r\n");
}

/// Report that the parsed command cannot run yet: guest E2E is conditional
/// on the VFS server task, which is not in boot.
pub fn write_conditional(emit: &mut dyn FnMut(&[u8]), cmd: &[u8]) {
    emit_display(emit, cmd);
    emit(b": VFS unavailable in this build (guest end-to-end is conditional).\r\n");
}

/// Render a failure as `<cmd>: <path>: <reason>\r\n` (or the usage line when
/// the invocation itself was malformed). Cmd and path are message text and
/// render display-sanitized (see `emit_display`); the constant reason and
/// usage text stays byte-exact.
pub fn write_error(
    emit: &mut dyn FnMut(&[u8]),
    cmd: &[u8],
    path: &[u8],
    err: FileCmdError,
) {
    match err {
        FileCmdError::Usage => {
            if cmd == b"cat" {
                emit(usage_cat());
            } else {
                emit(usage_ls());
            }
        }
        FileCmdError::MissingPath => {
            emit_display(emit, cmd);
            emit(b": missing path. ");
            emit(usage_cat());
        }
        _ => {
            emit_display(emit, cmd);
            emit(b": ");
            emit_display(emit, path);
            emit(match err {
                FileCmdError::NotFound => b": No such file or directory\r\n".as_slice(),
                FileCmdError::NotDirectory => b": Not a directory\r\n".as_slice(),
                FileCmdError::IsDirectory => b": Is a directory\r\n".as_slice(),
                FileCmdError::Denied => b": Permission denied\r\n".as_slice(),
                FileCmdError::InvalidPath => b": Invalid path\r\n".as_slice(),
                _ => b": I/O error\r\n".as_slice(),
            });
        }
    }
}

/// List `path`: open the directory, emit one line per entry, always close.
pub fn run_ls<B: LsBackend>(
    backend: &mut B,
    path: &[u8],
    emit: &mut dyn FnMut(&[u8]),
) -> Result<(), FileCmdError> {
    if let Err(e) = backend.open_dir(path) {
        backend.close();
        return Err(e);
    }
    // Bounded by LS_MAX_ENTRIES: exhausting the budget without seeing
    // end-of-directory is an I/O error, never an infinite loop.
    let mut result = Err(FileCmdError::Io);
    for _ in 0..LS_MAX_ENTRIES {
        match backend.next_entry() {
            Err(e) => {
                result = Err(e);
                break;
            }
            Ok(None) => {
                result = Ok(());
                break;
            }
            Ok(Some(entry)) => write_ls_entry(emit, entry.name_bytes(), entry.is_dir),
        }
    }
    backend.close();
    result
}

/// Print `path`: open the file, stream chunks verbatim, always close.
/// File bytes are data, not message text: they emit byte-exact on purpose
/// (ESC/C0/high bytes included). Display sanitize (`emit_display`) applies
/// to message writers only and must never be applied here.
pub fn run_cat<B: CatBackend>(
    backend: &mut B,
    path: &[u8],
    emit: &mut dyn FnMut(&[u8]),
) -> Result<(), FileCmdError> {
    if let Err(e) = backend.open_file(path) {
        backend.close();
        return Err(e);
    }
    let mut buf = [0u8; CAT_CHUNK];
    // Bounded by CAT_MAX_READS: exhausting the budget without seeing
    // EOF is an I/O error, never an infinite loop (wave43 residual).
    let mut result = Err(FileCmdError::Io);
    for _ in 0..CAT_MAX_READS {
        match backend.read_chunk(&mut buf) {
            Err(e) => {
                result = Err(e);
                break;
            }
            Ok(None) | Ok(Some(0)) => {
                result = Ok(());
                break;
            }
            Ok(Some(n)) => {
                let n = n.min(buf.len());
                emit(&buf[..n]);
            }
        }
    }
    backend.close();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collected_len(f: impl FnOnce(&mut dyn FnMut(&[u8]))) -> ([u8; 256], usize) {
        let mut out = [0u8; 256];
        let mut len = 0usize;
        {
            let mut emit = |chunk: &[u8]| {
                let room = out.len() - len;
                let n = chunk.len().min(room);
                out[len..len + n].copy_from_slice(&chunk[..n]);
                len += n;
            };
            f(&mut emit);
        }
        (out, len)
    }

    #[test]
    fn ls_bare_lists_root() {
        assert_eq!(parse_ls(b"ls"), Ok(b"/".as_slice()));
    }

    #[test]
    fn ls_explicit_path() {
        assert_eq!(parse_ls(b"ls /"), Ok(b"/".as_slice()));
        assert_eq!(parse_ls(b"ls /a"), Ok(b"/a".as_slice()));
        assert_eq!(parse_ls(b"ls  /a"), Ok(b"/a".as_slice()));
        assert_eq!(parse_ls(b"ls "), Ok(b"/".as_slice()));
    }

    #[test]
    fn ls_extra_args_is_usage() {
        assert_eq!(parse_ls(b"ls a b"), Err(FileCmdError::Usage));
        assert_eq!(parse_ls(b"ls /a /b"), Err(FileCmdError::Usage));
    }

    #[test]
    fn ls_wrong_verb_is_usage() {
        assert_eq!(parse_ls(b"cat /x"), Err(FileCmdError::Usage));
        assert_eq!(parse_ls(b"l"), Err(FileCmdError::Usage));
    }

    #[test]
    fn ls_nul_path_is_invalid() {
        assert_eq!(parse_ls(b"ls a\x00b"), Err(FileCmdError::InvalidPath));
        // Control bytes share the server's < 0x20 rejection; DEL and
        // high bytes remain parseable, matching normalize_inner.
        assert_eq!(parse_ls(b"ls /a\tb"), Err(FileCmdError::InvalidPath));
        assert_eq!(parse_cat(b"cat /a\x1bb"), Err(FileCmdError::InvalidPath));
        assert_eq!(parse_ls(b"ls /a\x7f\x80"), Ok(b"/a\x7f\x80".as_slice()));
    }

    #[test]
    fn cat_requires_path() {
        assert_eq!(parse_cat(b"cat"), Err(FileCmdError::MissingPath));
        assert_eq!(parse_cat(b"cat "), Err(FileCmdError::MissingPath));
    }

    #[test]
    fn cat_explicit_path() {
        assert_eq!(parse_cat(b"cat /f"), Ok(b"/f".as_slice()));
    }

    #[test]
    fn cat_extra_args_is_usage() {
        assert_eq!(parse_cat(b"cat a b"), Err(FileCmdError::Usage));
        assert_eq!(parse_cat(b"ls"), Err(FileCmdError::Usage));
    }

    #[test]
    fn ls_entry_shape_marks_dirs() {
        let (out, len) = collected_len(|emit| {
            write_ls_entry(emit, b"file", false);
            write_ls_entry(emit, b"dir", true);
        });
        assert_eq!(&out[..len], b"file\r\ndir/\r\n");
    }

    #[test]
    fn ls_error_shape_names_path() {
        let (out, len) = collected_len(|emit| {
            write_error(emit, b"ls", b"/nope", FileCmdError::NotFound);
        });
        assert_eq!(&out[..len], b"ls: /nope: No such file or directory\r\n");
    }

    #[test]
    fn cat_error_shapes() {
        let (out, len) = collected_len(|emit| {
            write_error(emit, b"cat", b"/d", FileCmdError::IsDirectory);
        });
        assert_eq!(&out[..len], b"cat: /d: Is a directory\r\n");

        let (out, len) = collected_len(|emit| {
            write_error(emit, b"cat", b"", FileCmdError::MissingPath);
        });
        assert_eq!(&out[..len], b"cat: missing path. Usage: cat <path>\r\n");
    }

    #[test]
    fn conditional_notice_is_explicit() {
        let (out, len) = collected_len(|emit| {
            write_conditional(emit, b"ls");
        });
        assert_eq!(
            &out[..len],
            b"ls: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
        );
    }

    struct FakeLs {
        entries: [(bool, &'static [u8]); 4],
        count: usize,
        pos: usize,
        opened: bool,
        closed: usize,
        fail_open: Option<FileCmdError>,
        fail_at: Option<usize>,
    }

    impl FakeLs {
        fn with(entries: [(bool, &'static [u8]); 4], count: usize) -> Self {
            Self {
                entries,
                count,
                pos: 0,
                opened: false,
                closed: 0,
                fail_open: None,
                fail_at: None,
            }
        }
    }

    fn dir_entry(is_dir: bool, name: &'static [u8]) -> (bool, &'static [u8]) {
        (is_dir, name)
    }

    impl LsBackend for FakeLs {
        fn open_dir(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
            if let Some(e) = self.fail_open {
                return Err(e);
            }
            self.opened = true;
            Ok(())
        }

        fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError> {
            if self.fail_at == Some(self.pos) {
                return Err(FileCmdError::Io);
            }
            if self.pos >= self.count {
                return Ok(None);
            }
            let (is_dir, name) = self.entries[self.pos];
            self.pos += 1;
            let mut entry = DirEntry {
                name: [0u8; MAX_ENTRY_NAME],
                name_len: name.len() as u8,
                is_dir,
            };
            entry.name[..name.len()].copy_from_slice(name);
            Ok(Some(entry))
        }

        fn close(&mut self) {
            self.closed += 1;
        }
    }

    #[test]
    fn run_ls_emits_shaped_listing_and_closes() {
        let mut backend = FakeLs::with(
            [
                dir_entry(false, b"a"),
                dir_entry(true, b"d"),
                dir_entry(false, b"f2"),
                dir_entry(false, b""),
            ],
            3,
        );
        let (out, len) = collected_len(|emit| {
            assert_eq!(run_ls(&mut backend, b"/", emit), Ok(()));
        });
        assert_eq!(&out[..len], b"a\r\nd/\r\nf2\r\n");
        assert!(backend.opened);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_ls_empty_dir_emits_nothing() {
        let mut backend = FakeLs::with(
            [
                dir_entry(false, b""),
                dir_entry(false, b""),
                dir_entry(false, b""),
                dir_entry(false, b""),
            ],
            0,
        );
        let (_out, len) = collected_len(|emit| {
            assert_eq!(run_ls(&mut backend, b"/empty", emit), Ok(()));
        });
        assert_eq!(len, 0);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_ls_open_failure_closes() {
        let mut backend = FakeLs::with(
            [
                dir_entry(false, b""),
                dir_entry(false, b""),
                dir_entry(false, b""),
                dir_entry(false, b""),
            ],
            0,
        );
        backend.fail_open = Some(FileCmdError::NotFound);
        let mut n = 0usize;
        let mut emit = |chunk: &[u8]| {
            n += chunk.len();
        };
        assert_eq!(run_ls(&mut backend, b"/nope", &mut emit), Err(FileCmdError::NotFound));
        assert_eq!(n, 0);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_ls_mid_stream_failure_closes() {
        let mut backend = FakeLs::with(
            [
                dir_entry(false, b"a"),
                dir_entry(false, b"b"),
                dir_entry(false, b""),
                dir_entry(false, b""),
            ],
            2,
        );
        backend.fail_at = Some(1);
        let (out, len) = collected_len(|emit| {
            assert_eq!(run_ls(&mut backend, b"/", emit), Err(FileCmdError::Io));
        });
        assert_eq!(&out[..len], b"a\r\n");
        assert_eq!(backend.closed, 1);
    }

    /// Dishonest backend: every call yields another entry, never
    /// end-of-directory, unless `entries` caps how many precede it.
    struct AlwaysStreamingLs {
        entries: usize,
        calls: usize,
        closed: usize,
    }

    impl LsBackend for AlwaysStreamingLs {
        fn open_dir(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
            Ok(())
        }

        fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError> {
            self.calls += 1;
            if self.calls > self.entries {
                return Ok(None);
            }
            let mut entry = DirEntry {
                name: [0u8; MAX_ENTRY_NAME],
                name_len: 1,
                is_dir: false,
            };
            entry.name[0] = b'x';
            Ok(Some(entry))
        }

        fn close(&mut self) {
            self.closed += 1;
        }
    }

    #[test]
    fn run_ls_always_streaming_server_terminates_at_bound() {
        // Without LS_MAX_ENTRIES this never returns.
        let mut backend = AlwaysStreamingLs {
            entries: usize::MAX,
            calls: 0,
            closed: 0,
        };
        let mut emitted = 0usize;
        let mut emit = |chunk: &[u8]| {
            emitted += chunk.len();
        };
        assert_eq!(run_ls(&mut backend, b"/", &mut emit), Err(FileCmdError::Io));
        assert_eq!(backend.calls, LS_MAX_ENTRIES);
        // Each entry emits "x\r\n".
        assert_eq!(emitted, LS_MAX_ENTRIES * 3);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_ls_end_within_bound_still_succeeds() {
        // Entries up to one short of the bound, then end-of-directory:
        // the terminating call itself is inside the budget, so this is
        // a clean listing.
        let mut backend = AlwaysStreamingLs {
            entries: LS_MAX_ENTRIES - 1,
            calls: 0,
            closed: 0,
        };
        let mut emitted = 0usize;
        let mut emit = |chunk: &[u8]| {
            emitted += chunk.len();
        };
        assert_eq!(run_ls(&mut backend, b"/", &mut emit), Ok(()));
        assert_eq!(backend.calls, LS_MAX_ENTRIES);
        assert_eq!(emitted, (LS_MAX_ENTRIES - 1) * 3);
        assert_eq!(backend.closed, 1);
    }

    struct FakeCat {
        chunks: [&'static [u8]; 4],
        count: usize,
        pos: usize,
        closed: usize,
        fail_open: Option<FileCmdError>,
    }

    impl CatBackend for FakeCat {
        fn open_file(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
            if let Some(e) = self.fail_open {
                return Err(e);
            }
            Ok(())
        }

        fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError> {
            if self.pos >= self.count {
                return Ok(None);
            }
            let chunk = self.chunks[self.pos];
            self.pos += 1;
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            Ok(Some(n))
        }

        fn close(&mut self) {
            self.closed += 1;
        }
    }

    #[test]
    fn run_cat_streams_chunks_verbatim_and_closes() {
        let mut backend = FakeCat {
            chunks: [b"Hello, ", b"Veridian!\n", b"", b""],
            count: 2,
            pos: 0,
            closed: 0,
            fail_open: None,
        };
        let (out, len) = collected_len(|emit| {
            assert_eq!(run_cat(&mut backend, b"/f", emit), Ok(()));
        });
        assert_eq!(&out[..len], b"Hello, Veridian!\n");
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_cat_empty_file_emits_nothing() {
        let mut backend = FakeCat {
            chunks: [b"", b"", b"", b""],
            count: 0,
            pos: 0,
            closed: 0,
            fail_open: None,
        };
        let (_out, len) = collected_len(|emit| {
            assert_eq!(run_cat(&mut backend, b"/empty", emit), Ok(()));
        });
        assert_eq!(len, 0);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_cat_missing_file_reports_and_closes() {
        let mut backend = FakeCat {
            chunks: [b"", b"", b"", b""],
            count: 0,
            pos: 0,
            closed: 0,
            fail_open: Some(FileCmdError::NotFound),
        };
        let mut n = 0usize;
        let mut emit = |chunk: &[u8]| {
            n += chunk.len();
        };
        assert_eq!(
            run_cat(&mut backend, b"/nope", &mut emit),
            Err(FileCmdError::NotFound)
        );
        assert_eq!(n, 0);
        assert_eq!(backend.closed, 1);
    }

    /// Dishonest backend: every Read returns a full buffer, never EOF,
    /// unless `full_reads` caps how many full chunks precede EOF.
    struct AlwaysFullCat {
        full_reads: usize,
        reads: usize,
        closed: usize,
    }

    impl CatBackend for AlwaysFullCat {
        fn open_file(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
            Ok(())
        }

        fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError> {
            self.reads += 1;
            if self.reads > self.full_reads {
                return Ok(None);
            }
            for b in buf.iter_mut() {
                *b = b'x';
            }
            Ok(Some(buf.len()))
        }

        fn close(&mut self) {
            self.closed += 1;
        }
    }

    #[test]
    fn run_cat_always_full_server_terminates_at_bound() {
        // Wave43 residual: without CAT_MAX_READS this never returns.
        let mut backend = AlwaysFullCat {
            full_reads: usize::MAX,
            reads: 0,
            closed: 0,
        };
        let mut emitted = 0usize;
        let mut emit = |chunk: &[u8]| {
            emitted += chunk.len();
        };
        assert_eq!(
            run_cat(&mut backend, b"/f", &mut emit),
            Err(FileCmdError::Io)
        );
        assert_eq!(backend.reads, CAT_MAX_READS);
        assert_eq!(emitted, CAT_MAX_READS * CAT_CHUNK);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn run_cat_eof_within_bound_still_succeeds() {
        // Full chunks up to one short of the bound, then EOF: the EOF
        // read itself is inside the budget, so this is a clean cat.
        let mut backend = AlwaysFullCat {
            full_reads: CAT_MAX_READS - 1,
            reads: 0,
            closed: 0,
        };
        let mut emitted = 0usize;
        let mut emit = |chunk: &[u8]| {
            emitted += chunk.len();
        };
        assert_eq!(run_cat(&mut backend, b"/f", &mut emit), Ok(()));
        assert_eq!(backend.reads, CAT_MAX_READS);
        assert_eq!(emitted, (CAT_MAX_READS - 1) * CAT_CHUNK);
        assert_eq!(backend.closed, 1);
    }

    #[test]
    fn single_entry_shape() {
        let (out, len) = collected_len(|emit| {
            write_ls_entry(emit, b"x", false);
        });
        assert_eq!(&out[..len], b"x\r\n");
    }
}
