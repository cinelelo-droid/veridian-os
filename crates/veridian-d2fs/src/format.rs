//! VRD2FS on-disk codecs and geometry validation (D2 v1).
//!
//! Everything here is pure byte↔struct code over 512-byte sector
//! images; the fs engine stages these images through the journal. The
//! normative layout lives in `kernel/docs/phase7/D2-PERSISTENT-FS.md`;
//! `tools/build_d2_disk.py` mirrors it byte-for-byte (the host
//! `python_mkfs_image_mounts` test pins that parity).

use crate::{crc32, D2Error, D2Result, SECTOR};
use veridian_shared::d2_contract as d2c;

pub const SUPERBLOCK_COPIES: u64 = 2;
/// Offset of the CRC field inside the superblock.
const SB_CRC_OFF: usize = 96;
/// Bytes the superblock CRC covers.
const SB_CRC_SPAN: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2Superblock {
    pub format_version: u32,
    pub block_bytes: u32,
    pub total_blocks: u64,
    pub inode_table_start: u64,
    pub inode_count: u32,
    pub bitmap_start: u64,
    pub bitmap_blocks: u64,
    pub journal_start: u64,
    pub journal_blocks: u64,
    pub data_start: u64,
    pub root_inode: u32,
    pub flags: u32,
    pub fs_uuid: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2Geometry {
    pub sb: D2Superblock,
    pub inode_table_blocks: u64,
}

impl D2Superblock {
    pub fn encode(&self, out: &mut [u8; SECTOR]) {
        *out = [0u8; SECTOR];
        out[0..8].copy_from_slice(d2c::D2_MAGIC);
        out[8..12].copy_from_slice(&self.format_version.to_le_bytes());
        out[12..16].copy_from_slice(&self.block_bytes.to_le_bytes());
        out[16..24].copy_from_slice(&self.total_blocks.to_le_bytes());
        out[24..32].copy_from_slice(&self.inode_table_start.to_le_bytes());
        out[32..36].copy_from_slice(&self.inode_count.to_le_bytes());
        out[40..48].copy_from_slice(&self.bitmap_start.to_le_bytes());
        out[48..56].copy_from_slice(&self.bitmap_blocks.to_le_bytes());
        out[56..64].copy_from_slice(&self.journal_start.to_le_bytes());
        out[64..72].copy_from_slice(&self.journal_blocks.to_le_bytes());
        out[72..80].copy_from_slice(&self.data_start.to_le_bytes());
        out[80..84].copy_from_slice(&self.root_inode.to_le_bytes());
        out[84..88].copy_from_slice(&self.flags.to_le_bytes());
        out[88..96].copy_from_slice(&self.fs_uuid.to_le_bytes());
        let crc = crc32(&out[..SB_CRC_SPAN]);
        out[SB_CRC_OFF..SB_CRC_OFF + 4].copy_from_slice(&crc.to_le_bytes());
    }

    /// Decode + validate one superblock copy. `None` = not a valid
    /// D2 v1 superblock (bad magic, version, block size, or CRC).
    pub fn decode(sector: &[u8; SECTOR]) -> Option<D2Superblock> {
        if sector[0..8] != *d2c::D2_MAGIC {
            return None;
        }
        let crc_stored = u32::from_le_bytes(sector[SB_CRC_OFF..SB_CRC_OFF + 4].try_into().ok()?);
        if crc32(&sector[..SB_CRC_SPAN]) != crc_stored {
            return None;
        }
        let format_version = u32::from_le_bytes(sector[8..12].try_into().ok()?);
        let block_bytes = u32::from_le_bytes(sector[12..16].try_into().ok()?);
        if format_version != d2c::D2_FORMAT_VERSION || block_bytes != SECTOR as u32 {
            return None;
        }
        Some(D2Superblock {
            format_version,
            block_bytes,
            total_blocks: u64::from_le_bytes(sector[16..24].try_into().ok()?),
            inode_table_start: u64::from_le_bytes(sector[24..32].try_into().ok()?),
            inode_count: u32::from_le_bytes(sector[32..36].try_into().ok()?),
            bitmap_start: u64::from_le_bytes(sector[40..48].try_into().ok()?),
            bitmap_blocks: u64::from_le_bytes(sector[48..56].try_into().ok()?),
            journal_start: u64::from_le_bytes(sector[56..64].try_into().ok()?),
            journal_blocks: u64::from_le_bytes(sector[64..72].try_into().ok()?),
            data_start: u64::from_le_bytes(sector[72..80].try_into().ok()?),
            root_inode: u32::from_le_bytes(sector[80..84].try_into().ok()?),
            flags: u32::from_le_bytes(sector[84..88].try_into().ok()?),
            fs_uuid: u64::from_le_bytes(sector[88..96].try_into().ok()?),
        })
    }

    /// Cross-field geometry validation: containment, disjointness, and
    /// the exact bitmap cover. `Ok(geometry)` carries the derived
    /// inode-table block count.
    pub fn validate(&self, capacity_blocks: u64) -> D2Result<D2Geometry> {
        use D2Error::*;
        if self.total_blocks == 0 || self.total_blocks > capacity_blocks {
            return Err(GeometryMismatch);
        }
        if self.inode_count == 0 || self.inode_count as usize > 4096 {
            return Err(CorruptSuperblock);
        }
        if self.root_inode as usize >= self.inode_count as usize {
            return Err(CorruptSuperblock);
        }
        let inode_table_blocks =
            (self.inode_count as u64 * d2c::D2_INODE_SIZE as u64 + SECTOR as u64 - 1) / 512;
        let bitmap_needed = (self.total_blocks - self.data_start + 7) / 8;
        let bitmap_needed_blocks = (bitmap_needed + 511) / 512;
        let inode_table_end = self.inode_table_start + inode_table_blocks;
        let bitmap_end = self.bitmap_start + self.bitmap_blocks;
        let journal_end = self.journal_start + self.journal_blocks;
        // Regions ordered and disjoint, inside the image, journal with
        // room for at least one minimal transaction (2 entries + commit).
        if self.inode_table_start < SUPERBLOCK_COPIES
            || self.bitmap_start < inode_table_end
            || self.journal_start < bitmap_end
            || self.data_start < journal_end
            || self.data_start >= self.total_blocks
            || self.journal_blocks < 8
            || self.bitmap_blocks != bitmap_needed_blocks
        {
            return Err(CorruptSuperblock);
        }
        Ok(D2Geometry {
            sb: *self,
            inode_table_blocks,
        })
    }

    /// The bitmap bit index of block `lba`.
    pub fn bitmap_index(&self, lba: u64) -> u64 {
        lba - self.data_start
    }
}

// ── Inodes ───────────────────────────────────────────────────────────────

pub const INODE_TYPE_FREE: u8 = 0;
pub const INODE_TYPE_FILE: u8 = 1;
pub const INODE_TYPE_DIR: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2Inode {
    pub ino: u32,
    pub generation: u32,
    pub kind: u8,
    pub link_count: u32,
    pub size: u64,
    /// Dense, ascending, non-adjacent extents (allocator invariant).
    pub extents: [(u32, u32); d2c::D2_EXTENTS_MAX],
    pub ext_count: u32,
}

impl D2Inode {
    pub const fn free(ino: u32) -> Self {
        D2Inode {
            ino,
            generation: 0,
            kind: INODE_TYPE_FREE,
            link_count: 0,
            size: 0,
            extents: [(0, 0); d2c::D2_EXTENTS_MAX],
            ext_count: 0,
        }
    }

    pub fn blocks(&self) -> u64 {
        self.extents[..(self.ext_count as usize).min(d2c::D2_EXTENTS_MAX)]
            .iter()
            .map(|&(_, n)| u64::from(n))
            .sum()
    }

    pub fn encode(&self, out: &mut [u8; 128]) {
        *out = [0u8; 128];
        if self.kind == INODE_TYPE_FREE {
            // Free slots keep `ino` (self-check) and `generation` (the
            // stale-handle clock survives the free so a later occupant
            // of the slot mints a strictly newer generation); the rest
            // is zero.
            out[0..4].copy_from_slice(&self.ino.to_le_bytes());
            out[4..8].copy_from_slice(&self.generation.to_le_bytes());
            return;
        }
        out[0..4].copy_from_slice(&self.ino.to_le_bytes());
        out[4..8].copy_from_slice(&self.generation.to_le_bytes());
        out[8] = self.kind;
        out[12..16].copy_from_slice(&self.link_count.to_le_bytes());
        out[16..24].copy_from_slice(&self.size.to_le_bytes());
        out[24..28].copy_from_slice(&self.ext_count.to_le_bytes());
        for (i, &(start, blocks)) in self.extents.iter().enumerate() {
            let base = 32 + i * 8;
            out[base..base + 4].copy_from_slice(&start.to_le_bytes());
            out[base + 4..base + 8].copy_from_slice(&blocks.to_le_bytes());
        }
        let crc = crc32(&out[..112]);
        out[112..116].copy_from_slice(&crc.to_le_bytes());
    }

    /// Decode an inode image. Free slots are all-zero (the mkfs shape)
    /// OR carry `ino` + `generation` with everything else zero (the
    /// freed-by-unlink shape — the generation survives for stale-handle
    /// protection); a used inode must carry a matching CRC and the
    /// self `ino` field.
    pub fn decode(ino: u32, image: &[u8; 128]) -> D2Result<D2Inode> {
        let kind = image[8];
        if kind == INODE_TYPE_FREE {
            if image[9..16].iter().any(|&b| b != 0) || image[16..].iter().any(|&b| b != 0) {
                return Err(D2Error::CorruptMetadata);
            }
            let stored_ino = u32::from_le_bytes(image[0..4].try_into().unwrap());
            if stored_ino != 0 && stored_ino != ino {
                return Err(D2Error::CorruptMetadata);
            }
            return Ok(D2Inode {
                ino,
                generation: u32::from_le_bytes(image[4..8].try_into().unwrap()),
                kind: INODE_TYPE_FREE,
                link_count: 0,
                size: 0,
                extents: [(0, 0); d2c::D2_EXTENTS_MAX],
                ext_count: 0,
            });
        }
        let crc_stored = u32::from_le_bytes(image[112..116].try_into().unwrap());
        if crc32(&image[..112]) != crc_stored {
            return Err(D2Error::CorruptMetadata);
        }
        let self_ino = u32::from_le_bytes(image[0..4].try_into().unwrap());
        if self_ino != ino || (kind != INODE_TYPE_FILE && kind != INODE_TYPE_DIR) {
            return Err(D2Error::CorruptMetadata);
        }
        let ext_count = u32::from_le_bytes(image[24..28].try_into().unwrap());
        if ext_count as usize > d2c::D2_EXTENTS_MAX {
            return Err(D2Error::CorruptMetadata);
        }
        let mut extents = [(0u32, 0u32); d2c::D2_EXTENTS_MAX];
        for (i, extent) in extents.iter_mut().enumerate() {
            let base = 32 + i * 8;
            extent.0 = u32::from_le_bytes(image[base..base + 4].try_into().unwrap());
            extent.1 = u32::from_le_bytes(image[base + 4..base + 8].try_into().unwrap());
        }
        let inode = D2Inode {
            ino,
            generation: u32::from_le_bytes(image[4..8].try_into().unwrap()),
            kind,
            link_count: u32::from_le_bytes(image[12..16].try_into().unwrap()),
            size: u64::from_le_bytes(image[16..24].try_into().unwrap()),
            extents,
            ext_count,
        };
        if inode.extents[..ext_count as usize].iter().any(|&(_, n)| n == 0) {
            return Err(D2Error::CorruptMetadata);
        }
        Ok(inode)
    }
}

// ── Dirents (the 64-byte stream inside a directory's content) ───────────

pub const DIRENT_TOMBSTONE: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D2DirentImage {
    pub ino: u32,
    pub generation: u32,
    pub kind: u8,
    pub name_len: u8,
    pub name: [u8; d2c::D2_NAME_MAX],
}

impl D2DirentImage {
    pub fn live_name(&self) -> Option<&[u8]> {
        if self.ino == DIRENT_TOMBSTONE
            || self.name_len == 0
            || self.name_len as usize > d2c::D2_NAME_MAX
        {
            return None;
        }
        Some(&self.name[..self.name_len as usize])
    }

    pub fn encode(&self, out: &mut [u8; 64]) {
        *out = [0u8; 64];
        out[0..4].copy_from_slice(&self.ino.to_le_bytes());
        out[4..8].copy_from_slice(&self.generation.to_le_bytes());
        out[8] = self.kind;
        out[9] = self.name_len;
        out[16..16 + d2c::D2_NAME_MAX].copy_from_slice(&self.name);
    }

    /// Decode one dirent. A tombstone is `ino == 0` with an all-zero
    /// tail; anything inconsistent is corruption.
    pub fn decode(image: &[u8; 64]) -> D2Result<D2DirentImage> {
        let ino = u32::from_le_bytes(image[0..4].try_into().unwrap());
        let generation = u32::from_le_bytes(image[4..8].try_into().unwrap());
        let kind = image[8];
        let name_len = image[9];
        if image[10..16].iter().any(|&b| b != 0) {
            return Err(D2Error::CorruptMetadata);
        }
        if ino == DIRENT_TOMBSTONE {
            // Reserved bytes still zero; nothing else may be set.
            if image[4..].iter().any(|&b| b != 0) {
                return Err(D2Error::CorruptMetadata);
            }
            return Ok(D2DirentImage {
                ino,
                generation: 0,
                kind: 0,
                name_len: 0,
                name: [0; d2c::D2_NAME_MAX],
            });
        }
        if (kind != INODE_TYPE_FILE && kind != INODE_TYPE_DIR)
            || name_len == 0
            || name_len as usize > d2c::D2_NAME_MAX
        {
            return Err(D2Error::CorruptMetadata);
        }
        let mut name = [0u8; d2c::D2_NAME_MAX];
        name.copy_from_slice(&image[16..16 + d2c::D2_NAME_MAX]);
        if name[..name_len as usize].iter().any(|&b| b == 0) {
            return Err(D2Error::CorruptMetadata);
        }
        Ok(D2DirentImage {
            ino,
            generation,
            kind,
            name_len,
            name,
        })
    }
}

// ── Journal records ─────────────────────────────────────────────────────

/// Entry header sector (the payload is the NEXT sector).
pub const JENT_MAGIC_OFF: usize = 0;
pub const JENT_TX_OFF: usize = 8;
pub const JENT_INDEX_OFF: usize = 16;
pub const JENT_LBA_OFF: usize = 24;
pub const JENT_CRC_OFF: usize = 32;

pub fn encode_entry_header(
    out: &mut [u8; SECTOR],
    tx_id: u64,
    index: u64,
    target_lba: u64,
    data_crc: u32,
) {
    *out = [0u8; SECTOR];
    out[0..8].copy_from_slice(d2c::D2_JENT_MAGIC);
    out[8..16].copy_from_slice(&tx_id.to_le_bytes());
    out[16..24].copy_from_slice(&index.to_le_bytes());
    out[24..32].copy_from_slice(&target_lba.to_le_bytes());
    out[32..36].copy_from_slice(&data_crc.to_le_bytes());
}

/// Decode + validate an entry header. `None` = not a valid header
/// (magic/zero mismatch).
pub fn decode_entry_header(
    sector: &[u8; SECTOR],
) -> Option<(u64, u64, u64, u32)> {
    if sector[0..8] != *d2c::D2_JENT_MAGIC {
        return None;
    }
    if sector[36..].iter().any(|&b| b != 0) {
        return None;
    }
    Some((
        u64::from_le_bytes(sector[8..16].try_into().ok()?),
        u64::from_le_bytes(sector[16..24].try_into().ok()?),
        u64::from_le_bytes(sector[24..32].try_into().ok()?),
        u32::from_le_bytes(sector[32..36].try_into().ok()?),
    ))
}

pub const JCMT_MAGIC_OFF: usize = 0;
pub const JCMT_TX_OFF: usize = 8;
pub const JCMT_COUNT_OFF: usize = 16;
pub const JCMT_CRC_OFF: usize = 24;

pub fn encode_commit_record(out: &mut [u8; SECTOR], tx_id: u64, count: u64, entries_crc: u32) {
    *out = [0u8; SECTOR];
    out[0..8].copy_from_slice(d2c::D2_JCMT_MAGIC);
    out[8..16].copy_from_slice(&tx_id.to_le_bytes());
    out[16..24].copy_from_slice(&count.to_le_bytes());
    out[24..28].copy_from_slice(&entries_crc.to_le_bytes());
}

/// A commit record read back from the journal (magic validated; the
/// entries CRC is checked by the replay scan against the chain).
pub fn decode_commit_record(sector: &[u8; SECTOR]) -> Option<(u64, u64, u32)> {
    if sector[0..8] != *d2c::D2_JCMT_MAGIC {
        return None;
    }
    if sector[28..].iter().any(|&b| b != 0) {
        return None;
    }
    Some((
        u64::from_le_bytes(sector[8..16].try_into().ok()?),
        u64::from_le_bytes(sector[16..24].try_into().ok()?),
        u32::from_le_bytes(sector[24..28].try_into().ok()?),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superblock_roundtrip_and_crc_tamper() {
        let sb = D2Superblock {
            format_version: d2c::D2_FORMAT_VERSION,
            block_bytes: 512,
            total_blocks: 16384,
            inode_table_start: 2,
            inode_count: 256,
            bitmap_start: 66,
            bitmap_blocks: 4,
            journal_start: 70,
            journal_blocks: 64,
            data_start: 134,
            root_inode: 1,
            flags: 0,
            fs_uuid: 0x1234_5678_9abc_def0,
        };
        let mut img = [0u8; SECTOR];
        sb.encode(&mut img);
        assert_eq!(D2Superblock::decode(&img), Some(sb));
        // Any byte flip inside the CRC span breaks decode.
        img[40] ^= 0x01;
        assert_eq!(D2Superblock::decode(&img), None);
    }

    #[test]
    fn inode_roundtrip_and_crc_tamper() {
        let mut inode = D2Inode::free(7);
        inode.kind = INODE_TYPE_FILE;
        inode.generation = 3;
        inode.link_count = 1;
        inode.size = 768;
        inode.ext_count = 2;
        inode.extents[0] = (134, 1);
        inode.extents[1] = (140, 2);
        let mut img = [0u8; 128];
        inode.encode(&mut img);
        assert_eq!(D2Inode::decode(7, &img).unwrap(), inode);
        img[20] ^= 0x80; // inside the CRC span (size field)
        assert_eq!(D2Inode::decode(7, &img), Err(D2Error::CorruptMetadata));
        // A FREE slot keeps ino + generation; anything else set is
        // corruption; a wrong self-ino is corruption.
        let mut free_img = [0u8; 128];
        let mut free = D2Inode::free(8);
        free.generation = 5;
        free.encode(&mut free_img);
        let decoded = D2Inode::decode(8, &free_img).unwrap();
        assert_eq!(decoded.kind, INODE_TYPE_FREE);
        assert_eq!(decoded.generation, 5, "generation survives the free");
        free_img[16] = 1;
        assert_eq!(D2Inode::decode(8, &free_img), Err(D2Error::CorruptMetadata));
        assert_eq!(D2Inode::decode(9, &free_img), Err(D2Error::CorruptMetadata));
    }

    #[test]
    fn dirent_roundtrip_tombstone_and_tamper() {
        let mut d = D2DirentImage {
            ino: 9,
            generation: 1,
            kind: INODE_TYPE_FILE,
            name_len: 3,
            name: [0; d2c::D2_NAME_MAX],
        };
        d.name[..3].copy_from_slice(b"abc");
        let mut img = [0u8; 64];
        d.encode(&mut img);
        assert_eq!(D2DirentImage::decode(&img).unwrap(), d);
        img[10] = 1; // reserved byte set — corruption
        assert_eq!(D2DirentImage::decode(&img), Err(D2Error::CorruptMetadata));
    }

    #[test]
    fn journal_records_roundtrip() {
        let mut img = [0u8; SECTOR];
        encode_entry_header(&mut img, 5, 2, 0x1234, 0xdead_beef);
        assert_eq!(decode_entry_header(&img), Some((5, 2, 0x1234, 0xdead_beef)));
        img[100] = 1;
        assert_eq!(decode_entry_header(&img), None);
        encode_commit_record(&mut img, 5, 3, 0xcafe_f00d);
        assert_eq!(decode_commit_record(&img), Some((5, 3, 0xcafe_f00d)));
        img[400] = 1;
        assert_eq!(decode_commit_record(&img), None);
    }

    #[test]
    fn geometry_validation_matrix() {
        let base = D2Superblock {
            format_version: 1,
            block_bytes: 512,
            total_blocks: 16384,
            inode_table_start: 2,
            inode_count: 256,
            bitmap_start: 66,
            bitmap_blocks: 4,
            journal_start: 70,
            journal_blocks: 64,
            data_start: 134,
            root_inode: 1,
            flags: 0,
            fs_uuid: 42,
        };
        assert!(base.validate(16384).is_ok());
        assert_eq!(base.validate(16383), Err(D2Error::GeometryMismatch));
        let mut sb = base;
        sb.bitmap_blocks = 3; // wrong exact cover
        assert_eq!(sb.validate(16384), Err(D2Error::CorruptSuperblock));
        let mut sb = base;
        sb.journal_start = 60; // overlaps the bitmap
        assert_eq!(sb.validate(16384), Err(D2Error::CorruptSuperblock));
        let mut sb = base;
        sb.journal_blocks = 4; // below the minimal-transaction bound
        assert_eq!(sb.validate(16384), Err(D2Error::CorruptSuperblock));
        let mut sb = base;
        sb.root_inode = 256; // outside the table
        assert_eq!(sb.validate(16384), Err(D2Error::CorruptSuperblock));
    }
}
