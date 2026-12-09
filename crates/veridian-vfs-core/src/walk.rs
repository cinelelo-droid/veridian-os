//! Host-testable D1 storage walk shared by the virtio-blk driver and tests.
//!
//! The driver (`storage-d1`) enumerates the flat D1 root directory, opens
//! every listed entry, and verifies `stat.size` against the directory entry
//! size plus a live first-chunk read. [`d1_walk`] performs exactly that walk
//! over any [`VfsTransport`] through [`VfsClient`]; each failure maps to one
//! distinct [`WalkFail`] variant whose [`WalkFail::as_marker`] string is the
//! `[D1] FAIL reason=vfs-walk-*` marker the driver parks with. The mapping is
//! total (every failure path returns a variant, never a generic error) and
//! panic-free (bounds-checked copies only, no unwrap), so host tests exercise
//! the same mapping the guest driver runs.
//!
//! [`VfsTransport`]: crate::mock_transport::VfsTransport
//! [`VfsClient`]: crate::client::VfsClient

use crate::block_transport::D1_MAX_ENTRIES;
use crate::client::VfsClient;
use crate::ipc::VFS_DIRENT_NAME_MAX;
use crate::mock_transport::VfsTransport;
use crate::types::{BufferRef, FileMode, OpenFlags, PathRef};

/// Bytes read to prove the data path is live for each non-empty walked file.
pub const D1_WALK_CHUNK: usize = 128;

/// Maximum bytes of a fully formatted `[D1] FAIL reason=<marker>\n` line.
/// The longest marker below is 22 bytes; prefix (17) + marker + newline fit.
pub const WALK_FAIL_LINE_MAX: usize = 64;

/// One distinct walk failure. Each variant maps 1:1 to a `vfs-walk-*` marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkFail {
    /// Opening the root directory failed.
    OpenRoot,
    /// A `readdir` step failed.
    Readdir,
    /// A directory entry carried an empty or over-long name.
    BadName,
    /// Opening a listed entry failed.
    Open,
    /// `stat` on an opened entry failed.
    Stat,
    /// `stat.size` disagreed with the directory entry size.
    SizeMismatch,
    /// The first-chunk data read failed.
    Read,
    /// The first-chunk read returned fewer bytes than `min(size, chunk)`.
    ShortRead,
    /// Closing a walked file failed.
    Close,
    /// The bounded walk exhausted its iterations without reaching EOF.
    NoEof,
    /// Closing the root directory failed.
    CloseRoot,
}

impl WalkFail {
    /// The exact `vfs-walk-*` marker the driver parks with for this failure.
    /// These strings are the lane's existing walk marker vocabulary; no new
    /// `FAIL` reason strings are introduced.
    pub const fn as_marker(self) -> &'static str {
        match self {
            WalkFail::OpenRoot => "vfs-walk-open-root",
            WalkFail::Readdir => "vfs-walk-readdir",
            WalkFail::BadName => "vfs-walk-bad-name",
            WalkFail::Open => "vfs-walk-open",
            WalkFail::Stat => "vfs-walk-stat",
            WalkFail::SizeMismatch => "vfs-walk-size-mismatch",
            WalkFail::Read => "vfs-walk-read",
            WalkFail::ShortRead => "vfs-walk-short-read",
            WalkFail::Close => "vfs-walk-close",
            WalkFail::NoEof => "vfs-walk-no-eof",
            WalkFail::CloseRoot => "vfs-walk-close-root",
        }
    }
}

/// Format the full parked line `[D1] FAIL reason=<marker>\n` into `out`,
/// returning the number of bytes written (always fits: see
/// [`WALK_FAIL_LINE_MAX`]). The output is pure ASCII by construction.
pub fn walk_fail_line(fail: WalkFail, out: &mut [u8; WALK_FAIL_LINE_MAX]) -> usize {
    let mut pos = 0usize;
    for &byte in b"[D1] FAIL reason=" {
        if pos < out.len() {
            out[pos] = byte;
            pos += 1;
        }
    }
    for &byte in fail.as_marker().as_bytes() {
        if pos < out.len() {
            out[pos] = byte;
            pos += 1;
        }
    }
    if pos < out.len() {
        out[pos] = b'\n';
        pos += 1;
    }
    pos
}

/// Walk every entry of the flat D1 root directory.
///
/// For each entry the walk opens the listed name, checks
/// `stat.size == dirent.size`, and — for non-empty files only — reads
/// `min(size, [`D1_WALK_CHUNK`])` bytes to prove the data path is live.
/// Empty files are stat-checked without issuing any read. Returns the number
/// of walked entries, or the single distinct [`WalkFail`] for the first fault
/// encountered. Read-only by design: the walk issues no write-path operation.
pub fn d1_walk<T: VfsTransport>(
    client: &mut VfsClient<T>,
    chunk: &mut [u8; D1_WALK_CHUNK],
) -> Result<u64, WalkFail> {
    let root = b"/";
    let root_fd = client
        .open(
            PathRef::new(root.as_ptr() as u64, root.len() as u32),
            OpenFlags::READ | OpenFlags::DIRECTORY,
            FileMode::empty(),
        )
        .map_err(|_| WalkFail::OpenRoot)?;

    let mut entries = 0u64;
    let mut at_eof = false;
    let mut step = 0usize;
    // Bounded by entry capacity + 1 so a transport that never reports EOF
    // terminates with `NoEof` instead of spinning.
    while step < D1_MAX_ENTRIES + 1 {
        step += 1;
        let entry = client.readdir(root_fd).map_err(|_| WalkFail::Readdir)?;
        let Some(entry) = entry else {
            at_eof = true;
            break;
        };
        let name_len = entry.name_len as usize;
        if name_len == 0 || name_len > VFS_DIRENT_NAME_MAX {
            return Err(WalkFail::BadName);
        }
        let mut name = [0u8; VFS_DIRENT_NAME_MAX];
        name[..name_len].copy_from_slice(&entry.name[..name_len]);
        let fd = client
            .open(
                PathRef::new(name.as_ptr() as u64, name_len as u32),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .map_err(|_| WalkFail::Open)?;
        let stat = client.stat(fd).map_err(|_| WalkFail::Stat)?;
        if stat.size != entry.size {
            return Err(WalkFail::SizeMismatch);
        }
        if stat.size > 0 {
            let expect = core::cmp::min(stat.size, D1_WALK_CHUNK as u64) as usize;
            let got = client
                .read(fd, BufferRef::new(chunk.as_mut_ptr() as u64, expect as u32))
                .map_err(|_| WalkFail::Read)? as usize;
            if got != expect {
                return Err(WalkFail::ShortRead);
            }
        }
        client.close(fd).map_err(|_| WalkFail::Close)?;
        entries += 1;
    }
    if !at_eof {
        return Err(WalkFail::NoEof);
    }
    client.close(root_fd).map_err(|_| WalkFail::CloseRoot)?;
    Ok(entries)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::block_transport::{BlockVfsTransport, D1_SECTOR_SIZE};
    use crate::error::{VfsError, VfsResult};
    use crate::ipc::{
        CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest, MkdirResponse,
        ReadDirRequest, ReadDirResponse, ReadRequest, ReadResponse, RenameRequest, RenameResponse,
        RmdirRequest, RmdirResponse, SeekRequest, SeekResponse, StatRequest, StatResponse,
        UnlinkRequest, UnlinkResponse, VfsDirEntry,
    };
    use crate::types::{FileMode, FileType, OpenFlags, ProcessId};
    use std::vec::Vec;

    const PID: ProcessId = ProcessId::new(7);
    const D1_MAGIC: &[u8; 8] = b"VRD1FS\0\0";
    const D1_ENTRY_SIZE: usize = 80;
    const D1_ENTRIES_OFFSET: usize = 16;

    fn image(files: &[(&[u8], u64, &[u8])]) -> Vec<[u8; D1_SECTOR_SIZE]> {
        let max_sector = files
            .iter()
            .map(|(_, lba, data)| *lba as usize + data.len().div_ceil(D1_SECTOR_SIZE))
            .max()
            .unwrap_or(0);
        let mut sectors = std::vec![[0u8; D1_SECTOR_SIZE]; core::cmp::max(1, max_sector)];
        sectors[0][0..8].copy_from_slice(D1_MAGIC);
        sectors[0][8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
        for (index, (name, lba, data)) in files.iter().enumerate() {
            let base = D1_ENTRIES_OFFSET + index * D1_ENTRY_SIZE;
            sectors[0][base..base + name.len()].copy_from_slice(name);
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80].copy_from_slice(&(data.len() as u64).to_le_bytes());
            for (offset, byte) in data.iter().copied().enumerate() {
                sectors[*lba as usize + offset / D1_SECTOR_SIZE][offset % D1_SECTOR_SIZE] = byte;
            }
        }
        sectors
    }

    /// Mid-walk transport fault to inject on top of a healthy D1 image.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Fault {
        None,
        /// First successful file read returns one byte fewer than asked.
        ShortRead,
        /// File `stat.size` is reported one byte larger than the dirent size.
        StatBump,
        /// `readdir` replays the first entry forever instead of reaching EOF.
        NoEof,
        /// First dirent reports `name_len` past the name buffer.
        BadNameOversized,
        /// First dirent reports an empty name while `has_entry` is set.
        BadNameEmpty,
    }

    /// [`VfsTransport`] decorator that delegates to the real D1 transport and
    /// injects exactly one mid-walk fault while counting every operation, so
    /// tests can prove the walk parks at the intended step and never touches
    /// a write path.
    struct Faults<T: VfsTransport> {
        inner: T,
        fault: Fault,
        fired: bool,
        first_entry: Option<VfsDirEntry>,
        opens: u32,
        readdirs: u32,
        stats: u32,
        reads: u32,
        closes: u32,
        write_path_ops: u32,
    }

    impl<T: VfsTransport> Faults<T> {
        fn new(inner: T, fault: Fault) -> Self {
            Self {
                inner,
                fault,
                fired: false,
                first_entry: None,
                opens: 0,
                readdirs: 0,
                stats: 0,
                reads: 0,
                closes: 0,
                write_path_ops: 0,
            }
        }

        fn note_write_path(&mut self) {
            self.write_path_ops += 1;
        }
    }

    impl<T: VfsTransport> VfsTransport for Faults<T> {
        fn send_open(&mut self, req: &crate::ipc::OpenRequest) -> crate::ipc::OpenResponse {
            self.opens += 1;
            self.inner.send_open(req)
        }
        fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
            self.closes += 1;
            self.inner.send_close(req)
        }
        fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
            self.reads += 1;
            let mut rsp = self.inner.send_read(req);
            if self.fault == Fault::ShortRead
                && !self.fired
                && rsp.header.result.is_ok()
                && rsp.bytes > 0
            {
                rsp.bytes -= 1;
                self.fired = true;
            }
            rsp
        }
        fn send_write(&mut self, req: &crate::ipc::WriteRequest) -> crate::ipc::WriteResponse {
            self.note_write_path();
            self.inner.send_write(req)
        }
        fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
            self.inner.send_seek(req)
        }
        fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
            self.stats += 1;
            let mut rsp = self.inner.send_stat(req);
            if self.fault == Fault::StatBump
                && !self.fired
                && rsp.header.result.is_ok()
                && rsp.stat.file_type == FileType::File
            {
                rsp.stat.size += 1;
                self.fired = true;
            }
            rsp
        }
        fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
            self.readdirs += 1;
            let mut rsp = self.inner.send_readdir(req);
            if !rsp.header.result.is_ok() {
                return rsp;
            }
            match self.fault {
                Fault::NoEof => {
                    if rsp.has_entry != 0 {
                        if self.first_entry.is_none() {
                            self.first_entry = Some(rsp.entry);
                            self.fired = true;
                        }
                    } else if let Some(first) = self.first_entry {
                        rsp.entry = first;
                        rsp.has_entry = 1;
                        rsp.end_of_dir = 0;
                    }
                }
                Fault::BadNameOversized => {
                    if rsp.has_entry != 0 && !self.fired {
                        rsp.entry.name_len = (VFS_DIRENT_NAME_MAX + 1) as u16;
                        self.fired = true;
                    }
                }
                Fault::BadNameEmpty => {
                    if rsp.has_entry != 0 && !self.fired {
                        rsp.entry.name_len = 0;
                        self.fired = true;
                    }
                }
                Fault::None | Fault::ShortRead | Fault::StatBump => {}
            }
            rsp
        }
        fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
            self.note_write_path();
            self.inner.send_create(req)
        }
        fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
            self.note_write_path();
            self.inner.send_mkdir(req)
        }
        fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
            self.note_write_path();
            self.inner.send_unlink(req)
        }
        fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
            self.note_write_path();
            self.inner.send_rmdir(req)
        }
        fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
            self.note_write_path();
            self.inner.send_rename(req)
        }
        fn send_offer_handle(
            &mut self,
            req: &crate::ipc::OfferHandleRequest,
        ) -> crate::ipc::OfferHandleResponse {
            self.inner.send_offer_handle(req)
        }
        fn send_claim_handle(
            &mut self,
            req: &crate::ipc::ClaimHandleRequest,
        ) -> crate::ipc::ClaimHandleResponse {
            self.inner.send_claim_handle(req)
        }
        fn send_cancel_handle(
            &mut self,
            req: &crate::ipc::CancelHandleRequest,
        ) -> crate::ipc::CancelHandleResponse {
            self.inner.send_cancel_handle(req)
        }
        fn send_observe_handle_move(
            &mut self,
            req: &crate::ipc::ObserveHandleMoveRequest,
        ) -> crate::ipc::ObserveHandleMoveResponse {
            self.inner.send_observe_handle_move(req)
        }
        fn send_acknowledge_handle_move(
            &mut self,
            req: &crate::ipc::AcknowledgeHandleMoveRequest,
        ) -> crate::ipc::AcknowledgeHandleMoveResponse {
            self.inner.send_acknowledge_handle_move(req)
        }
        fn send_acknowledge_handle_claim(
            &mut self,
            req: &crate::ipc::AcknowledgeHandleClaimRequest,
        ) -> crate::ipc::AcknowledgeHandleClaimResponse {
            self.inner.send_acknowledge_handle_claim(req)
        }
    }

    fn walk_client(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
        fault: Fault,
    ) -> VfsClient<
        Faults<BlockVfsTransport<impl FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>>>,
    > {
        let transport = BlockVfsTransport::new(move |lba, output| {
            let source = sectors.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        })
        .unwrap();
        VfsClient::new(PID, Faults::new(transport, fault))
    }

    /// Read a whole file back through a fresh client over the same sectors.
    fn fresh_read_all(sectors: Vec<[u8; D1_SECTOR_SIZE]>, name: &[u8]) -> Vec<u8> {
        let transport = BlockVfsTransport::new(move |lba, output| {
            let source = sectors.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        })
        .unwrap();
        let mut client = VfsClient::new(PID, transport);
        let fd = client
            .open(
                PathRef::new(name.as_ptr() as u64, name.len() as u32),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .unwrap();
        let stat = client.stat(fd).unwrap();
        let mut out = std::vec![0u8; stat.size as usize];
        let mut got = 0usize;
        while got < out.len() {
            let mut piece = [0u8; 64];
            let want = core::cmp::min(out.len() - got, piece.len());
            let n = client
                .read(fd, BufferRef::new(piece.as_mut_ptr() as u64, want as u32))
                .unwrap() as usize;
            if n == 0 {
                break;
            }
            out[got..got + n].copy_from_slice(&piece[..n]);
            got += n;
        }
        client.close(fd).unwrap();
        out.truncate(got);
        out
    }

    fn walk_with(
        sectors: Vec<[u8; D1_SECTOR_SIZE]>,
        fault: Fault,
    ) -> (
        Result<u64, WalkFail>,
        VfsClient<
            Faults<BlockVfsTransport<impl FnMut(u64, &mut [u8; D1_SECTOR_SIZE]) -> VfsResult<()>>>,
        >,
    ) {
        let mut client = walk_client(sectors, fault);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        (result, client)
    }

    #[test]
    fn all_markers_are_distinct_existing_walk_reasons() {
        let cases = [
            (WalkFail::OpenRoot, "vfs-walk-open-root"),
            (WalkFail::Readdir, "vfs-walk-readdir"),
            (WalkFail::BadName, "vfs-walk-bad-name"),
            (WalkFail::Open, "vfs-walk-open"),
            (WalkFail::Stat, "vfs-walk-stat"),
            (WalkFail::SizeMismatch, "vfs-walk-size-mismatch"),
            (WalkFail::Read, "vfs-walk-read"),
            (WalkFail::ShortRead, "vfs-walk-short-read"),
            (WalkFail::Close, "vfs-walk-close"),
            (WalkFail::NoEof, "vfs-walk-no-eof"),
            (WalkFail::CloseRoot, "vfs-walk-close-root"),
        ];
        for (index, (_, marker)) in cases.iter().enumerate() {
            for (_, other) in cases.iter().skip(index + 1) {
                assert_ne!(marker, other, "walk markers must be distinct");
            }
        }
        for (fail, marker) in cases {
            assert_eq!(fail.as_marker(), marker);
        }
    }

    #[test]
    fn fail_lines_carry_the_exact_parked_marker() {
        let cases = [
            (WalkFail::OpenRoot, "[D1] FAIL reason=vfs-walk-open-root\n"),
            (
                WalkFail::SizeMismatch,
                "[D1] FAIL reason=vfs-walk-size-mismatch\n",
            ),
            (
                WalkFail::ShortRead,
                "[D1] FAIL reason=vfs-walk-short-read\n",
            ),
            (WalkFail::NoEof, "[D1] FAIL reason=vfs-walk-no-eof\n"),
            (WalkFail::BadName, "[D1] FAIL reason=vfs-walk-bad-name\n"),
        ];
        for (fail, expected) in cases {
            let mut line = [0u8; WALK_FAIL_LINE_MAX];
            let len = walk_fail_line(fail, &mut line);
            assert_eq!(&line[..len], expected.as_bytes());
        }
    }

    fn assert_read_only(faults: &Faults<impl VfsTransport>) {
        assert_eq!(
            faults.write_path_ops, 0,
            "walk must never exercise a write path"
        );
    }

    #[test]
    fn short_first_chunk_read_parks_with_short_read_marker() {
        let sectors = image(&[(b"f", 1, b"D1 filesystem")]);
        let mut client = walk_client(sectors.clone(), Fault::ShortRead);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        assert_eq!(result, Err(WalkFail::ShortRead));
        assert_eq!(result.unwrap_err().as_marker(), "vfs-walk-short-read");
        let faults = client.transport_mut();
        assert!(faults.fired, "fault must have been injected");
        assert_read_only(faults);
        // Parked after open + stat + first read, before any close.
        assert_eq!((faults.opens, faults.readdirs, faults.stats), (2, 1, 1));
        assert_eq!((faults.reads, faults.closes), (1, 0));
        // The refused walk changed nothing: file contents stay intact.
        assert_eq!(fresh_read_all(sectors, b"f"), b"D1 filesystem");
    }

    #[test]
    fn stat_vs_dirent_size_mismatch_parks_with_size_mismatch_marker() {
        let sectors = image(&[(b"f", 1, b"D1 filesystem")]);
        let mut client = walk_client(sectors.clone(), Fault::StatBump);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        assert_eq!(result, Err(WalkFail::SizeMismatch));
        assert_eq!(result.unwrap_err().as_marker(), "vfs-walk-size-mismatch");
        let faults = client.transport_mut();
        assert!(faults.fired, "fault must have been injected");
        assert_read_only(faults);
        // Parked right after stat, before any data read or close.
        assert_eq!((faults.opens, faults.readdirs, faults.stats), (2, 1, 1));
        assert_eq!((faults.reads, faults.closes), (0, 0));
        assert_eq!(fresh_read_all(sectors, b"f"), b"D1 filesystem");
    }

    #[test]
    fn missing_eof_parks_with_no_eof_marker() {
        let sectors = image(&[(b"f", 1, b"D1 filesystem")]);
        let mut client = walk_client(sectors.clone(), Fault::NoEof);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        assert_eq!(result, Err(WalkFail::NoEof));
        assert_eq!(result.unwrap_err().as_marker(), "vfs-walk-no-eof");
        let faults = client.transport_mut();
        assert!(faults.fired, "fault must have been injected");
        assert_read_only(faults);
        // The bounded walk ran all D1_MAX_ENTRIES + 1 iterations, opening,
        // stat-ing, reading and closing the replayed entry each time, and
        // never saw EOF.
        assert_eq!((faults.opens, faults.readdirs), (8, 7));
        assert_eq!((faults.stats, faults.reads, faults.closes), (7, 7, 7));
        assert_eq!(fresh_read_all(sectors, b"f"), b"D1 filesystem");
    }

    #[test]
    fn oversized_dirent_name_parks_with_bad_name_marker() {
        let sectors = image(&[(b"f", 1, b"D1 filesystem")]);
        let mut client = walk_client(sectors.clone(), Fault::BadNameOversized);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        assert_eq!(result, Err(WalkFail::BadName));
        assert_eq!(result.unwrap_err().as_marker(), "vfs-walk-bad-name");
        let faults = client.transport_mut();
        assert!(faults.fired, "fault must have been injected");
        assert_read_only(faults);
        // Parked on the name check: only the root is open, no file touched.
        assert_eq!((faults.opens, faults.readdirs), (1, 1));
        assert_eq!((faults.stats, faults.reads, faults.closes), (0, 0, 0));
        assert_eq!(fresh_read_all(sectors, b"f"), b"D1 filesystem");
    }

    #[test]
    fn truncated_dirent_name_parks_with_bad_name_marker() {
        let sectors = image(&[(b"f", 1, b"D1 filesystem")]);
        let mut client = walk_client(sectors.clone(), Fault::BadNameEmpty);
        let mut chunk = [0u8; D1_WALK_CHUNK];
        let result = d1_walk(&mut client, &mut chunk);
        assert_eq!(result, Err(WalkFail::BadName));
        assert_eq!(result.unwrap_err().as_marker(), "vfs-walk-bad-name");
        let faults = client.transport_mut();
        assert!(faults.fired, "fault must have been injected");
        assert_read_only(faults);
        assert_eq!((faults.opens, faults.readdirs), (1, 1));
        assert_eq!((faults.stats, faults.reads, faults.closes), (0, 0, 0));
        assert_eq!(fresh_read_all(sectors, b"f"), b"D1 filesystem");
    }

    #[test]
    fn zero_byte_file_walks_without_any_read() {
        let sectors = image(&[(b"empty", 1, b"")]);
        let (result, mut client) = walk_with(sectors.clone(), Fault::None);
        assert_eq!(result, Ok(1));
        let faults = client.transport_mut();
        assert_read_only(faults);
        // Stat-checked only: no data read issued for a zero-byte file. The
        // second readdir observes EOF.
        assert_eq!((faults.opens, faults.readdirs, faults.stats), (2, 2, 1));
        assert_eq!((faults.reads, faults.closes), (0, 2));
        assert_eq!(fresh_read_all(sectors, b"empty"), b"");
    }

    #[test]
    fn exactly_128_byte_file_walks_as_single_full_chunk() {
        let data: Vec<u8> = (0..128).map(|index| (index % 251) as u8).collect();
        let sectors = image(&[(b"full", 1, &data)]);
        let (result, mut client) = walk_with(sectors.clone(), Fault::None);
        assert_eq!(result, Ok(1));
        let faults = client.transport_mut();
        assert_read_only(faults);
        assert_eq!((faults.opens, faults.readdirs, faults.stats), (2, 2, 1));
        assert_eq!((faults.reads, faults.closes), (1, 2));
        assert_eq!(fresh_read_all(sectors, b"full"), data);
    }

    #[test]
    fn file_129_bytes_walks_chunk_then_reports_eof() {
        let data: Vec<u8> = (0..129).map(|index| (index % 251) as u8).collect();
        let sectors = image(&[(b"over", 1, &data)]);
        let (result, mut client) = walk_with(sectors.clone(), Fault::None);
        assert_eq!(result, Ok(1));
        let faults = client.transport_mut();
        assert_read_only(faults);
        assert_eq!((faults.opens, faults.readdirs, faults.stats), (2, 2, 1));
        assert_eq!((faults.reads, faults.closes), (1, 2));
        // The boundary remainder is one byte followed by EOF.
        let check_sectors = sectors.clone();
        let transport = BlockVfsTransport::new(move |lba, output| {
            let source = check_sectors.get(lba as usize).ok_or(VfsError::IoError)?;
            output.copy_from_slice(source);
            Ok(())
        })
        .unwrap();
        let mut check = VfsClient::new(PID, transport);
        let fd = check
            .open(
                PathRef::new(b"over".as_ptr() as u64, 4),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .unwrap();
        let mut first = [0u8; 128];
        assert_eq!(
            check
                .read(
                    fd,
                    BufferRef::new(first.as_mut_ptr() as u64, first.len() as u32),
                )
                .unwrap(),
            128
        );
        assert_eq!(&first, &data[..128]);
        let mut tail = [0u8; 8];
        assert_eq!(
            check
                .read(
                    fd,
                    BufferRef::new(tail.as_mut_ptr() as u64, tail.len() as u32),
                )
                .unwrap(),
            1
        );
        assert_eq!(tail[0], data[128]);
        assert_eq!(
            check
                .read(
                    fd,
                    BufferRef::new(tail.as_mut_ptr() as u64, tail.len() as u32),
                )
                .unwrap(),
            0
        );
        check.close(fd).unwrap();
        assert_eq!(fresh_read_all(sectors, b"over"), data);
    }

    #[test]
    fn empty_directory_walks_done_with_zero_entries() {
        let sectors = image(&[]);
        let (result, mut client) = walk_with(sectors, Fault::None);
        assert_eq!(result, Ok(0));
        let faults = client.transport_mut();
        assert_read_only(faults);
        // Root opened, immediate EOF, root closed: no FAIL involved.
        assert_eq!((faults.opens, faults.readdirs), (1, 1));
        assert_eq!((faults.stats, faults.reads, faults.closes), (0, 0, 1));
    }
}
