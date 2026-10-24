//! # VirtIO-Net policy (lane-08)
//!
//! Pure, host-testable half of the virtio-net bring-up: device-id
//! classification, the feature-negotiation mask, the kernel DMA-window
//! layout the two virtqueues are programmed against, and the wire
//! builders/parsers the IP proof rounds use — ARP probe, DHCP
//! discover/offer, ICMP echo round-trip (round-3), and the DNS-over-UDP
//! query/response exchange (round-4).
//!
//! The MMIO/IOMMU sequence that drives a real device lives in
//! [`crate::virtio::net_boot`] behind `virtio-net`; this module carries
//! zero `unsafe` and zero hardware access so the r01a host suite executes
//! the same arithmetic the boot path asserts.
//!
//! ## Deliberate scope cuts (fail-closed)
//!
//! * No checksum/TSO/GSO offload bits are ever requested — the tx header
//!   is the fixed 12-byte no-offload form VERSION_1 requires and every
//!   frame we emit is complete on the wire.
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

/// Feature-accept mask `SYS_VIRTIO_SET_STATUS` may write for a ring-3
/// session on `device` (lane-08 round-5). Non-net devices keep the
/// transport-only pair (VERSION_1 | IOMMU_PLATFORM) the blk claimer was
/// proven against; a virtio-net device additionally accepts MAC|STATUS
/// — the bits whose config-window reads
/// (`SYS_VIRTIO_READ_CFG`: MAC at device_cfg+0..6, link status at +6..8)
/// are the claimer's ownership evidence. Nothing outside
/// NET_DRIVER_FEATURE_MASK can ever be accepted — offloads the
/// MVP never fills would silently corrupt frames.
pub const fn claim_feature_mask(device: &VirtioPciDevice) -> u64 {
    if is_virtio_net(device) {
        NET_DRIVER_FEATURE_MASK
    } else {
        VIRTIO_F_VERSION_1 | VIRTIO_F_IOMMU_PLATFORM
    }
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
/// tx payload region: 12-byte virtio-net header, then the ethernet frame.
pub const TX_FRAME_OFF: u64 = 0x400;
/// Capacity of the tx payload region (header + frame ≤ 3 KiB; the ARP
/// probe is 54 B with the header, the DNS query ≤ ~134 B).
pub const TX_FRAME_CAP: u64 = RX_BUF_BASE - TX_FRAME_OFF; // 0xC00
/// First posted rx buffer offset; buffers are `RX_BUF_LEN` apart.
/// Round-4 moved this 0x800→0x1000: the tx region grew to 3 KiB so the
/// DNS query gets a dedicated slot (TX_SLOT_DNS) without aliasing the
/// still-live DHCP payload; rx buffers now occupy 0x1000..0x3000, well
/// inside the 16 KiB window.
pub const RX_BUF_BASE: u64 = 0x1000;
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

/// Validate one rx used-ring element written by the DEVICE and locate its
/// frame inside the DMA window: `(buffer id, window offset of the ethernet
/// frame, frame length)`. `None` when `id` does not name one of the
/// `RX_POSTED` buffers the driver posted.
///
/// Both fields are untrusted. The id is checked at its full 32-bit width
/// BEFORE it scales an offset: the earlier inline form tested
/// `(id as u16) < RX_POSTED` but computed the offset from the untruncated
/// `id`, so `id = 0x1_0000` passed the check and pointed the frame copy
/// ~128 MiB past the 16 KiB window (found while wiring phase4-fuzz
/// `virtio_net_rx_fuzz`; that target now pins this contract). The frame
/// length is clamped to the caller's
/// copy buffer and to the posted buffer's capacity.
pub fn rx_used_buffer(id: u32, len: u32, frame_cap: usize) -> Option<(u16, u64, usize)> {
    let buf = u16::try_from(id).ok().filter(|&b| b < RX_POSTED)?;
    let room = (RX_BUF_LEN - VIRTIO_NET_HDR_LEN) as usize;
    let flen = usize::try_from(len)
        .unwrap_or(usize::MAX)
        .saturating_sub(VIRTIO_NET_HDR_LEN as usize)
        .min(frame_cap)
        .min(room);
    Some((
        buf,
        RX_BUF_BASE + u64::from(buf) * RX_BUF_LEN + VIRTIO_NET_HDR_LEN,
        flen,
    ))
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

/// Add `bytes` to a running RFC 1071 ones-complement sum (big-endian
/// u16 words; a trailing odd byte pads into the high half of the final
/// word). Segments are concatenated in order — keep every segment
/// before the last even-length so the pad lands exactly at the end.
fn csum_words(mut sum: u32, bytes: &[u8]) -> u32 {
    let mut chunks = bytes.chunks_exact(2);
    for c in &mut chunks {
        sum = sum.wrapping_add(u16::from_be_bytes([c[0], c[1]]) as u32);
    }
    if let [last] = chunks.remainder() {
        sum = sum.wrapping_add((*last as u32) << 8);
    }
    sum
}

/// Fold a running sum to its 16-bit ones-complement residue.
fn csum_fold(mut sum: u32) -> u16 {
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    sum as u16
}

/// RFC 1071 ones-complement checksum over `bytes` (used for the IPv4
/// header and the ICMP message).
pub fn ip_checksum(bytes: &[u8]) -> u16 {
    !csum_fold(csum_words(0, bytes))
}

/// RFC 768 UDP checksum: the IPv4 pseudo-header (src, dst, zero+proto,
/// udp length) plus `udp` — the whole datagram, header included. The
/// checksum field is whatever is on the wire: the builder computes this
/// with the field zeroed then writes `0xFFFF` if it comes out 0 (a
/// transmitted 0x0000 means "no checksum"); a *received* datagram is
/// valid when this returns 0 (the field folds the total to -0).
pub fn udp_checksum(src_ip: [u8; 4], dst_ip: [u8; 4], udp: &[u8]) -> u16 {
    let mut sum = csum_words(0, &src_ip);
    sum = csum_words(sum, &dst_ip);
    sum = sum.wrapping_add(0x0011); // zero byte + proto 17
    sum = sum.wrapping_add(udp.len() as u32);
    sum = csum_words(sum, udp);
    !csum_fold(sum)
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

// ── Round-3: IP-layer proof (DHCP OFFER parse + ICMP echo round-trip) ───────
//
// Closing an honest IP loop on SLIRP instead of "frames moved":
//
//   1. rx-parse SLIRP's DHCPOFFER (eth 0x0800 → IPv4/UDP 67→68 → BOOTP
//      op=2) — the offered yiaddr + gateway become the ping endpoints.
//   2. tx a real ICMPv4 echo-request to the gateway (IPv4 + ICMP
//      checksums computed here — `ip_checksum`), rx-parse the
//      echo-REPLY and validate src ip == offered gw.
//   3. ARP honesty: the echo request's dst MAC prefers the gateway MAC
//      observed in SLIRP's ARP reply; [`SLIRP_GATEWAY_MAC`] is the
//      documented fallback (SLIRP hard-wires 52:55:0a:00:02:02 on
//      10.0.2.2). An ARP request aimed at our address is answered with a
//      real ARP reply so SLIRP can resolve us even if its cache missed
//      our original probe.
//
// Everything below stays pure byte arithmetic over a frame slice — the
// r01a host suite runs the same code the boot path asserts on.

/// QEMU SLIRP's fixed gateway MAC (the emulated router on 10.0.2.2).
/// Used only when no ARP reply was observed to pin it.
pub const SLIRP_GATEWAY_MAC: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];

/// BOOTP transaction id the DISCOVER was sent with — an OFFER is ours
/// only when its xid matches (SLIRP echoes it back).
pub const DHCP_XID: u32 = 0x3903_F326;

/// Ethertype IPv4.
pub const ETHERTYPE_IPV4: u16 = 0x0800;

/// tx-region slot offsets inside the 3 KiB tx payload region
/// (`TX_FRAME_OFF..+TX_FRAME_CAP`): ARP request (54 B), DHCP discover
/// (304 B — the only slot wider than 0x100), ARP reply (54 B), ICMP
/// echo request (86 B), DNS query (≤ 134 B). Non-overlapping and
/// in-bounds, asserted by the `tx_slots_fit_region` host test.
pub const TX_SLOT_ARP_REQ: u64 = 0x000;
pub const TX_SLOT_DHCP: u64 = 0x200;
pub const TX_SLOT_ARP_REPLY: u64 = 0x340;
pub const TX_SLOT_ICMP: u64 = 0x380;
pub const TX_SLOT_DNS: u64 = 0x800;

/// Ethertype of a frame whose first byte is the ethernet dst MAC
/// (callers pass the rx buffer *past* the virtio-net header).
pub fn frame_ethertype(frame: &[u8]) -> Option<u16> {
    if frame.len() < 14 {
        return None;
    }
    Some(u16::from_be_bytes([frame[12], frame[13]]))
}

/// Parsed+validated IPv4 header view over a frame that starts at the
/// ethernet header: `(ihl_bytes, proto, src_ip, dst_ip, total_len)`.
/// Refuses non-IPv4, truncated, or checksum-invalid headers — a frame
/// that fails here is malformed, not evidence.
fn ipv4_header(frame: &[u8]) -> Option<(usize, u8, [u8; 4], [u8; 4], usize)> {
    if frame.len() < 14 + 20 {
        return None;
    }
    if frame_ethertype(frame) != Some(ETHERTYPE_IPV4) {
        return None;
    }
    if frame[14] >> 4 != 4 {
        return None;
    }
    let ihl = ((frame[14] & 0x0F) as usize) * 4;
    if ihl < 20 || frame.len() < 14 + ihl {
        return None;
    }
    let total = u16::from_be_bytes([frame[16], frame[17]]) as usize;
    // total_len must cover its own header and fit inside the rx frame.
    if total < ihl || frame.len() < 14 + total {
        return None;
    }
    // Ones-complement over the header including its checksum field
    // must fold to zero — the wire proof the header arrived intact.
    if ip_checksum(&frame[14..14 + ihl]) != 0 {
        return None;
    }
    Some((
        ihl,
        frame[14 + 9],
        [frame[26], frame[27], frame[28], frame[29]],
        [frame[30], frame[31], frame[32], frame[33]],
        total,
    ))
}

/// A parsed ARP packet (frame starts at the ethernet header). IPv4-over-
/// ethernet shape only — htype=1/ptype=0x0800/hlen=6/plen=4 or `None`.
pub struct ArpPacket {
    /// oper: 1=request, 2=reply.
    pub oper: u16,
    /// sender hardware + protocol address.
    pub sha: [u8; 6],
    pub spa: [u8; 4],
    /// target hardware + protocol address.
    pub tha: [u8; 6],
    pub tpa: [u8; 4],
}

/// Parse an ARP frame; `None` unless it is a well-formed
/// ethernet/IPv4 ARP packet of at least the canonical 42 bytes.
pub fn parse_arp(frame: &[u8]) -> Option<ArpPacket> {
    if frame.len() < ARP_FRAME_LEN {
        return None;
    }
    if frame_ethertype(frame) != Some(ETHERTYPE_ARP) {
        return None;
    }
    let htype = u16::from_be_bytes([frame[14], frame[15]]);
    let ptype = u16::from_be_bytes([frame[16], frame[17]]);
    if htype != 1 || ptype != ETHERTYPE_IPV4 || frame[18] != 6 || frame[19] != 4 {
        return None;
    }
    let mut sha = [0u8; 6];
    let mut tha = [0u8; 6];
    sha.copy_from_slice(&frame[22..28]);
    tha.copy_from_slice(&frame[32..38]);
    Some(ArpPacket {
        oper: u16::from_be_bytes([frame[20], frame[21]]),
        sha,
        spa: [frame[28], frame[29], frame[30], frame[31]],
        tha,
        tpa: [frame[38], frame[39], frame[40], frame[41]],
    })
}

/// Build a unicast ARP reply: dst=`dst_mac`, oper=2, sha/spa = our
/// mac/ip, tha/tpa = the requester's. Our IP is the DHCP-offered yiaddr
/// when known, else the SLIRP guest constant (SLIRP only ever probes
/// 10.0.2.15 on this fabric).
pub fn build_arp_reply(
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_mac: &[u8; 6],
    dst_ip: [u8; 4],
) -> [u8; ARP_FRAME_LEN] {
    let mut f = build_arp_request(src_mac, src_ip, dst_ip);
    // Retarget the ethernet header + flip oper + fill tha.
    f[0..6].copy_from_slice(dst_mac);
    f[20..22].copy_from_slice(&2u16.to_be_bytes()); // oper = reply
    f[32..38].copy_from_slice(dst_mac); // tha
    f
}

/// What the DHCPOFFER told us: the leased address and the gateway to
/// ping (router option / siaddr / packet source — first truth wins).
pub struct DhcpOffer {
    /// yiaddr — the lease SLIRP granted us (10.0.2.5-ish; QEMU default
    /// dhcpstart yields 10.0.2.15).
    pub yiaddr: [u8; 4],
    /// The gateway the offer names (option 3 router preferred, then a
    /// nonzero siaddr, then the IP source the reply came from).
    pub gateway: [u8; 4],
}

/// Parse a DHCPOFFER out of an IPv4 frame (starts at the ethernet
/// header). Strict: IPv4 checksum-verified header, UDP 67→68, BOOTP
/// op=2, xid == `want_xid`, nonzero yiaddr. The option parser runs only
/// when the magic cookie is present (older SLIRP emits a bare BOOTP
/// reply — still a valid offer); when option 53 appears it must say
/// OFFER (2). `None` on anything else.
pub fn parse_dhcp_offer(frame: &[u8], want_xid: u32) -> Option<DhcpOffer> {
    let (ihl, proto, src_ip, _dst, total) = ipv4_header(frame)?;
    if proto != 17 {
        return None; // UDP
    }
    let udp = 14 + ihl;
    if total < ihl + 8 {
        return None;
    }
    if u16::from_be_bytes([frame[udp], frame[udp + 1]]) != 67
        || u16::from_be_bytes([frame[udp + 2], frame[udp + 3]]) != 68
    {
        return None;
    }
    let b = udp + 8; // bootp fixed fields
    if total < ihl + 8 + BOOTP_FIXED {
        return None;
    }
    if frame[b] != 2 {
        return None; // BOOTREPLY
    }
    if u32::from_be_bytes([frame[b + 4], frame[b + 5], frame[b + 6], frame[b + 7]]) != want_xid {
        return None;
    }
    let yiaddr = [frame[b + 16], frame[b + 17], frame[b + 18], frame[b + 19]];
    if yiaddr == [0; 4] {
        return None;
    }
    let siaddr = [frame[b + 20], frame[b + 21], frame[b + 22], frame[b + 23]];

    // Options live at b+236 past the cookie; bounded by the IP end.
    let ip_end = 14 + total;
    let mut router: Option<[u8; 4]> = None;
    if frame.len() >= b + BOOTP_FIXED + 4
        && frame[b + BOOTP_FIXED..b + BOOTP_FIXED + 4] == [99, 130, 83, 99]
    {
        let mut i = b + BOOTP_FIXED + 4;
        while i < ip_end {
            let opt = frame[i];
            if opt == 255 {
                break;
            }
            if opt == 0 {
                i += 1;
                continue;
            }
            if i + 1 >= ip_end {
                break;
            }
            let l = frame[i + 1] as usize;
            if i + 2 + l > ip_end {
                break;
            }
            if opt == 53 && l >= 1 && frame[i + 2] != 2 {
                return None; // DHCP message that is not an OFFER
            }
            if opt == 3 && l >= 4 && router.is_none() {
                router = Some([frame[i + 2], frame[i + 3], frame[i + 4], frame[i + 5]]);
            }
            i += 2 + l;
        }
    }
    let gateway = match router {
        Some(r) => r,
        None if siaddr != [0; 4] => siaddr,
        None => src_ip,
    };
    Some(DhcpOffer { yiaddr, gateway })
}

/// ICMP echo id for our request (arbitrary, matched on the reply).
pub const ICMP_ECHO_ID: u16 = 0x5608;
/// ICMP echo payload — 32 B keeps the frame ≥ the 60-byte ethernet min.
pub const ICMP_PAYLOAD_LEN: usize = 32;
/// Byte length of the ICMP echo-request ethernet frame:
/// eth 14 + ip 20 + icmp 8 + payload 32 = 74.
pub const ICMP_FRAME_LEN: usize = 14 + 20 + 8 + ICMP_PAYLOAD_LEN;

/// Build a complete ICMPv4 echo-request frame: dst/src MAC, IPv4
/// `src_ip`→`dst_ip` ttl=64 proto=1 (real header checksum), ICMP
/// type=8 code=0 id=[`ICMP_ECHO_ID`] seq=`seq` (real message checksum),
/// payload = repeating 0x10.. ramp.
pub fn build_icmp_echo_request(
    dst_mac: &[u8; 6],
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    seq: u16,
) -> [u8; ICMP_FRAME_LEN] {
    let mut f = [0u8; ICMP_FRAME_LEN];
    f[0..6].copy_from_slice(dst_mac);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    let ip = 14;
    f[ip] = 0x45;
    f[ip + 2..ip + 4]
        .copy_from_slice(&((20 + 8 + ICMP_PAYLOAD_LEN) as u16).to_be_bytes());
    f[ip + 8] = 64; // ttl
    f[ip + 9] = 1; // proto ICMP
    f[ip + 12..ip + 16].copy_from_slice(&src_ip);
    f[ip + 16..ip + 20].copy_from_slice(&dst_ip);
    let csum = ip_checksum(&f[ip..ip + 20]);
    f[ip + 10..ip + 12].copy_from_slice(&csum.to_be_bytes());
    let ic = ip + 20;
    f[ic] = 8; // echo request
    f[ic + 4..ic + 6].copy_from_slice(&ICMP_ECHO_ID.to_be_bytes());
    f[ic + 6..ic + 8].copy_from_slice(&seq.to_be_bytes());
    for (i, b) in f[ic + 8..ic + 8 + ICMP_PAYLOAD_LEN].iter_mut().enumerate() {
        *b = 0x10 + (i as u8 & 0x2F);
    }
    let csum = ip_checksum(&f[ic..ic + 8 + ICMP_PAYLOAD_LEN]);
    f[ic + 2..ic + 4].copy_from_slice(&csum.to_be_bytes());
    f
}

/// A validated ICMP echo reply to our request.
pub struct IcmpEchoReply {
    /// IPv4 source of the reply — the caller validates it against the
    /// offered gateway.
    pub src_ip: [u8; 4],
    /// ICMP sequence echoed back.
    pub seq: u16,
    /// IPv4 TTL the reply carried.
    pub ttl: u8,
}

/// Parse an ICMP echo-REPLY frame (starts at the ethernet header):
/// checksum-verified IPv4 header, proto 1, ICMP type=0, id ==
/// `want_id`, and a valid ICMP message checksum. `None` on anything
/// else — including an echo *request* (type 8) or a mismatched id.
pub fn parse_icmp_echo_reply(frame: &[u8], want_id: u16) -> Option<IcmpEchoReply> {
    let (ihl, proto, src_ip, _dst, total) = ipv4_header(frame)?;
    if proto != 1 {
        return None;
    }
    let ic = 14 + ihl;
    if total < ihl + 8 {
        return None;
    }
    if frame[ic] != 0 || frame[ic + 1] != 0 {
        return None; // type echo-reply, code 0
    }
    if u16::from_be_bytes([frame[ic + 4], frame[ic + 5]]) != want_id {
        return None;
    }
    // The whole ICMP message must checksum to zero — the reply's own
    // checksum field included (bounded by the IP total length so a
    // padded ethernet tail can't fake it).
    if ip_checksum(&frame[ic..14 + total]) != 0 {
        return None;
    }
    Some(IcmpEchoReply {
        src_ip,
        seq: u16::from_be_bytes([frame[ic + 6], frame[ic + 7]]),
        ttl: frame[14 + 8],
    })
}

// ── Round-4: UDP service round-trip — DNS query → parsed response ───────────
//
// Round-3 proved host/guest IP (DHCP lease facts + a ping). Round-4
// closes a real UDP *service* loop: a standards-shaped DNS query to
// SLIRP's DNS relay at 10.0.2.3:53 — which forwards to the host's
// resolver — and an honest structural parse of the response.
//
// The proof is binding, not payload optimism: txid echo + QR=1 + a
// decoded rcode/ancount from a checksum-verified UDP/IPv4 datagram that
// arrived addressed to our query's source port. NOERROR with an A
// record additionally prints '[NET] dns answer name= ip='; NXDOMAIN or
// any other well-formed response still prints '[NET] dns response
// rcode= ancount=' — the honest outcome of a parsed wire exchange.
//
// `DNS_QUERY_NAME` is example.com: a name every working host resolver
// answers deterministically. If the host resolver is unreachable SLIRP
// simply relays nothing (or an error rcode) — the fail-closed SKIP in
// net_boot.rs covers silence, the parser covers the rest.

/// QEMU SLIRP's built-in DNS relay — the guest's resolver address.
pub const SLIRP_DNS_IP: [u8; 4] = [10, 0, 2, 3];
/// DNS service port.
pub const DNS_SERVER_PORT: u16 = 53;
/// Our UDP source port — echoed as the response's dport, part of the
/// reply binding alongside the txid.
pub const DNS_SRC_PORT: u16 = 49152;
/// Query transaction id the response must echo.
pub const DNS_TXID: u16 = 0x5308;
/// Hostname the query asks for.
pub const DNS_QUERY_NAME: &str = "example.com";
/// Encoded-QNAME cap the builder accepts — bounds the tx frame.
pub const DNS_QNAME_MAX: usize = 64;
/// Upper bound on the full query frame
/// (eth 14 + ip 20 + udp 8 + dns-hdr 12 + qname 64 + qtype/qclass 4).
pub const DNS_FRAME_MAX: usize = 14 + 20 + 8 + 12 + DNS_QNAME_MAX + 4;
/// Decode cap for a DNS name rendered as dotted text (`dns answer
/// name=`). Longer decoded names refuse — the marker never prints raw
/// packet bytes.
pub const DNS_NAME_TEXT_MAX: usize = 128;
/// Compression-pointer hop bound shared by name skip/decode — a cyclic
/// pointer chain can never spin the parser.
const DNS_PTR_HOPS_MAX: u32 = 8;

/// RFC 1035 §4.1.2 encoder: "example.com" → `07 'example' 03 'com' 00`
/// written into `out`; returns the encoded length. Fail-closed on an
/// empty name, an empty interior label ("a..b"), a label >63 B, a wire
/// total >255 B or > out.len(), and any byte outside printable ASCII —
/// a name that cannot encode cleanly is a caller bug, never truncated
/// into a corrupt query. A trailing dot is accepted (FQDN form) and
/// encodes identically to the bare name.
pub fn dns_encode_qname(name: &str, out: &mut [u8]) -> Option<usize> {
    let b = name.as_bytes();
    if b.is_empty() {
        return None;
    }
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let end = match b[i..].iter().position(|&c| c == b'.') {
            Some(p) => i + p,
            None => b.len(),
        };
        let lab = &b[i..end];
        // An interior empty label is malformed; a trailing dot leaves
        // i == b.len() and never reaches this arm.
        if lab.is_empty() || lab.len() > 63 {
            return None;
        }
        for &c in lab {
            if !(0x21..=0x7E).contains(&c) {
                return None;
            }
        }
        // len octet + label + the root terminator must fit out AND the
        // 255 B wire maximum.
        if pos + 1 + lab.len() + 1 > out.len() || pos + 1 + lab.len() + 1 > 255 {
            return None;
        }
        out[pos] = lab.len() as u8;
        out[pos + 1..pos + 1 + lab.len()].copy_from_slice(lab);
        pos += 1 + lab.len();
        i = end + 1;
    }
    out[pos] = 0;
    Some(pos + 1)
}

/// Build the complete DNS query frame into `out`; returns the frame
/// length. eth: dst `dst_mac` (the SLIRP gateway MAC — the relay binds
/// 10.0.2.3 behind the same L2 address), src `src_mac`, type IPv4.
/// IPv4: `src_ip` (the offered yiaddr) → [`SLIRP_DNS_IP`], ttl 64,
/// proto UDP, real header checksum. UDP: [`DNS_SRC_PORT`] → 53, REAL
/// checksum over pseudo-header + datagram (never the "absent" 0). DNS:
/// `txid`, flags 0x0100 (RD), qdcount 1, QNAME-encoded `hostname`,
/// QTYPE=A(1), QCLASS=IN(1). `None` when the name cannot encode or
/// `out` cannot hold the frame.
pub fn build_dns_query(
    dst_mac: &[u8; 6],
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    txid: u16,
    hostname: &str,
    out: &mut [u8],
) -> Option<usize> {
    let mut qname = [0u8; DNS_QNAME_MAX];
    let qlen = dns_encode_qname(hostname, &mut qname)?;
    let msg_len = 12 + qlen + 4;
    let udp_len = 8 + msg_len;
    let ip_total = 20 + udp_len;
    let frame_len = 14 + ip_total;
    if out.len() < frame_len {
        return None;
    }
    let f = &mut out[..frame_len];
    f.fill(0);
    // Ethernet.
    f[0..6].copy_from_slice(dst_mac);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    // IPv4 header (offset 14, 20 B).
    let ip = 14;
    f[ip] = 0x45;
    f[ip + 2..ip + 4].copy_from_slice(&(ip_total as u16).to_be_bytes());
    f[ip + 8] = 64; // ttl
    f[ip + 9] = 17; // proto UDP
    f[ip + 12..ip + 16].copy_from_slice(&src_ip);
    f[ip + 16..ip + 20].copy_from_slice(&SLIRP_DNS_IP);
    let c = ip_checksum(&f[ip..ip + 20]);
    f[ip + 10..ip + 12].copy_from_slice(&c.to_be_bytes());
    // UDP header (offset 34, 8 B).
    let udp = ip + 20;
    f[udp..udp + 2].copy_from_slice(&DNS_SRC_PORT.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&DNS_SERVER_PORT.to_be_bytes());
    f[udp + 4..udp + 6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    // DNS message (offset 42): header then the single question.
    let d = udp + 8;
    f[d..d + 2].copy_from_slice(&txid.to_be_bytes());
    f[d + 2..d + 4].copy_from_slice(&0x0100u16.to_be_bytes()); // RD
    f[d + 4..d + 6].copy_from_slice(&1u16.to_be_bytes()); // qdcount
    // ancount/nscount/arcount stay 0.
    f[d + 12..d + 12 + qlen].copy_from_slice(&qname[..qlen]);
    let q = d + 12 + qlen;
    f[q..q + 2].copy_from_slice(&1u16.to_be_bytes()); // QTYPE A
    f[q + 2..q + 4].copy_from_slice(&1u16.to_be_bytes()); // QCLASS IN
    // Real UDP checksum last, over the complete datagram.
    let c = udp_checksum(src_ip, SLIRP_DNS_IP, &f[udp..udp + udp_len]);
    let wire = if c == 0 { 0xFFFF } else { c };
    f[udp + 6..udp + 8].copy_from_slice(&wire.to_be_bytes());
    Some(frame_len)
}

/// Cursor-returning DNS name skip: returns the offset just past the
/// name AT `off` in `msg` — for a pointer-terminated name that is
/// `off + 2` (the compression jump target is not part of the linear
/// layout). Bounded: ≤ [`DNS_PTR_HOPS_MAX`] pointer hops, every read
/// inside `msg`, reserved label types (0x40/0x80) refused.
fn dns_name_skip(msg: &[u8], mut off: usize) -> Option<usize> {
    let mut hops = 0u32;
    let mut next: Option<usize> = None;
    loop {
        let b = *msg.get(off)?;
        if b == 0 {
            return Some(next.unwrap_or(off + 1));
        }
        if b & 0xC0 == 0xC0 {
            let lo = *msg.get(off + 1)? as usize;
            if next.is_none() {
                next = Some(off + 2);
            }
            off = ((b as usize & 0x3F) << 8) | lo;
            hops += 1;
            if hops > DNS_PTR_HOPS_MAX {
                return None;
            }
            continue;
        }
        if b & 0xC0 != 0 {
            return None; // reserved label encodings
        }
        off = off.checked_add(1 + b as usize)?;
        if off > msg.len() {
            return None;
        }
    }
}

/// Decode the DNS name at `off` in `msg` into dotted ASCII in `out`;
/// returns the text length. Compression pointers are followed under the
/// same hop bound as the skip. Labels must be ≤63 B of printable ASCII
/// — anything else refuses rather than leaking raw bytes into a serial
/// marker.
pub fn dns_name_decode(msg: &[u8], mut off: usize, out: &mut [u8]) -> Option<usize> {
    let mut hops = 0u32;
    let mut n = 0usize;
    let mut first = true;
    loop {
        let b = *msg.get(off)?;
        if b == 0 {
            return Some(n);
        }
        if b & 0xC0 == 0xC0 {
            let lo = *msg.get(off + 1)? as usize;
            off = ((b as usize & 0x3F) << 8) | lo;
            hops += 1;
            if hops > DNS_PTR_HOPS_MAX {
                return None;
            }
            continue;
        }
        if b & 0xC0 != 0 {
            return None;
        }
        let l = b as usize;
        off += 1;
        if off + l > msg.len() {
            return None;
        }
        if !first {
            if n >= out.len() {
                return None;
            }
            out[n] = b'.';
            n += 1;
        }
        first = false;
        if n + l > out.len() {
            return None;
        }
        for &c in &msg[off..off + l] {
            if !(0x20..=0x7E).contains(&c) {
                return None;
            }
            out[n] = c;
            n += 1;
        }
        off += l;
    }
}

/// The first usable A answer: owner name decoded to dotted text and the
/// 4-byte address.
pub struct DnsAnswer {
    /// Decoded owner name (≤ [`DNS_NAME_TEXT_MAX`]); `name_len == 0`
    /// means the wire name did not decode — the address still counts.
    pub name: [u8; DNS_NAME_TEXT_MAX],
    /// Valid bytes of `name`.
    pub name_len: usize,
    /// The A record's RDATA.
    pub ip: [u8; 4],
}

/// A validated DNS response to our query.
pub struct DnsResponse {
    /// Echoed transaction id (== the query's).
    pub txid: u16,
    /// Header rcode — reported, never gated (NXDOMAIN is a valid proof).
    pub rcode: u8,
    /// Header question/answer counts as received.
    pub qdcount: u16,
    pub ancount: u16,
    /// IPv4 src/dst of the response (src is verified == SLIRP_DNS_IP).
    pub src_ip: [u8; 4],
    pub dst_ip: [u8; 4],
    /// First A/IN record in the answer section (CNAMEs skipped), if any.
    pub answer: Option<DnsAnswer>,
}

/// Parse a DNS response to our query; `frame` starts at the ethernet
/// header. Strict binding: checksum-verified IPv4, proto UDP, src ==
/// [`SLIRP_DNS_IP`] port 53 (the relay we addressed), dport ==
/// `want_sport`, the UDP checksum verified whenever present, DNS txid
/// == `want_txid`, QR=1. The question section is skipped per qdcount;
/// the answer section walks ≤ ancount RRs with compression-aware name
/// skips and rdlen bounds — a CNAME chain cannot crash it and the first
/// A/IN record supplies the `dns answer` marker. `None` on any binding
/// or bounds failure — malformed is never evidence.
pub fn parse_dns_response(
    frame: &[u8],
    want_txid: u16,
    want_sport: u16,
) -> Option<DnsResponse> {
    let (ihl, proto, src_ip, dst_ip, total) = ipv4_header(frame)?;
    if proto != 17 || src_ip != SLIRP_DNS_IP {
        return None;
    }
    let udp = 14 + ihl;
    if total < ihl + 8 {
        return None;
    }
    if u16::from_be_bytes([frame[udp], frame[udp + 1]]) != DNS_SERVER_PORT
        || u16::from_be_bytes([frame[udp + 2], frame[udp + 3]]) != want_sport
    {
        return None;
    }
    let udp_len = u16::from_be_bytes([frame[udp + 4], frame[udp + 5]]) as usize;
    // udp_len must cover its own header and fit inside the IP payload.
    if udp_len < 8 || udp_len > total - ihl {
        return None;
    }
    let wire_csum = u16::from_be_bytes([frame[udp + 6], frame[udp + 7]]);
    if wire_csum != 0
        && udp_checksum(src_ip, dst_ip, &frame[udp..udp + udp_len]) != 0
    {
        return None;
    }
    let msg = &frame[udp + 8..udp + udp_len];
    if msg.len() < 12 {
        return None;
    }
    let txid = u16::from_be_bytes([msg[0], msg[1]]);
    let flags = u16::from_be_bytes([msg[2], msg[3]]);
    if txid != want_txid || flags & 0x8000 == 0 {
        return None; // txid echo + QR=1 are the binding
    }
    let rcode = (flags & 0x000F) as u8;
    let qdcount = u16::from_be_bytes([msg[4], msg[5]]);
    let ancount = u16::from_be_bytes([msg[6], msg[7]]);
    let mut cur = 12usize;
    // Skip the question section (name + qtype/qclass per question).
    for _ in 0..qdcount {
        cur = dns_name_skip(msg, cur)?;
        cur = cur.checked_add(4)?;
        if cur > msg.len() {
            return None;
        }
    }
    // Walk the answer RRs: name, type, class, ttl, rdlength, rdata.
    let mut answer: Option<DnsAnswer> = None;
    for _ in 0..ancount {
        let name_off = cur;
        cur = dns_name_skip(msg, cur)?;
        if cur + 10 > msg.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([msg[cur], msg[cur + 1]]);
        let rclass = u16::from_be_bytes([msg[cur + 2], msg[cur + 3]]);
        let rdlen = u16::from_be_bytes([msg[cur + 8], msg[cur + 9]]) as usize;
        cur += 10;
        if cur + rdlen > msg.len() {
            return None;
        }
        if answer.is_none() && rtype == 1 && rclass == 1 && rdlen == 4 {
            let mut name = [0u8; DNS_NAME_TEXT_MAX];
            let name_len = dns_name_decode(msg, name_off, &mut name).unwrap_or(0);
            answer = Some(DnsAnswer {
                name,
                name_len,
                ip: [msg[cur], msg[cur + 1], msg[cur + 2], msg[cur + 3]],
            });
        }
        cur += rdlen;
    }
    Some(DnsResponse {
        txid,
        rcode,
        qdcount,
        ancount,
        src_ip,
        dst_ip,
        answer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rx_used_buffer_rejects_truncating_ids() {
        // Regression: the u16-truncated check accepted these and the
        // offset was computed from the full id.
        for id in [0x1_0000u32, 0x1_0001, 0x1_0003, 0xFFFF_0000, u32::MAX] {
            assert_eq!(rx_used_buffer(id, 64, 1024), None, "id {id:#x}");
        }
        assert_eq!(rx_used_buffer(u32::from(RX_POSTED), 64, 1024), None);
    }

    #[test]
    fn rx_used_buffer_stays_inside_posted_buffer() {
        for id in 0..u32::from(RX_POSTED) {
            for len in [0u32, 11, 12, 26, 1500, 2048, 4096, u32::MAX] {
                let (buf, off, flen) = rx_used_buffer(id, len, 1024).unwrap();
                assert_eq!(u32::from(buf), id);
                let start = RX_BUF_BASE + u64::from(buf) * RX_BUF_LEN;
                assert_eq!(off, start + VIRTIO_NET_HDR_LEN);
                assert!(off + flen as u64 <= start + RX_BUF_LEN);
                assert!(off + flen as u64 <= NET_DMA_WINDOW_LEN);
                assert!(flen <= 1024);
                assert_eq!(flen, (len as usize).saturating_sub(12).min(1024));
            }
        }
    }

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

    #[test]
    fn dns_query_self_consistent() {
        // The full wire check lives in the r01a suite; here: the frame
        // builds for the pinned name, checksums fold to zero, and the
        // DNS header names our txid + RD query.
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let mut buf = [0u8; DNS_FRAME_MAX];
        let n = build_dns_query(
            &SLIRP_GATEWAY_MAC,
            &mac,
            SLIRP_GUEST_IP,
            DNS_TXID,
            DNS_QUERY_NAME,
            &mut buf,
        )
        .expect("pinned name must encode");
        let f = &buf[..n];
        assert_eq!(&f[12..14], &[0x08, 0x00]);
        assert_eq!(f[23], 17);
        assert_eq!(&f[30..34], &SLIRP_DNS_IP);
        assert_eq!(ip_checksum(&f[14..34]), 0);
        let udp_len = u16::from_be_bytes([f[38], f[39]]) as usize;
        assert_eq!(udp_len, n - 14 - 20);
        // UDP checksum present + valid: recompute over the datagram.
        assert_eq!(
            udp_checksum(SLIRP_GUEST_IP, SLIRP_DNS_IP, &f[34..34 + udp_len]),
            0
        );
        assert_eq!(&f[42..44], &DNS_TXID.to_be_bytes());
        assert_eq!(&f[44..46], &0x0100u16.to_be_bytes());
        assert_eq!(&f[46..48], &1u16.to_be_bytes()); // qdcount
    }

    #[test]
    fn dns_encode_qname_rejects_malformed() {
        let mut out = [0u8; DNS_QNAME_MAX];
        assert_eq!(dns_encode_qname("", &mut out), None);
        assert_eq!(dns_encode_qname("a..b", &mut out), None);
        assert_eq!(dns_encode_qname(".a", &mut out), None);
        // A 64-byte label exceeds the 63-octet limit.
        assert_eq!(
            dns_encode_qname(
                "llllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll",
                &mut out
            ),
            None
        );
        // Output buffer bound is honoured, not just the wire bound.
        let mut tiny = [0u8; 4];
        assert_eq!(dns_encode_qname("example.com", &mut tiny), None);
    }
}
