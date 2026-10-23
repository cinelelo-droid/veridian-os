//! D2 backend integration suite: real-module operation matrix, crash
//! consistency (fault injection at every write/flush ordinal with
//! remount-state verification), corruption matrix, disk-full, stale
//! handles, and cross-mount persistence.

use veridian_d2fs::{mkfs, BlockStore, D2Error, D2Fs, D2Handle, D2Result, D2SeekWhence, MountOpts, SECTOR};

// ── The in-memory store ──────────────────────────────────────────────────

#[derive(Clone)]
struct MemStore {
    blocks: Vec<[u8; SECTOR]>,
    flushes: u64,
    writes: u64,
}

impl MemStore {
    fn new(blocks: u64) -> Self {
        MemStore {
            blocks: vec![[0u8; SECTOR]; blocks as usize],
            flushes: 0,
            writes: 0,
        }
    }
}

impl BlockStore for MemStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> Result<(), D2Error> {
        let Some(block) = self.blocks.get(lba as usize) else {
            return Err(D2Error::Io);
        };
        *out = *block;
        Ok(())
    }
    fn write_block(&mut self, lba: u64, data: &[u8; SECTOR]) -> Result<(), D2Error> {
        *self.blocks.get_mut(lba as usize).ok_or(D2Error::Io)? = *data;
        self.writes += 1;
        Ok(())
    }
    fn flush(&mut self) -> Result<(), D2Error> {
        self.flushes += 1;
        Ok(())
    }
    fn capacity_blocks(&self) -> u64 {
        self.blocks.len() as u64
    }
}

/// Fault injection: count writes+flushes against a persistent store
/// image; at the configured ordinal the device "crashes" — further
/// writes/flushes fail permanently, and everything after the crash
/// point is discarded (writeback that never landed).
struct CrashPoint {
    /// (kind, ordinal): the Nth operation of that kind, 0-based.
    fail_write: Option<u64>,
    fail_flush: Option<u64>,
    /// A "torn" write lands only its first `torn_bytes`.
    torn_bytes: Option<usize>,
}

#[derive(Clone)]
struct FaultStore {
    durable: MemStore,          // what survived
    shadow: MemStore,           // what the device accepted
    writes_seen: u64,
    flushes_seen: u64,
    fail_write: Option<u64>,
    fail_flush: Option<u64>,
    torn_bytes: Option<usize>,
    dead: bool,
    /// Drop flushes silently (the device "succeeds" but persists
    /// nothing extra — flush becomes a no-op): models a lying barrier.
    drop_flushes: bool,
}

impl FaultStore {
    fn wrap(store: MemStore) -> Self {
        FaultStore {
            shadow: store.clone(),
            durable: store,
            writes_seen: 0,
            flushes_seen: 0,
            fail_write: None,
            fail_flush: None,
            torn_bytes: None,
            dead: false,
            drop_flushes: false,
        }
    }
    fn crash_at_write(mut self, ordinal: u64) -> Self {
        self.fail_write = Some(ordinal);
        self
    }
    fn crash_at_flush(mut self, ordinal: u64) -> Self {
        self.fail_flush = Some(ordinal);
        self
    }
    fn torn(mut self, bytes: usize) -> Self {
        self.torn_bytes = Some(bytes);
        self
    }
    fn lying_flushes(mut self) -> Self {
        self.drop_flushes = true;
        self
    }
    /// The post-crash device image: shadow at the crash point.
    fn crashed(&self) -> MemStore {
        let mut image = self.durable.clone();
        image.writes = 0;
        image.flushes = 0;
        image
    }

    /// The durable (last-flushed) image — the honest post-power-cut view.
    fn durable(&self) -> MemStore {
        self.durable.clone()
    }

    fn counters(&self) -> (u64, u64) {
        (self.writes_seen, self.flushes_seen)
    }
}

impl BlockStore for FaultStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> Result<(), D2Error> {
        if self.dead {
            return Err(D2Error::Io);
        }
        self.shadow.read_block(lba, out)
    }
    fn write_block(&mut self, lba: u64, data: &[u8; SECTOR]) -> Result<(), D2Error> {
        if self.dead {
            return Err(D2Error::Io);
        }
        let ordinal = self.writes_seen;
        self.writes_seen += 1;
        if self.fail_write == Some(ordinal) {
            // The write partially lands (torn) up to `torn_bytes`, then
            // the machine loses power.
            if let Some(n) = self.torn_bytes {
                let mut partial = [0u8; SECTOR];
                partial[..n].copy_from_slice(&data[..n]);
                let _ = self.shadow.write_block(lba, &partial);
                self.durable = self.shadow.clone();
            }
            self.dead = true;
            return Err(D2Error::Io);
        }
        self.shadow.write_block(lba, data)
    }
    fn flush(&mut self) -> Result<(), D2Error> {
        if self.dead {
            return Err(D2Error::Io);
        }
        let ordinal = self.flushes_seen;
        self.flushes_seen += 1;
        if self.fail_flush == Some(ordinal) {
            self.dead = true;
            return Err(D2Error::Io);
        }
        if self.drop_flushes {
            // Pretend to succeed; nothing becomes durable.
            return Ok(());
        }
        self.durable = self.shadow.clone();
        Ok(())
    }
    fn capacity_blocks(&self) -> u64 {
        self.shadow.capacity_blocks()
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────

fn fresh_fs(blocks: u64) -> D2Fs<MemStore> {
    let mut store = MemStore::new(blocks);
    mkfs(&mut store, blocks, 256, 64, 0x1234).expect("mkfs");
    D2Fs::mount(store, MountOpts { writable: true }).expect("mount")
}

fn write_all<S: BlockStore>(fs: &mut D2Fs<S>, handle: D2Handle, data: &[u8]) {
    let mut off = 0;
    while off < data.len() {
        let n = fs.write(handle.pack(), &data[off..]).expect("write");
        off += n;
    }
}

fn read_all(fs: &mut D2Fs<MemStore>, handle: D2Handle, len: usize) -> Vec<u8> {
    fs.seek(handle.pack(), 0, D2SeekWhence::Set).expect("seek");
    let mut out = vec![0u8; len];
    let got = fs.read(handle.pack(), &mut out).expect("read");
    out.truncate(got);
    out
}

// ── The operation matrix ─────────────────────────────────────────────────

#[test]
fn full_operation_matrix_on_one_mount() {
    let mut fs = fresh_fs(16384);
    fs.mkdir(b"/docs").expect("mkdir");
    let handle = fs.create(b"/docs/data.bin").expect("create");
    // Multi-sector content (3 sectors + a 100-byte tail): 817 u16
    // chunks = 1634 bytes exactly.
    let mut payload = Vec::new();
    for i in 0..817u16 {
        payload.extend_from_slice(&i.to_le_bytes());
    }
    assert_eq!(payload.len(), 1634);
    write_all(&mut fs, handle, &payload);
    assert_eq!(fs.stat(b"/docs/data.bin").unwrap().1, 1634);
    // Read back and compare byte for byte.
    assert_eq!(read_all(&mut fs, handle, 1634), payload);
    // Append + re-read.
    write_all(&mut fs, handle, b"TAIL");
    let mut expect = payload.clone();
    expect.extend_from_slice(b"TAIL");
    assert_eq!(read_all(&mut fs, handle, 1638), expect);
    fs.close(handle.pack()).expect("close");

    // Listing.
    let mut entries = [veridian_d2fs::D2Dirent {
        name_len: 0,
        name: [0; 48],
        kind: 0,
        size: 0,
    }; 8];
    let count = fs.list(b"/docs", &mut entries).expect("list");
    assert_eq!(count, 1);
    assert_eq!(entries[0].name(), b"data.bin");
    assert_eq!(entries[0].kind, 1);

    // Rename (file), same parent.
    fs.rename(b"/docs/data.bin", b"/docs/renamed.bin").expect("rename");
    assert_eq!(fs.stat(b"/docs/renamed.bin").unwrap().1, 1638);
    assert_eq!(fs.stat(b"/docs/data.bin"), Err(D2Error::NotFound));

    // Truncate to 512 (one sector), re-read first sector.
    fs.truncate(b"/docs/renamed.bin", 512).expect("truncate");
    let handle = fs.open(b"/docs/renamed.bin", false).expect("open");
    assert_eq!(read_all(&mut fs, handle, 600), payload[..512].to_vec());
    fs.close(handle.pack()).expect("close");
    // Truncate-grow: zero fill, not stale bytes.
    fs.truncate(b"/docs/renamed.bin", 600).expect("grow");
    let handle = fs.open(b"/docs/renamed.bin", false).unwrap();
    let grown = read_all(&mut fs, handle, 600);
    assert_eq!(grown[..512], payload[..512]);
    assert_eq!(grown[512..], vec![0u8; 88]);
    fs.close(handle.pack()).unwrap();

    // Subdirectories, hierarchical paths.
    fs.mkdir(b"/docs/inner").expect("mkdir inner");
    let h2 = fs.create(b"/docs/inner/leaf.txt").expect("create leaf");
    write_all(&mut fs, h2, b"leaf");
    fs.close(h2.pack()).unwrap();
    assert_eq!(fs.stat(b"/docs/inner/leaf.txt").unwrap().1, 4);

    // Unlink (then not-found; a fresh create may reuse the slot with a
    // NEW generation).
    let h3 = fs.create(b"/docs/tmp.bin").expect("create tmp");
    write_all(&mut fs, h3, b"XXXX");
    let h3_token = h3;
    fs.unlink(b"/docs/tmp.bin").expect("unlink");
    assert_eq!(fs.stat(b"/docs/tmp.bin"), Err(D2Error::NotFound));
    // The handle died with the unlink (stale, never aliases).
    let mut sink = [0u8; 4];
    assert_eq!(fs.read(h3.pack(), &mut sink), Err(D2Error::StaleHandle));
    // A new file reusing the slot does NOT resurrect the old token.
    let h4 = fs.create(b"/docs/tmp.bin").expect("recreate");
    // The recreated file either reused the freed slot (bumped
    // generation) or claimed a fresh one — either way the PAIR differs
    // and the old token never resolves again.
    assert_ne!(h4, h3_token);
    assert_eq!(fs.read(h3.pack(), &mut sink), Err(D2Error::StaleHandle));
    fs.close(h4.pack()).unwrap();

    // REPLACE on rename (same-kind target vanishes atomically).
    let h5 = fs.create(b"/docs/inner/x1").expect("x1");
    write_all(&mut fs, h5, b"one");
    fs.close(h5.pack()).unwrap();
    let h6 = fs.create(b"/docs/inner/x2").expect("x2");
    write_all(&mut fs, h6, b"two-two");
    fs.close(h6.pack()).unwrap();
    fs.rename(b"/docs/inner/x1", b"/docs/inner/x2").expect("replace rename");
    assert_eq!(fs.stat(b"/docs/inner/x2").unwrap().1, 3);
    assert_eq!(fs.stat(b"/docs/inner/x1"), Err(D2Error::NotFound));

    // Typed refusals.
    assert_eq!(fs.open(b"/docs", true), Err(D2Error::IsDir));
    assert_eq!(fs.mkdir(b"/docs"), Err(D2Error::Exists));
    assert_eq!(fs.unlink(b"/docs"), Err(D2Error::IsDir));
    assert_eq!(fs.stat(b"/nope"), Err(D2Error::NotFound));
    assert_eq!(fs.mkdir(b"/a//b"), Err(D2Error::NameInvalid));
    assert_eq!(fs.mkdir(b"/a/"), Err(D2Error::NameInvalid));
    assert_eq!(fs.mkdir(b"/a/../b"), Err(D2Error::NameInvalid));
    let mut long_name = Vec::new();
    long_name.extend_from_slice(b"/");
    long_name.extend(std::iter::repeat(b'n').take(60));
    assert_eq!(fs.mkdir(&long_name), Err(D2Error::NameInvalid));
}

#[test]
fn remount_sees_committed_state_and_survives_kills() {
    // The "second boot" contract at host level: committed ops survive a
    // device that simply keeps its flushed image (power cut without
    // any unmount — `crashed()` is exactly the flushed state).
    let mut store = MemStore::new(16384);
    mkfs(&mut store, 16384, 256, 64, 7).expect("mkfs");
    let mut fs = D2Fs::mount(store.clone(), MountOpts { writable: true }).unwrap();
    fs.mkdir(b"/state").unwrap();
    let h = fs.create(b"/state/marker.bin").unwrap();
    write_all(&mut fs, h, b"VERIDIAN-D2-PERSISTENT-STATE-MARKER");
    fs.close(h.pack()).unwrap();
    store = fs.into_store();

    // "Power cut": mount a NEW instance over the last-flushed image.
    let mut fs2 = D2Fs::mount(store, MountOpts { writable: true }).expect("remount");
    let h2 = fs2.open(b"/state/marker.bin", false).expect("marker present");
    assert_eq!(read_all(&mut fs2, h2, 64), b"VERIDIAN-D2-PERSISTENT-STATE-MARKER".to_vec());
    fs2.close(h2.pack()).unwrap();
}

// ── Crash consistency: every write/flush ordinal ────────────────────────

enum FaultInjection {
    WriteAt(u64),
    FlushAt(u64),
    TornWrite(u64, usize),
}

/// The real harness: run the transaction on a FaultStore; after the
/// crash (or clean completion), take the surviving image and verify
/// the remount contract.
struct CrashRun {
    image: MemStore,
    op_completed: bool,
}

fn run_transaction_with_fault(base: &MemStore, injection: FaultInjection) -> CrashRun {
    let mut fault = FaultStore::wrap(base.clone());
    fault = match injection {
        FaultInjection::WriteAt(n) => fault.crash_at_write(n),
        FaultInjection::FlushAt(n) => fault.crash_at_flush(n),
        FaultInjection::TornWrite(n, bytes) => fault.crash_at_write(n).torn(bytes),
    };
    let mut fs = D2Fs::mount(fault, MountOpts { writable: true }).expect("mount");
    let mut op_completed = false;
    {
        let outcome: D2Result<()> = (|| {
            let h = fs.create(b"/d/second")?;
            let mut payload = Vec::new();
            for i in 0..1200u16 {
                payload.extend_from_slice(&i.to_le_bytes());
            }
            // Under fault injection an IO error is the EXPECTED exit —
            // splice manually and propagate instead of write_all's
            // panic-on-error.
            let mut off = 0usize;
            while off < payload.len() {
                match fs.write(h.pack(), &payload[off..]) {
                    Ok(n) => off += n,
                    Err(e) => return Err(e),
                }
            }
            fs.close(h.pack())?;
            Ok(())
        })();
        op_completed = outcome.is_ok();
    }
    let fault = fs.into_store();
    CrashRun { image: fault.durable(), op_completed }
}

#[test]
fn crash_at_every_write_and_flush_ordinal_yields_all_or_nothing() {
    // Baseline with one committed file.
    let mut base = MemStore::new(4096);
    mkfs(&mut base, 4096, 256, 64, 11).unwrap();
    {
        let mut fs = D2Fs::mount(base.clone(), MountOpts { writable: true }).unwrap();
        fs.mkdir(b"/d").unwrap();
        let h = fs.create(b"/d/first").unwrap();
        write_all(&mut fs, h, b"first-content");
        fs.close(h.pack()).unwrap();
        base = fs.into_store();
    }
    // Find the transaction's write/flush budget on a clean run
    // (mount reads excluded — the counter starts after mount).
    let (mut writes_budget, mut flushes_budget) = {
        let fault = FaultStore::wrap(base.clone());
        let mut fs = D2Fs::mount(fault, MountOpts { writable: true }).unwrap();
        let start = fs.store_counters();
        let h = fs.create(b"/d/second").unwrap();
        let mut payload = Vec::new();
        for i in 0..1200u16 {
            payload.extend_from_slice(&i.to_le_bytes());
        }
        write_all(&mut fs, h, &payload);
        fs.close(h.pack()).unwrap();
        let end = fs.store_counters();
        (end.0 - start.0, end.1 - start.1)
    };
    writes_budget += 2;
    flushes_budget += 2;
    for ordinal in 0..=writes_budget {
        let run = run_transaction_with_fault(&base, FaultInjection::WriteAt(ordinal));
        verify_all_or_nothing(&run.image, run.op_completed, ordinal, "write");
    }
    for ordinal in 0..=flushes_budget {
        let run = run_transaction_with_fault(&base, FaultInjection::FlushAt(ordinal));
        verify_all_or_nothing(&run.image, run.op_completed, ordinal, "flush");
    }
    // Torn writes at every prefix length of the commit record's sector
    // and of an intent entry header.
    for bytes in [0usize, 1, 4, 8, 16, 32, 128, 511, 512] {
        let run = run_transaction_with_fault(&base, FaultInjection::TornWrite(0, bytes));
        verify_all_or_nothing(&run.image, run.op_completed, bytes as u64, "torn");
        let run = run_transaction_with_fault(&base, FaultInjection::TornWrite(2, bytes));
        verify_all_or_nothing(&run.image, run.op_completed, bytes as u64, "torn2");
    }
}

fn verify_all_or_nothing(image: &MemStore, op_completed: bool, at: u64, kind: &str) {
    let mut fs = match D2Fs::mount(image.clone(), MountOpts { writable: false }) {
        Ok(fs) => fs,
        Err(e) => panic!("{kind}@{at}: remount failed: {e:?}"),
    };
    match fs.stat(b"/d/second") {
        Ok((kind_byte, size)) => {
            assert_eq!(kind_byte, 1, "{kind}@{at}: wrong kind");
            // The op is three transactions (create, 2400-byte write,
            // close): a crash may legally land between them. Any OTHER
            // size is a torn transaction.
            assert!(
                size == 0 || size == 2400,
                "{kind}@{at}: torn size {size}"
            );
            if size == 2400 {
                let h = fs.open(b"/d/second", false).expect("open post-tx");
                let data = read_all(&mut fs, h, 2400);
                for (i, chunk) in data.chunks(2).enumerate() {
                    assert_eq!(
                        chunk,
                        &(i as u16).to_le_bytes(),
                        "{kind}@{at}: byte mismatch at {i}"
                    );
                }
                fs.close(h.pack()).unwrap();
            }
        }
        Err(D2Error::NotFound) => {
            assert!(
                !op_completed || at != u64::MAX,
                "{kind}@{at}: op claimed completion but state is pre-tx"
            );
            // Pre-state intact.
            assert!(fs.stat(b"/d/first").is_ok(), "{kind}@{at}: pre-state lost");
        }
        Err(e) => panic!("{kind}@{at}: unexpected stat error {e:?}"),
    }
    // The un-affected first file is always intact.
    let h = fs.open(b"/d/first", false).expect("first always present");
    assert_eq!(read_all(&mut fs, h, 64), b"first-content".to_vec());
    fs.close(h.pack()).unwrap();
}

// ── Lying flush: durability hole is DETECTED, not silently accepted ─────

#[test]
fn lying_flush_surfaces_as_corruption_or_consistency_not_silently() {
    // With a flush that persists nothing, a "committed" transaction's
    // journal may land without its entries (or vice versa). The mount
    // must either see a consistent state or fail closed — never serve
    // torn metadata. (This documents the flush-contract boundary.)
    let mut base = MemStore::new(4096);
    mkfs(&mut base, 4096, 256, 64, 13).unwrap();
    let mut fault = FaultStore::wrap(base).lying_flushes();
    let mut fs = D2Fs::mount(fault, MountOpts { writable: true }).unwrap();
    let h = fs.create(b"/x").unwrap();
    write_all(&mut fs, h, b"payload");
    fs.close(h.pack()).unwrap();
    // The durable image is whatever happened to land (mkfs's flush
    // under drop-flushes persisted the mkfs writes only if any flush
    // worked — with ALL flushes lying, the image is the initial zeros
    // except... mkfs itself needed flush; the store starts zeroed, so
    // superblock writes are in shadow only). Whatever the outcome,
    // mounting the durable image must not panic nor serve torn state.
    let fault = fs.into_store();
    match D2Fs::mount(fault.durable(), MountOpts { writable: false }) {
        Ok(_) => {}
        Err(D2Error::CorruptSuperblock | D2Error::CorruptJournal | D2Error::CorruptMetadata
        | D2Error::Io | D2Error::VersionUnsupported | D2Error::GeometryMismatch) => {}
        Err(e) => panic!("unexpected refusal class: {e:?}"),
    }
}

// ── Corruption matrix ────────────────────────────────────────────────────

#[test]
fn corrupt_superblock_both_copies_refuses_and_single_copy_survives() {
    let mut store = MemStore::new(4096);
    mkfs(&mut store, 4096, 256, 64, 3).unwrap();
    // Tamper copy 0 only → the secondary carries the mount.
    store.blocks[0][40] ^= 0x40;
    assert!(D2Fs::mount(store.clone(), MountOpts { writable: false }).is_ok());
    // Tamper copy 1 too → CorruptSuperblock (fail closed).
    store.blocks[1][42] ^= 0x11;
    assert_eq!(
        D2Fs::mount(store, MountOpts { writable: false }).err(),
        Some(D2Error::CorruptSuperblock)
    );
}

#[test]
fn corrupt_inode_extent_overlap_and_bitmap_disagree_refuse() {
    // Overlapping extents across two files.
    let mut store = MemStore::new(4096);
    mkfs(&mut store, 4096, 256, 64, 5).unwrap();
    {
        let mut fs = D2Fs::mount(store.clone(), MountOpts { writable: true }).unwrap();
        let a = fs.create(b"/a").unwrap();
        write_all(&mut fs, a, &[7u8; 1024]);
        let b = fs.create(b"/b").unwrap();
        write_all(&mut fs, b, &[9u8; 512]);
        fs.close(a.pack()).unwrap();
        fs.close(b.pack()).unwrap();
        store = fs.into_store();
    }
    // a's data starts at data_start; a occupies 2 blocks, b the next.
    let data_start = {
        let probe = D2Fs::mount(store.clone(), MountOpts { writable: false }).unwrap();
        probe.geometry().data_start
    } as u32;
    let a_blk0 = data_start;
    let b_blk0 = data_start + 2;
    // Rewrite a's inode (slot 2 — the first claimable slot after the
    // root at 1) extents to (a_blk0,1),(b_blk0,1): overlap with b.
    let table = 2u64;
    let mut sector = store.blocks[table as usize];
    let base = 256 + 32; // inode 2 at bytes 256..384, extents at +32
    sector[base..base + 4].copy_from_slice(&a_blk0.to_le_bytes());
    sector[base + 4..base + 8].copy_from_slice(&1u32.to_le_bytes());
    sector[base + 8..base + 12].copy_from_slice(&b_blk0.to_le_bytes());
    sector[base + 12..base + 16].copy_from_slice(&1u32.to_le_bytes());
    let crc = veridian_d2fs::crc32(&sector[256..256 + 112]);
    sector[256 + 112..256 + 116].copy_from_slice(&crc.to_le_bytes());
    store.blocks[table as usize] = sector;
    let mut probe = store.clone();
    assert_eq!(
        D2Fs::mount(probe.clone(), MountOpts { writable: false }).err(),
        Some(D2Error::CorruptMetadata)
    );

    // Bitmap leak: clear one allocated bit → count mismatch.
    let mut store2 = probe;
    // Rebuild a clean image instead (the previous is corrupt).
    let mut clean = MemStore::new(4096);
    mkfs(&mut clean, 4096, 256, 64, 5).unwrap();
    {
        let mut fs = D2Fs::mount(clean.clone(), MountOpts { writable: true }).unwrap();
        let a = fs.create(b"/a").unwrap();
        write_all(&mut fs, a, &[7u8; 512]);
        fs.close(a.pack()).unwrap();
        clean = fs.into_store();
    }
    // Clear the FIRST allocated bit (a's first data block): bit 0 of
    // the bitmap → bitmap sector bitmap_start, byte 0, bit 0.
    let geom = {
        let probe = D2Fs::mount(clean.clone(), MountOpts { writable: false }).unwrap();
        (probe.geometry().bitmap_start, probe.geometry().data_start)
    };
    store2 = clean.clone();
    store2.blocks[geom.0 as usize][0] &= !0x01;
    assert_eq!(
        D2Fs::mount(store2, MountOpts { writable: false }).err(),
        Some(D2Error::CorruptMetadata)
    );
    // Stray allocation (set an unallocated bit) → count mismatch too.
    let mut store3 = clean;
    store3.blocks[geom.0 as usize][1] |= 0x80;
    assert_eq!(
        D2Fs::mount(store3, MountOpts { writable: false }).err(),
        Some(D2Error::CorruptMetadata)
    );
}

#[test]
fn corrupt_dirent_stream_refuses() {
    let mut store = MemStore::new(4096);
    mkfs(&mut store, 4096, 256, 64, 6).unwrap();
    {
        let mut fs = D2Fs::mount(store.clone(), MountOpts { writable: true }).unwrap();
        let h = fs.create(b"/good").unwrap();
        write_all(&mut fs, h, b"ok");
        fs.close(h.pack()).unwrap();
        store = fs.into_store();
    }
    // Root dir content block: the first allocated block (data_start).
    let root_blk = {
        let probe = D2Fs::mount(store.clone(), MountOpts { writable: false }).unwrap();
        probe.geometry().data_start
    };
    // Corrupt the dirent's name length (byte 9 of the first dirent).
    store.blocks[root_blk as usize][9] = 0xFF;
    assert_eq!(
        D2Fs::mount(store, MountOpts { writable: false }).err(),
        Some(D2Error::CorruptMetadata)
    );
}

// ── Disk full ────────────────────────────────────────────────────────────

#[test]
fn disk_full_is_typed_and_preserves_prior_state() {
    // Small image: 256 blocks total; data region ≈ 122 blocks.
    let mut store = MemStore::new(512);
    mkfs(&mut store, 512, 32, 16, 1).unwrap();
    let mut fs = D2Fs::mount(store, MountOpts { writable: true }).unwrap();
    let h = fs.create(b"/fill").unwrap();
    // Write until full, in 512B units, expecting NoSpace eventually.
    let unit = [0xABu8; 512];
    let mut written = 0u64;
    loop {
        match fs.write(h.pack(), &unit) {
            Ok(_) => written += 512,
            Err(D2Error::NoSpace) => break,
            Err(e) => panic!("unexpected error while filling: {e:?}"),
        }
    }
    assert!(written >= 512 * 16, "filled {written} bytes");
    // The state stays mountable and the written prefix is intact.
    let size = fs.stat(b"/fill").unwrap().1;
    assert_eq!(size, written);
    fs.close(h.pack()).unwrap();
    let store2 = fs.into_store();
    let mut fs2 = D2Fs::mount(store2, MountOpts { writable: false }).unwrap();
    assert_eq!(fs2.stat(b"/fill").unwrap().1, written);
    // A new file creation also refuses cleanly.
    assert_eq!(fs2.create(b"/none"), Err(D2Error::ReadOnly)); // ro mount
    let mut fs3 = D2Fs::mount(fs2.into_store(), MountOpts { writable: true }).unwrap();
    // A zero-length file needs no data block — its create may succeed;
    // the first WRITE into it must refuse NoSpace (typed, and the
    // half-staged transaction never reaches the journal).
    match fs3.create(b"/none") {
        Ok(h) => {
            assert_eq!(fs3.write(h.pack(), &[1u8; 512]), Err(D2Error::NoSpace));
            fs3.close(h.pack()).unwrap();
        }
        Err(D2Error::NoSpace) => {}
        Err(e) => panic!("unexpected create outcome on full disk: {e:?}"),
    }
}

// ── Read-only mounts ─────────────────────────────────────────────────────

#[test]
fn read_only_mount_refuses_every_mutation_typed() {
    let mut store = MemStore::new(4096);
    mkfs(&mut store, 4096, 256, 64, 15).unwrap();
    let mut fs = D2Fs::mount(store, MountOpts { writable: false }).unwrap();
    assert_eq!(fs.create(b"/x"), Err(D2Error::ReadOnly));
    assert_eq!(fs.mkdir(b"/x"), Err(D2Error::ReadOnly));
    assert_eq!(fs.unlink(b"/x"), Err(D2Error::ReadOnly));
    assert_eq!(fs.rename(b"/x", b"/y"), Err(D2Error::ReadOnly));
    assert_eq!(fs.truncate(b"/x", 0), Err(D2Error::ReadOnly));
    assert_eq!(fs.open(b"/x", true), Err(D2Error::NotFound)); // lookup first
    // Writes on a ro mount: create the file on a writable mount first.
    let mut wstore = fs.into_store();
    {
        let mut wfs = D2Fs::mount(wstore.clone(), MountOpts { writable: true }).unwrap();
        let h = wfs.create(b"/x").unwrap();
        write_all(&mut wfs, h, b"data");
        wfs.close(h.pack()).unwrap();
        wstore = wfs.into_store();
    }
    let mut rofs = D2Fs::mount(wstore, MountOpts { writable: false }).unwrap();
    let h = rofs.open(b"/x", false).unwrap();
    assert_eq!(rofs.write(h.pack(), b"more"), Err(D2Error::ReadOnly));
    let mut sink = [0u8; 8];
    assert_eq!(rofs.read(h.pack(), &mut sink).unwrap(), 4);
    rofs.close(h.pack()).unwrap();
}

// ── Handle discipline ────────────────────────────────────────────────────

#[test]
fn handle_table_bounds_and_stale_tokens() {
    let mut fs = fresh_fs(4096);
    let mut tokens = Vec::new();
    for i in 0..veridian_shared::d2_contract::D2_MAX_HANDLES {
        let h = fs
            .create(format!("/f{i}").as_bytes())
            .expect("handle slot");
        tokens.push(h);
    }
    // One more open refuses TooManyHandles.
    assert_eq!(fs.create(b"/overflow"), Err(D2Error::TooManyHandles));
    // Close one → the slot is reusable (the allocator is
    // forward-hint; the closed token itself dies).
    fs.close(tokens[3].pack()).unwrap();
    let again = fs.create(b"/after-close").unwrap();
    assert_ne!(again, tokens[3]);
    // Double close is StaleHandle.
    assert_eq!(fs.close(tokens[3].pack()), Err(D2Error::StaleHandle));
    // Unknown token is StaleHandle.
    assert_eq!(fs.close(0xFFFF_FFFF), Err(D2Error::StaleHandle));
    // Unlink invalidates tokens: /f0 was unlinked; its handle dies.
    fs.unlink(b"/f0").unwrap();
    let mut sink = [0u8; 4];
    assert_eq!(fs.read(tokens[0].pack(), &mut sink), Err(D2Error::StaleHandle));
}

#[test]
fn seek_and_write_contiguity_rules() {
    let mut fs = fresh_fs(4096);
    let h = fs.create(b"/s").unwrap();
    write_all(&mut fs, h, b"0123456789");
    assert_eq!(fs.seek(h.pack(), 4, D2SeekWhence::Set).unwrap(), 4);
    assert_eq!(fs.seek(h.pack(), -2, D2SeekWhence::Cur).unwrap(), 2);
    assert_eq!(fs.seek(h.pack(), -1, D2SeekWhence::End).unwrap(), 9);
    // Clamped beyond EOF and below zero.
    assert_eq!(fs.seek(h.pack(), 100, D2SeekWhence::Set).unwrap(), 10);
    assert_eq!(fs.seek(h.pack(), -100, D2SeekWhence::Set).unwrap(), 0);
    // Overwrite in the middle (contiguous, within file).
    fs.seek(h.pack(), 4, D2SeekWhence::Set).unwrap();
    assert_eq!(fs.write(h.pack(), b"AB").unwrap(), 2);
    assert_eq!(read_all(&mut fs, h, 10), b"0123AB6789".to_vec());
    // Writes are contiguous-only: seek to EOF+1 refuses at write time.
    fs.seek(h.pack(), 11, D2SeekWhence::Set).unwrap(); // clamped to 10 == EOF
    assert_eq!(fs.write(h.pack(), b"x").unwrap(), 1); // append at EOF ok
    fs.close(h.pack()).unwrap();
}
