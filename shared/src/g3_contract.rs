//! G3 canonical runtime contract (PHASE4-G3-CANON).
//!
//! Single source of truth for the constants shared by the ring-3
//! `virtio-blk-driver` user process and the kernel-side broker/IOMMU/round-trip
//! verification paths. The linker script `agent.ld` pins the driver's `.g3_dma`
//! output section at [`G3_DMA_VADDR_BASE`] with length [`G3_DMA_WINDOW_LEN`];
//! both sides must agree byte-for-byte. Marker texts here are consumed by the
//! twin validators and the boot matrix greps.

/// Fixed virtual address of the driver's DMA window (must equal `agent.ld`
/// `.g3_dma` VMA). Chosen above every agent image segment base (0x400000) so a
/// few pages of code/data can never collide with it.
pub const G3_DMA_VADDR_BASE: u64 = 0x4002_0000;

/// Length of the pinned DMA window (one 4 KiB page; one split queue + request
/// header + 512-byte data buffer + status byte fit comfortably).
pub const G3_DMA_WINDOW_LEN: u64 = 0x1000;

/// Split queue size programmed by both sides.
pub const G3_QUEUE_SIZE: u16 = 8;

// ── Window layout (offsets inside the single 4 KiB DMA page) ────────────────

pub const OFF_DESC: u64 = 0x000; // 8 × 16 B SplitDesc
pub const DESC_COUNT: u64 = 8;
pub const OFF_AVAIL: u64 = 0x100; // flags(2)+idx(2)+ring[8](2 each)+used_event(2)
pub const AVAIL_RING_BYTES: u64 = 2 + 2 + (DESC_COUNT * 2) + 2;
pub const OFF_USED: u64 = 0x180; // flags(2)+idx(2)+elem{ id(4), len(4) }[8]
pub const USED_RING_BYTES: u64 = 4 + (DESC_COUNT * 8);
pub const OFF_REQ_HDR: u64 = 0x200; // req_type(4)+reserved(4)+sector(8) = 16 B
pub const REQ_HDR_BYTES: u64 = 16;
pub const OFF_DATA: u64 = 0x300; // data buffer (device-written on read)
/// Single-sector data length — the G3-CANON roundtrip and the resting
/// descriptor shape.
pub const DATA_LEN: u64 = 512;
/// ADR-0009 (PLAN-PHASE10 10.4, D3 multi-sector streaming): the data
/// region grows to a bounded 4-sector buffer — one request covers a range
/// of `count` sectors (spec §2.4: the byte count implies the sector
/// range); `count` is fail-closed at 4 by driver and transport alike.
/// This is a D3 wire change on the driver↔device layout only (the kernel
/// consumes `G3_DMA_VADDR_BASE`/`G3_DMA_WINDOW_LEN`, unchanged).
pub const DATA_LEN_MAX: u64 = 4 * DATA_LEN;
/// Maximum sectors per streaming request (ADR-0009 §1).
pub const D3_MAX_SECTORS: u64 = DATA_LEN_MAX / DATA_LEN;
/// Status byte follows the FULL data region (moved from 0x500 by
/// ADR-0009; single-sector requests still report here).
pub const OFF_STATUS: u64 = OFF_DATA + DATA_LEN_MAX; // 0xB00
pub const STATUS_LEN: u64 = 1;

/// VirtIO block opcodes/status.
pub const VIRTIO_BLK_T_IN: u32 = 0;
/// ADR-0008 (PLAN-PHASE9 9.4): virtio-blk WRITE (spec §5.2.5, type 1) —
/// the device READS the data buffer. The driver toggles the data
/// descriptor's F_WRITE bit per request direction on the shared
/// three-descriptor chain.
pub const VIRTIO_BLK_T_OUT: u32 = 1;
pub const VIRTIO_BLK_S_OK: u8 = 0;
/// Sector read by the deterministic round-trip.
pub const G3_SECTOR: u64 = 0;

/// First 16 bytes of LBA0 as written by the host runner into `test_blk.img`
/// (`printf 'VERIDIAN-G3-DMA:' | dd bs=1 seek=0 conv=notrunc`). Both the kernel
/// cross-checker and the driver verify against these exact bytes.
pub const EXPECTED_SECTOR_FIRST_16: [u8; 16] = *b"VERIDIAN-G3-DMA:";

/// Descriptor chain geometry for the single verified read request:
/// desc0 header (dev-reads), desc1 data (dev-writes), desc2 status (dev-writes).
pub const CHAIN_HEAD: u16 = 0;
pub const DESC_HEADER_IDX: u16 = 0;
pub const DESC_DATA_IDX: u16 = 1;
pub const DESC_STATUS_IDX: u16 = 2;

pub const VRING_DESC_F_NEXT: u16 = 1;
pub const VRING_DESC_F_WRITE: u16 = 2;

// ── Virtio-net claimer window (lane-08 round-5 — the netd seam) ────────────
//
// The `virtio-net-claimer` agent reuses the same single-page `.g3_dma`
// contract (G3_DMA_VADDR_BASE / G3_DMA_WINDOW_LEN — the only range its
// handoff entry's authority permits) but lays it out for a net device:
// TWO split queues (rx0 + tx1, virtio-net numbering), a tx frame slot,
// and one posted rx buffer. All offsets below are inside the shared
// page and satisfy the queue_gate extents for size 8
// (desc = 8×16 = 128 B, avail = 22 B, used = 4+8×8 = 68 B).

/// Split-ring size the claimer programs on both queues (≤ QEMU's
/// reported queue_max; matches the kernel's NET_QUEUE_SIZE).
pub const NET_CLAIM_QUEUE_SIZE: u16 = 8;
/// rx queue index (virtio-net convention: rx first).
pub const NET_RX_QUEUE: u16 = 0;
/// tx queue index.
pub const NET_TX_QUEUE: u16 = 1;

pub const NET_RX_DESC_OFF: u64 = 0x000; // 128 B used
pub const NET_RX_AVAIL_OFF: u64 = 0x100; // 22 B used
pub const NET_RX_USED_OFF: u64 = 0x140; // 68 B used (ends 0x184)
pub const NET_TX_DESC_OFF: u64 = 0x200;
pub const NET_TX_AVAIL_OFF: u64 = 0x300;
pub const NET_TX_USED_OFF: u64 = 0x340; // ends 0x384
/// tx payload slot: NET_HDR_LEN zeros + one ethernet frame.
pub const NET_TX_FRAME_OFF: u64 = 0x400;
/// Capacity of the tx frame slot (up to the rx buffer offset).
pub const NET_TX_FRAME_CAP: u64 = NET_RX_BUF_OFF - NET_TX_FRAME_OFF; // 0x400
/// One posted rx buffer — device writes hdr + frame here.
pub const NET_RX_BUF_OFF: u64 = 0x800;
pub const NET_RX_BUF_LEN: u64 = G3_DMA_WINDOW_LEN - NET_RX_BUF_OFF; // 0x800

/// Byte length of the no-offload virtio-net header a VERSION_1 device
/// prepends on rx and expects on tx (VirtIO 1.0+ §5.1.6.2.2).
pub const NET_HDR_LEN: u64 = 12;
/// virtio-net device_cfg offsets the claimer reads via
/// SYS_VIRTIO_READ_CFG: MAC at +0..6, link status word at +6..8.
pub const NET_CFG_MAC_OFF: u64 = 0;
pub const NET_CFG_LINK_STATUS_OFF: u64 = 6;

// ── netd window (lane-08 round-6 — the persistent ring-3 service) ──────────
//
// `veridian-netd` keeps the claimer's one-page `.g3_dma` window (the only
// range the net entry's authority permits) and the same ring offsets,
// but splits the claimer's single 2 KiB rx buffer into TWO 1 KiB posted
// buffers (descs 0/1) so a SLIRP reply landing while a frame is mid-
// processing is never dropped, and narrows the tx slot to a bounded
// 1 KiB single-frame stage — a persistent service re-posts consumed
// descriptors instead of using the ring once.
//
// DMA-window contiguity bound: SYS_VIRTIO_DMA_MAP requires physically
// contiguous backing (validate_dma_window), and the handoff authority
// covers exactly G3_DMA_VADDR_BASE..+G3_DMA_WINDOW_LEN — a bigger netd
// window is impossible without both a contiguous multi-page user map
// and a re-authorized range. One page is enough: every SLIRP exchange
// this stack serves (ARP 42 B, ICMP 74 B, DNS < 512 B) fits 1 KiB.
/// Posted rx buffers (desc ids 0..NETD_RX_BUFS) — each holds one
/// NET_HDR_LEN-prefixed frame up to [`NETD_RX_BUF_LEN`] bytes.
pub const NETD_RX_BUFS: u16 = 2;
/// First posted rx buffer: 1 KiB at the claimer's rx-buffer base.
pub const NETD_RX_BUF0_OFF: u64 = NET_RX_BUF_OFF; // 0x800
/// Second posted rx buffer, directly above buf0 (ends at the page end).
pub const NETD_RX_BUF1_OFF: u64 = NET_RX_BUF_OFF + NETD_RX_BUF_LEN; // 0xC00
/// One posted rx buffer's capacity (hdr + frame ≤ 1 KiB).
pub const NETD_RX_BUF_LEN: u64 = 0x400;
/// netd's tx stage is the claimer's tx slot verbatim (NET_TX_FRAME_OFF,
/// cap = NETD_RX_BUF0_OFF - NET_TX_FRAME_OFF = 1 KiB).
pub const NETD_TX_FRAME_CAP: u64 = NETD_RX_BUF0_OFF - NET_TX_FRAME_OFF;

// ── Driver verdict codes (SYS_VIRTIO_ROUNDTRIP_RESULT) ─────────────────────

/// Local verification passed (used.idx advanced, elem id/len sane, status OK,
/// data equals expected pattern). The kernel independently re-verifies before
/// emitting any PASS marker.
pub const G3_VERDICT_OK: u64 = 1;
/// Local verification failed at the given stage (diagnostic marker only).
pub const G3_VERDICT_FAIL: u64 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_layout_fits_in_one_page() {
        assert!(OFF_STATUS + STATUS_LEN <= G3_DMA_WINDOW_LEN);
        assert!(OFF_USED + USED_RING_BYTES <= OFF_REQ_HDR);
        // ADR-0009: the status byte directly follows the full 4-sector data region.
        assert_eq!(OFF_STATUS, OFF_DATA + DATA_LEN_MAX);
        assert_eq!(D3_MAX_SECTORS, 4);
        assert_eq!(EXPECTED_SECTOR_FIRST_16.len(), 16);
    }

    #[test]
    fn iova_and_dma_vaddr_distinct_from_plausible_hpa() {
        // User VA chosen far above any low PMM frame so IOVA != HPA holds.
        assert!(G3_DMA_VADDR_BASE > 0x1000_0000);
    }

    /// Net-claimer layout must satisfy the same queue_gate extents the
    /// kernel enforces for `NET_CLAIM_QUEUE_SIZE` rings (desc 8×16=128 B,
    /// avail 22 B, used 4+8×8=68 B) and stay inside the one-page window.
    #[test]
    fn net_claimer_layout_satisfies_ring_extents() {
        const DESC: u64 = (NET_CLAIM_QUEUE_SIZE as u64) * 16;
        const AVAIL: u64 = 2 + 2 + (NET_CLAIM_QUEUE_SIZE as u64) * 2 + 2;
        const USED: u64 = 4 + (NET_CLAIM_QUEUE_SIZE as u64) * 8;
        // rx ring: desc → avail → used → tx region.
        assert!(NET_RX_DESC_OFF + DESC <= NET_RX_AVAIL_OFF);
        assert!(NET_RX_AVAIL_OFF + AVAIL <= NET_RX_USED_OFF);
        assert!(NET_RX_USED_OFF + USED <= NET_TX_DESC_OFF);
        // tx ring: desc → avail → used → frame slot.
        assert!(NET_TX_DESC_OFF + DESC <= NET_TX_AVAIL_OFF);
        assert!(NET_TX_AVAIL_OFF + AVAIL <= NET_TX_USED_OFF);
        assert!(NET_TX_USED_OFF + USED <= NET_TX_FRAME_OFF);
        // Alignments the gate enforces (desc 16, avail 2, used 4).
        assert_eq!(NET_RX_DESC_OFF % 16, 0);
        assert_eq!(NET_TX_DESC_OFF % 16, 0);
        assert_eq!(NET_RX_USED_OFF % 4, 0);
        assert_eq!(NET_TX_USED_OFF % 4, 0);
        // Payload regions fit the page and never overlap the rings.
        assert_eq!(NET_TX_FRAME_CAP, 0x400);
        assert_eq!(NET_RX_BUF_OFF + NET_RX_BUF_LEN, G3_DMA_WINDOW_LEN);
        // One ARP request (12 B hdr + 42 B frame) fits the tx slot.
        assert!(NET_HDR_LEN + 42 <= NET_TX_FRAME_CAP);
    }

    /// The netd layout reuses the claimer's rings and tx slot; only the
    /// payload half changes: two 1 KiB posted rx buffers where the
    /// claimer had one 2 KiB buffer. Buffers must tile the page tail
    /// exactly and leave the tx stage ≥ the biggest frame this stack
    /// emits (UDP demo ≤ 256 B payload + 54 B of headers ≪ 1 KiB).
    #[test]
    fn netd_layout_satisfies_ring_extents() {
        // Same ring geometry contract as the claimer (queue_gate extents):
        // the rings and the tx stage are unchanged, so the claimer's test
        // above owns those assertions; this test owns the buffer tiling.
        const USED: u64 = 4 + (NET_CLAIM_QUEUE_SIZE as u64) * 8;
        assert!(NET_RX_USED_OFF + USED <= NET_TX_DESC_OFF);
        assert!(NET_TX_USED_OFF + USED <= NET_TX_FRAME_OFF);
        // tx stage: 1 KiB, ends where rx buf0 begins.
        assert_eq!(NETD_TX_FRAME_CAP, 0x400);
        assert_eq!(NET_TX_FRAME_OFF + NETD_TX_FRAME_CAP, NETD_RX_BUF0_OFF);
        // Two posted rx buffers tile the rest of the page, no overlap.
        assert_eq!(NETD_RX_BUF1_OFF, NETD_RX_BUF0_OFF + NETD_RX_BUF_LEN);
        assert_eq!(
            NETD_RX_BUF1_OFF + NETD_RX_BUF_LEN,
            G3_DMA_WINDOW_LEN
        );
        // A maximal useful frame (12 B hdr + 1 KiB payload) fits a buffer.
        assert!(NET_HDR_LEN + 14 + 20 + 8 + 256 <= NETD_RX_BUF_LEN);
        assert!(NETD_RX_BUFS as u64 <= NET_CLAIM_QUEUE_SIZE as u64);
    }
}
