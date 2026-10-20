//! # VirtIO-Net policy (lane-08 MVP)
//!
//! Pure, host-testable half of the virtio-net bring-up: device-id
//! classification, the feature-negotiation mask, the kernel DMA-window
//! layout the two virtqueues are programmed against, and the ARP-probe
//! frame builder/parser used for the tx/rx proof-of-life markers.
//!
//! The MMIO/IOMMU sequence that drives a real device lives in
//! [`crate::virtio::net_boot`] behind `virtio-net`; this module carries
//! zero `unsafe` and zero hardware access so the r01a host suite executes
//! the same arithmetic the boot path asserts.
//!
//! ## Deliberate scope cuts (fail-closed)
//!
//! * No checksum/TSO/GSO offload bits are ever requested — the tx header
//!   is the fixed 10-byte no-offload form and every frame we emit is
//!   complete on the wire.
//! * No `VIRTIO_NET_F_MRG_RXBUF` — every posted rx buffer is one
//!   descriptor sized for header + full ethernet frame.
//! * No `VIRTIO_NET_F_CTRL_VQ` / `F_MQ` — exactly two queues (rx0, tx1).
//! * MSI-X is armed (round-2) as evidence-only: entry 0 → vector 44,
//!   IRQ token 12, shared across config/rx/tx — but there is no ring-3
//!   consumer to park on a notification, so the interrupt proof is the
//!   per-token dispatch counter (deliveries observed inside
//!   `trigger_hardware_interrupt`). The used-ring poll remains the
//!   completion contract; a dead line degrades to the round-1 poll.

use crate::virtio::transport::{VirtioPciDevice, VIRTIO_PCI_VENDOR_ID};

/// Modern non-transitional VirtIO Network device ID (0x1040 + 1).
pub const VIRTIO_PCI_DEVICE_ID_NET: u16 = 0x1041;

/// Transitional VirtIO Network device ID (legacy/transitional).
pub const VIRTIO_PCI_DEVICE_ID_NET_TRANSITIONAL: u16 = 0x1000;

/// `true` when `device` is a VirtIO network function (modern or
/// transitional). The probe accepts both IDs; capability parsing +
/// feature negotiation are identical on the modern transport.
pub const fn is_virtio_net(device: &VirtioPciDevice) -> bool {
    device.vendor_id == VIRTIO_PCI_VENDOR_ID
        && (device.device_id == VIRTIO_PCI_DEVICE_ID_NET
            || device.device_id == VIRTIO_PCI_DEVICE_ID_NET_TRANSITIONAL)
}

// ── Feature negotiation ─────────────────────────────────────────────────────
//
// Bit numbers per VirtIO 1.1 §5.1.3 (net) + §2.1 reserved bits. Only the
// masked subset may ever appear in the driver's accepted-features dword —
// checksum offloads (CSUM, GUEST_CSUM, the TSO/UFO family, GUEST_ECN,
// HOST_ECN …) are deliberately absent: accepting them would make the
// device expect/emit csum-metadata the MVP stack never fills in, and a
// tx header with unpopulated csum fields produces silently corrupt frames.

/// bit 5 — device config carries a valid MAC address.
pub const VIRTIO_NET_F_MAC: u64 = 1 << 5;
/// bit 16 — device config carries a live link-status word.
pub const VIRTIO_NET_F_STATUS: u64 = 1 << 16;
/// bit 32 — VIRTIO_F_VERSION_1: mandatory on the modern transport.
pub const VIRTIO_F_VERSION_1: u64 = 1 << 32;
/// bit 33 — VIRTIO_F_IOMMU_PLATFORM: DMA addresses are IOVAs; required
/// for the VT-d translated path (`iommu_platform=on`).
pub const VIRTIO_F_IOMMU_PLATFORM: u64 = 1 << 33;

/// Every feature bit the net driver is willing to accept. ANDing the
/// device-offered mask with this yields the driver-accepted mask; any bit
/// outside it (checksum offloads, MRG_RXBUF bit 15, CTRL_VQ bit 17, MQ
/// bit 22, RING_EVENT_IDX bit 29, RING_PACKED bit 34, …) is ignored even
/// when the device offers it.
pub const NET_DRIVER_FEATURE_MASK: u64 =
    VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS | VIRTIO_F_VERSION_1 | VIRTIO_F_IOMMU_PLATFORM;

/// Why negotiation cannot proceed — each arm maps to a fail-closed
/// `[NET] FAIL reason=…` marker at the boot site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetFeatureError {
    /// The device did not offer VIRTIO_F_VERSION_1 — not a modern
    /// device; the transitional-legacy path is out of scope.
    NotModern,
    /// VIRTIO_NET_F_MAC was not offered: there is no trustworthy MAC to
    /// report, and emitting frames with a fabricated source address would
    /// make the `[NET] virtio-net found mac=` marker a lie.
    NoMac,
}

/// Compute the driver-accepted feature dword. Returns the intersection
/// of the device-offered `offered` with [`NET_DRIVER_FEATURE_MASK`];
/// refuses when a mandatory bit is missing.
pub fn negotiate_net_features(offered: u64) -> Result<u64, NetFeatureError> {
    let accepted = offered & NET_DRIVER_FEATURE_MASK;
    if accepted & VIRTIO_F_VERSION_1 == 0 {
        return Err(NetFeatureError::NotModern);
    }
    if accepted & VIRTIO_NET_F_MAC == 0 {
        return Err(NetFeatureError::NoMac);
    }
    Ok(accepted)
}

// ── Kernel DMA-window layout ────────────────────────────────────────────────
//
// One contiguous PMM block (order `NET_DMA_ORDER` = 16 KiB) holds both
// split rings, the tx frame (virtio-net header + ethernet frame), and the
// posted rx buffers. The whole block is mapped 1:1 IOVA→HPA in the net
// device's authorized DMA domain at `NET_DMA_IOVA_BASE` (distinct from
// the blk driver's `G3_DMA_VADDR_BASE` window so the two domains never
// alias an IOVA).

/// Buddy order for the DMA block: 4 pages = 16 KiB.
pub const NET_DMA_ORDER: usize = 2;
/// IOVA base of the net DMA window (also the authority range base).
pub const NET_DMA_IOVA_BASE: u64 = 0x6000_0000;
/// Window length: 16 KiB.
pub const NET_DMA_WINDOW_LEN: u64 = 0x4000;

/// Split-ring size programmed on both queues.
pub const NET_QUEUE_SIZE: u16 = 8;

/// rx queue index (VirtIO §5.1.2: rxq0 = 0, txq0 = 1).
pub const NET_RX_QUEUE: u16 = 0;
/// tx queue index.
pub const NET_TX_QUEUE: u16 = 1;

// Ring offsets inside the window (desc table 16B-aligned, avail 2B,
// used 4B — see `queue_gate::ring_extents` geometry; each region is
// padded generously so nothing abuts).
pub const RX_DESC_OFF: u64 = 0x000; // 8×16 = 128 B used
pub const RX_AVAIL_OFF: u64 = 0x100; // 22 B used
pub const RX_USED_OFF: u64 = 0x140; // 70 B used
pub const TX_DESC_OFF: u64 = 0x200;
pub const TX_AVAIL_OFF: u64 = 0x300;
pub const TX_USED_OFF: u64 = 0x340;
/// tx payload region: 10-byte virtio-net header, then the ethernet frame.
pub const TX_FRAME_OFF: u64 = 0x400;
/// Capacity of the tx payload region (header + frame ≤ 1 KiB; the ARP
/// probe is 52 B).
pub const TX_FRAME_CAP: u64 = RX_BUF_BASE - TX_FRAME_OFF; // 0x400
/// First posted rx buffer offset; buffers are `RX_BUF_LEN` apart.
pub const RX_BUF_BASE: u64 = 0x800;
/// Each rx buffer holds the 10-byte net header + a full 1518-byte frame
/// (rounded up; QEMU's SLIRP replies are ≤ a few hundred bytes).
pub const RX_BUF_LEN: u64 = 2048;
/// Number of rx buffers posted before tx (of the 8 descriptor slots).
pub const RX_POSTED: u16 = 4;

/// Byte length of the no-offload virtio-net header on a VERSION_1
/// device (VirtIO 1.0+ §5.1.6.2.2): the legacy 10-byte header gains a
/// trailing `num_buffers` le16 — for modern devices the field is always
/// present even without MRG_RXBUF. (QEMU empirically strips 12 bytes on
/// tx under VERSION_1: a 10-byte assumption shifts the wire frame left
/// by 2, which is exactly the malformed-pcap symptom.) Because the
/// driver only accepts VERSION_1 devices (see `negotiate_net_features`),
/// 12 is unconditional here.
pub const VIRTIO_NET_HDR_LEN: u64 = 12;

/// IOVA of rx buffer `i` (0-based).
pub const fn rx_buf_iova(i: u16) -> u64 {
    NET_DMA_IOVA_BASE + RX_BUF_BASE + (i as u64) * RX_BUF_LEN
}

/// `true` when the layout is internally consistent — every region inside
/// the window, no overlap between the tx payload region and the rx
/// buffers, and at least `RX_POSTED` buffers mapped. Checked at compile
/// time below and re-asserted in the host suite.
pub const fn layout_valid() -> bool {
    RX_USED_OFF + 4 + (NET_QUEUE_SIZE as u64) * 8 <= TX_DESC_OFF
        && TX_USED_OFF + 4 + (NET_QUEUE_SIZE as u64) * 8 <= TX_FRAME_OFF
        && RX_BUF_BASE + (RX_POSTED as u64) * RX_BUF_LEN <= NET_DMA_WINDOW_LEN
        && RX_POSTED <= NET_QUEUE_SIZE
        && RX_DESC_OFF % 16 == 0
        && TX_DESC_OFF % 16 == 0
        && RX_AVAIL_OFF % 2 == 0
        && TX_AVAIL_OFF % 2 == 0
        && RX_USED_OFF % 4 == 0
        && TX_USED_OFF % 4 == 0
}

const _: () = assert!(layout_valid());

// ── ARP probe frame ─────────────────────────────────────────────────────────
//
// The strongest host-reachable proof on QEMU user networking: SLIRP owns
// 10.0.2.2 (the virtual gateway/DHCP server) and answers ARP requests for
// it unconditionally — no DHCP state machine, no checksum offload, no
// external reachability required. The tx side emits a 42-byte broadcast
// ARP request; the rx side then observes SLIRP's reply (ethertype 0x0806)
// in a posted buffer.

/// Byte length of the ARP-request ethernet frame (14 eth + 28 arp).
pub const ARP_FRAME_LEN: usize = 42;
/// Ethernet broadcast destination.
pub const ETH_BROADCAST: [u8; 6] = [0xFF; 6];
/// Ethertype ARP.
pub const ETHERTYPE_ARP: u16 = 0x0806;
/// QEMU SLIRP's virtual gateway — the ARP target that always answers.
pub const SLIRP_GATEWAY_IP: [u8; 4] = [10, 0, 2, 2];

/// Build the ARP request frame: dst=broadcast, src=`src_mac`,
/// ethertype 0x0806; ARP htype=1 (ethernet), ptype=0x0800 (IPv4),
/// hlen=6, plen=4, oper=1 (request), sha=`src_mac`, spa=`sender_ip`
/// (a real sender — SLIRP answers canonical "who-has" requests and a
/// nonzero spa also lands us in its ARP table), tha=0,
/// tpa=`target_ip`.
pub fn build_arp_request(
    src_mac: &[u8; 6],
    sender_ip: [u8; 4],
    target_ip: [u8; 4],
) -> [u8; ARP_FRAME_LEN] {
    let mut f = [0u8; ARP_FRAME_LEN];
    // Ethernet header.
    f[0..6].copy_from_slice(&ETH_BROADCAST);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_ARP.to_be_bytes());
    // ARP payload (big-endian fields).
    f[14..16].copy_from_slice(&1u16.to_be_bytes()); // htype = ethernet
    f[16..18].copy_from_slice(&0x0800u16.to_be_bytes()); // ptype = IPv4
    f[18] = 6; // hlen
    f[19] = 4; // plen
    f[20..22].copy_from_slice(&1u16.to_be_bytes()); // oper = request
    f[22..28].copy_from_slice(src_mac); // sha
    f[28..32].copy_from_slice(&sender_ip); // spa
    // tha = 00:00:00:00:00:00 (already zeroed).
    f[38..42].copy_from_slice(&target_ip); // tpa
    f
}

/// Ethertype of a received frame inside a posted rx buffer. `buf` starts
/// at the virtio-net header; the ethernet frame follows at
/// `VIRTIO_NET_HDR_LEN`. Returns `None` when `len` cannot cover header +
/// ethernet header — the caller treats the completion as malformed, not
/// as the proof marker.
pub fn rx_frame_ethertype(buf: &[u8], len: usize) -> Option<u16> {
    let hdr = VIRTIO_NET_HDR_LEN as usize;
    if len < hdr + 14 || buf.len() < hdr + 14 {
        return None;
    }
    Some(u16::from_be_bytes([buf[hdr + 12], buf[hdr + 13]]))
}

// ── DHCP DISCOVER probe ─────────────────────────────────────────────────────
//
// The guaranteed reply on QEMU user networking: SLIRP's built-in BOOTP
// server answers a broadcast DHCPDISCOVER with a DHCPOFFER naming
// yiaddr=10.0.2.15 — no external reachability, no ARP-table edge cases.
// The frame below is a canonical minimal discover: IPv4/UDP with a real
// IP checksum (UDP checksum left 0 — legal for IPv4), BOOTP fixed fields,
// magic cookie, and options {53 discover, 55 PRL, ff end}.

/// Conventional SLIRP guest address (slirp dhcpstart default).
pub const SLIRP_GUEST_IP: [u8; 4] = [10, 0, 2, 15];
/// BOOTP fixed-field bytes (op..file inclusive).
const BOOTP_FIXED: usize = 236;
/// Byte length of the DHCP discover ethernet frame:
/// eth 14 + ip 20 + udp 8 + bootp 236 + cookie 4 + opts 10 = 292.
pub const DHCP_FRAME_LEN: usize = 14 + 20 + 8 + BOOTP_FIXED + 4 + 10;
/// UDP payload = bootp + cookie + options = 250; UDP len field = 258.
const DHCP_UDP_LEN: u16 = 8 + BOOTP_FIXED as u16 + 4 + 10;
/// IPv4 total-length field = 20 + UDP len = 278.
const DHCP_IP_LEN: u16 = 20 + DHCP_UDP_LEN;

/// RFC 1071 ones-complement checksum over `bytes` (used for the IPv4
/// header — the UDP checksum stays 0, which IPv4 permits).
pub fn ip_checksum(bytes: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut chunks = bytes.chunks_exact(2);
    for c in &mut chunks {
        sum = sum.wrapping_add(u16::from_be_bytes([c[0], c[1]]) as u32);
    }
    if let [last] = chunks.remainder() {
        sum = sum.wrapping_add((*last as u32) << 8);
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Build a minimal DHCP DISCOVER broadcast frame. `xid` is the BOOTP
/// transaction id. Ethernet dst=broadcast, src=`src_mac`; IPv4
/// 0.0.0.0 → 255.255.255.255 proto UDP; UDP 68→67 checksum 0; BOOTP op=1
/// htype=1 hlen=6 flags=broadcast, chaddr=`src_mac`; options
/// {53.1.discover, 55.4.{1,3,15,6}, end}.
pub fn build_dhcp_discover(src_mac: &[u8; 6], xid: u32) -> [u8; DHCP_FRAME_LEN] {
    let mut f = [0u8; DHCP_FRAME_LEN];
    // Ethernet.
    f[0..6].copy_from_slice(&ETH_BROADCAST);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&0x0800u16.to_be_bytes()); // IPv4
    // IPv4 header (offset 14, 20 B).
    let ip = 14;
    f[ip] = 0x45; // ver=4, ihl=5
    f[ip + 1] = 0; // tos
    f[ip + 2..ip + 4].copy_from_slice(&DHCP_IP_LEN.to_be_bytes());
    // id=0, flags/frag=0 (zeroed)
    f[ip + 8] = 64; // ttl
    f[ip + 9] = 17; // proto UDP
    // src 0.0.0.0 (zeroed), dst broadcast
    f[ip + 16..ip + 20].copy_from_slice(&[255, 255, 255, 255]);
    let csum = ip_checksum(&f[ip..ip + 20]);
    f[ip + 10..ip + 12].copy_from_slice(&csum.to_be_bytes());
    // UDP (offset 34, 8 B): 68 -> 67, csum 0.
    let udp = ip + 20;
    f[udp..udp + 2].copy_from_slice(&68u16.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&67u16.to_be_bytes());
    f[udp + 4..udp + 6].copy_from_slice(&DHCP_UDP_LEN.to_be_bytes());
    // BOOTP (offset 42).
    let b = udp + 8;
    f[b] = 1; // op BOOTREQUEST
    f[b + 1] = 1; // htype ethernet
    f[b + 2] = 6; // hlen
    // hops=0
    f[b + 4..b + 8].copy_from_slice(&xid.to_be_bytes());
    // secs=0, flags=broadcast
    f[b + 10..b + 12].copy_from_slice(&0x8000u16.to_be_bytes());
    // ciaddr/yiaddr/siaddr/giaddr = 0 (zeroed)
    f[b + 28..b + 34].copy_from_slice(src_mac); // chaddr[0..6]
    // sname[64] + file[128] zeroed
    // magic cookie + options (offset b + 236).
    let o = b + BOOTP_FIXED;
    f[o..o + 4].copy_from_slice(&[99, 130, 83, 99]);
    // 53 msg-type discover; 55 param-request-list {subnet,bcast,router,dns}
    f[o + 4..o + 14].copy_from_slice(&[53, 1, 1, 55, 4, 1, 3, 15, 6, 255]);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiation_accepts_only_mask_bits() {
        // Device offers everything; driver accepts only the mask.
        let accepted = negotiate_net_features(u64::MAX).unwrap();
        assert_eq!(accepted, NET_DRIVER_FEATURE_MASK);
    }

    #[test]
    fn negotiation_refuses_missing_version1() {
        assert_eq!(
            negotiate_net_features(VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS),
            Err(NetFeatureError::NotModern)
        );
    }

    #[test]
    fn negotiation_refuses_missing_mac() {
        assert_eq!(
            negotiate_net_features(VIRTIO_F_VERSION_1 | VIRTIO_F_IOMMU_PLATFORM),
            Err(NetFeatureError::NoMac)
        );
    }

    #[test]
    fn arp_frame_is_well_formed() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = build_arp_request(&mac, SLIRP_GUEST_IP, SLIRP_GATEWAY_IP);
        assert_eq!(&f[0..6], &[0xFF; 6]);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[12..14], &[0x08, 0x06]);
        assert_eq!(&f[20..22], &[0x00, 0x01]);
        assert_eq!(&f[22..28], &mac);
        assert_eq!(&f[28..32], &[10, 0, 2, 15]);
        assert_eq!(&f[38..42], &[10, 0, 2, 2]);
    }

    #[test]
    fn dhcp_discover_is_well_formed() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = build_dhcp_discover(&mac, 0x3903_F326);
        assert_eq!(f.len(), 292);
        assert_eq!(&f[0..6], &[0xFF; 6]);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[12..14], &[0x08, 0x00]);
        // IPv4: ver/ihl, proto UDP, dst broadcast, checksum self-consistent.
        assert_eq!(f[14], 0x45);
        assert_eq!(f[23], 17);
        assert_eq!(&f[30..34], &[255, 255, 255, 255]);
        // Recomputing over the header (with the checksum field present)
        // must yield 0 — the wire is the proof.
        assert_eq!(ip_checksum(&f[14..34]), 0);
        // UDP ports + bootp op + magic cookie + discover option.
        assert_eq!(&f[34..38], &[0, 68, 0, 67]);
        assert_eq!(f[42], 1);
        assert_eq!(&f[42 + 28..42 + 34], &mac);
        assert_eq!(&f[278..282], &[99, 130, 83, 99]);
        assert_eq!(&f[282..285], &[53, 1, 1]);
        assert_eq!(f[291], 255);
    }

    #[test]
    fn rx_ethertype_requires_full_header() {
        let mut buf = [0u8; 64];
        buf[24] = 0x08; // hdr(12) + ethertype hi
        buf[25] = 0x06;
        assert_eq!(rx_frame_ethertype(&buf, 26), Some(0x0806));
        assert_eq!(rx_frame_ethertype(&buf, 13), None);
        assert_eq!(rx_frame_ethertype(&buf[..12], 26), None);
    }
}
