//! D2 persistent-storage wire constants (VRD2FS phase, ADR-0014).
//!
//! Self-versioned D2 v1: the virtio-blk feature/request bits the driver
//! negotiates through the amended `SYS_VIRTIO_SET_STATUS`/`DEVICE_INFO`
//! surface, and the on-disk format constants shared verbatim between
//! `crates/veridian-d2fs`, `tools/build_d2_disk.py`, and the vfs server's
//! D2 mount. Nothing here touches `g3_contract.rs` (the DMA window and its
//! offsets stay frozen verbatim); the D3 op additions this phase carries
//! live in `d3_contract.rs` beside their bands.
//!
//! The on-disk format itself is specified in
//! `kernel/docs/phase7/D2-PERSISTENT-FS.md`; this module pins only the
//! numbers two or more components must agree on.

// ── virtio-blk device features (device config words, spec §5.2.3) ────────

/// Device is read-only; the driver MUST NOT present writes (spec bit 5).
pub const VIRTIO_BLK_F_RO: u64 = 1 << 5;
/// Device supports the FLUSH request type (spec bit 9). The D2 journal's
/// commit point does not exist without a device barrier: the D2 mount
/// refuses fail-closed when this bit was not negotiated.
pub const VIRTIO_BLK_F_FLUSH: u64 = 1 << 9;

// ── virtio-blk request types / status beyond the g3 pair ─────────────────

/// FLUSH request type (spec §5.2.5 type 4): header-only chain
/// (header → status, no data descriptor); sector field MUST be 0.
pub const VIRTIO_BLK_T_FLUSH: u32 = 4;

// ── SYS_VIRTIO_DEVICE_INFO selectors (row 95, ADR-0014) ─────────────────

/// Selector 0: the feature word the kernel mirrored at FEATURES_OK
/// negotiation (0 before any negotiation leg ran on this device).
pub const VIRTIO_INFO_NEGOTIATED_FEATURES: u64 = 0;
/// Selector 1: read a u32 of the device config region at the 4-aligned
/// byte offset in `sub` (bounds-checked against the devcfg PCI cap).
pub const VIRTIO_INFO_DEVCFG_U32: u64 = 1;
/// Selector 2: read a u64 of the device config region at the 8-aligned
/// byte offset in `sub`.
pub const VIRTIO_INFO_DEVCFG_U64: u64 = 2;

// ── VRD2FS on-disk geometry (v1) ─────────────────────────────────────────

/// Sector size of every D2 image.
pub const D2_SECTOR_SIZE: usize = 512;
/// Superblock magic, primary and secondary copies (LBA 0 and LBA 1).
pub const D2_MAGIC: &[u8; 8] = b"VRD2FS\0\0";
/// Journal entry-header magic (sector A of each journaled block).
pub const D2_JENT_MAGIC: &[u8; 8] = b"VRD2JENT";
/// Journal commit-record magic.
pub const D2_JCMT_MAGIC: &[u8; 8] = b"VRD2JCMT";
/// The only v1 format version; a different major refuses the mount.
pub const D2_FORMAT_VERSION: u32 = 1;
/// Bytes per inode (128 = 4 per 512-byte sector — an inode never
/// straddles a sector boundary).
pub const D2_INODE_SIZE: usize = 128;
/// Inline extents per inode (each { start u32, blocks u32 }).
pub const D2_EXTENTS_MAX: usize = 10;
/// Dirent size inside a directory's content stream.
pub const D2_DIRENT_SIZE: usize = 64;
/// Longest single name component stored in a dirent (dirent bytes 16..64).
pub const D2_NAME_MAX: usize = 48;
/// Longest path accepted by the backend (bytes, without a trailing NUL).
pub const D2_PATH_MAX: usize = 128;
/// Bounded open-handle table per filesystem instance.
pub const D2_MAX_HANDLES: usize = 32;
/// One directory's dirent stream bound (`D2_DIRENT_SIZE` × 64 entries).
pub const D2_DIR_MAX_BYTES: usize = 4096;
/// Maximum sectors one journaled transaction may stage (sector
/// images); operations that would exceed it refuse `TxTooLarge`
/// BEFORE the first journal write. 24 covers the worst in-tree shape:
/// a cross-directory rename staging both directories' content blocks
/// (8 + 8) beside the inode/bitmap sectors.
pub const D2_TX_STAGE_SECTORS: usize = 24;

// ── Tagged pull framing (D3_OP_LOAD_TAGGED / NEXT_TAGGED) ────────────────

/// Data-class tag: every tagged data reply carries bit 63; the stream
/// control words (`D3_OP_DONE`/`D3_OP_ERR`) never do. Payload groups are
/// 7 bytes little-endian, so a tagged reply's value is at most
/// `0x80FF_FFFF_FFFF_FFFF` — strictly below `LAPSE_BAND_FLOOR`, never
/// colliding with the kernel's lapse band either.
pub const D3_TAGGED_BIT: u64 = 1 << 63;
/// Bytes of payload per tagged data reply.
pub const D3_TAGGED_GROUP_BYTES: usize = 7;

/// Encode a tagged data reply from a 7-byte group.
pub const fn d3_tag_data(group: [u8; 7]) -> u64 {
    let mut w: u64 = 0;
    let mut i = 0;
    while i < 7 {
        w |= (group[i] as u64) << (8 * i);
        i += 1;
    }
    w | D3_TAGGED_BIT
}

/// True when a pull reply is a tagged data word (vs. an untagged
/// terminator or a lapse word).
pub const fn d3_tag_is_data(word: u64) -> bool {
    word & D3_TAGGED_BIT != 0
}

/// Strip the tag and decode a tagged reply into its 7 payload bytes.
pub const fn d3_tag_payload(word: u64) -> [u8; 7] {
    let p = word & !D3_TAGGED_BIT;
    let mut out = [0u8; 7];
    let mut i = 0;
    while i < 7 {
        out[i] = ((p >> (8 * i)) & 0xff) as u8;
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syscall_abi::LAPSE_BAND_FLOOR;

    #[test]
    fn tagged_replies_never_collide_with_control_or_lapse_words() {
        // Every possible tagged data value sits strictly between the op
        // band and the lapse band: bit 63 set, top payload byte ≤ 0xFF in
        // bits 56..63 means value ≤ 0x80FF…, and DONE/ERR (≤ 0x39) plus
        // every lapse word (≥ LAPSE_BAND_FLOOR ≈ u64::MAX−20) are disjoint
        // from that range.
        let max_tagged = D3_TAGGED_BIT | 0x00ff_ffff_ffff_ffff;
        assert!(max_tagged < LAPSE_BAND_FLOOR);
        assert!(!d3_tag_is_data(crate::d3_contract::D3_OP_DONE));
        assert!(!d3_tag_is_data(crate::d3_contract::D3_OP_ERR));
        assert!(d3_tag_is_data(d3_tag_data([0; 7])));
        // The exact historical collision payload (word 0x35) round-trips
        // as a tagged data word, distinct from DONE.
        let mut g = [0u8; 7];
        g[0] = 0x35;
        let w = d3_tag_data(g);
        assert!(d3_tag_is_data(w));
        assert_ne!(w, crate::d3_contract::D3_OP_DONE);
        assert_eq!(d3_tag_payload(w), g);
    }

    #[test]
    fn tagged_roundtrip_all_byte_values() {
        for b in 0..=255u8 {
            let g = [b; 7];
            assert_eq!(d3_tag_payload(d3_tag_data(g)), g);
        }
    }

    #[test]
    fn format_constants_stay_self_consistent() {
        assert_eq!(D2_DIRENT_SIZE * 64, D2_DIR_MAX_BYTES);
        assert!(D2_NAME_MAX + 16 <= D2_DIRENT_SIZE);
        assert!(D2_EXTENTS_MAX * 8 + 32 <= D2_INODE_SIZE);
        assert_eq!(D2_MAGIC.len(), 8);
    }
}
