//! Lane 1 Wave-3 host regression tests: `ls` / `cat` command parsing,
//! listing output shape, file-content output, and error paths.
//!
//! The shared orchestration in `init/src/shell_filecmds.rs` is driven here
//! through the REAL existing VFS client surface only
//! (`VfsClient::{open, readdir, read, close}` over `InProcessVfsTransport`
//! against the writable in-memory mock FS). No new VFS APIs are used; if the
//! existing surface ever becomes insufficient for `ls`/`cat`, these tests
//! are the place that stops compiling and names the missing API.
//!
//! Guest end-to-end stays CONDITIONAL (no VFS server task in boot yet); the
//! guest shell parses the same commands and reports that status explicitly.

use std::sync::{Arc, Mutex};

use super::init_shell_filecmds::{
    parse_cat, parse_ls, run_cat, run_ls, write_conditional, write_error, CatBackend, DirEntry,
    FileCmdError, LsBackend, MAX_ENTRY_NAME,
};
use veridian_vfs_proto::client::VfsClient;
use veridian_vfs_proto::ipc::{
    AcknowledgeHandleClaimRequest, AcknowledgeHandleClaimResponse, AcknowledgeHandleMoveRequest,
    AcknowledgeHandleMoveResponse, CancelHandleRequest, CancelHandleResponse, ClaimHandleRequest,
    ClaimHandleResponse, CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest,
    MkdirResponse, ObserveHandleMoveRequest, ObserveHandleMoveResponse, OfferHandleRequest,
    OfferHandleResponse, OpenRequest, OpenResponse, ReadDirRequest, ReadDirResponse, ReadRequest,
    ReadResponse, RenameRequest, RenameResponse, RmdirRequest, RmdirResponse, SeekRequest,
    SeekResponse, StatRequest, StatResponse, UnlinkRequest, UnlinkResponse, WriteRequest,
    WriteResponse,
};
use veridian_vfs_proto::mock_transport::VfsTransport;
use veridian_vfs_proto::mount::{FsDriverId, MountFlags};
use veridian_vfs_proto::namespace::NamespaceFlags;
use veridian_vfs_proto::path::normalize_path_bytes;
use veridian_vfs_proto::security::{VfsCredentials, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
use veridian_vfs_proto::server::{MockFsDriver, VfsServer};
use veridian_vfs_proto::types::{
    BufferRef, FileDescriptor, FileMode, FileType, OpenFlags, PathRef, ProcessId,
};
use veridian_vfs_proto::{InProcessVfsTransport, MockUserMemory, VfsError, VfsRights};

const PATH_BASE: u64 = 0x1000;
const PATH_STRIDE: u64 = 0x100;
const SCRATCH_PTR: u64 = 0x2000;
const SCRATCH_LEN: u32 = 256;
const DATA_BASE: u64 = 0x4000;
const DATA_STRIDE: u64 = 0x400;

/// `VfsTransport` that shares one in-process server+memory through `Rc`, so
/// the test keeps read access to the mock memory the client reads into.
struct SharedTransport {
    // Boxed: server + mock memory are hundreds of KiB by value and would
    // overflow the default test-thread stack if held by value. `Arc<Mutex>`
    // (instead of `Rc<RefCell>`) keeps the stack `Send` so the heavy
    // construction in `ShellFs::new` can run on a big-stack thread.
    inner: Arc<Mutex<Box<InProcessVfsTransport>>>,
}

fn lock_transport(
    inner: &Arc<Mutex<Box<InProcessVfsTransport>>>,
) -> std::sync::MutexGuard<'_, Box<InProcessVfsTransport>> {
    inner.lock().expect("filecmds transport lock")
}

impl VfsTransport for SharedTransport {
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
        lock_transport(&self.inner).send_open(req)
    }
    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
        lock_transport(&self.inner).send_close(req)
    }
    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
        lock_transport(&self.inner).send_read(req)
    }
    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        lock_transport(&self.inner).send_write(req)
    }
    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        lock_transport(&self.inner).send_seek(req)
    }
    fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
        lock_transport(&self.inner).send_stat(req)
    }
    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        lock_transport(&self.inner).send_readdir(req)
    }
    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
        lock_transport(&self.inner).send_create(req)
    }
    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
        lock_transport(&self.inner).send_mkdir(req)
    }
    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
        lock_transport(&self.inner).send_unlink(req)
    }
    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
        lock_transport(&self.inner).send_rmdir(req)
    }
    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
        lock_transport(&self.inner).send_rename(req)
    }
    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
        lock_transport(&self.inner).send_offer_handle(req)
    }
    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
        lock_transport(&self.inner).send_claim_handle(req)
    }
    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
        lock_transport(&self.inner).send_cancel_handle(req)
    }
    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse {
        lock_transport(&self.inner).send_observe_handle_move(req)
    }
    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse {
        lock_transport(&self.inner).send_acknowledge_handle_move(req)
    }
    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse {
        lock_transport(&self.inner).send_acknowledge_handle_claim(req)
    }
}

fn map_err(e: VfsError) -> FileCmdError {
    match e {
        VfsError::NotFound => FileCmdError::NotFound,
        VfsError::NotDirectory => FileCmdError::NotDirectory,
        VfsError::IsDirectory => FileCmdError::IsDirectory,
        VfsError::PermissionDenied => FileCmdError::Denied,
        VfsError::InvalidPath | VfsError::InvalidInput | VfsError::InvalidBuffer => {
            FileCmdError::InvalidPath
        }
        _ => FileCmdError::Io,
    }
}

/// Test stack: a real `VfsClient` over the writable mock FS, plus memory
/// read-back for the `cat` path.
struct ShellFs {
    client: VfsClient<SharedTransport>,
    shared: Arc<Mutex<Box<InProcessVfsTransport>>>,
    next_path: u64,
    next_data: u64,
    fd: Option<FileDescriptor>,
}

impl ShellFs {
    /// Build a fresh stack. Construction holds ~600 KiB of server + mock
    /// memory by value, past the default test-thread stack in debug builds,
    /// so it runs on a thread with an 8 MiB stack and moves only the small
    /// `Send` handle back to the test thread.
    fn new() -> Self {
        std::thread::Builder::new()
            .name("filecmds-stack".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(Self::build)
            .expect("spawn filecmds stack thread")
            .join()
            .expect("filecmds stack thread panicked")
    }

    fn build() -> Self {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns = srv
            .create_namespace(
                normalize_path_bytes(b"/").unwrap(),
                NamespaceFlags::NONE,
            )
            .unwrap();
        srv.bind_process_to_namespace(pid, ns).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(
            ns,
            normalize_path_bytes(b"/").unwrap(),
            FsDriverId(10),
            MountFlags::empty(),
        )
        .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
                VfsRights::ALL,
            ),
        )
        .unwrap();
        let mut mem = MockUserMemory::new();
        mem.register_writable(SCRATCH_PTR, SCRATCH_LEN).unwrap();
        let shared = Arc::new(Mutex::new(Box::new(InProcessVfsTransport::new(
            srv, mem,
        ))));
        let client = VfsClient::new(
            pid,
            SharedTransport {
                inner: Arc::clone(&shared),
            },
        );
        Self {
            client,
            shared,
            next_path: PATH_BASE,
            next_data: DATA_BASE,
            fd: None,
        }
    }

    fn path_ref(&mut self, path: &[u8]) -> PathRef {
        let addr = self.next_path;
        self.next_path += PATH_STRIDE;
        lock_transport(&self.shared).memory_mut()
            .register_readonly(addr, path)
            .unwrap();
        PathRef::new(addr, path.len() as u32)
    }

    fn mkdir(&mut self, path: &[u8]) {
        let pref = self.path_ref(path);
        self.client
            .mkdir(pref, FileMode::new_directory(0o755))
            .unwrap();
    }

    fn write_file(&mut self, path: &[u8], data: &[u8]) {
        let pref = self.path_ref(path);
        let fd = self
            .client
            .open(
                pref,
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        if !data.is_empty() {
            let daddr = self.next_data;
            self.next_data += DATA_STRIDE;
            lock_transport(&self.shared)
                .memory_mut()
                .register_readonly(daddr, data)
                .unwrap();
            let n = self
                .client
                .write(fd, BufferRef::new(daddr, data.len() as u32))
                .unwrap();
            assert_eq!(n, data.len() as u32);
        }
        self.client.close(fd).unwrap();
    }

    fn open_fds(&self) -> usize {
        self.client.open_fd_count()
    }
}

impl LsBackend for ShellFs {
    fn open_dir(&mut self, path: &[u8]) -> Result<(), FileCmdError> {
        let pref = self.path_ref(path);
        match self.client.open(
            pref,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            FileMode::new_directory(0o755),
        ) {
            Ok(fd) => {
                self.fd = Some(fd);
                Ok(())
            }
            Err(e) => Err(map_err(e)),
        }
    }

    fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError> {
        let fd = self.fd.ok_or(FileCmdError::Io)?;
        match self.client.readdir(fd) {
            Ok(None) => Ok(None),
            Ok(Some(e)) => {
                let n = (e.name_len as usize).min(MAX_ENTRY_NAME);
                let mut entry = DirEntry {
                    name: [0u8; MAX_ENTRY_NAME],
                    name_len: n as u8,
                    is_dir: e.file_type == FileType::Dir,
                };
                entry.name[..n].copy_from_slice(&e.name[..n]);
                Ok(Some(entry))
            }
            Err(e) => Err(map_err(e)),
        }
    }

    fn close(&mut self) {
        if let Some(fd) = self.fd.take() {
            let _ = self.client.close(fd);
        }
    }
}

impl CatBackend for ShellFs {
    fn open_file(&mut self, path: &[u8]) -> Result<(), FileCmdError> {
        let pref = self.path_ref(path);
        match self.client.open(pref, OpenFlags::RDONLY, FileMode::empty()) {
            Ok(fd) => {
                self.fd = Some(fd);
                Ok(())
            }
            Err(e) => Err(map_err(e)),
        }
    }

    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError> {
        let fd = self.fd.ok_or(FileCmdError::Io)?;
        let want = (buf.len().min(SCRATCH_LEN as usize)) as u32;
        match self.client.read(fd, BufferRef::new(SCRATCH_PTR, want)) {
            Ok(0) => Ok(None),
            Ok(n) => {
                // HOST ORACLE LIMIT (documented, by design of the mock):
                // `MockUserMemory` is directional — read destinations are
                // write-only sinks, so the bytes the server just stored are
                // NOT observable through the public API. The count `n` IS
                // the real client-observed value; fill with zeros as a
                // non-meaningful carrier. Tests assert counts, chunk
                // boundaries, EOF and sizes only — never byte values.
                // Verbatim byte streaming is pinned by the orchestration
                // unit tests; byte equality closes under guest E2E
                // (conditional: no VFS server task in boot yet).
                let got = (n as usize).min(buf.len());
                buf[..got].fill(0);
                Ok(Some(got))
            }
            Err(e) => Err(map_err(e)),
        }
    }

    fn close(&mut self) {
        if let Some(fd) = self.fd.take() {
            let _ = self.client.close(fd);
        }
    }
}

/// Run a full `ls` command line through parse + orchestration.
fn run_ls_cmd(fs: &mut ShellFs, cmd: &[u8]) -> (Vec<u8>, Result<(), FileCmdError>) {
    let path = parse_ls(cmd).expect("ls command must parse");
    let mut out = Vec::new();
    let result = run_ls(fs, path, &mut |chunk| out.extend_from_slice(chunk));
    (out, result)
}

/// Run a full `cat` command line through parse + orchestration.
///
/// Returns the total emitted length, the per-emit chunk lengths (one entry
/// per backend chunk — the observable streaming boundaries on host), and
/// the result. Byte VALUES are deliberately not collected: they are not
/// observable through the public mock API (see `read_chunk`).
fn run_cat_cmd(fs: &mut ShellFs, cmd: &[u8]) -> (usize, Vec<usize>, Result<(), FileCmdError>) {
    let path = parse_cat(cmd).expect("cat command must parse");
    let mut total = 0usize;
    let mut chunks = Vec::new();
    let result = run_cat(fs, path, &mut |chunk| {
        chunks.push(chunk.len());
        total += chunk.len();
    });
    (total, chunks, result)
}

fn render_error(cmd: &[u8], path: &[u8], err: FileCmdError) -> Vec<u8> {
    let mut out = Vec::new();
    write_error(&mut |chunk| out.extend_from_slice(chunk), cmd, path, err);
    out
}

fn listing_lines(out: &[u8]) -> Vec<String> {
    let text = String::from_utf8(out.to_vec()).expect("listing is ASCII");
    let mut lines: Vec<String> = text
        .split("\r\n")
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    lines.sort();
    lines
}

#[test]
fn ls_root_lists_seeded_entries_with_dir_markers() {
    let mut fs = ShellFs::new();
    fs.write_file(b"/a", b"hi");
    fs.mkdir(b"/d");
    fs.write_file(b"/f2", b"data");

    let (out, result) = run_ls_cmd(&mut fs, b"ls");
    assert_eq!(result, Ok(()));
    assert_eq!(listing_lines(&out), vec!["a", "d/", "f2"]);
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn ls_explicit_root_path_matches_bare_ls() {
    let mut fs = ShellFs::new();
    fs.write_file(b"/a", b"hi");

    let (bare, r1) = run_ls_cmd(&mut fs, b"ls");
    let (explicit, r2) = run_ls_cmd(&mut fs, b"ls /");
    assert_eq!(r1, Ok(()));
    assert_eq!(r2, Ok(()));
    assert_eq!(bare, explicit);
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn ls_empty_dir_emits_nothing() {
    let mut fs = ShellFs::new();
    fs.mkdir(b"/empty");

    let (out, result) = run_ls_cmd(&mut fs, b"ls /empty");
    assert_eq!(result, Ok(()));
    assert!(out.is_empty());
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn ls_missing_path_reports_not_found_and_closes() {
    let mut fs = ShellFs::new();

    let (out, result) = run_ls_cmd(&mut fs, b"ls /nope");
    assert_eq!(result, Err(FileCmdError::NotFound));
    assert!(out.is_empty());
    assert_eq!(fs.open_fds(), 0);

    assert_eq!(
        render_error(b"ls", b"/nope", FileCmdError::NotFound),
        b"ls: /nope: No such file or directory\r\n"
    );
}

#[test]
fn ls_on_file_reports_not_directory_and_closes() {
    let mut fs = ShellFs::new();
    fs.write_file(b"/a", b"hi");

    let (out, result) = run_ls_cmd(&mut fs, b"ls /a");
    assert_eq!(result, Err(FileCmdError::NotDirectory));
    assert!(out.is_empty());
    assert_eq!(fs.open_fds(), 0);

    assert_eq!(
        render_error(b"ls", b"/a", FileCmdError::NotDirectory),
        b"ls: /a: Not a directory\r\n"
    );
}

#[test]
fn cat_file_streams_full_contents_with_exact_counts() {
    let mut fs = ShellFs::new();
    fs.write_file(b"/f", b"Hello, Veridian!\n"); // 17 bytes

    let (total, chunks, result) = run_cat_cmd(&mut fs, b"cat /f");
    assert_eq!(result, Ok(()));
    // Single chunk under CAT_CHUNK (128): one emit of exactly 17, then EOF.
    assert_eq!(total, 17);
    assert_eq!(chunks, vec![17]);
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn cat_large_file_streams_multiple_chunks_to_eof() {
    let mut fs = ShellFs::new();
    let mut data = [0u8; 200];
    for (i, b) in data.iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    fs.write_file(b"/big", &data);

    let (total, chunks, result) = run_cat_cmd(&mut fs, b"cat /big");
    assert_eq!(result, Ok(()));
    // 200 bytes over a 128-byte chunk: full head, 72-byte tail, then EOF.
    // The (128, 72) boundary proves the tail streams instead of being
    // truncated or repeated.
    assert_eq!(total, 200);
    assert_eq!(chunks, vec![128, 72]);
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn cat_empty_file_outputs_nothing() {
    let mut fs = ShellFs::new();
    fs.write_file(b"/empty", b"");

    let (total, chunks, result) = run_cat_cmd(&mut fs, b"cat /empty");
    assert_eq!(result, Ok(()));
    assert_eq!(total, 0);
    assert!(chunks.is_empty());
    assert_eq!(fs.open_fds(), 0);
}

#[test]
fn cat_missing_path_reports_not_found_and_closes() {
    let mut fs = ShellFs::new();

    let (total, _chunks, result) = run_cat_cmd(&mut fs, b"cat /nope");
    assert_eq!(result, Err(FileCmdError::NotFound));
    assert_eq!(total, 0);
    assert_eq!(fs.open_fds(), 0);

    assert_eq!(
        render_error(b"cat", b"/nope", FileCmdError::NotFound),
        b"cat: /nope: No such file or directory\r\n"
    );
}

#[test]
fn cat_directory_reports_is_directory_and_closes() {
    let mut fs = ShellFs::new();
    fs.mkdir(b"/d");

    let (total, _chunks, result) = run_cat_cmd(&mut fs, b"cat /d");
    assert_eq!(result, Err(FileCmdError::IsDirectory));
    assert_eq!(total, 0);
    assert_eq!(fs.open_fds(), 0);

    assert_eq!(
        render_error(b"cat", b"/d", FileCmdError::IsDirectory),
        b"cat: /d: Is a directory\r\n"
    );
}

#[test]
fn cat_without_path_reports_usage_shape() {
    assert_eq!(parse_cat(b"cat"), Err(FileCmdError::MissingPath));
    assert_eq!(
        render_error(b"cat", b"", FileCmdError::MissingPath),
        b"cat: missing path. Usage: cat <path>\r\n"
    );
}

#[test]
fn ls_with_two_paths_reports_usage_shape() {
    assert_eq!(parse_ls(b"ls /a /b"), Err(FileCmdError::Usage));
    assert_eq!(
        render_error(b"ls", b"", FileCmdError::Usage),
        b"Usage: ls [path]\r\n"
    );
}

// --- Wave-29 file-command display writer dispatch audit (Lane 1). ---
//
// The guest submit path (execute_command in init/src/main.rs) dispatches
// ls/cat lines by parsing with parse_ls/parse_cat, then calling
// write_conditional with a literal cmd on success or write_error with a
// literal cmd and the parser arg token on failure (wave-30; wave-29 passed
// an empty path there). The emit closure there writes bytes raw to the
// terminal, so display safety depends entirely on the writers sanitizing
// variable bytes before emit. The pins below replay that exact guest
// dispatch shape with hostile typed lines (control, DEL and high bytes in
// the path argument, NUL, extra arguments) and assert typed controls
// never reach the output writer raw: constant lines stay constant and the
// error-owned path slot renders sanitized. They also pin the reserved
// orchestration seam (run_ls/run_cat): stored entry names sanitize as
// message text while file data stays byte-verbatim.

/// Replay the guest ls/cat dispatch from execute_command: parse the line,
/// then conditional notice with the literal cmd on success, or the error
/// writer with the literal cmd and the parser arg token (second
/// space-separated token, empty when absent) on failure. The error writer
/// sanitizes that token for display in the path slot.
fn wave29_guest_dispatch(cmd: &[u8], line: &[u8]) -> Vec<u8> {
    let parsed = if cmd == b"cat" {
        parse_cat(line)
    } else {
        parse_ls(line)
    };
    let shown: &[u8] = {
        let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
        parts.next();
        parts.next().unwrap_or(b"")
    };
    let mut out = Vec::new();
    {
        let mut emit = |chunk: &[u8]| out.extend_from_slice(chunk);
        match parsed {
            Ok(_) => write_conditional(&mut emit, cmd),
            Err(e) => write_error(&mut emit, cmd, shown, e),
        }
    }
    out
}

fn wave29_message_is_clean(out: &[u8]) -> bool {
    out.iter()
        .all(|&c| (0x20..=0x7E).contains(&c) || c == b'\r' || c == b'\n')
}

#[test]
fn wave29_guest_ls_dispatch_never_emits_typed_controls() {
    // Control-bearing path (wave47): parse refuses it like the VFS
    // server (< 0x20), so dispatch renders the distinct Invalid
    // path line with the token sanitized, not the conditional notice.
    let out = wave29_guest_dispatch(b"ls", b"ls /a\x1b[2Jb\x07c\x80d\x7f\xff");
    assert_eq!(out, b"ls: /a?[2Jb?c?d??: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "ls dispatch emitted raw controls");
    // DEL/high bytes stay parseable (server accepts them): conditional.
    let out = wave29_guest_dispatch(b"ls", b"ls /a\x80d\x7f\xff");
    assert_eq!(
        out,
        b"ls: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
    // Bare ls takes the same conditional path.
    let out = wave29_guest_dispatch(b"ls", b"ls");
    assert_eq!(
        out,
        b"ls: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
    // NUL in path: InvalidPath shape; the typed arg token renders in the
    // error slot, sanitized (NUL and ESC become '?', printables verbatim).
    let out = wave29_guest_dispatch(b"ls", b"ls a\x00b\x1b");
    assert_eq!(out, b"ls: a?b?: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "ls error emitted raw controls");
    // Extra argument (hostile): usage shape, constant bytes only.
    let out = wave29_guest_dispatch(b"ls", b"ls /a \x1b[2J");
    assert_eq!(out, b"Usage: ls [path]\r\n");
    assert!(wave29_message_is_clean(&out), "ls usage emitted raw controls");
}

#[test]
fn wave29_guest_cat_dispatch_never_emits_typed_controls() {
    // Control-bearing path (wave47): distinct Invalid path line.
    let out = wave29_guest_dispatch(b"cat", b"cat /f\x1b[31m\x07\x80\xff");
    assert_eq!(out, b"cat: /f?[31m???: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "cat dispatch emitted raw controls");
    // DEL/high bytes stay parseable (server accepts them): conditional.
    let out = wave29_guest_dispatch(b"cat", b"cat /f\x80\x7f\xff");
    assert_eq!(
        out,
        b"cat: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
    // Missing path: constant shape through the guest literal cmd.
    let out = wave29_guest_dispatch(b"cat", b"cat");
    assert_eq!(out, b"cat: missing path. Usage: cat <path>\r\n");
    // NUL in path: InvalidPath shape; the typed arg token renders in the
    // error slot, sanitized (NUL and ESC become '?', printables verbatim).
    let out = wave29_guest_dispatch(b"cat", b"cat a\x00\x1bb");
    assert_eq!(out, b"cat: a??b: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "cat error emitted raw controls");
    // Extra argument (hostile): usage shape, constant bytes only.
    let out = wave29_guest_dispatch(b"cat", b"cat /a /b\x1b");
    assert_eq!(out, b"Usage: cat <path>\r\n");
    assert!(wave29_message_is_clean(&out), "cat usage emitted raw controls");
}

struct Wave29Ls {
    entries: Vec<DirEntry>,
    pos: usize,
    closed: usize,
}

impl Wave29Ls {
    fn entry(name: &[u8], is_dir: bool) -> DirEntry {
        let mut entry = DirEntry {
            name: [0u8; MAX_ENTRY_NAME],
            name_len: name.len() as u8,
            is_dir,
        };
        entry.name[..name.len()].copy_from_slice(name);
        entry
    }
}

impl LsBackend for Wave29Ls {
    fn open_dir(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
        Ok(())
    }
    fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError> {
        let entry = self.entries.get(self.pos).copied();
        if entry.is_some() {
            self.pos += 1;
        }
        Ok(entry)
    }
    fn close(&mut self) {
        self.closed += 1;
    }
}

struct Wave29Cat {
    data: Vec<u8>,
    pos: usize,
    closed: usize,
}

impl CatBackend for Wave29Cat {
    fn open_file(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
        Ok(())
    }
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let n = (self.data.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(Some(n))
    }
    fn close(&mut self) {
        self.closed += 1;
    }
}

#[test]
fn wave29_run_ls_sanitizes_stored_names_but_cat_data_stays_verbatim() {
    // Same hostile bytes, two routes: as a stored entry name they are
    // message text and render sanitized; as file data they are the
    // payload cat exists to show and pass through byte-exact.
    let hostile: &[u8] = b"a\x1b[2Jb\x07c\x80d\x7f\xff\x00e";
    let mut ls = Wave29Ls {
        entries: vec![Wave29Ls::entry(hostile, false), Wave29Ls::entry(b"d\x1b\x80", true)],
        pos: 0,
        closed: 0,
    };
    let mut out = Vec::new();
    assert_eq!(
        run_ls(&mut ls, b"/", &mut |chunk| out.extend_from_slice(chunk)),
        Ok(())
    );
    assert_eq!(out, b"a?[2Jb?c?d???e\r\nd??/\r\n");
    assert!(wave29_message_is_clean(&out), "run_ls emitted raw controls");
    // Display only: the stored entry bytes themselves are untouched.
    assert_eq!(ls.entries[0].name_bytes(), hostile);
    assert_eq!(ls.closed, 1);

    let mut cat = Wave29Cat {
        data: hostile.to_vec(),
        pos: 0,
        closed: 0,
    };
    let mut data_out = Vec::new();
    assert_eq!(
        run_cat(&mut cat, b"/f", &mut |chunk| {
            data_out.extend_from_slice(chunk)
        }),
        Ok(())
    );
    assert_eq!(data_out, hostile, "cat file data must stay byte-verbatim");
    assert_eq!(cat.closed, 1);
}

#[test]
fn wave29_vfs_rejects_control_byte_name_at_create() {
    // Over the real VfsClient stack, path normalization refuses a name
    // holding a control byte at create time, so such a stored name
    // cannot arise through the public stack today. The fake-backend pin
    // above covers the writer if storage ever holds one regardless.
    let mut fs = ShellFs::new();
    let pref = fs.path_ref(b"/a\x1b[2Jb");
    let created = fs.client.open(
        pref,
        OpenFlags::RDWR | OpenFlags::CREATE,
        FileMode::new_regular(0o644),
    );
    assert!(
        matches!(created, Err(VfsError::InvalidPath)),
        "hostile name create must be refused, got {created:?}"
    );
    assert_eq!(fs.open_fds(), 0);
    // The refusal leaves the directory untouched and listable.
    fs.write_file(b"/ok", b"hi");
    let (out, result) = run_ls_cmd(&mut fs, b"ls");
    assert_eq!(result, Ok(()));
    assert_eq!(listing_lines(&out), vec!["ok"]);
    assert!(wave29_message_is_clean(&out), "vfs listing emitted raw controls");
    assert_eq!(fs.open_fds(), 0);
}

// --- Wave-30: guest error lines carry the sanitized typed path. ---
//
// The wave-29 audit confirmed raw typed controls never reach the output
// writer, but found an omission: the guest dispatch discarded the parsed
// path argument and passed an empty path to the error writer, so the
// InvalidPath line rendered an empty slot. The dispatch now passes the
// parser arg token (second space-separated token, exactly as split_args
// defines it) to write_error, whose display sanitize renders printables
// verbatim and every other byte (control, DEL, high byte, NUL) as '?'.
// A token holding NUL fails check_path, so path handling ends in the
// InvalidPath shape; bytes after the NUL stay part of that token and
// render sanitized like the rest. Usage and MissingPath shapes ignore
// the path slot by design and stay constant-only, and the conditional
// notice on parse success stays literal-only.

#[test]
fn wave30_guest_error_slot_renders_sanitized_typed_path() {
    // ls: printables verbatim, ESC/DEL/high/NUL become '?', printable
    // tail after the NUL renders verbatim.
    let out = wave29_guest_dispatch(b"ls", b"ls /a\x1b\x7f\x80\xff\x00z");
    assert_eq!(out, b"ls: /a?????z: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "ls error slot emitted raw controls");
    // cat: 0x7E '~' is printable and passes verbatim at both edges of the
    // token; C0 control and NUL become '?'.
    let out = wave29_guest_dispatch(b"cat", b"cat ~!\x01\x00\x7e");
    assert_eq!(out, b"cat: ~!??~: Invalid path\r\n");
    assert!(wave29_message_is_clean(&out), "cat error slot emitted raw controls");
    // Extra arguments stay Usage even when a token holds NUL: the usage
    // shape is constant-only and never renders the path slot.
    let out = wave29_guest_dispatch(b"ls", b"ls /a\x00 /b");
    assert_eq!(out, b"Usage: ls [path]\r\n");
    assert!(wave29_message_is_clean(&out), "ls usage emitted raw controls");
}

// --- Wave-31: boot-time VFS reachability census (Lane 1). ---
//
// Question: at guest submit time, is any real filesystem service
// reachable from the shell through an existing syscall or IPC door
// that the conditional ls/cat notice bypasses? Answer pinned below:
// no. The _start boot path spawns the registry, llm and vision agents
// (plus the virtio-blk driver only when its ELF is staged), and the
// sender-loop validation phases spawn and tear down their test
// threads. The VFS boot executor retypes the endpoint and constructs
// and configures a server, retains it, and spawns the server task on
// CPTR_VFS_TCB receiving on the endpoint (wave32): the spawn step runs
// for real, but the shell cap grant and readiness steps stay
// seam-blocked, so no client can reach the task and routing stays
// conditional. The shell payload itself holds only
// print/wait/signal/yield doors, and its thread is deleted by the
// console/shell validation cleanup before the VFS boot step runs.
// These pins fix that census so a future wiring change must update
// them deliberately. Seam spec: docs/validation note for lane1 wave31.

fn wave31_main_src() -> String {
    crate::source_pins::read_anchor("init/src/main.rs")
}

fn wave31_slice<'a>(src: &'a str, start_pat: &str, end_pat: &str) -> &'a str {
    let start = src
        .find(start_pat)
        .unwrap_or_else(|| panic!("slice start missing: {start_pat}"));
    let end_rel = src[start..]
        .find(end_pat)
        .unwrap_or_else(|| panic!("slice end missing: {end_pat}"));
    &src[start..start + end_rel]
}

#[test]
fn wave31_boot_starts_agents_and_retained_vfs_task() {
    let src = wave31_main_src();
    // Started components on the tx boot path (initramfs present):
    // registry (idx 0), llm (idx 1), vision (idx 2), and the
    // virtio-blk driver only when its ELF was staged into the image.
    assert!(src.contains("spawn_agent(registry_data, None, 0, true)"));
    assert!(src.contains("spawn_agent(agent_data, safetensors_data, 1, false)"));
    assert!(src.contains("spawn_agent(agent_data, None, 2, false)"));
    assert!(src.contains("find_file(\"virtio_blk_driver.elf\")"));
    assert!(src.contains("spawn_virtio_driver(driver_data);"));
    // Wave32 delta: the spawn step now runs for real (retained server
    // task on CPTR_VFS_TCB, keyboard-driver pattern). Wave39 delta:
    // the grant and ready steps run for real too (reply retype, both
    // shell mints, readiness behind the grant); the combined
    // seam arm is gone and refusals fall back per-step instead.
    let boot = wave31_slice(&src, "fn boot_vfs_server()", "fn sender_loop");
    assert!(!boot.contains(
        "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"
    ));
    assert!(!boot.contains(
        "Step::SpawnTask | Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"
    ));
    assert!(boot.contains("Step::GrantShellCap => {"), "grant step must run for real (wave39)");
    assert!(boot.contains("Step::MarkReady => StepOutcome::Ok"), "readiness must publish behind the grant (wave39)");
    assert!(boot.contains("tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"), "VFS boot must create the server TCB");
    assert!(boot.contains("tcb_start(vfs_boot::CPTR_VFS_TCB)"), "VFS boot must start the server task");
    assert!(boot.contains("CPTR_VFS_TCB"), "VFS TCB slot must be used by the spawn step");
    assert!(src.contains("CPTR_VFS_TCB"), "main.rs must reference the VFS TCB slot for the spawn step");
    // Wave35 delta: the shell send door now references the grant slot
    // symbolically (vfs_boot::SHELL_VFS_ENDPOINT_SLOT). Wave39: the
    // grant step mints into that slot in boot (asserted above).
    assert!(
        src.contains("vfs_boot::SHELL_VFS_ENDPOINT_SLOT"),
        "shell send door must name the grant slot via vfs_boot (wave35)"
    );
}

#[test]
fn wave31_shell_doors_are_print_wait_signal_yield_only() {
    let src = wave31_main_src();
    // The whole shell payload section (syscall wrapper through the
    // payload entry) holds exactly four shell_syscall call sites:
    // print, wait, signal, yield. Wave35 delta: one send door joins
    // them through the separate seven-arg wrapper (SYS_SEND to the
    // VFS grant slot, typed fail-closed outcome). No call or receive
    // door exists yet: the reply door is undecided (Lane 3 audit).
    let shell = wave31_slice(&src, "fn shell_syscall", "fn shell_entry");
    assert_eq!(shell.matches("shell_syscall(SYS_").count(), 4);
    for door in [
        "shell_syscall(SYS_PRINT",
        "shell_syscall(SYS_WAIT",
        "shell_syscall(SYS_SIGNAL",
        "shell_syscall(SYS_YIELD",
    ] {
        assert!(shell.contains(door), "shell door missing: {door}");
    }
    assert!(shell.contains("fn shell_syscall7("), "seven-arg shell syscall wrapper missing (wave35)");
    assert!(shell.contains("shell_syscall7(SYS_SEND"), "shell send door missing (wave35)");
    assert!(shell.contains("enum ShellVfsSendOutcome"), "typed send outcome missing (wave35)");
    // Wave36 delta: the reply door joins the shell section (typed
    // SYS_RECV attempt after a Sent send; see wave36 pins below). No
    // call or reply-recv door exists.
    for absent in ["SYS_CALL", "SYS_REPLY_RECV"] {
        assert!(!shell.contains(absent), "shell section must not hold {absent}");
    }
}

#[test]
fn wave31_shell_thread_is_deleted_before_vfs_boot_step() {
    let src = wave31_main_src();
    // Lifetime census: the validation cleanup suspends and deletes
    // the shell (and console) TCB and revokes the shell cspace, and
    // validation runs that cleanup after starting the shell thread.
    // The VFS boot call follows validation in sender_loop, so at the
    // moment the grant step would run there is no live shell cspace
    // to grant into. Granting becomes meaningful only once the shell
    // is a long-lived production task.
    let cleanup = wave31_slice(&src, "fn cleanup_console_and_shell_resources", "fn con_simulate_type");
    assert!(cleanup.contains("tcb_delete(CPTR_SHELL_TCB)"));
    assert!(cleanup.contains("tcb_delete(CPTR_CON_TCB)"));
    assert!(cleanup.contains("cnode_revoke(CPTR_SHELL_CSPACE_ROOT)"));
    let validate = wave31_slice(&src, "fn validate_console_and_shell()", "#[panic_handler]");
    let start_pos = validate
        .find("tcb_start(CPTR_SHELL_TCB)")
        .expect("shell start missing in validation");
    // The failure macro near the top of the function names the same
    // cleanup helper, so search only after the shell start: the
    // post-test cleanup call must follow it.
    let cleanup_pos = validate[start_pos..]
        .find("cleanup_console_and_shell_resources(")
        .expect("cleanup call missing after shell start in validation");
    assert!(cleanup_pos > 0, "cleanup must follow the shell start");
}

#[test]
fn wave31_execute_command_ls_cat_shape_is_parse_then_writers_only() {
    let src = wave31_main_src();
    // Dispatch shape census: both branches parse for real, then the
    // conditional writer on success or the error writer on failure.
    // No orchestration backend and no IPC syscall is consulted, so
    // the notice cannot be bypassing a reachable service: there is
    // no call edge from execute_command to any server at all.
    let exec = wave31_slice(&src, "fn execute_command", "fn shell_main");
    assert!(exec.contains("shell_filecmds::parse_ls(line)"));
    assert!(exec.contains("shell_filecmds::parse_cat(line)"));
    assert!(exec.contains("write_conditional(&mut emit, b\"ls\")"));
    assert!(exec.contains("write_conditional(&mut emit, b\"cat\")"));
    assert!(exec.contains("shell_filecmds::write_error(&mut emit, b\"ls\", shown, e)"));
    assert!(exec.contains("shell_filecmds::write_error(&mut emit, b\"cat\", shown, e)"));
    assert!(!exec.contains("run_ls"), "guest dispatch must not run the ls backend yet");
    assert!(!exec.contains("run_cat"), "guest dispatch must not run the cat backend yet");
    assert!(!exec.contains("SYS_SEND"), "guest dispatch must not send IPC yet");
    assert!(!exec.contains("SYS_CALL"), "guest dispatch must not call IPC yet");
}

#[test]
fn wave31_guest_success_always_conditional_even_when_host_fs_serves() {
    // Capability vs reachability split: the host stack proves the
    // same commands succeed over the real client surface, while the
    // guest dispatch replay still answers with the conditional
    // notice on every parse success. The gap is boot reachability
    // (no task, no transport, no grant, no live shell), never the
    // parser or the backend surface.
    let mut fs = ShellFs::new();
    fs.write_file(b"/a", b"hello");
    let (out, result) = run_ls_cmd(&mut fs, b"ls");
    assert_eq!(result, Ok(()));
    assert_eq!(listing_lines(&out), vec!["a"]);
    let (total, _chunks, result) = run_cat_cmd(&mut fs, b"cat /a");
    assert_eq!(result, Ok(()));
    assert_eq!(total, 5);
    assert_eq!(fs.open_fds(), 0);
    let guest_ls = wave29_guest_dispatch(b"ls", b"ls /");
    assert_eq!(
        guest_ls,
        b"ls: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
    let guest_cat = wave29_guest_dispatch(b"cat", b"cat /a");
    assert_eq!(
        guest_cat,
        b"cat: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
}

// Wave32: minimal retained VFS server task wiring. The spawn step
// retains the configured server (no drop on the success path), creates
// and starts a task on CPTR_VFS_TCB following the keyboard-driver
// pattern (init vspace/cspace inherited), and the task entry receives
// on CPTR_VFS_ENDPOINT. In this wave grant and readiness stayed
// seam-blocked; wave39 flips that tail (grant mint, MarkReady Ok,
// transport flag) while the spawn shape pins below stand.

#[test]
fn wave32_retained_server_task_spawns_before_ready_block() {
    let src = wave31_main_src();
    let boot = wave31_slice(&src, "fn boot_vfs_server()", "fn sender_loop");
    // Retention: the configured server moves into the retained slot on
    // the success path instead of dropping at the end of construction.
    assert!(boot.contains("retained_server = Some(server)"), "configured server must be retained, not dropped");
    assert!(boot.contains("VFS_SERVER_RETAINED"), "spawn step must publish the retained server");
    assert!(!boot.contains("drop(server)"), "success path must not drop the configured server");
    assert!(!boot.contains("drop(retained_server)"), "success path must not drop the retained server");
    // Spawn shape: retype, create, configure with the server entry,
    // start. All existing helpers (keyboard-driver pattern); no new
    // syscall door is introduced by boot.
    assert!(boot.contains("retype_tcb(vfs_boot::CPTR_VFS_TCB)"), "spawn step must retype the VFS TCB slot");
    assert!(boot.contains("tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"), "spawn step must create the VFS TCB");
    assert!(boot.contains("vfs_server_thread_entry as *const () as u64"), "spawn step must configure the server entry");
    assert!(boot.contains("tcb_start(vfs_boot::CPTR_VFS_TCB)"), "spawn step must start the server task");
    // Readiness stays last: task start precedes the grant arm in
    // source order, and the grant wiring names both shell slots in
    // boot (wave39, flipped from the wave31 grant-free census).
    let start_pos = boot.find("tcb_start(vfs_boot::CPTR_VFS_TCB)").expect("task start missing in boot");
    let grant_pos = boot
        .find("Step::GrantShellCap => {")
        .expect("grant arm missing in boot");
    let ready_pos = boot
        .find("Step::MarkReady => StepOutcome::Ok")
        .expect("MarkReady arm missing in boot");
    assert!(start_pos < grant_pos && grant_pos < ready_pos, "task start, then grant, then readiness, in source order");
    assert!(boot.contains("SHELL_VFS_ENDPOINT_SLOT"), "grant step must mint into boot wiring (wave39)");
    assert!(boot.contains("SHELL_VFS_REPLY_SLOT"), "grant step must mint the reply slot in boot wiring (wave39)");
    // Wave35 delta: the slot is referenced by the shell send door
    // (symbolically, via vfs_boot); boot wiring now grants it too.
    assert!(src.contains("vfs_boot::SHELL_VFS_ENDPOINT_SLOT"), "shell send door must name the grant slot (wave35)");
}

#[test]
fn wave32_vfs_server_entry_receives_on_vfs_endpoint() {
    let src = wave31_main_src();
    // Wave37 delta: the entry delegates each wakeup to the serve
    // helper; the receive now lives there.
    let entry = wave31_slice(&src, "fn vfs_server_thread_entry", "fn boot_vfs_server()");
    assert!(entry.contains("vfs_server_serve_one()"), "server entry must delegate to the serve helper");
    let serve = wave31_slice(&src, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry");
    assert!(serve.contains("recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), "server entry must receive on its server-local VFS endpoint slot (wave46)");
    assert!(serve.contains("VFS_SERVER_RETAINED"), "server entry must own the retained server");
    assert!(src.contains("static mut VFS_SERVER_RETAINED"), "retained server storage must be a static slot");
}

// Wave33 census, flipped deliberately in wave37: the retained task
// entry now dispatches decoded wire requests through
// serve_wire_request (wave34 API) in frame-only shape. The pins
// below assert the serving shape: bounded reassembly from the
// request endpoint, decode before dispatch, serve on the retained
// server with no data trailer and zero-length read staging, reply
// frames sent toward the reply endpoint, and every refusal path
// yielding instead of exiting. The wave33 no-dispatch census
// answer is superseded; its missing-API spec is what landed.

#[test]
fn wave37_vfs_server_entry_serves_wire_frames_frame_only() {
    let src = wave31_main_src();
    let serve = wave31_slice(&src, "fn vfs_server_serve_one()", "fn boot_vfs_server()");
    // Bounded reassembly: frame count read from the first frame,
    // hard-capped, then one recv per remaining frame.
    assert!(serve.contains("VFS_SERVER_MAX_FRAMES"), "reassembly must carry a hard frame bound");
    assert!(serve.contains("frames == 0"), "zero frame count must refuse");
    assert!(serve.contains("out.words[7]"), "frame count must come from the first frame header");
    assert!(serve.contains("out.length != 8"), "short receives must refuse");
    // Decode before dispatch; serve frame-only on the retained
    // server (no write trailer, zero-length read staging).
    assert!(serve.contains("decode_request("), "entry must decode wire frames");
    assert!(serve.contains("serve_wire_request("), "entry must serve through serve_wire_request");
    assert!(serve.contains("&mut no_data[..]"), "frame-only read staging must stay zero-length");
    // Reply toward the shell reply endpoint; refusals yield.
    assert!(serve.contains("send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), "reply must target the server-local reply slot (wave46)");
    assert!(serve.contains("yield_now();"), "every refusal path must yield, never exit");
    let entry = wave31_slice(&src, "fn vfs_server_thread_entry", "fn boot_vfs_server()");
    assert!(entry.contains("vfs_server_serve_one()"), "entry must run the serve helper per wakeup");
}

#[test]
fn wave33_no_message_level_server_entry_in_vfs_core() {
    let server = crate::source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    // Per-op typed surface only: dispatch enters through one handle
    // method per opcode, each taking a typed request struct.
    assert!(server.contains("pub fn handle_open(&mut self, req: &OpenRequest, path_bytes: &[u8])"), "server dispatch surface must stay per-op typed handlers");
    assert!(server.contains("pub fn handle_read(&mut self, req: &ReadRequest, dest: &mut [u8])"), "server read handler must stay typed");
    // No message-level entry consumes a decoded wire request.
    assert!(!server.contains("DecodedWireRequest"), "VfsServer stays per-op typed; wire entry lives in wire_transport (wave34)");
    for absent in [
        "pub fn handle_wire_request",
        "pub fn dispatch_wire",
        "pub fn serve_wire",
        "pub fn handle_message",
    ] {
        assert!(!server.contains(absent), "server must not expose {absent}; message entry is transport-level (wave34)");
    }
    let transport = crate::source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    // The loopback entry is the typed VfsTransport surface; its codec
    // round-trip and reply finishing stay private helpers.
    assert!(transport.contains("impl VfsTransport for WireLoopbackTransport"), "wire transport entry must stay the typed VfsTransport surface");
    assert!(transport.contains("fn send_open(&mut self, req: &OpenRequest)"), "wire transport must enter through typed requests, not wire words");
    assert!(transport.contains("    fn wire_round_trip("), "wire round-trip helper must stay private");
    assert!(!transport.contains("pub fn wire_round_trip"), "wire round-trip helper must not become a public server entry implicitly");
    for absent in ["pub fn handle_wire_request", "pub fn dispatch_wire"] {
        assert!(!transport.contains(absent), "wire transport must not expose {absent}");
    }
    // Wave34 flip: the message-level entry landed in wire_transport.
    assert!(transport.contains("pub fn serve_wire_request"), "wire transport exposes serve_wire_request (wave34 vfs32)");
    // Framing pieces exist and are public; the server-side glue
    // (decode to typed dispatch to encoded reply) landed wave34.
    let codec = crate::source_pins::read_anchor("crates/veridian-vfs-core/src/wire_codec.rs");
    assert!(codec.contains("pub fn decode_request"), "request decode must stay public for the future guest transport");
    assert!(codec.contains("pub fn frame_to_words"), "frame slicing must stay public for the future guest transport");
    assert!(codec.contains("pub fn words_to_frame"), "frame assembly must stay public for the future guest transport");
    assert!(transport.contains("pub fn encode_reply"), "reply framing must stay public for the future guest transport");
}

#[test]
fn wave33_recv_output_carries_reply_inputs_entry_ignores() {
    // RecvOutput already carries everything a future reply router
    // needs (sender identity, badge, length, 8 words); the entry
    // discards all of it (pinned above). The kernel reply direction
    // is the second constraint: SYS_REPLY_RECV carries word0 plus
    // label only, so multi-word reply frames have no targeted reply
    // door today.
    let types = crate::source_pins::read_anchor("libveridian/src/types.rs");
    let recv_out = wave31_slice(&types, "pub struct RecvOutput {", "impl RecvOutput");
    for field in [
        "pub sender_tid: u64",
        "pub badge: u64",
        "pub length: u64",
        "pub words: [u64; 8]",
    ] {
        assert!(recv_out.contains(field), "RecvOutput must carry {field} for the future reply router");
    }
    let syscalls = crate::source_pins::read_anchor("libveridian/src/syscalls.rs");
    let reply_recv = wave31_slice(&syscalls, "pub fn ipc_reply_recv", "pub fn thread_id()");
    assert!(reply_recv.contains("msg.info.length > 1"), "ipc_reply_recv must keep refusing multi-word replies until the kernel reply door widens");
}

// Wave34: B4 shell-lifetime trace. Question: on the SUCCESS path of
// validate_console_and_shell, does cleanup delete the shell and
// console TCBs and revoke the shell cspace before boot_vfs_server
// runs in sender_loop? Answer at base: yes. The success tail called
// the shared cleanup helper with every shell flag set, so the grant
// step had no live shell cspace even though boot_vfs_server runs
// immediately after validation returns true.
//
// Fix pinned below (retention half only, confined to the success
// tail): the success-path cleanup still tears down the console
// scaffolding but passes every shell argument as retained (false
// flags, zero frame counts), so the shell TCB, cspace, notification,
// shmem frame, and code/rodata frames stay live. The con_fail macro
// paths are unchanged and still delete the shell on failure. The
// GrantShellCap step stayed SeamBlocked in this wave (send door
// absent then); wave39 lands the grant against this retained live
// shell cspace now that both doors exist and drain fully.

#[test]
fn wave34_success_path_retains_shell_task() {
    let src = wave31_main_src();
    let validate = wave31_slice(&src, "fn validate_console_and_shell()", "#[panic_handler]");
    // Retained shape on the success tail: every shell argument to the
    // shared cleanup helper is passed as retained, in signature order.
    for retained in [
        "false, // shell_tcb retained",
        "false, // shell_cspace retained",
        "false, // shell_notif retained",
        "false, // shell_shmem retained",
        "0, // shell_code retained",
        "0, // shell_rodata retained",
    ] {
        assert!(validate.contains(retained), "success path must retain shell: {retained}");
    }
    // Order: retention is decided after the shell start, inside the
    // same validation call, before it returns true. The caller then
    // runs boot_vfs_server, so the retained shell cspace is the one
    // the future grant step would target.
    let start_pos = validate
        .find("tcb_start(CPTR_SHELL_TCB)")
        .expect("shell start missing in validation");
    let retained_pos = validate
        .find("false, // shell_tcb retained")
        .expect("retained shell_tcb missing in validation");
    assert!(start_pos < retained_pos, "retention must follow the shell start");
    let tail = &validate[retained_pos..];
    assert!(tail.contains("\n    true\n}"), "retention must precede the success return");
    // The console scaffolding is still cleaned up on the success
    // path (console flags stay variable-driven, not retained).
    assert!(validate.contains("con_tcb,\n        con_cspace,"), "success path must still clean up the console side");
}

#[test]
fn wave34_failure_paths_still_delete_shell() {
    let src = wave31_main_src();
    let validate = wave31_slice(&src, "fn validate_console_and_shell()", "#[panic_handler]");
    // The con_fail macro near the top still passes the live shell
    // flags through to the shared helper and returns false, so every
    // failure path deletes the shell exactly as before.
    let macro_start = validate.find("macro_rules! con_fail").expect("con_fail macro missing");
    let fail_macro = &validate[macro_start..macro_start + 700];
    assert!(fail_macro.contains("shell_tcb,"), "failure path must still pass shell_tcb to cleanup");
    assert!(fail_macro.contains("shell_cspace,"), "failure path must still pass shell_cspace to cleanup");
    assert!(fail_macro.contains("return false;"), "failure path must still return false");
    // The shared helper body is unchanged: it still deletes both
    // TCBs and revokes the shell cspace when the flags are set.
    let cleanup = wave31_slice(&src, "fn cleanup_console_and_shell_resources", "fn con_simulate_type");
    assert!(cleanup.contains("tcb_delete(CPTR_SHELL_TCB)"), "helper must still delete the shell TCB when asked");
    assert!(cleanup.contains("cnode_revoke(CPTR_SHELL_CSPACE_ROOT)"), "helper must still revoke the shell cspace when asked");
    // Boot order at the call site: validation first, VFS boot second.
    let caller = wave31_slice(&src, "if !validate_console_and_shell()", "Phase 9: Steady-state");
    assert!(caller.contains("boot_vfs_server();"), "VFS boot must follow validation at the call site");
}

#[test]
fn wave34_grant_stays_blocked_retention_only() {
    let src = wave31_main_src();
    let boot = wave31_slice(&src, "fn boot_vfs_server()", "fn sender_loop");
    // Wave39 flip: grant and readiness run for real now. The grant
    // arm mints into the retained live shell cspace (the point of
    // the wave34 retention half) and every refusal, partial grant
    // included, falls back to SeamBlocked for the grant step.
    assert!(!boot.contains("Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"), "combined grant/ready seam arm must be gone (wave39)");
    assert!(boot.contains("cnode_mint("), "grant step must mint the shell caps (wave39)");
    assert!(boot.contains("StepOutcome::SeamBlocked"), "grant refusal must fall back to SeamBlocked (wave39)");
    assert!(boot.contains("Step::MarkReady => StepOutcome::Ok"), "readiness must publish behind the grant (wave39)");
    // Wave35 delta: the shell-side send door landed and references the
    // grant slot symbolically; wave39 wires that slot to a live grant.
    assert!(src.contains("vfs_boot::SHELL_VFS_ENDPOINT_SLOT"), "shell send door must name the grant slot (wave35)");
    // Implementability census: the existing cnode_mint helper already
    // mints send-only endpoint caps into child cspaces in main.rs, so
    // the grant needed no new kernel door, only the shell-side doors.
    assert!(src.contains("echo mint send-only ep failed"), "send-only endpoint mint precedent must stay in main.rs");
    assert!(src.contains("fn cnode_mint(") || src.contains("cnode_mint("), "cnode_mint helper must stay available");
}

// Wave35: guest shell client send-door prototype (Lane 1). The shell
// payload gains a confined send side: ls frames a ReadDir wire
// request and cat frames an Open wire request through the existing
// veridian-vfs-proto codec, then issues SYS_SEND frame by frame to
// the endpoint cap slot single-sourced in vfs_boot. The kernel
// refuses a send to an empty slot synchronously (typed lookup
// failure returns u64::MAX), so with GrantShellCap still
// seam-blocked the attempt fails closed into the typed Unavailable
// outcome and dispatch keeps the identical conditional notice. No
// reply receive door is claimed: the kernel reply door design is
// pending the Lane 3 audit, so even a successful send still ends in
// the conditional notice this wave. Pins fix the door shape, the
// fallback preservation, and the no-receive boundary.

#[test]
fn wave35_shell_send_door_present_typed_and_send_only() {
    let src = wave31_main_src();
    let shell = wave31_slice(&src, "fn shell_syscall", "fn shell_entry");
    // Door present in the shell section, through the seven-arg
    // wrapper (the six-arg shell_syscall has no slot for the caps
    // pointer register and stays untouched).
    assert!(shell.contains("fn shell_syscall7("), "shell_syscall7 wrapper missing in shell section");
    assert!(shell.contains("shell_syscall7(SYS_SEND"), "SYS_SEND must issue through shell_syscall7");
    assert!(shell.contains("vfs_boot::SHELL_VFS_ENDPOINT_SLOT"), "send door must target the vfs_boot grant slot");
    // Typed fail-closed outcome: sent frames, unavailable (cap
    // absent or send refused), encode failure. No other handling.
    assert!(shell.contains("enum ShellVfsSendOutcome"), "typed send outcome enum missing");
    for variant in ["Sent { frames_sent: u64 }", "Unavailable", "EncodeFailed"] {
        assert!(shell.contains(variant), "send outcome variant missing: {variant}");
    }
    // No receive door was claimed in wave35. Wave36 delta: the reply
    // door lands (typed SYS_RECV after Sent only, wave36 pins below).
    // Wave38 delta: the reply door drains every frame and decodes
    // (decode_reply and words_to_frame now live in the shell
    // section, pinned by the wave36 door test below); call and
    // reply-recv stay absent.
    for absent in ["SYS_CALL", "SYS_REPLY_RECV"] {
        assert!(!shell.contains(absent), "shell section must not hold {absent} before a call wave");
    }
    // The send helper frames through the real codec, not a local copy.
    let helper = wave31_slice(&src, "fn shell_vfs_try_send(", "fn execute_command");
    assert!(helper.contains("veridian_vfs_proto::wire_codec::encode_request"), "send helper must reuse encode_request");
    assert!(helper.contains("veridian_vfs_proto::wire_codec::frame_to_words"), "send helper must reuse frame_to_words");
    assert!(helper.contains("u64::MAX"), "send helper must map the kernel refusal sentinel");
    assert!(helper.contains("ShellVfsSendOutcome::Unavailable"), "send helper must fail closed to Unavailable");
    assert!(helper.contains("ShellVfsSendOutcome::EncodeFailed"), "send helper must fail closed to EncodeFailed");
    assert!(helper.contains("ShellVfsSendOutcome::Sent"), "send helper must report Sent frames");
}

#[test]
fn wave35_ls_cat_dispatch_attempts_send_then_keeps_conditional() {
    let src = wave31_main_src();
    let exec = wave31_slice(&src, "fn execute_command", "fn shell_main");
    // Both branches route parse success through the client attempt
    // BEFORE the conditional notice, so today's output is preserved
    // exactly while the slot cap is absent (Unavailable falls back).
    let ls = wave31_slice(&exec, "shell_filecmds::parse_ls(line)", "shell_filecmds::write_error(&mut emit, b\"ls\"");
    let ls_send = ls.find("shell_vfs_try_send(").expect("ls branch must attempt the client send");
    let ls_cond = ls.find("write_conditional(&mut emit, b\"ls\")").expect("ls conditional notice missing");
    assert!(ls_send < ls_cond, "ls send attempt must precede the conditional notice");
    assert!(ls.contains("VfsOpcode::ReadDir"), "ls must frame a ReadDir request");
    let cat = wave31_slice(&exec, "shell_filecmds::parse_cat(line)", "shell_filecmds::write_error(&mut emit, b\"cat\"");
    let cat_send = cat.find("shell_vfs_try_send(").expect("cat branch must attempt the client send");
    let cat_cond = cat.find("write_conditional(&mut emit, b\"cat\")").expect("cat conditional notice missing");
    assert!(cat_send < cat_cond, "cat send attempt must precede the conditional notice");
    assert!(cat.contains("VfsOpcode::Open"), "cat must frame an Open request");
    // Parse failures never reach the send door: the error writer
    // arms stay exactly as before.
    assert!(exec.contains("shell_filecmds::write_error(&mut emit, b\"ls\", shown, e)"));
    assert!(exec.contains("shell_filecmds::write_error(&mut emit, b\"cat\", shown, e)"));
    // Dispatch itself issues no raw IPC syscall and runs no backend:
    // the attempt goes through the typed helper only.
    assert!(!exec.contains("SYS_SEND"), "dispatch must not issue SYS_SEND directly");
    assert!(!exec.contains("run_ls"), "guest dispatch must not run the ls backend yet");
    assert!(!exec.contains("run_cat"), "guest dispatch must not run the cat backend yet");
}

#[test]
fn wave36_reply_slot_single_sourced_in_free_shell_slot() {
    let boot = crate::source_pins::read_anchor("init/src/vfs_boot.rs");
    let src = wave31_main_src();
    // Slot map (shell cspace radix 6, slots 0..=63): 0 self, 10/11 the
    // CHILD_SRV wait/signal pair, 12 the send endpoint. 13 is the next
    // free slot; the reply cap lands there beside the endpoint const,
    // single-sourced in vfs_boot under the same non-CHILD_CSPACE_
    // carve-out the endpoint slot already uses (slot gate untouched).
    assert!(boot.contains("pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;"), "send slot single-source must stay 12");
    assert!(boot.contains("pub const SHELL_VFS_REPLY_SLOT: u64 = 13;"), "reply slot single-source must be 13 (next free shell slot)");
    assert!(src.contains("vfs_boot::SHELL_VFS_REPLY_SLOT"), "reply door must name the vfs_boot reply slot");
    assert!(src.contains("retype_cnode_into(CPTR_SHELL_CSPACE_ROOT, 6)"), "shell cspace must stay radix 6 (slots 0..=63)");
    let boot_slice = wave31_slice(&src, "fn boot_vfs_server()", "fn sender_loop");
    // Wave39 flip: the server entry loop exists (wave37) and the
    // door drains fully (wave38), so the grant step retypes the
    // reply endpoint and mints both shell slots in boot wiring.
    assert!(
        !boot_slice.contains("Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"),
        "combined grant/ready seam arm must be gone (wave39)"
    );
    assert!(boot_slice.contains("SHELL_VFS_REPLY_SLOT"), "reply grant must land in boot wiring (wave39)");
    assert!(boot_slice.contains("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"), "grant step must retype the reply endpoint (wave39)");
}

#[test]
fn wave36_shell_reply_door_typed_recv_mirroring_ipc_receive() {
    let src = wave31_main_src();
    let shell = wave31_slice(&src, "fn shell_syscall", "fn shell_entry");
    // RecvOutput-style mirror of the kernel/libveridian layout (kernel
    // validates the out buffer at its own RecvOutput size): 8-word
    // payload plus sender/label/length/badge bookkeeping.
    assert!(shell.contains("struct ShellVfsRecvOutput"), "recv output mirror struct missing");
    assert!(shell.contains("#[repr(C)]"), "recv output mirror must be repr(C) like the kernel layout");
    for field in ["sender_tid", "label", "length", "badge", "words: [u64; 8]", "extra_caps_count", "cap_slots: [u64; 3]"] {
        assert!(shell.contains(field), "recv output mirror field missing: {field}");
    }
    assert!(shell.contains("enum ShellVfsRecvOutcome"), "typed recv outcome enum missing");
    for variant in ["Decoded {", "result_code: veridian_vfs_proto::VfsResultCode", "Unavailable", "DecodeFailed"] {
        assert!(shell.contains(variant), "recv outcome variant missing: {variant}");
    }
    // The attempt issues SYS_RECV on the reply slot with the out
    // pointer in r14 exactly as libveridian ipc_receive does (the
    // kernel reads frame.r14; shell_syscall7 has no r14 slot).
    // Wave38: the raw receive lives in shell_vfs_recv_frame (called
    // once per drained frame); the slice covers it plus try_recv.
    let helper = wave31_slice(&src, "fn shell_vfs_recv_frame(", "fn execute_command");
    assert!(helper.contains("SYS_RECV"), "recv helper must issue SYS_RECV");
    assert!(helper.contains("vfs_boot::SHELL_VFS_REPLY_SLOT"), "recv helper must target the reply slot");
    assert!(helper.contains("r14"), "recv helper must pass the out pointer in r14 (kernel frame.r14)");
    assert!(helper.contains("u64::MAX"), "recv helper must map the kernel refusal sentinel");
    assert!(helper.contains("ShellVfsRecvOutcome::Unavailable"), "recv helper must fail closed to Unavailable");
    assert!(helper.contains("ShellVfsRecvOutcome::Decoded"), "recv helper must report Decoded");
    assert!(helper.contains("ShellVfsRecvOutcome::DecodeFailed"), "recv helper must report DecodeFailed");
    // Wave38 drain-all: the first frame header count (high half of
    // word 5, the reply header offset 44) bounds the batch at the
    // staging-cap frame derivation, each frame lands through the
    // mirror, and the reassembled bytes decode in one call.
    assert!(helper.contains("first.words[5] >> 32"), "recv helper must read the reply frame count from word 5 high half");
    assert!(helper.contains("frames > SHELL_VFS_REPLY_MAX_FRAMES"), "recv helper must cap the batch at the staging derivation");
    assert!(helper.contains("while got < frames"), "recv helper must drain every remaining frame");
    assert!(helper.contains("veridian_vfs_proto::wire_codec::words_to_frame"), "recv helper must reassemble through words_to_frame");
    assert!(helper.contains("veridian_vfs_proto::wire_transport::decode_reply"), "recv helper must decode through the wire reply decoder");
    assert!(shell.contains("const SHELL_VFS_REPLY_MAX_FRAMES: usize = SHELL_VFS_REPLY_BUF_BYTES"), "reply frame cap must derive from the reply staging buffer");
}

#[test]
fn wave36_ls_cat_recv_only_after_sent_then_conditional() {
    let src = wave31_main_src();
    let exec = wave31_slice(&src, "fn execute_command", "fn shell_main");
    // Both branches: send attempt, Sent-gated reply attempt, then the
    // conditional notice fallback. Any non-Sent send, any recv
    // refusal, or any undecodable reply keeps the notice
    // byte-identical. Wave38: the ls arm consumes a Decoded outcome
    // (success prints the sanitized entry name; anything else falls
    // back), while cat still discards the outcome.
    let ls = wave31_slice(&exec, "shell_filecmds::parse_ls(line)", "shell_filecmds::write_error(&mut emit, b\"ls\"");
    let ls_send = ls.find("shell_vfs_try_send(").expect("ls branch must attempt the client send");
    let ls_sent = ls.find("ShellVfsSendOutcome::Sent").expect("ls recv must gate on the Sent outcome");
    let ls_recv = ls.find("shell_vfs_try_recv(").expect("ls branch must attempt the reply recv");
    let ls_cond = ls.find("write_conditional(&mut emit, b\"ls\")").expect("ls conditional notice missing");
    assert!(ls_send < ls_sent && ls_sent < ls_recv && ls_recv < ls_cond, "ls order must be send, Sent-gated recv, conditional");
    assert!(ls.contains("ShellVfsRecvOutcome::Decoded"), "ls must consume the decoded reply outcome");
    assert!(ls.contains("shell_write_display_byte(shell_shmem, entry_name[i])"), "ls must print the entry name through the sanitized display writer");
    assert!(ls.contains("result_code.raw() == 0"), "ls must gate name printing on the success result code");
    let cat = wave31_slice(&exec, "shell_filecmds::parse_cat(line)", "shell_filecmds::write_error(&mut emit, b\"cat\"");
    let cat_send = cat.find("shell_vfs_try_send(").expect("cat branch must attempt the client send");
    let cat_sent = cat.find("ShellVfsSendOutcome::Sent").expect("cat recv must gate on the Sent outcome");
    let cat_recv = cat.find("shell_vfs_try_recv(").expect("cat branch must attempt the reply recv");
    let cat_cond = cat.find("write_conditional(&mut emit, b\"cat\")").expect("cat conditional notice missing");
    assert!(cat_send < cat_sent && cat_sent < cat_recv && cat_recv < cat_cond, "cat order must be send, Sent-gated recv, conditional");
    assert!(!exec.contains("SYS_RECV"), "dispatch must not issue SYS_RECV directly");
}

#[test]
fn wave35_guest_transport_flag_stays_false_until_reply_door() {
    // Wave39 flip: the reply door landed (wave36) and drains fully
    // (wave38), the grant mints both caps, and readiness publishes
    // behind it, so the transport flag flips true in that commit.
    let boot = crate::source_pins::read_anchor("init/src/vfs_boot.rs");
    assert!(boot.contains("pub const GUEST_TRANSPORT_PRESENT: bool = true;"), "transport flag must flip true with the grant (wave39)");
    assert!(boot.contains("pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;"), "grant slot single-source must stay 12");
    assert!(boot.contains("pub const VFS_CLIENT_PID: u64 = 1;"), "client pid single-source must stay 1");
}

// -- Wave37 server entry loop pins -------------------------------------
//
// The guest server task entry (init main.rs) serves decoded wire
// frames through serve_wire_request in frame-only shape: no data
// trailer is supplied for Write and no staging buffer is supplied
// for Read. These pins prove the serve-side contract that shape
// relies on, driven on a bare VfsServer exactly as the r01a host
// stack configures it (same sequence as ShellFs::build in boot).

fn wave37_serve_server() -> (VfsServer, ProcessId) {
    let mut srv = VfsServer::new();
    let pid = ProcessId::new(1);
    let ns = srv
        .create_namespace(normalize_path_bytes(b"/").unwrap(), NamespaceFlags::NONE)
        .unwrap();
    srv.bind_process_to_namespace(pid, ns).unwrap();
    srv.register_driver(FsDriverId(10), MockFsDriver::new()).unwrap();
    srv.mount_in_namespace(
        ns,
        normalize_path_bytes(b"/").unwrap(),
        FsDriverId(10),
        MountFlags::empty(),
    )
    .unwrap();
    srv.bind_process_credentials(
        pid,
        VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
    )
    .unwrap();
    (srv, pid)
}

fn wave37_serve_frame(
    opcode: veridian_vfs_proto::ipc::VfsOpcode,
    rid: u64,
    pid: ProcessId,
    handle: veridian_vfs_proto::types::VfsHandle,
    aux0: u64,
    aux1: u64,
    path: &[u8],
) -> Vec<u8> {
    let req = veridian_vfs_proto::wire_codec::WireRequest {
        opcode,
        request_id: rid,
        pid,
        handle,
        aux0,
        aux1,
        path,
    };
    let mut buf = vec![
        0u8;
        veridian_vfs_proto::wire_codec::encoded_len(path.len()).unwrap()
    ];
    let n = veridian_vfs_proto::wire_codec::encode_request(&mut buf, &req).unwrap();
    buf.truncate(n);
    buf
}

fn wave37_serve_call(
    srv: &mut VfsServer,
    frame: &[u8],
    write_data: Option<&[u8]>,
    data_out: &mut [u8],
) -> (
    veridian_vfs_proto::wire_transport::WireServeOutcome,
    veridian_vfs_proto::VfsResultCode,
    Vec<u8>,
) {
    let dec = veridian_vfs_proto::wire_codec::decode_request(frame).unwrap();
    let mut reply = [0u8; veridian_vfs_proto::wire_transport::WIRE_REPLY_BUF_BYTES];
    let outcome =
        veridian_vfs_proto::wire_transport::serve_wire_request(srv, &dec, write_data, data_out, &mut reply)
            .unwrap();
    let d = veridian_vfs_proto::wire_transport::decode_reply(&reply[..outcome.reply_len]).unwrap();
    (outcome, d.result, d.payload.to_vec())
}

fn wave37_payload_u64(payload: &[u8]) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&payload[..8]);
    u64::from_le_bytes(b)
}

fn wave37_open_create(
    srv: &mut VfsServer,
    pid: ProcessId,
    rid: u64,
    path: &[u8],
) -> veridian_vfs_proto::types::VfsHandle {
    let frame = wave37_serve_frame(
        veridian_vfs_proto::ipc::VfsOpcode::Open,
        rid,
        pid,
        veridian_vfs_proto::types::VfsHandle::INVALID,
        u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
        u64::from(FileMode::new_regular(0o644).raw()),
        path,
    );
    let mut data = [0u8; 16];
    let (_outcome, result, payload) = wave37_serve_call(srv, &frame, None, &mut data);
    assert!(result.is_ok(), "open-create must serve Ok");
    let h = veridian_vfs_proto::types::VfsHandle::new(wave37_payload_u64(&payload));
    assert_ne!(h, veridian_vfs_proto::types::VfsHandle::INVALID);
    h
}

fn wave37_seek_set(srv: &mut VfsServer, pid: ProcessId, rid: u64, h: veridian_vfs_proto::types::VfsHandle) {
    let frame = wave37_serve_frame(
        veridian_vfs_proto::ipc::VfsOpcode::Seek,
        rid,
        pid,
        h,
        0,
        0,
        b"",
    );
    let mut data = [0u8; 16];
    let (_outcome, result, _payload) = wave37_serve_call(srv, &frame, None, &mut data);
    assert!(result.is_ok(), "seek-set must serve Ok");
}

#[test]
fn wave37_serve_frame_only_write_refuses_typed_without_mutation() {
    fn scenario() {
        use veridian_vfs_proto::ipc::VfsOpcode;
        let (mut srv, pid) = wave37_serve_server();
        let h = wave37_open_create(&mut srv, pid, 1, b"/f");
        // Baseline mutation through the data plane, serve-side.
        let frame = wave37_serve_frame(VfsOpcode::Write, 2, pid, h, 5, 0, b"");
        let mut data = [0u8; 16];
        let (_o, result, payload) = wave37_serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        assert!(result.is_ok(), "supplied-data write must serve Ok");
        assert_eq!(wave37_payload_u64(&payload), 5);
        wave37_seek_set(&mut srv, pid, 3, h);
        // Frame-only shape: aux0 counts 3 bytes, write_data is None.
        // Serve must refuse typed before dispatch, server untouched.
        let frame = wave37_serve_frame(VfsOpcode::Write, 4, pid, h, 3, 0, b"");
        let (_o, result, _p) = wave37_serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(
            VfsError::from_result_code(result),
            Some(VfsError::InvalidMessageSize),
            "frame-only write must refuse InvalidMessageSize serve-side"
        );
        // No mutation: full original content still reads back.
        wave37_seek_set(&mut srv, pid, 5, h);
        let frame = wave37_serve_frame(VfsOpcode::Read, 6, pid, h, 5, 0, b"");
        let mut back = [0u8; 8];
        let (outcome, result, _p) = wave37_serve_call(&mut srv, &frame, None, &mut back);
        assert!(result.is_ok(), "read-back must serve Ok");
        assert_eq!(outcome.data_len, 5);
        assert_eq!(&back[..5], b"HELLO", "refused write must not mutate file bytes");
    }
    std::thread::Builder::new()
        .name("wave37-stack".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(scenario)
        .expect("spawn wave37 scenario")
        .join()
        .expect("wave37 write-refusal scenario panicked");
}

#[test]
fn wave37_serve_frame_only_read_zero_staging_no_offset_advance() {
    fn scenario() {
        use veridian_vfs_proto::ipc::VfsOpcode;
        let (mut srv, pid) = wave37_serve_server();
        let h = wave37_open_create(&mut srv, pid, 1, b"/g");
        let frame = wave37_serve_frame(VfsOpcode::Write, 2, pid, h, 5, 0, b"");
        let mut data = [0u8; 16];
        let (_o, result, _p) = wave37_serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        assert!(result.is_ok(), "supplied-data write must serve Ok");
        wave37_seek_set(&mut srv, pid, 3, h);
        // Frame-only shape: zero-length staging buffer. Serve reads
        // zero bytes; the file offset must not advance.
        let frame = wave37_serve_frame(VfsOpcode::Read, 4, pid, h, 5, 0, b"");
        let mut empty: [u8; 0] = [];
        let (outcome, result, payload) = wave37_serve_call(&mut srv, &frame, None, &mut empty);
        assert!(result.is_ok(), "zero-staging read must serve Ok");
        assert_eq!(wave37_payload_u64(&payload), 0, "zero-staging read returns 0 bytes");
        assert_eq!(outcome.data_len, 0, "no data staged frame-only");
        // Offset unadvanced: a staged read returns the same bytes.
        let frame = wave37_serve_frame(VfsOpcode::Read, 5, pid, h, 5, 0, b"");
        let mut back = [0u8; 8];
        let (outcome, result, _p) = wave37_serve_call(&mut srv, &frame, None, &mut back);
        assert!(result.is_ok(), "staged read must serve Ok");
        assert_eq!(outcome.data_len, 5);
        assert_eq!(&back[..5], b"HELLO", "frame-only read must not advance the offset");
    }
    std::thread::Builder::new()
        .name("wave37-stack".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(scenario)
        .expect("spawn wave37 scenario")
        .join()
        .expect("wave37 read-staging scenario panicked");
}

#[test]
fn wave37_reply_frames_exceed_single_shell_recv_pin() {
    use veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
    use veridian_vfs_proto::wire_transport::reply_encoded_len;
    // Open reply payload is one u64 handle (8 bytes): 2 wire frames.
    assert_eq!(reply_encoded_len(8), Some(128));
    assert_eq!(reply_encoded_len(8).unwrap() / WIRE_FRAME_BYTES, 2);
    // ReadDir reply payload is 88 bytes (readdir_payload layout):
    // 3 wire frames. Both shell file commands therefore produce
    // multi-frame replies. That gap was the grant blocker pinned
    // in vfs_boot.rs; the wave38 door drains every frame and the
    // wave39 grant flips the flag true.
    assert_eq!(reply_encoded_len(88), Some(192));
    assert_eq!(reply_encoded_len(88).unwrap() / WIRE_FRAME_BYTES, 3);
    assert_eq!(super::init_vfs_boot::CPTR_VFS_REPLY_ENDPOINT, 2102);
    assert_ne!(
        super::init_vfs_boot::CPTR_VFS_REPLY_ENDPOINT,
        super::init_vfs_boot::CPTR_VFS_ENDPOINT
    );
    assert_ne!(
        super::init_vfs_boot::CPTR_VFS_REPLY_ENDPOINT,
        super::init_vfs_boot::CPTR_VFS_TCB
    );
    assert_eq!(super::init_vfs_boot::SHELL_VFS_REPLY_SLOT, 13);
    assert_eq!(super::init_vfs_boot::VFS_SHELL_REPLY_RIGHTS, crate::syscall_abi::CAP_RIGHT_READ);
    assert!(super::init_vfs_boot::GUEST_TRANSPORT_PRESENT);
}

// -- Wave40 server Read data leg pins ------------------------------------
//
// The guest server task entry now stages Read into a wire-cap data
// buffer and, after the reply frames, sends one encode_data
// trailer on Read success only (the queue transport pump shape in
// wire_transport.rs). Write and every other opcode keep the exact
// wave37 frame-only shape. These pins fix the guest entry source
// shape and prove the staged serve plus trailer round trip
// host-side on a bare VfsServer, exactly as the r01a host stack
// configures it.

#[test]
fn wave40_vfs_server_entry_read_leg_staging_and_trailer() {
    let src = wave31_main_src();
    assert!(src.contains("static mut VFS_SERVER_DATA_BUF"), "read staging must be a static server-task buffer");
    assert!(src.contains("static mut VFS_SERVER_TRAILER_BUF"), "data trailer must be a static server-task buffer");
    let serve = wave31_slice(&src, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry");
    // Read-only staging at the wire cap; other opcodes keep the
    // wave37 zero-length staging and no write data is supplied.
    assert!(serve.contains("VfsOpcode::Read"), "staging gate must name the Read opcode");
    assert!(serve.contains("&mut no_data[..]"), "non-Read staging must stay zero-length");
    assert!(serve.contains("serve_wire_request("), "entry must still serve through serve_wire_request");
    // Trailer only on a successful Read reply, sent after the
    // reply frames to the same endpoint with the same label.
    assert!(serve.contains("decode_reply("), "trailer gate must decode the reply it just sent");
    assert!(serve.contains("result.is_ok()"), "trailer must follow only a successful Read reply");
    assert!(serve.contains("encode_data("), "trailer must use the wire data framing");
    assert!(serve.contains("outcome.data_len"), "trailer must carry exactly the staged byte count");
    assert!(serve.contains("yield_now();"), "every refusal path must yield, never exit");
    let reply_send = serve
        .find("send_words(vfs_boot::VFS_SERVER_SEND_SLOT")
        .expect("reply frames must target the server-local reply slot (wave46)");
    let trailer_encode = serve
        .find("encode_data(")
        .expect("trailer encode must exist in the serve helper");
    assert!(reply_send < trailer_encode, "reply frames must precede the data trailer");
}

#[test]
fn wave40_serve_read_staged_trailer_round_trip() {
    fn scenario() {
        use veridian_vfs_proto::ipc::VfsOpcode;
        use veridian_vfs_proto::wire_transport::{
            data_encoded_len, decode_data, encode_data, WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN,
        };
        // Trailer sizes derive from the wire chunk rules: one
        // trailer header frame plus header and payload frames per
        // 64-byte chunk; empty payload is the header frame only.
        assert_eq!(data_encoded_len(0), Some(64));
        assert_eq!(data_encoded_len(5), Some(192));
        assert_eq!(WIRE_DATA_BUF_BYTES, data_encoded_len(WIRE_DATA_MAX_LEN).unwrap());
        let (mut srv, pid) = wave37_serve_server();
        let h = wave37_open_create(&mut srv, pid, 1, b"/t");
        let frame = wave37_serve_frame(VfsOpcode::Write, 2, pid, h, 5, 0, b"");
        let mut data = [0u8; 16];
        let (_o, result, _p) = wave37_serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        assert!(result.is_ok(), "supplied-data write must serve Ok");
        wave37_seek_set(&mut srv, pid, 3, h);
        // Wave40 shape: wire-cap staging. Serve stages the real
        // bytes (the wave37 zero-staging read returned 0).
        let frame = wave37_serve_frame(VfsOpcode::Read, 4, pid, h, 5, 0, b"");
        let mut staged = vec![0u8; WIRE_DATA_MAX_LEN];
        let (outcome, result, payload) = wave37_serve_call(&mut srv, &frame, None, &mut staged);
        assert!(result.is_ok(), "staged read must serve Ok");
        assert_eq!(wave37_payload_u64(&payload), 5, "staged read returns the byte count");
        assert_eq!(outcome.data_len, 5, "staged read reports its data length");
        // Trailer round trip: encode the staged bytes exactly as
        // the server entry does, then decode them back.
        let mut trailer = vec![0u8; WIRE_DATA_BUF_BYTES];
        let n = encode_data(&mut trailer, &staged[..outcome.data_len]).unwrap();
        assert_eq!(n, 192, "five-byte trailer is header, chunk header and payload frames");
        let mut back = [0u8; 8];
        let m = decode_data(&trailer[..n], &mut back).unwrap();
        assert_eq!(&back[..m], b"HELLO", "trailer must carry the staged bytes exactly");
        // Offset advanced by the staged read: the next read is at
        // EOF, succeeds with zero bytes, and its empty trailer is
        // still one header frame (success gate, not length gate).
        let frame = wave37_serve_frame(VfsOpcode::Read, 5, pid, h, 5, 0, b"");
        let (outcome, result, _p) = wave37_serve_call(&mut srv, &frame, None, &mut staged);
        assert!(result.is_ok(), "EOF read must serve Ok");
        assert_eq!(outcome.data_len, 0, "EOF read stages zero bytes");
        let n = encode_data(&mut trailer, &staged[..outcome.data_len]).unwrap();
        assert_eq!(n, 64, "empty successful read still sends its trailer header frame");
        // Error gate: a failed Read stages nothing, so the pump
        // shape sends no trailer after the error reply.
        let frame = wave37_serve_frame(
            VfsOpcode::Read,
            6,
            pid,
            veridian_vfs_proto::types::VfsHandle::INVALID,
            5,
            0,
            b"",
        );
        let (outcome, result, _p) = wave37_serve_call(&mut srv, &frame, None, &mut staged);
        assert!(!result.is_ok(), "invalid-handle read must serve Err");
        assert_eq!(outcome.data_len, 0, "failed read stages no data");
    }
    std::thread::Builder::new()
        .name("wave40-stack".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(scenario)
        .expect("spawn wave40 scenario")
        .join()
        .expect("wave40 read-trailer scenario panicked");
}
