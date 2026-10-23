//! The D2 filesystem engine: mount/recovery/scan, the journal
//! transaction protocol, and every mutating operation as exactly one
//! transaction. See `kernel/docs/phase7/D2-PERSISTENT-FS.md` §5–§6 for
//! the normative commit/recovery contract.
//!
//! Concurrency: one filesystem instance serves one requester (the D3
//! single-requester discipline); operations are phase-separated, and
//! the buffers below are per-instance.

use crate::format::{
    decode_commit_record, decode_entry_header, encode_commit_record, encode_entry_header,
    D2DirentImage, D2Geometry, D2Inode, D2Superblock, DIRENT_TOMBSTONE, INODE_TYPE_DIR,
    INODE_TYPE_FILE, INODE_TYPE_FREE,
};
use crate::{crc32, BlockStore, D2Error, D2Result, SECTOR};
use veridian_shared::d2_contract as d2c;

/// A caller-visible handle: `(ino, generation)` packed in a u64 — the
/// generation is what makes a stale handle stale after the slot is
/// freed and reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2Handle {
    pub ino: u32,
    pub generation: u32,
}

impl D2Handle {
    pub const fn pack(self) -> u64 {
        ((self.generation as u64) << 32) | self.ino as u64
    }
    pub const fn unpack(word: u64) -> Self {
        D2Handle {
            ino: word as u32,
            generation: (word >> 32) as u32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D2SeekWhence {
    Set,
    Cur,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MountOpts {
    /// Mount-time writability (the vfs server derives it from the
    /// provider `D3_OP_MODE` reply — a read-only device mounts
    /// read-only and every mutating op is the typed `ReadOnly`).
    pub writable: bool,
}

/// One live directory entry as served to callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2Dirent {
    pub name_len: u8,
    pub name: [u8; d2c::D2_NAME_MAX],
    pub kind: u8,
    pub size: u64,
}

impl D2Dirent {
    pub fn name(&self) -> &[u8] {
        &self.name[..self.name_len as usize]
    }
}

#[derive(Clone, Copy)]
struct OpenHandle {
    handle: D2Handle,
    cursor: u64,
}

/// One staged sector image of the running transaction.
#[derive(Clone, Copy)]
struct StagedSector {
    lba: u64,
    image: [u8; SECTOR],
}

/// mkfs defaults (must mirror `tools/build_d2_disk.py` exactly — the
/// `python_mkfs_image_mounts` host test pins the parity).
pub const MKFS_DEFAULT_INODES: u32 = 256;
pub const MKFS_DEFAULT_JOURNAL_BLOCKS: u64 = 64;
/// The deterministic default image uuid ("VIRIAN_2" little-endian).
pub const MKFS_DEFAULT_UUID: u64 = 0x325f_4e41_4952_4956;

// ── mkfs ─────────────────────────────────────────────────────────────────

/// Build an empty VRD2FS v1 image in `store` (both superblock copies,
/// an empty root directory at slot 1, zeroed metadata regions).
/// Deterministic: no clock, no randomness — the uuid is caller-supplied.
pub fn mkfs<S: BlockStore>(
    store: &mut S,
    total_blocks: u64,
    inode_count: u32,
    journal_blocks: u64,
    fs_uuid: u64,
) -> D2Result<()> {
    if total_blocks < 256 || inode_count == 0 || journal_blocks < 8 {
        return Err(D2Error::GeometryMismatch);
    }
    let inode_table_blocks = (u64::from(inode_count) * d2c::D2_INODE_SIZE as u64 + 511) / 512;
    let inode_table_start = 2u64;
    let bitmap_start = inode_table_start + inode_table_blocks;
    let data_start_hint = bitmap_start + journal_blocks; // bitmap size depends on it
    let bitmap_needed = (total_blocks - data_start_hint + 7) / 8;
    let bitmap_blocks = (bitmap_needed + 511) / 512;
    let journal_start = bitmap_start + bitmap_blocks;
    let data_start = journal_start + journal_blocks;
    let sb = D2Superblock {
        format_version: d2c::D2_FORMAT_VERSION,
        block_bytes: SECTOR as u32,
        total_blocks,
        inode_table_start,
        inode_count,
        bitmap_start,
        bitmap_blocks,
        journal_start,
        journal_blocks,
        data_start,
        root_inode: 1,
        flags: 0,
        fs_uuid,
    };
    let geo = sb.validate(store.capacity_blocks())?;
    let zero = [0u8; SECTOR];
    for lba in 0..geo.sb.data_start {
        store.write_block(lba, &zero).map_err(|_| D2Error::Io)?;
    }
    let mut root = D2Inode::free(1);
    root.kind = INODE_TYPE_DIR;
    root.link_count = 1;
    let mut image = [0u8; 128];
    root.encode(&mut image);
    let mut sector = [0u8; SECTOR];
    store
        .read_block(geo.sb.inode_table_start, &mut sector)
        .map_err(|_| D2Error::Io)?;
    sector[128..256].copy_from_slice(&image);
    store
        .write_block(geo.sb.inode_table_start, &sector)
        .map_err(|_| D2Error::Io)?;
    let mut sb_img = [0u8; SECTOR];
    sb.encode(&mut sb_img);
    store.write_block(0, &sb_img).map_err(|_| D2Error::Io)?;
    store.write_block(1, &sb_img).map_err(|_| D2Error::Io)?;
    store.flush().map_err(|_| D2Error::Io)?;
    Ok(())
}

/// The filesystem. Sized for a static (no-heap) instantiation in the
/// vfs server: transaction staging, one directory buffer, one data
/// staging sector, and the handle table — no whole-table caches (the
/// inode table and bitmap stay on disk, read per operation).
pub struct D2Fs<S: BlockStore> {
    store: S,
    geo: D2Geometry,
    writable: bool,
    handles: [Option<OpenHandle>; d2c::D2_MAX_HANDLES],
    /// The running transaction's staged sector images (deduped by LBA:
    /// staging the same sector twice keeps the newest image — the
    /// journal writes each target exactly once per transaction).
    staged: [Option<StagedSector>; d2c::D2_TX_STAGE_SECTORS],
    staged_count: usize,
    tx_id: u64,
    /// Directory content buffer (one directory at a time).
    dir_buf: [u8; d2c::D2_DIR_MAX_BYTES],
    /// One data-sector staging image (partial-block splicing).
    data_buf: [u8; SECTOR],
    /// Scan hint for the first free inode slot.
    free_hint: u32,
}

impl<S: BlockStore> D2Fs<S> {
    // ── Mount ───────────────────────────────────────────────────────

    /// Mount: superblock selection, geometry validation against the
    /// store capacity, journal recovery (exactly-once replay of a
    /// committed transaction), and the full consistency scan.
    pub fn mount(mut store: S, opts: MountOpts) -> D2Result<Self> {
        let mut primary = [0u8; SECTOR];
        let mut secondary = [0u8; SECTOR];
        store.read_block(0, &mut primary).map_err(|_| D2Error::Io)?;
        store.read_block(1, &mut secondary).map_err(|_| D2Error::Io)?;
        let sb = match (D2Superblock::decode(&primary), D2Superblock::decode(&secondary)) {
            (Some(a), _) => a,
            (None, Some(b)) => b,
            (None, None) => return Err(D2Error::CorruptSuperblock),
        };
        if sb.format_version != d2c::D2_FORMAT_VERSION {
            return Err(D2Error::VersionUnsupported);
        }
        let geo = sb.validate(store.capacity_blocks())?;
        let mut fs = Self {
            store,
            geo,
            writable: opts.writable,
            handles: [None; d2c::D2_MAX_HANDLES],
            staged: [None; d2c::D2_TX_STAGE_SECTORS],
            staged_count: 0,
            tx_id: 1,
            dir_buf: [0; d2c::D2_DIR_MAX_BYTES],
            data_buf: [0; SECTOR],
            free_hint: 2,
        };
        fs.recover_journal()?;
        fs.consistency_scan()?;
        Ok(fs)
    }

    pub fn geometry(&self) -> &D2Superblock {
        &self.geo.sb
    }

    pub fn writable(&self) -> bool {
        self.writable
    }

    /// Device barrier passthrough — the explicit durability op.
    pub fn sync(&mut self) -> D2Result<()> {
        self.store.flush().map_err(|_| D2Error::Io)
    }

    /// Clean-shutdown diagnostic flag (advisory only — never
    /// authoritative; the journal is).
    pub fn mark_clean(&mut self) -> D2Result<()> {
        self.require_writable()?;
        let mut sb = self.geo.sb;
        sb.flags |= 1;
        let mut img = [0u8; SECTOR];
        sb.encode(&mut img);
        self.tx_reset();
        self.tx_stage(0, img)?;
        self.tx_stage(1, img)?;
        self.tx_commit()
    }

    // ── Journal recovery ────────────────────────────────────────────

    /// Scan the journal for a valid committed chain; replay it
    /// idempotently; checkpoint it away. A commit record whose chain
    /// is broken *after* being validly committed is indistinguishable
    /// here from a never-committed chain — the protocol's write order
    /// guarantees both leave a consistent state: checkpoint zeroing
    /// only starts after the apply flush. A chain entry whose payload
    /// is intact but whose target is outside geometry is post-commit
    /// corruption — fail closed.
    fn recover_journal(&mut self) -> D2Result<()> {
        let sb = self.geo.sb;
        let mut chain: [(u64, u64, [u8; SECTOR]); d2c::D2_TX_STAGE_SECTORS] =
            [((0, 0, [0; SECTOR])); d2c::D2_TX_STAGE_SECTORS];
        let mut chain_len = 0usize;
        let mut header = [0u8; SECTOR];
        let mut payload = [0u8; SECTOR];
        let mut index = 0u64;
        while (index as usize) < d2c::D2_TX_STAGE_SECTORS {
            let header_lba = sb.journal_start + index * 2;
            if header_lba + 1 >= sb.journal_start + sb.journal_blocks {
                break;
            }
            self.store.read_block(header_lba, &mut header).map_err(|_| D2Error::Io)?;
            self.store.read_block(header_lba + 1, &mut payload).map_err(|_| D2Error::Io)?;
            let Some((tx_id, idx, lba, data_crc)) = decode_entry_header(&header) else {
                break;
            };
            if idx != index || crc32(&payload) != data_crc {
                break;
            }
            chain[chain_len] = (tx_id, lba, payload);
            payload = [0u8; SECTOR];
            chain_len += 1;
            index += 1;
        }
        if chain_len == 0 {
            return Ok(()); // nothing staged — no commit can exist
        }
        let commit_lba = sb.journal_start + chain_len as u64 * 2;
        if commit_lba >= sb.journal_start + sb.journal_blocks {
            return Ok(()); // entries without commit room = dead intent
        }
        self.store.read_block(commit_lba, &mut header).map_err(|_| D2Error::Io)?;
        let Some((commit_tx, commit_count, entries_crc)) = decode_commit_record(&header) else {
            return Ok(()); // no commit record — the transaction never happened
        };
        if commit_count as usize != chain_len {
            return Ok(()); // a commit naming more entries than staged = dead
        }
        if chain[..chain_len].iter().any(|&(tx, _, _)| tx != commit_tx) {
            return Ok(()); // mixed chain — no single committed transaction
        }
        let mut lba_bytes = [0u8; d2c::D2_TX_STAGE_SECTORS * 8];
        for (i, &(_, lba, _)) in chain[..chain_len].iter().enumerate() {
            lba_bytes[i * 8..i * 8 + 8].copy_from_slice(&lba.to_le_bytes());
        }
        if crc32(&lba_bytes[..chain_len * 8]) != entries_crc {
            return Ok(()); // a different/older chain — no valid commit
        }
        // Replay: apply every payload to its target, flush, invalidate
        // the commit record, flush. Idempotent.
        for &(_, lba, ref image) in chain[..chain_len].iter() {
            if lba >= sb.total_blocks {
                return Err(D2Error::CorruptJournal);
            }
            self.store.write_block(lba, image).map_err(|_| D2Error::Io)?;
        }
        self.store.flush().map_err(|_| D2Error::Io)?;
        let zero = [0u8; SECTOR];
        self.store.write_block(commit_lba, &zero).map_err(|_| D2Error::Io)?;
        self.store.flush().map_err(|_| D2Error::Io)?;
        self.tx_id = commit_tx.wrapping_add(1).max(1);
        Ok(())
    }

    // ── Consistency scan ────────────────────────────────────────────

    /// Post-recovery invariant walk (fail-closed `CorruptMetadata`).
    ///
    /// Allocation exactness proof used below: (1) every extent-covered
    /// bitmap bit is set, and (2) the count of set bitmap bits equals
    /// the sum of all extents' blocks. Then covered ⊆ setbits and
    /// |covered| ≤ Σ ≥ |covered| with |setbits| == Σ forces
    /// |covered| == Σ == |setbits|, i.e. no extent overlap (within an
    /// inode is also checked structurally) and no stray allocations —
    /// the whole double-allocation/leak class in two linear passes.
    fn consistency_scan(&mut self) -> D2Result<()> {
        let sb = self.geo.sb;
        let data_blocks = sb.total_blocks - sb.data_start;
        let mut total_extent_blocks: u64 = 0;
        let mut dir_list: [u32; 128] = [0; 128];
        let mut dirs = 0usize;
        let mut root_seen = false;
        for slot in 0..sb.inode_count {
            let inode = self.read_inode_raw(slot)?;
            if inode.kind == INODE_TYPE_FREE {
                continue;
            }
            if slot == sb.root_inode {
                if inode.kind != INODE_TYPE_DIR {
                    return Err(D2Error::CorruptMetadata);
                }
                root_seen = true;
            }
            if inode.size > inode.blocks() * 512 {
                return Err(D2Error::CorruptMetadata);
            }
            if inode.kind == INODE_TYPE_DIR && inode.size > d2c::D2_DIR_MAX_BYTES as u64 {
                return Err(D2Error::CorruptMetadata);
            }
            if inode.link_count != 1 {
                return Err(D2Error::CorruptMetadata);
            }
            for i in 0..inode.ext_count as usize {
                let (start, len) = inode.extents[i];
                if len == 0
                    || u64::from(start) < sb.data_start
                    || u64::from(start) + u64::from(len) > sb.total_blocks
                {
                    return Err(D2Error::CorruptMetadata);
                }
                if i + 1 < inode.ext_count as usize {
                    let (next_start, _) = inode.extents[i + 1];
                    // Ascending AND non-adjacent (the allocator merges).
                    if u64::from(start) + u64::from(len) >= u64::from(next_start) {
                        return Err(D2Error::CorruptMetadata);
                    }
                }
                total_extent_blocks += u64::from(len);
            }
            if inode.kind == INODE_TYPE_DIR {
                if dirs == dir_list.len() {
                    return Err(D2Error::CorruptMetadata);
                }
                dir_list[dirs] = slot;
                dirs += 1;
            }
        }
        if !root_seen {
            return Err(D2Error::CorruptMetadata);
        }
        // Pass 2: bitmap bits — every covered bit set + count equality.
        let mut set_bits: u64 = 0;
        let mut bitmap_sector = [0u8; SECTOR];
        let mut cached_lba = u64::MAX;
        for bit in 0..data_blocks {
            let lba = sb.data_start + bit;
            let sector_lba = sb.bitmap_start + bit / (512 * 8);
            if sector_lba != cached_lba {
                self.read_sector_raw(sector_lba, &mut bitmap_sector)?;
                cached_lba = sector_lba;
            }
            let within = (bit % (512 * 8)) as usize;
            let set = bitmap_sector[within / 8] & (1 << (within % 8)) != 0;
            if set {
                set_bits += 1;
            }
        }
        if set_bits != total_extent_blocks {
            return Err(D2Error::CorruptMetadata);
        }
        // Every extent-covered bit must be set (see the proof above).
        for slot in 0..sb.inode_count {
            let inode = self.read_inode_raw(slot)?;
            if inode.kind == INODE_TYPE_FREE {
                continue;
            }
            for i in 0..inode.ext_count as usize {
                let (start, len) = inode.extents[i];
                for b in 0..u64::from(len) {
                    if !self.read_bitmap_bit_raw(u64::from(start) + b)? {
                        return Err(D2Error::CorruptMetadata);
                    }
                }
            }
        }
        // Directory streams parse; live entries resolve and are unique.
        for &dir_ino in dir_list[..dirs].iter() {
            let inode = self.read_inode_raw(dir_ino)?;
            let len = inode.size as usize;
            if len % d2c::D2_DIRENT_SIZE != 0 {
                return Err(D2Error::CorruptMetadata);
            }
            let mut buf = [0u8; d2c::D2_DIR_MAX_BYTES];
            if len > 0 {
                self.read_file_bytes_raw(&inode, &mut buf[..len])?;
            }
            let mut seen: [[u8; d2c::D2_NAME_MAX]; 64] = [[0; d2c::D2_NAME_MAX]; 64];
            let mut seen_lens = [0usize; 64];
            let mut seen_count = 0usize;
            for off in (0..len).step_by(d2c::D2_DIRENT_SIZE) {
                let mut img = [0u8; 64];
                img.copy_from_slice(&buf[off..off + 64]);
                let dirent = D2DirentImage::decode(&img)?;
                if let Some(name) = dirent.live_name() {
                    for prev in 0..seen_count {
                        if seen_lens[prev] == name.len()
                            && seen[prev][..name.len()] == *name
                        {
                            return Err(D2Error::CorruptMetadata); // duplicate name
                        }
                    }
                    let target = self.read_inode_raw(dirent.ino)?;
                    if target.kind != dirent.kind
                        || target.generation != dirent.generation
                        || target.kind == INODE_TYPE_FREE
                    {
                        return Err(D2Error::CorruptMetadata);
                    }
                    if seen_count == seen.len() {
                        return Err(D2Error::CorruptMetadata);
                    }
                    seen[seen_count][..name.len()].copy_from_slice(name);
                    seen_lens[seen_count] = name.len();
                    seen_count += 1;
                }
            }
        }
        Ok(())
    }

    // ── Raw sector/inode/bitmap access (bypass staging) ─────────────

    fn read_sector_raw(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> D2Result<()> {
        self.store.read_block(lba, out).map_err(|_| D2Error::Io)
    }

    fn read_inode_raw(&mut self, ino: u32) -> D2Result<D2Inode> {
        let sb = self.geo.sb;
        if ino >= sb.inode_count {
            return Err(D2Error::CorruptMetadata);
        }
        let byte_off = u64::from(ino) * d2c::D2_INODE_SIZE as u64;
        let sector = sb.inode_table_start + byte_off / 512;
        let within = (byte_off % 512) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector_raw(sector, &mut img)?;
        let mut inode_img = [0u8; 128];
        inode_img.copy_from_slice(&img[within..within + 128]);
        D2Inode::decode(ino, &inode_img)
    }

    fn read_bitmap_bit_raw(&mut self, lba: u64) -> D2Result<bool> {
        let sb = self.geo.sb;
        let bit = sb.bitmap_index(lba);
        let sector = sb.bitmap_start + bit / (512 * 8);
        let within = (bit % (512 * 8)) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector_raw(sector, &mut img)?;
        Ok(img[within / 8] & (1 << (within % 8)) != 0)
    }

    /// Read `out.len()` bytes of an inode's content starting at byte
    /// `from` (bounds already validated by the caller).
    fn read_file_range(&mut self, inode: &D2Inode, from: u64, out: &mut [u8]) -> D2Result<()> {
        let mut block_index = from / 512;
        let mut skip = (from % 512) as usize;
        let mut done = 0usize;
        let mut sector = [0u8; SECTOR];
        while done < out.len() {
            let abs = self.inode_block_lba(inode, block_index)?;
            self.read_sector_raw(abs, &mut sector)?;
            let take = core::cmp::min(512 - skip, out.len() - done);
            out[done..done + take].copy_from_slice(&sector[skip..skip + take]);
            done += take;
            skip = 0;
            block_index += 1;
        }
        Ok(())
    }

    /// Absolute LBA of an inode's `block_index`-th content block.
    fn inode_block_lba(&self, inode: &D2Inode, block_index: u64) -> D2Result<u64> {
        let mut remaining = block_index;
        for i in 0..inode.ext_count as usize {
            let (start, len) = inode.extents[i];
            if remaining < u64::from(len) {
                return Ok(u64::from(start) + remaining);
            }
            remaining -= u64::from(len);
        }
        Err(D2Error::CorruptMetadata)
    }

    fn read_file_bytes_raw(&mut self, inode: &D2Inode, out: &mut [u8]) -> D2Result<()> {
        self.read_file_range(inode, 0, out)
    }

    // ── The transaction engine ──────────────────────────────────────

    fn tx_reset(&mut self) {
        self.staged = [None; d2c::D2_TX_STAGE_SECTORS];
        self.staged_count = 0;
    }

    fn require_writable(&self) -> D2Result<()> {
        if self.writable {
            Ok(())
        } else {
            Err(D2Error::ReadOnly)
        }
    }

    /// Stage a sector image (read-modify-write callers read the CURRENT
    /// staged image through [`Self::read_sector`] first). Deduped by
    /// LBA; the staging bound is the preflight `TxTooLarge` refusal —
    /// it fires before the FIRST journal write, so a too-large
    /// operation never leaves a partial journal behind.
    fn tx_stage(&mut self, lba: u64, image: [u8; SECTOR]) -> D2Result<()> {
        if lba >= self.geo.sb.total_blocks {
            return Err(D2Error::CorruptMetadata);
        }
        for slot in self.staged[..d2c::D2_TX_STAGE_SECTORS].iter_mut() {
            if let Some(s) = slot {
                if s.lba == lba {
                    s.image = image;
                    return Ok(());
                }
            }
        }
        if self.staged_count >= d2c::D2_TX_STAGE_SECTORS {
            return Err(D2Error::TxTooLarge);
        }
        self.staged[self.staged_count] = Some(StagedSector { lba, image });
        self.staged_count += 1;
        Ok(())
    }

    /// Read a sector THROUGH staging (the running transaction's view).
    fn read_sector(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> D2Result<()> {
        if let Some(slot) = self.staged[..d2c::D2_TX_STAGE_SECTORS]
            .iter()
            .find(|s| s.as_ref().is_some_and(|s| s.lba == lba))
        {
            *out = slot.as_ref().unwrap().image;
            return Ok(());
        }
        self.read_sector_raw(lba, out)
    }

    fn read_inode(&mut self, ino: u32) -> D2Result<D2Inode> {
        let sb = self.geo.sb;
        if ino >= sb.inode_count {
            return Err(D2Error::CorruptMetadata);
        }
        let byte_off = u64::from(ino) * d2c::D2_INODE_SIZE as u64;
        let sector = sb.inode_table_start + byte_off / 512;
        let within = (byte_off % 512) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector(sector, &mut img)?;
        let mut inode_img = [0u8; 128];
        inode_img.copy_from_slice(&img[within..within + 128]);
        D2Inode::decode(ino, &inode_img)
    }

    fn stage_inode(&mut self, inode: &D2Inode) -> D2Result<()> {
        let sb = self.geo.sb;
        let byte_off = u64::from(inode.ino) * d2c::D2_INODE_SIZE as u64;
        let sector = sb.inode_table_start + byte_off / 512;
        let within = (byte_off % 512) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector(sector, &mut img)?;
        let mut inode_img = [0u8; 128];
        inode.encode(&mut inode_img);
        img[within..within + 128].copy_from_slice(&inode_img);
        self.tx_stage(sector, img)
    }

    /// Stage the bitmap sector holding `lba`'s bit, set/clear the bit.
    fn stage_bitmap_bit(&mut self, lba: u64, set: bool) -> D2Result<()> {
        let sb = self.geo.sb;
        let bit = sb.bitmap_index(lba);
        let sector = sb.bitmap_start + bit / (512 * 8);
        let within = (bit % (512 * 8)) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector(sector, &mut img)?;
        if set {
            img[within / 8] |= 1 << (within % 8);
        } else {
            img[within / 8] &= !(1 << (within % 8));
        }
        self.tx_stage(sector, img)
    }

    /// The staging-visible bitmap bit for `lba`.
    fn bitmap_bit(&mut self, lba: u64) -> D2Result<bool> {
        let sb = self.geo.sb;
        let bit = sb.bitmap_index(lba);
        let sector = sb.bitmap_start + bit / (512 * 8);
        let within = (bit % (512 * 8)) as usize;
        let mut img = [0u8; SECTOR];
        self.read_sector(sector, &mut img)?;
        Ok(img[within / 8] & (1 << (within % 8)) != 0)
    }

    /// Allocate a contiguous run of `blocks` free data blocks
    /// (first-fit over the staging-visible bitmap) and stage the bits.
    fn alloc_blocks(&mut self, blocks: u64) -> D2Result<u32> {
        let sb = self.geo.sb;
        let data_blocks = sb.total_blocks - sb.data_start;
        if blocks == 0 || blocks > data_blocks {
            return Err(D2Error::NoSpace);
        }
        let mut run = 0u64;
        let mut run_start = 0u64;
        for bit in 0..data_blocks {
            let lba = sb.data_start + bit;
            if self.bitmap_bit(lba)? {
                run = 0;
                continue;
            }
            if run == 0 {
                run_start = bit;
            }
            run += 1;
            if run == blocks {
                for b in 0..blocks {
                    self.stage_bitmap_bit(sb.data_start + run_start + b, true)?;
                }
                return Ok((sb.data_start + run_start) as u32);
            }
        }
        Err(D2Error::NoSpace)
    }

    /// Allocate exactly the block `lba` (contiguous file growth);
    /// refuses when the bitmap marks it used.
    fn alloc_at(&mut self, lba: u64) -> D2Result<u32> {
        let sb = self.geo.sb;
        if lba < sb.data_start || lba >= sb.total_blocks || self.bitmap_bit(lba)? {
            return Err(D2Error::NoSpace);
        }
        self.stage_bitmap_bit(lba, true)?;
        Ok(lba as u32)
    }

    /// Grow an inode to `need` blocks: prefer extending the last extent
    /// contiguously; fall back to first-fit single blocks (new
    /// extents, merged when adjacent by `inode_push_extent`).
    fn grow_inode(&mut self, inode: &mut D2Inode, need: u64) -> D2Result<()> {
        while inode.blocks() < need {
            let last_end = if inode.ext_count > 0 {
                let (start, len) = inode.extents[inode.ext_count as usize - 1];
                Some(u64::from(start) + u64::from(len))
            } else {
                None
            };
            let start = match last_end {
                Some(end) => match self.alloc_at(end) {
                    Ok(s) => s,
                    Err(D2Error::NoSpace) => self.alloc_blocks(1)?,
                    Err(e) => return Err(e),
                },
                None => self.alloc_blocks(1)?,
            };
            Self::inode_push_extent(inode, start, 1)?;
        }
        Ok(())
    }

    /// Append/merge one extent (keeps the ascending + non-adjacent
    /// invariant the scan enforces).
    fn inode_push_extent(inode: &mut D2Inode, start: u32, blocks: u32) -> D2Result<()> {
        if inode.ext_count as usize >= d2c::D2_EXTENTS_MAX {
            return Err(D2Error::NoSpace);
        }
        if inode.ext_count > 0 {
            let last = inode.extents[inode.ext_count as usize - 1];
            if u64::from(last.0) + u64::from(last.1) == u64::from(start) {
                inode.extents[inode.ext_count as usize - 1].1 += blocks;
                return Ok(());
            }
            if u64::from(last.0) + u64::from(last.1) > u64::from(start) {
                return Err(D2Error::CorruptMetadata);
            }
        }
        inode.extents[inode.ext_count as usize] = (start, blocks);
        inode.ext_count += 1;
        Ok(())
    }

    /// Free an inode's blocks beyond `keep_blocks` (bitmap clears via
    /// staging) and truncate its extent list.
    fn shrink_inode(&mut self, inode: &mut D2Inode, keep_blocks: u64) -> D2Result<()> {
        let mut kept: u64 = 0;
        let mut write_at = 0usize;
        for i in 0..inode.ext_count as usize {
            let (start, len) = inode.extents[i];
            let extent_end = kept + u64::from(len);
            if kept >= keep_blocks {
                for b in 0..u64::from(len) {
                    self.stage_bitmap_bit(u64::from(start) + b, false)?;
                }
            } else if extent_end > keep_blocks {
                let keep_here = keep_blocks - kept;
                for b in keep_here..u64::from(len) {
                    self.stage_bitmap_bit(u64::from(start) + b, false)?;
                }
                inode.extents[write_at] = (start, keep_here as u32);
                write_at += 1;
            } else {
                inode.extents[write_at] = (start, len);
                write_at += 1;
            }
            kept = extent_end;
        }
        inode.ext_count = write_at as u32;
        for i in write_at..d2c::D2_EXTENTS_MAX {
            inode.extents[i] = (0, 0);
        }
        Ok(())
    }

    /// Free ALL of an inode's blocks (bitmap clears via staging).
    fn free_inode_blocks(&mut self, inode: &D2Inode) -> D2Result<()> {
        self.shrink_inode(&mut { *inode }, 0)
    }

    /// **The commit protocol** (format §5): intent entries → flush →
    /// commit record → flush (**the commit point**) → apply → flush →
    /// checkpoint (zero the commit record) → flush. On exit the store
    /// holds the post-transaction state with the journal empty. An
    /// empty transaction is a no-op.
    fn tx_commit(&mut self) -> D2Result<()> {
        let sb = self.geo.sb;
        let count = self.staged_count;
        if count == 0 {
            return Ok(());
        }
        let tx_id = self.tx_id;
        if count as u64 * 2 + 1 > sb.journal_blocks {
            return Err(D2Error::TxTooLarge);
        }
        let mut lba_bytes = [0u8; d2c::D2_TX_STAGE_SECTORS * 8];
        for index in 0..count {
            let staged = self.staged[index].as_ref().unwrap();
            let header_lba = sb.journal_start + index as u64 * 2;
            let mut header = [0u8; SECTOR];
            encode_entry_header(
                &mut header,
                tx_id,
                index as u64,
                staged.lba,
                crc32(&staged.image),
            );
            self.store
                .write_block(header_lba, &header)
                .map_err(|_| D2Error::Io)?;
            self.store
                .write_block(header_lba + 1, &staged.image)
                .map_err(|_| D2Error::Io)?;
            lba_bytes[index * 8..index * 8 + 8].copy_from_slice(&staged.lba.to_le_bytes());
        }
        self.store.flush().map_err(|_| D2Error::Io)?;
        let commit_lba = sb.journal_start + count as u64 * 2;
        let mut commit = [0u8; SECTOR];
        encode_commit_record(&mut commit, tx_id, count as u64, crc32(&lba_bytes[..count * 8]));
        self.store
            .write_block(commit_lba, &commit)
            .map_err(|_| D2Error::Io)?;
        // **COMMIT POINT** — the flush that makes this transaction
        // mandatory for every later mount.
        self.store.flush().map_err(|_| D2Error::Io)?;
        for index in 0..count {
            let staged = self.staged[index].as_ref().unwrap();
            self.store
                .write_block(staged.lba, &staged.image)
                .map_err(|_| D2Error::Io)?;
        }
        self.store.flush().map_err(|_| D2Error::Io)?;
        let zero = [0u8; SECTOR];
        self.store
            .write_block(commit_lba, &zero)
            .map_err(|_| D2Error::Io)?;
        self.store.flush().map_err(|_| D2Error::Io)?;
        self.tx_id = self.tx_id.wrapping_add(1).max(1);
        self.tx_reset();
        Ok(())
    }

    // ── Paths ───────────────────────────────────────────────────────

    /// Validate a component: 1..=NAME_MAX, no NUL, no '/', not `.`/`..`.
    fn valid_component(name: &[u8]) -> bool {
        if name.is_empty() || name.len() > d2c::D2_NAME_MAX {
            return false;
        }
        if name == b"." || name == b".." {
            return false;
        }
        !name.contains(&0) && !name.contains(&b'/')
    }

    fn for_each_component(
        path: &[u8],
        mut f: impl FnMut(&[u8]) -> D2Result<()>,
    ) -> D2Result<()> {
        if path.len() > d2c::D2_PATH_MAX {
            return Err(D2Error::PathTooLong);
        }
        let trimmed = if !path.is_empty() && path[0] == b'/' {
            &path[1..]
        } else {
            path
        };
        if trimmed.is_empty() {
            return Ok(()); // the root itself
        }
        if trimmed[trimmed.len() - 1] == b'/' || trimmed.contains(&0) {
            return Err(D2Error::NameInvalid);
        }
        // Shape-first: EVERY component validates before the walk
        // invokes the first lookup — a malformed path never probes
        // (or leaks) filesystem state.
        let mut start = 0usize;
        for (i, &b) in trimmed.iter().enumerate() {
            if b == b'/' {
                if !Self::valid_component(&trimmed[start..i]) {
                    return Err(D2Error::NameInvalid);
                }
                start = i + 1;
            }
        }
        if !Self::valid_component(&trimmed[start..]) {
            return Err(D2Error::NameInvalid);
        }
        start = 0usize;
        for (i, &b) in trimmed.iter().enumerate() {
            if b == b'/' {
                f(&trimmed[start..i])?;
                start = i + 1;
            }
        }
        f(&trimmed[start..])
    }

    /// Resolve a full path to its inode.
    fn resolve(&mut self, path: &[u8]) -> D2Result<u32> {
        if path.is_empty() {
            return Err(D2Error::NameInvalid);
        }
        let mut current = self.geo.sb.root_inode;
        let root = self.read_inode(current)?;
        if root.kind != INODE_TYPE_DIR {
            return Err(D2Error::CorruptMetadata);
        }
        let mut carrier = Ok(());
        Self::for_each_component(path, |component| {
            carrier = (|| {
                let inode = self.read_inode(current)?;
                if inode.kind != INODE_TYPE_DIR {
                    return Err(D2Error::NotDir);
                }
                current = self.dir_lookup_inode(current, component)?;
                Ok(())
            })();
            carrier
        })?;
        carrier?;
        Ok(current)
    }

    /// Resolve a path's PARENT directory inode and final component.
    fn resolve_parent<'a>(&mut self, path: &'a [u8]) -> D2Result<(u32, &'a [u8])> {
        if path.is_empty() || path.len() > d2c::D2_PATH_MAX {
            return Err(D2Error::PathTooLong);
        }
        let trimmed = if path[0] == b'/' { &path[1..] } else { path };
        if trimmed.is_empty() {
            return Err(D2Error::NameInvalid); // the root has no parent
        }
        // The LAST slash splits parent from the final component
        // (`position` would hand the whole remaining path to the name).
        let Some(last_slash) = trimmed.iter().rposition(|&b| b == b'/') else {
            if !Self::valid_component(trimmed) {
                return Err(D2Error::NameInvalid);
            }
            return Ok((self.geo.sb.root_inode, trimmed));
        };
        if last_slash == 0 || last_slash == trimmed.len() - 1 {
            return Err(D2Error::NameInvalid);
        }
        let parent_path = &trimmed[..last_slash];
        let name = &trimmed[last_slash + 1..];
        if !Self::valid_component(name) {
            return Err(D2Error::NameInvalid);
        }
        let parent = self.resolve(parent_path)?;
        let inode = self.read_inode(parent)?;
        if inode.kind != INODE_TYPE_DIR {
            return Err(D2Error::NotDir);
        }
        Ok((parent, name))
    }

    // ── Directory content (through dir_buf) ─────────────────────────

    /// Load a directory's content into `dir_buf`; returns its length.
    fn load_dir(&mut self, dir_ino: u32) -> D2Result<usize> {
        let inode = self.read_inode(dir_ino)?;
        if inode.kind != INODE_TYPE_DIR {
            return Err(D2Error::NotDir);
        }
        let len = inode.size as usize;
        if len > d2c::D2_DIR_MAX_BYTES {
            return Err(D2Error::CorruptMetadata);
        }
        if len > 0 {
            // The buffer swaps out for the read (read_file_range is a
            // &mut self method; dir_buf is a member).
            let mut buf = [0u8; d2c::D2_DIR_MAX_BYTES];
            core::mem::swap(&mut self.dir_buf, &mut buf);
            let verdict = self.read_file_range(&inode, 0, &mut buf[..len]);
            core::mem::swap(&mut self.dir_buf, &mut buf);
            verdict?;
        }
        Ok(len)
    }

    /// Store `dir_buf[..len]` back as the directory's content (grows by
    /// single blocks through `grow_inode`; shrink never happens in v1).
    fn store_dir(&mut self, dir_ino: u32, len: usize) -> D2Result<()> {
        let mut inode = self.read_inode(dir_ino)?;
        let need = (len as u64 + 511) / 512;
        if need > inode.blocks() {
            self.grow_inode(&mut inode, need)?;
        }
        for i in 0..inode.ext_count as usize {
            let (start, blk) = inode.extents[i];
            let base = (0..i).map(|k| u64::from(inode.extents[k].1)).sum::<u64>() * 512;
            let mut img = [0u8; SECTOR];
            for b in 0..u64::from(blk) {
                let from = ((base + b * 512) as usize).min(len);
                let to = ((base + (b + 1) * 512) as usize).min(len);
                if to > from {
                    img[..to - from].copy_from_slice(&self.dir_buf[from..to]);
                }
                self.tx_stage(u64::from(start) + b, img)?;
                img = [0u8; SECTOR];
            }
        }
        inode.size = len as u64;
        self.stage_inode(&inode)
    }

    /// Find the dirent slot index of `name` in the LOADED directory.
    fn dir_find(&self, len: usize, name: &[u8]) -> D2Result<Option<usize>> {
        for off in (0..len).step_by(64) {
            let mut img = [0u8; 64];
            img.copy_from_slice(&self.dir_buf[off..off + 64]);
            let dirent = D2DirentImage::decode(&img)?;
            if dirent.live_name() == Some(name) {
                return Ok(Some(off / 64));
            }
        }
        Ok(None)
    }

    fn dirent_at(&self, slot: usize) -> D2Result<D2DirentImage> {
        let mut img = [0u8; 64];
        img.copy_from_slice(&self.dir_buf[slot * 64..slot * 64 + 64]);
        D2DirentImage::decode(&img)
    }

    /// The ino of `name` inside `dir_ino` (loads the directory).
    fn dir_lookup_inode(&mut self, dir_ino: u32, name: &[u8]) -> D2Result<u32> {
        let len = self.load_dir(dir_ino)?;
        match self.dir_find(len, name)? {
            Some(slot) => Ok(self.dirent_at(slot)?.ino),
            None => Err(D2Error::NotFound),
        }
    }

    /// First tombstone slot, else the append position (`DirFull` when
    /// the stream is full).
    fn dir_free_slot(&self, len: usize) -> D2Result<usize> {
        for off in (0..len).step_by(64) {
            let mut img = [0u8; 64];
            img.copy_from_slice(&self.dir_buf[off..off + 64]);
            let dirent = D2DirentImage::decode(&img)?;
            if dirent.ino == DIRENT_TOMBSTONE {
                return Ok(off / 64);
            }
        }
        if len + 64 > d2c::D2_DIR_MAX_BYTES {
            return Err(D2Error::DirFull);
        }
        Ok(len / 64)
    }

    fn dir_put(&mut self, slot: usize, dirent: &D2DirentImage) {
        let mut img = [0u8; 64];
        dirent.encode(&mut img);
        self.dir_buf[slot * 64..slot * 64 + 64].copy_from_slice(&img);
    }

    fn dirent_for(name: &[u8], inode: &D2Inode) -> D2DirentImage {
        let mut d = D2DirentImage {
            ino: inode.ino,
            generation: inode.generation,
            kind: inode.kind,
            name_len: name.len() as u8,
            name: [0; d2c::D2_NAME_MAX],
        };
        d.name[..name.len()].copy_from_slice(name);
        d
    }

    fn tombstone_dirent() -> D2DirentImage {
        D2DirentImage {
            ino: DIRENT_TOMBSTONE,
            generation: 0,
            kind: 0,
            name_len: 0,
            name: [0; d2c::D2_NAME_MAX],
        }
    }

    /// Find a free inode slot from the hint forward (wraps once);
    /// bumps the retained generation and stages the fresh inode.
    fn claim_inode_slot(&mut self, kind: u8) -> D2Result<D2Inode> {
        let sb = self.geo.sb;
        let mut slot = self.free_hint;
        for _ in 0..sb.inode_count {
            if slot >= sb.inode_count {
                slot = 0;
            }
            let existing = self.read_inode(slot)?;
            if existing.kind == INODE_TYPE_FREE {
                let mut inode = D2Inode::free(slot);
                inode.kind = kind;
                inode.link_count = 1;
                inode.generation = existing.generation.saturating_add(1);
                self.free_hint = slot + 1;
                return Ok(inode);
            }
            slot += 1;
        }
        Err(D2Error::NoSpace)
    }

    /// Locate an open handle by token and revalidate it against the
    /// inode table (the stale-handle gate).
    fn live_handle(&mut self, token: u64) -> D2Result<usize> {
        let handle = D2Handle::unpack(token);
        for (i, slot) in self.handles.iter().enumerate() {
            if let Some(open) = slot {
                if open.handle == handle {
                    let inode = self.read_inode(handle.ino)?;
                    if inode.kind == INODE_TYPE_FREE || inode.generation != handle.generation {
                        return Err(D2Error::StaleHandle);
                    }
                    return Ok(i);
                }
            }
        }
        Err(D2Error::StaleHandle)
    }

    // ── Public operations ───────────────────────────────────────────

    /// Create-or-truncate a file at `path` and open it read-write (the
    /// D3 CREATE semantics: an existing FILE truncates in place; an
    /// existing DIRECTORY refuses `IsDir`).
    pub fn create(&mut self, path: &[u8]) -> D2Result<D2Handle> {
        self.tx_reset();
        let outcome = self.create_inner(path);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn create_inner(&mut self, path: &[u8]) -> D2Result<D2Handle> {
        self.require_writable()?;
        let (parent, name) = self.resolve_parent(path)?;
        let len = self.load_dir(parent)?;
        let handle = match self.dir_find(len, name)? {
            Some(slot) => {
                let dirent = self.dirent_at(slot)?;
                let mut inode = self.read_inode(dirent.ino)?;
                if inode.kind == INODE_TYPE_DIR {
                    return Err(D2Error::IsDir);
                }
                self.shrink_inode(&mut inode, 0)?;
                inode.size = 0;
                self.stage_inode(&inode)?;
                inode
            }
            None => {
                let mut inode = self.claim_inode_slot(INODE_TYPE_FILE)?;
                let slot = self.dir_free_slot(len)?;
                self.dir_put(slot, &Self::dirent_for(name, &inode));
                self.store_dir(parent, len.max((slot + 1) * 64))?;
                self.stage_inode(&inode)?;
                inode
            }
        };
        self.tx_commit()?;
        self.open_by_inode(handle.ino)
    }

    /// Create a directory at `path` (parents must exist).
    pub fn mkdir(&mut self, path: &[u8]) -> D2Result<()> {
        self.tx_reset();
        let outcome = self.mkdir_inner(path);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn mkdir_inner(&mut self, path: &[u8]) -> D2Result<()> {
        self.require_writable()?;
        let (parent, name) = self.resolve_parent(path)?;
        let len = self.load_dir(parent)?;
        if self.dir_find(len, name)?.is_some() {
            return Err(D2Error::Exists);
        }
        let inode = self.claim_inode_slot(INODE_TYPE_DIR)?;
        let slot = self.dir_free_slot(len)?;
        self.dir_put(slot, &Self::dirent_for(name, &inode));
        self.store_dir(parent, len.max((slot + 1) * 64))?;
        self.stage_inode(&inode)?;
        self.tx_commit()
    }

    /// Open a file (directories refuse `IsDir`).
    pub fn open(&mut self, path: &[u8], writable: bool) -> D2Result<D2Handle> {
        let ino = self.resolve(path)?;
        let inode = self.read_inode(ino)?;
        if inode.kind == INODE_TYPE_DIR {
            return Err(D2Error::IsDir);
        }
        if writable {
            self.require_writable()?;
        }
        self.open_by_inode(ino)
    }

    fn open_by_inode(&mut self, ino: u32) -> D2Result<D2Handle> {
        let inode = self.read_inode(ino)?;
        let handle = D2Handle {
            ino,
            generation: inode.generation,
        };
        for slot in self.handles.iter_mut() {
            if slot.is_none() {
                *slot = Some(OpenHandle { handle, cursor: 0 });
                return Ok(handle);
            }
        }
        Err(D2Error::TooManyHandles)
    }

    /// Read up to `buf.len()` bytes at the handle's cursor; returns the
    /// byte count (0 at EOF). The cursor advances by that count.
    pub fn read(&mut self, token: u64, buf: &mut [u8]) -> D2Result<usize> {
        let idx = self.live_handle(token)?;
        let handle = self.handles[idx].as_ref().unwrap().handle;
        let inode = self.read_inode(handle.ino)?;
        if inode.kind == INODE_TYPE_DIR {
            return Err(D2Error::IsDir);
        }
        let cursor = self.handles[idx].as_ref().unwrap().cursor;
        let available = inode.size.saturating_sub(cursor);
        let take = available.min(buf.len() as u64) as usize;
        if take > 0 {
            self.read_file_range(&inode, cursor, &mut buf[..take])?;
        }
        self.handles[idx].as_mut().unwrap().cursor += take as u64;
        Ok(take)
    }

    /// Write `data` at the handle's cursor (contiguous — the cursor
    /// may sit at EOF for append, never past it). ONE transaction; the
    /// device barrier completes before the call returns.
    pub fn write(&mut self, token: u64, data: &[u8]) -> D2Result<usize> {
        self.tx_reset();
        let outcome = self.write_inner(token, data);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn write_inner(&mut self, token: u64, data: &[u8]) -> D2Result<usize> {
        self.require_writable()?;
        let idx = self.live_handle(token)?;
        let handle = self.handles[idx].as_ref().unwrap().handle;
        let cursor = self.handles[idx].as_ref().unwrap().cursor;
        let mut inode = self.read_inode(handle.ino)?;
        if inode.kind == INODE_TYPE_DIR {
            return Err(D2Error::IsDir);
        }
        if cursor > inode.size {
            return Err(D2Error::InvalidOffset);
        }
        let end = cursor + data.len() as u64;
        let need = (end + 511) / 512;
        if need > inode.blocks() {
            self.grow_inode(&mut inode, need)?;
        }
        // Splice the data into its block range (read-modify-write for
        // partial blocks; zero-fill for new tail blocks).
        let mut done = 0usize;
        let mut block = cursor / 512;
        let mut skip = (cursor % 512) as usize;
        while done < data.len() {
            let lba = self.inode_block_lba(&inode, block)?;
            let mut img = [0u8; SECTOR];
            let head = skip;
            let tail = skip + core::cmp::min(512 - skip, data.len() - done);
            if head > 0 || tail < 512 {
                // Partial block: keep the bytes outside the write span.
                self.read_sector(lba, &mut img)?;
            }
            img[head..tail].copy_from_slice(&data[done..done + (tail - head)]);
            self.tx_stage(lba, img)?;
            done += tail - head;
            skip = 0;
            block += 1;
        }
        inode.size = inode.size.max(end);
        self.stage_inode(&inode)?;
        self.tx_commit()?;
        self.handles[idx].as_mut().unwrap().cursor = end;
        Ok(data.len())
    }

    /// Reposition the handle's cursor (clamped to `0..=size`).
    pub fn seek(&mut self, token: u64, offset: i64, whence: D2SeekWhence) -> D2Result<u64> {
        let idx = self.live_handle(token)?;
        let handle = self.handles[idx].as_ref().unwrap().handle;
        let inode = self.read_inode(handle.ino)?;
        let cursor = self.handles[idx].as_ref().unwrap().cursor as i64;
        let base = match whence {
            D2SeekWhence::Set => 0i64,
            D2SeekWhence::Cur => cursor,
            D2SeekWhence::End => inode.size as i64,
        };
        let target = base.saturating_add(offset).clamp(0, inode.size as i64) as u64;
        self.handles[idx].as_mut().unwrap().cursor = target;
        Ok(target)
    }

    /// Close a handle (idempotent on an already-closed token).
    pub fn close(&mut self, token: u64) -> D2Result<()> {
        let handle = D2Handle::unpack(token);
        for slot in self.handles.iter_mut() {
            if let Some(open) = slot {
                if open.handle == handle {
                    *slot = None;
                    return Ok(());
                }
            }
        }
        Err(D2Error::StaleHandle)
    }

    /// Remove a file (`unlink`); directories refuse `IsDir` (v1 has no
    /// rmdir — documented limit).
    pub fn unlink(&mut self, path: &[u8]) -> D2Result<()> {
        self.tx_reset();
        let outcome = self.unlink_inner(path);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn unlink_inner(&mut self, path: &[u8]) -> D2Result<()> {
        self.require_writable()?;
        let (parent, name) = self.resolve_parent(path)?;
        let len = self.load_dir(parent)?;
        let Some(slot) = self.dir_find(len, name)? else {
            return Err(D2Error::NotFound);
        };
        let dirent = self.dirent_at(slot)?;
        let mut inode = self.read_inode(dirent.ino)?;
        if inode.kind == INODE_TYPE_DIR {
            return Err(D2Error::IsDir);
        }
        // A handle on a dying file keeps its token but every later op
        // refuses StaleHandle: the free BUMPS the retained generation,
        // so the slot's next occupant can never mint the old pair.
        self.shrink_inode(&mut inode, 0)?;
        inode.kind = INODE_TYPE_FREE;
        inode.link_count = 0;
        inode.size = 0;
        inode.generation = inode.generation.saturating_add(1);
        self.stage_inode(&inode)?;
        self.dir_put(slot, &Self::tombstone_dirent());
        self.store_dir(parent, len)?;
        self.tx_commit()?;
        // Invalidate live handles of the freed inode so they can never
        // resolve again (the generation gate also refuses, but an open
        // table entry would hold a phantom cursor).
        for slot in self.handles.iter_mut() {
            if let Some(open) = slot {
                if open.handle.ino == dirent.ino {
                    *slot = None;
                }
            }
        }
        Ok(())
    }

    /// Rename/move `old` to `new` (same or different parent; files or
    /// directories; a same-kind target is replaced atomically; a
    /// target inside the moved subtree refuses `RenameCycle`).
    pub fn rename(&mut self, old: &[u8], new: &[u8]) -> D2Result<()> {
        self.tx_reset();
        let outcome = self.rename_inner(old, new);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn rename_inner(&mut self, old: &[u8], new: &[u8]) -> D2Result<()> {
        self.require_writable()?;
        // Cycle guard: `new` strictly inside `old`'s subtree.
        if old.len() < new.len() && new[..old.len()] == *old {
            let next = new.get(old.len());
            if next == Some(&b'/') {
                return Err(D2Error::RenameCycle);
            }
        }
        self.tx_reset();
        let (old_parent, old_name) = self.resolve_parent(old)?;
        let (new_parent, new_name) = self.resolve_parent(new)?;
        if old_parent == new_parent {
            let len = self.load_dir(old_parent)?;
            let Some(slot) = self.dir_find(len, old_name)? else {
                return Err(D2Error::NotFound);
            };
            let dirent = self.dirent_at(slot)?;
            if let Some(target_slot) = self.dir_find(len, new_name)? {
                let target = self.dirent_at(target_slot)?;
                let target_inode = self.read_inode(target.ino)?;
                if target_inode.kind != dirent.kind {
                    return Err(if target_inode.kind == INODE_TYPE_DIR {
                        D2Error::IsDir
                    } else {
                        D2Error::NotDir
                    });
                }
                self.replace_target(&target_inode)?;
                self.dir_put(target_slot, &Self::tombstone_dirent());
            }
            let inode = self.read_inode(dirent.ino)?;
            self.dir_put(slot, &Self::dirent_for(new_name, &inode));
            self.store_dir(old_parent, len)?;
        } else {
            // Two directory streams in one transaction: stage the old
            // parent's edit first, then the new parent's.
            let old_len = self.load_dir(old_parent)?;
            let Some(old_slot) = self.dir_find(old_len, old_name)? else {
                return Err(D2Error::NotFound);
            };
            let dirent = self.dirent_at(old_slot)?;
            let inode = self.read_inode(dirent.ino)?;
            self.dir_put(old_slot, &Self::tombstone_dirent());
            self.store_dir(old_parent, old_len)?;
            let new_len = self.load_dir(new_parent)?;
            if let Some(target_slot) = self.dir_find(new_len, new_name)? {
                let target = self.dirent_at(target_slot)?;
                let target_inode = self.read_inode(target.ino)?;
                if target_inode.kind != dirent.kind {
                    return Err(if target_inode.kind == INODE_TYPE_DIR {
                        D2Error::IsDir
                    } else {
                        D2Error::NotDir
                    });
                }
                self.replace_target(&target_inode)?;
                self.dir_put(target_slot, &Self::dirent_for(new_name, &inode));
            } else {
                let free = self.dir_free_slot(new_len)?;
                self.dir_put(free, &Self::dirent_for(new_name, &inode));
                self.store_dir(new_parent, new_len.max((free + 1) * 64))?;
            }
        }
        self.tx_commit()
    }

    /// Free a rename target's storage (same transaction).
    fn replace_target(&mut self, inode: &D2Inode) -> D2Result<()> {
        let mut doomed = *inode;
        if doomed.kind == INODE_TYPE_DIR {
            // Replacing a directory requires it empty (v1: a dirent
            // stream with no live entries).
            let len = self.load_dir(doomed.ino)?;
            for off in (0..len).step_by(64) {
                let mut img = [0u8; 64];
                img.copy_from_slice(&self.dir_buf[off..off + 64]);
                if D2DirentImage::decode(&img)?.live_name().is_some() {
                    return Err(D2Error::NameInvalid); // non-empty dir
                }
            }
        }
        self.shrink_inode(&mut doomed, 0)?;
        doomed.generation = doomed.generation.saturating_add(1);
        doomed.kind = INODE_TYPE_FREE;
        doomed.link_count = 0;
        doomed.size = 0;
        self.stage_inode(&doomed)?;
        Ok(())
    }

    /// Truncate the file at `path` to exactly `len` bytes (grow
    /// zero-fills the new blocks; shrink frees the tail blocks and
    /// zeroes the kept last block's tail).
    pub fn truncate(&mut self, path: &[u8], len: u64) -> D2Result<()> {
        self.tx_reset();
        let outcome = self.truncate_inner(path, len);
        if outcome.is_err() {
            self.tx_reset();
        }
        outcome
    }

    fn truncate_inner(&mut self, path: &[u8], len: u64) -> D2Result<()> {
        self.require_writable()?;
        let ino = self.resolve(path)?;
        let mut inode = self.read_inode(ino)?;
        if inode.kind == INODE_TYPE_DIR {
            return Err(D2Error::IsDir);
        }
        if len > inode.size {
            // Grow: allocate + zero-fill (explicit zero images — never
            // stale bytes from a previous occupant).
            let need = (len + 511) / 512;
            if need > inode.blocks() {
                self.grow_inode(&mut inode, need)?;
            }
            let zero = [0u8; SECTOR];
            for b in (inode.size / 512)..need {
                let lba = self.inode_block_lba(&inode, b)?;
                self.tx_stage(lba, zero)?;
            }
        } else {
            // Shrink: free tail blocks; zero the kept tail block's end.
            let keep = (len + 511) / 512;
            if keep < inode.blocks() {
                self.shrink_inode(&mut inode, keep)?;
            }
            if len % 512 != 0 {
                let lba = self.inode_block_lba(&inode, len / 512)?;
                let mut img = [0u8; SECTOR];
                self.read_sector(lba, &mut img)?;
                let at = (len % 512) as usize;
                img[at..].fill(0);
                self.tx_stage(lba, img)?;
            }
        }
        inode.size = len;
        self.stage_inode(&inode)?;
        self.tx_commit()
    }

    /// Stat a path: `(kind, size)`.
    pub fn stat(&mut self, path: &[u8]) -> D2Result<(u8, u64)> {
        let ino = self.resolve(path)?;
        let inode = self.read_inode(ino)?;
        Ok((inode.kind, inode.size))
    }

    /// List a directory into `out` (live entries only); returns the
    /// TOTAL live count (entries beyond `out.len()` are counted, not
    /// filled).
    pub fn list(&mut self, path: &[u8], out: &mut [D2Dirent]) -> D2Result<usize> {
        let ino = if path.is_empty() {
            self.geo.sb.root_inode
        } else {
            let resolved = self.resolve(path)?;
            let inode = self.read_inode(resolved)?;
            if inode.kind != INODE_TYPE_DIR {
                return Err(D2Error::NotDir);
            }
            resolved
        };
        let len = self.load_dir(ino)?;
        let mut total = 0usize;
        for off in (0..len).step_by(64) {
            let mut img = [0u8; 64];
            img.copy_from_slice(&self.dir_buf[off..off + 64]);
            let dirent = D2DirentImage::decode(&img)?;
            if let Some(name) = dirent.live_name() {
                let target = self.read_inode_raw(dirent.ino)?;
                if total < out.len() {
                    out[total] = D2Dirent {
                        name_len: name.len() as u8,
                        name: dirent.name,
                        kind: dirent.kind,
                        size: target.size,
                    };
                }
                total += 1;
            }
        }
        Ok(total)
    }

    /// The number of live open handles (diagnostics/tests).
    pub fn open_handle_count(&self) -> usize {
        self.handles.iter().filter(|h| h.is_some()).count()
    }

    /// Consume the filesystem and hand the store back (tests take the
    /// post-op device image this way; the server never needs it).
    pub fn into_store(self) -> S {
        self.store
    }

    /// Test-facing counters of the wrapped store when it exposes them
    /// (the fault-injection harness budgets its ordinals this way).
    pub fn store_counters(&self) -> (u64, u64) {
        self.store.counters()
    }
}
