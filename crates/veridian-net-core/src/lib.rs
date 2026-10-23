//! veridian-net-core — pure packet logic for the ring-3 `netd` service.
//!
//! Ported from the kernel's proven `virtio/net.rs` builders/parsers so the
//! wire behaviour is identical between the boot-time kernel fallback and
//! the persistent service, plus the service-only pieces the kernel path
//! never needed: an ICMP echo-*request* parser and echo-*reply* builder
//! (the guest becoming pingable), a generic UDP datagram builder/parser
//! (bounded `nc` tx/rx), and a bounded ARP cache.
//!
//! Everything is `#![no_std]`, allocation-free, and bounds-checked; every
//! parser returns `Option`/`None` on malformed input — malformed is never
//! evidence and never panics. Host tests cover the wire contracts.

#![no_std]
#![forbid(unsafe_code)]

// ── Ethernet / fabric constants ─────────────────────────────────────────────

/// Byte length of the ARP request/reply ethernet frame (14 eth + 28 arp).
pub const ARP_FRAME_LEN: usize = 42;
/// Ethernet broadcast destination.
pub const ETH_BROADCAST: [u8; 6] = [0xFF; 6];
/// Ethertype ARP.
pub const ETHERTYPE_ARP: u16 = 0x0806;
/// Ethertype IPv4.
pub const ETHERTYPE_IPV4: u16 = 0x0800;
/// QEMU SLIRP's virtual gateway — always answers ARP who-has and ICMP
/// echo requests (its built-in echo responder), so it is the canonical
/// deterministic ping target on user networking.
pub const SLIRP_GATEWAY_IP: [u8; 4] = [10, 0, 2, 2];
/// QEMU SLIRP's built-in DNS relay — the guest's resolver address.
pub const SLIRP_DNS_IP: [u8; 4] = [10, 0, 2, 3];
/// Conventional SLIRP guest address (slirp dhcpstart default). netd
/// runs a documented static lease — the kernel's DHCPOFFER probe proved
/// this is the address SLIRP assigns on this fabric.
pub const SLIRP_GUEST_IP: [u8; 4] = [10, 0, 2, 15];
/// SLIRP's L2 address behind the gateway/DNS services (52:55:0a:00:02:02
/// — QEMU's built-in pattern). Used as the tx destination before an ARP
/// reply confirms it; the ARP cache then takes over.
pub const SLIRP_GATEWAY_MAC: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
/// First three octets of the SLIRP virtual LAN — a target sharing them
/// is ARP-resolved directly; anything else goes through the gateway MAC.
pub const SLIRP_LAN_PREFIX: [u8; 3] = [10, 0, 2];

/// Ethertype of an ethernet frame (`frame` starts at the dst MAC).
pub fn frame_ethertype(frame: &[u8]) -> Option<u16> {
    if frame.len() < 14 {
        return None;
    }
    Some(u16::from_be_bytes([frame[12], frame[13]]))
}

// ── RFC 1071 checksums ──────────────────────────────────────────────────────

/// Add `bytes` to a running ones-complement sum (big-endian u16 words; a
/// trailing odd byte pads into the high half of the final word). Segments
/// are concatenated in order — keep every segment before the last
/// even-length so the pad lands exactly at the end.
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

/// RFC 1071 ones-complement checksum over `bytes` (IPv4 header and ICMP
/// message). A buffer that already carries its checksum field verifies
/// when this returns 0.
pub fn ip_checksum(bytes: &[u8]) -> u16 {
    !csum_fold(csum_words(0, bytes))
}

/// RFC 768 UDP checksum: the IPv4 pseudo-header (src, dst, zero+proto,
/// udp length) plus `udp` — the whole datagram, header included. The
/// builder computes this with the field zeroed then writes `0xFFFF` if
/// it comes out 0; a received datagram is valid when this returns 0.
pub fn udp_checksum(src_ip: [u8; 4], dst_ip: [u8; 4], udp: &[u8]) -> u16 {
    let mut sum = csum_words(0, &src_ip);
    sum = csum_words(sum, &dst_ip);
    sum = sum.wrapping_add(0x0011); // zero byte + proto 17
    sum = sum.wrapping_add(udp.len() as u32);
    sum = csum_words(sum, udp);
    !csum_fold(sum)
}

// ── IPv4 ────────────────────────────────────────────────────────────────────

/// A parsed+validated IPv4 header view over a frame that starts at the
/// ethernet header. `total` is the wire total-length (header + payload).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ipv4Header {
    /// Header length in bytes (≥ 20).
    pub ihl: usize,
    /// Protocol number (1 = ICMP, 17 = UDP).
    pub proto: u8,
    /// Time-to-live of the datagram as received.
    pub ttl: u8,
    /// Source/destination addresses.
    pub src_ip: [u8; 4],
    pub dst_ip: [u8; 4],
    /// IPv4 total length field.
    pub total: usize,
}

/// Parse and validate the IPv4 header of a frame starting at the
/// ethernet header: non-IPv4, truncated, IHL-mismatched, or
/// checksum-invalid headers refuse — a frame that fails here is
/// malformed, never a packet.
pub fn ipv4_header(frame: &[u8]) -> Option<Ipv4Header> {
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
    // Ones-complement over the header including its checksum field must
    // fold to zero — the wire proof the header arrived intact.
    if ip_checksum(&frame[14..14 + ihl]) != 0 {
        return None;
    }
    Some(Ipv4Header {
        ihl,
        proto: frame[14 + 9],
        ttl: frame[14 + 8],
        src_ip: [frame[26], frame[27], frame[28], frame[29]],
        dst_ip: [frame[30], frame[31], frame[32], frame[33]],
        total,
    })
}

/// Write a 20-byte IPv4 header at `f[ip..ip+20]` (ttl 64, proto `proto`,
/// `total` = header + payload) and stamp the real header checksum.
fn write_ipv4_header(f: &mut [u8], ip: usize, proto: u8, total: u16, src: [u8; 4], dst: [u8; 4]) {
    f[ip] = 0x45;
    f[ip + 2..ip + 4].copy_from_slice(&total.to_be_bytes());
    f[ip + 8] = 64; // ttl
    f[ip + 9] = proto;
    f[ip + 12..ip + 16].copy_from_slice(&src);
    f[ip + 16..ip + 20].copy_from_slice(&dst);
    let c = ip_checksum(&f[ip..ip + 20]);
    f[ip + 10..ip + 12].copy_from_slice(&c.to_be_bytes());
}

// ── ARP ─────────────────────────────────────────────────────────────────────

/// A parsed ARP packet (frame starts at the ethernet header). IPv4-over-
/// ethernet shape only — htype=1/ptype=0x0800/hlen=6/plen=4 or `None`.
#[derive(Clone, Copy, Debug)]
pub struct ArpPacket {
    /// oper: 1=request, 2=reply.
    pub oper: u16,
    /// Sender hardware + protocol address.
    pub sha: [u8; 6],
    pub spa: [u8; 4],
    /// Target hardware + protocol address.
    pub tha: [u8; 6],
    pub tpa: [u8; 4],
}

/// Parse an ARP frame; `None` unless it is a well-formed ethernet/IPv4
/// ARP packet of at least the canonical 42 bytes.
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

/// Build a broadcast ARP who-has: dst=broadcast, src=`src_mac`,
/// oper=1, sha=`src_mac`, spa=`sender_ip`, tha=0, tpa=`target_ip`.
pub fn build_arp_request(
    src_mac: &[u8; 6],
    sender_ip: [u8; 4],
    target_ip: [u8; 4],
) -> [u8; ARP_FRAME_LEN] {
    let mut f = [0u8; ARP_FRAME_LEN];
    f[0..6].copy_from_slice(&ETH_BROADCAST);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_ARP.to_be_bytes());
    f[14..16].copy_from_slice(&1u16.to_be_bytes()); // htype = ethernet
    f[16..18].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes()); // ptype
    f[18] = 6; // hlen
    f[19] = 4; // plen
    f[20..22].copy_from_slice(&1u16.to_be_bytes()); // oper = request
    f[22..28].copy_from_slice(src_mac); // sha
    f[28..32].copy_from_slice(&sender_ip); // spa
    f[38..42].copy_from_slice(&target_ip); // tpa
    f
}

/// Build a unicast ARP reply: dst=`dst_mac`, oper=2, sha/spa = our
/// mac/ip, tha/tpa = the requester's.
pub fn build_arp_reply(
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_mac: &[u8; 6],
    dst_ip: [u8; 4],
) -> [u8; ARP_FRAME_LEN] {
    let mut f = build_arp_request(src_mac, src_ip, dst_ip);
    f[0..6].copy_from_slice(dst_mac);
    f[20..22].copy_from_slice(&2u16.to_be_bytes()); // oper = reply
    f[32..38].copy_from_slice(dst_mac); // tha
    f
}

/// Bounded ARP cache: `N` IPv4→MAC entries, oldest overwritten.
/// `ArpCache<8>` covers every plausible SLIRP peer many times over; the
/// insert path is linear (N≤8) and never allocates.
#[derive(Clone)]
pub struct ArpCache<const N: usize> {
    entries: [Option<([u8; 4], [u8; 6])>; N],
    /// Insertion cursor — the oldest live slot, not an LRU clock.
    next: usize,
    /// Populated slot count (≤ N), for the stat surface.
    count: usize,
}

impl<const N: usize> Default for ArpCache<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> ArpCache<N> {
    /// Empty cache.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            next: 0,
            count: 0,
        }
    }
    /// Live entry count (≤ N).
    pub fn len(&self) -> usize {
        self.count
    }
    /// `true` when no bindings are recorded.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    /// Record `ip → mac` (same-IP refresh updates in place; a full table
    /// overwrites the oldest slot).
    pub fn insert(&mut self, ip: [u8; 4], mac: [u8; 6]) {
        for e in self.entries.iter_mut().flatten() {
            if e.0 == ip {
                *e = (ip, mac);
                return;
            }
        }
        // Claim the cursor slot; count only grows while a None dies.
        if self.entries[self.next].is_none() {
            self.count += 1;
        }
        self.entries[self.next] = Some((ip, mac));
        self.next = (self.next + 1) % N;
    }
    /// Look `ip` up; `None` when unbound.
    pub fn lookup(&self, ip: [u8; 4]) -> Option<[u8; 6]> {
        self.entries
            .iter()
            .flatten()
            .find(|e| e.0 == ip)
            .map(|e| e.1)
    }
}

// ── ICMP echo ───────────────────────────────────────────────────────────────

/// ICMP echo id for our requests (arbitrary, matched on the reply).
pub const ICMP_ECHO_ID: u16 = 0x5608;
/// ICMP echo payload — 32 B keeps the frame ≥ the 60-byte ethernet min.
pub const ICMP_PAYLOAD_LEN: usize = 32;
/// Byte length of the ICMP echo-request ethernet frame:
/// eth 14 + ip 20 + icmp 8 + payload 32 = 74.
pub const ICMP_FRAME_LEN: usize = 14 + 20 + 8 + ICMP_PAYLOAD_LEN;
/// Upper bound on an ICMP frame this stack produces or answers (an echo
/// request can carry up to 256 B of payload and still be replied to).
pub const ICMP_FRAME_MAX: usize = 14 + 20 + 8 + 256;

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
    write_ipv4_header(&mut f, ip, 1, (20 + 8 + ICMP_PAYLOAD_LEN) as u16, src_ip, dst_ip);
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

/// A validated ICMP echo request addressed to us — the input to
/// [`build_icmp_echo_reply`].
#[derive(Clone, Copy, Debug)]
pub struct IcmpEchoRequest {
    /// IPv4 source of the request — the reply's destination.
    pub src_ip: [u8; 4],
    /// ICMP id + sequence to echo back.
    pub id: u16,
    pub seq: u16,
    /// Byte length of the ICMP message (8-byte header + payload), so the
    /// reply echoes the same payload length.
    pub icmp_len: usize,
}

/// Parse an ICMP echo-REQUEST frame (starts at the ethernet header):
/// checksum-verified IPv4, proto 1, dst == `our_ip`, ICMP type=8 code=0,
/// valid message checksum. `None` on anything else.
pub fn parse_icmp_echo_request(frame: &[u8], our_ip: [u8; 4]) -> Option<IcmpEchoRequest> {
    let h = ipv4_header(frame)?;
    if h.proto != 1 || h.dst_ip != our_ip {
        return None;
    }
    let ic = 14 + h.ihl;
    if h.total < h.ihl + 8 {
        return None;
    }
    if frame[ic] != 8 || frame[ic + 1] != 0 {
        return None;
    }
    if ip_checksum(&frame[ic..14 + h.total]) != 0 {
        return None;
    }
    Some(IcmpEchoRequest {
        src_ip: h.src_ip,
        id: u16::from_be_bytes([frame[ic + 4], frame[ic + 5]]),
        seq: u16::from_be_bytes([frame[ic + 6], frame[ic + 7]]),
        icmp_len: h.total - h.ihl,
    })
}

/// A validated ICMP echo reply to our request.
#[derive(Clone, Copy, Debug)]
pub struct IcmpEchoReply {
    /// IPv4 source of the reply — the caller matches it to the target.
    pub src_ip: [u8; 4],
    /// ICMP sequence echoed back.
    pub seq: u16,
    /// IPv4 TTL the reply carried.
    pub ttl: u8,
}

/// Parse an ICMP echo-REPLY frame (starts at the ethernet header):
/// checksum-verified IPv4, proto 1, ICMP type=0 code=0, id ==
/// `want_id`, valid message checksum. `None` on anything else —
/// including an echo *request* (type 8) or a mismatched id.
pub fn parse_icmp_echo_reply(frame: &[u8], want_id: u16) -> Option<IcmpEchoReply> {
    let h = ipv4_header(frame)?;
    if h.proto != 1 {
        return None;
    }
    let ic = 14 + h.ihl;
    if h.total < h.ihl + 8 {
        return None;
    }
    if frame[ic] != 0 || frame[ic + 1] != 0 {
        return None;
    }
    if u16::from_be_bytes([frame[ic + 4], frame[ic + 5]]) != want_id {
        return None;
    }
    if ip_checksum(&frame[ic..14 + h.total]) != 0 {
        return None;
    }
    Some(IcmpEchoReply {
        src_ip: h.src_ip,
        seq: u16::from_be_bytes([frame[ic + 6], frame[ic + 7]]),
        ttl: h.ttl,
    })
}

/// Build the echo REPLY to a parsed request: the reply preserves the
/// request's ICMP id/seq/payload (RFC 792 — data comes back verbatim),
/// flips type 8 → 0, swaps ethernet and IPv4 addresses, and recomputes
/// both checksums. `req_frame` is the original wire frame (starts at
/// the ethernet header, validated by [`parse_icmp_echo_request`]);
/// `out` must hold `14 + req.icmp_len + 20` bytes. Returns the reply
/// frame length, `None` when `out` is short or `req_frame` does not
/// cover the declared ICMP length.
pub fn build_icmp_echo_reply(
    req_frame: &[u8],
    req: &IcmpEchoRequest,
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_mac: &[u8; 6],
    out: &mut [u8],
) -> Option<usize> {
    let frame_len = 14 + 20 + req.icmp_len;
    if out.len() < frame_len || req_frame.len() < frame_len {
        return None;
    }
    let f = &mut out[..frame_len];
    // Ethernet + IPv4 around a verbatim ICMP payload copy.
    f[0..6].copy_from_slice(dst_mac);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(f, 14, 1, (20 + req.icmp_len) as u16, src_ip, req.src_ip);
    let ic = 34;
    // Copy the ICMP message (type..payload), then flip type→0 and
    // recompute the checksum over the identical id/seq/payload.
    f[ic..ic + req.icmp_len].copy_from_slice(&req_frame[ic..ic + req.icmp_len]);
    f[ic] = 0; // echo reply
    f[ic + 1] = 0; // code 0
    f[ic + 2] = 0;
    f[ic + 3] = 0;
    let csum = ip_checksum(&f[ic..ic + req.icmp_len]);
    f[ic + 2..ic + 4].copy_from_slice(&csum.to_be_bytes());
    Some(frame_len)
}

// ── UDP ─────────────────────────────────────────────────────────────────────

/// A validated inbound UDP datagram (frame starts at the ethernet
/// header). Payload is a borrow into the frame — callers copy it out
/// into bounded staging before the ring buffer is reposted.
#[derive(Clone, Copy, Debug)]
pub struct UdpDatagram<'a> {
    /// IPv4 endpoints as received.
    pub src_ip: [u8; 4],
    pub dst_ip: [u8; 4],
    /// UDP ports as received.
    pub src_port: u16,
    pub dst_port: u16,
    /// The datagram payload (udp_len - 8 bytes, bounded by the IP total).
    pub payload: &'a [u8],
}

/// Parse a UDP datagram out of a frame (starts at the ethernet header):
/// checksum-verified IPv4, proto 17, sane UDP length bounded by the IP
/// total, and the wire UDP checksum verified when present (a received
/// checksum of 0 means "absent" in IPv4 — still accepted). `None` on
/// any structural or checksum failure.
pub fn parse_udp(frame: &[u8]) -> Option<UdpDatagram<'_>> {
    let h = ipv4_header(frame)?;
    if h.proto != 17 {
        return None;
    }
    let udp = 14 + h.ihl;
    if h.total < h.ihl + 8 {
        return None;
    }
    let udp_len = u16::from_be_bytes([frame[udp + 4], frame[udp + 5]]) as usize;
    if udp_len < 8 || udp_len > h.total - h.ihl {
        return None;
    }
    let wire_csum = u16::from_be_bytes([frame[udp + 6], frame[udp + 7]]);
    if wire_csum != 0 && udp_checksum(h.src_ip, h.dst_ip, &frame[udp..udp + udp_len]) != 0 {
        return None;
    }
    Some(UdpDatagram {
        src_ip: h.src_ip,
        dst_ip: h.dst_ip,
        src_port: u16::from_be_bytes([frame[udp], frame[udp + 1]]),
        dst_port: u16::from_be_bytes([frame[udp + 2], frame[udp + 3]]),
        payload: &frame[udp + 8..udp + udp_len],
    })
}

/// Build a complete UDP/IPv4 datagram frame into `out`; returns the
/// frame length. eth: `dst_mac`→`src_mac` type IPv4; IPv4 `src_ip`→
/// `dst_ip` ttl 64 proto 17 real checksum; UDP `sport`→`dport` with a
/// REAL checksum over pseudo-header + datagram (never the "absent" 0 —
/// SLIRP drops checksum-invalid UDP). `None` when `out` cannot hold the
/// frame.
pub fn build_udp_datagram(
    dst_mac: &[u8; 6],
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    sport: u16,
    dport: u16,
    payload: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    let udp_len = 8 + payload.len();
    let ip_total = 20 + udp_len;
    let frame_len = 14 + ip_total;
    if out.len() < frame_len || udp_len > u16::MAX as usize {
        return None;
    }
    let f = &mut out[..frame_len];
    f.fill(0);
    f[0..6].copy_from_slice(dst_mac);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(f, 14, 17, ip_total as u16, src_ip, dst_ip);
    let udp = 34;
    f[udp..udp + 2].copy_from_slice(&sport.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&dport.to_be_bytes());
    f[udp + 4..udp + 6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    f[udp + 8..udp + 8 + payload.len()].copy_from_slice(payload);
    let c = udp_checksum(src_ip, dst_ip, &f[udp..udp + udp_len]);
    let wire = if c == 0 { 0xFFFF } else { c };
    f[udp + 6..udp + 8].copy_from_slice(&wire.to_be_bytes());
    Some(frame_len)
}

// ── DNS (the deterministic SLIRP UDP round-trip) ────────────────────────────

/// DNS service port.
pub const DNS_SERVER_PORT: u16 = 53;
/// netd's UDP source port for queries — echoed as the response's dport.
pub const DNS_SRC_PORT: u16 = 49152;
/// Encoded-QNAME cap the builder accepts — bounds the tx frame.
pub const DNS_QNAME_MAX: usize = 64;
/// Upper bound on the full query frame
/// (eth 14 + ip 20 + udp 8 + dns-hdr 12 + qname 64 + qtype/qclass 4).
pub const DNS_FRAME_MAX: usize = 14 + 20 + 8 + 12 + DNS_QNAME_MAX + 4;
/// Compression-pointer hop bound — a cyclic pointer chain can never
/// spin the parser.
const DNS_PTR_HOPS_MAX: u32 = 8;

/// RFC 1035 §4.1.2 encoder: "example.com" → `07 'example' 03 'com' 00`
/// written into `out`; returns the encoded length. Fail-closed on an
/// empty name, an empty interior label, a label >63 B, a wire total
/// >255 B or > out.len(), and any byte outside printable ASCII.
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
        if lab.is_empty() || lab.len() > 63 {
            return None;
        }
        for &c in lab {
            if !(0x21..=0x7E).contains(&c) {
                return None;
            }
        }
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

/// Build a complete DNS query frame into `out`; returns the frame
/// length. eth: `dst_mac`→`src_mac` type IPv4; IPv4 `src_ip`→`dns_ip`
/// ttl 64 proto UDP; UDP `sport`→53 REAL checksum; DNS `txid`, flags
/// 0x0100 (RD), qdcount 1, QNAME-encoded `hostname`, QTYPE=A, QCLASS=IN.
/// `None` when the name cannot encode or `out` is short.
pub fn build_dns_query(
    dst_mac: &[u8; 6],
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    dns_ip: [u8; 4],
    sport: u16,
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
    f[0..6].copy_from_slice(dst_mac);
    f[6..12].copy_from_slice(src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(f, 14, 17, ip_total as u16, src_ip, dns_ip);
    let udp = 34;
    f[udp..udp + 2].copy_from_slice(&sport.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&DNS_SERVER_PORT.to_be_bytes());
    f[udp + 4..udp + 6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    let d = udp + 8;
    f[d..d + 2].copy_from_slice(&txid.to_be_bytes());
    f[d + 2..d + 4].copy_from_slice(&0x0100u16.to_be_bytes()); // RD
    f[d + 4..d + 6].copy_from_slice(&1u16.to_be_bytes()); // qdcount
    f[d + 12..d + 12 + qlen].copy_from_slice(&qname[..qlen]);
    let q = d + 12 + qlen;
    f[q..q + 2].copy_from_slice(&1u16.to_be_bytes()); // QTYPE A
    f[q + 2..q + 4].copy_from_slice(&1u16.to_be_bytes()); // QCLASS IN
    let c = udp_checksum(src_ip, dns_ip, &f[udp..udp + udp_len]);
    let wire = if c == 0 { 0xFFFF } else { c };
    f[udp + 6..udp + 8].copy_from_slice(&wire.to_be_bytes());
    Some(frame_len)
}

/// A validated DNS response bound to our query — rcode/ancount are the
/// proof fields (any well-formed response counts; NXDOMAIN included).
#[derive(Clone, Copy, Debug)]
pub struct DnsResponse {
    /// Echoed transaction id.
    pub txid: u16,
    /// Header rcode — reported, never gated.
    pub rcode: u8,
    /// Header question/answer counts as received.
    pub qdcount: u16,
    pub ancount: u16,
    /// IPv4 endpoints as received.
    pub src_ip: [u8; 4],
}

/// Cursor-returning DNS name skip: offset just past the name AT `off`
/// in `msg`. Bounded by [`DNS_PTR_HOPS_MAX`]; every read inside `msg`.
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
            return None;
        }
        off = off.checked_add(1 + b as usize)?;
        if off > msg.len() {
            return None;
        }
    }
}

/// Parse a DNS response to our query; `frame` starts at the ethernet
/// header. Strict binding: checksum-verified IPv4, proto UDP, sport 53 →
/// dport `want_sport`, UDP checksum verified when present, DNS txid ==
/// `want_txid`, QR=1. The question section is skipped per qdcount and
/// the answer section is walked with compression-aware name skips and
/// rdlen bounds — malformed is never evidence. `None` on any binding
/// or bounds failure.
pub fn parse_dns_response(
    frame: &[u8],
    want_txid: u16,
    want_sport: u16,
) -> Option<DnsResponse> {
    let h = ipv4_header(frame)?;
    if h.proto != 17 {
        return None;
    }
    let udp = 14 + h.ihl;
    if h.total < h.ihl + 8 {
        return None;
    }
    if u16::from_be_bytes([frame[udp], frame[udp + 1]]) != DNS_SERVER_PORT
        || u16::from_be_bytes([frame[udp + 2], frame[udp + 3]]) != want_sport
    {
        return None;
    }
    let udp_len = u16::from_be_bytes([frame[udp + 4], frame[udp + 5]]) as usize;
    if udp_len < 8 || udp_len > h.total - h.ihl {
        return None;
    }
    let wire_csum = u16::from_be_bytes([frame[udp + 6], frame[udp + 7]]);
    if wire_csum != 0
        && udp_checksum(h.src_ip, h.dst_ip, &frame[udp..udp + udp_len]) != 0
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
        return None; // txid echo + QR=1
    }
    let qdcount = u16::from_be_bytes([msg[4], msg[5]]);
    let ancount = u16::from_be_bytes([msg[6], msg[7]]);
    let rcode = (flags & 0x000F) as u8;
    // Walk the question section then the answer section — bounds-checked
    // name skips only (the point is proving the message is parseable,
    // not decoding records).
    let mut off = 12usize;
    for _ in 0..qdcount.min(16) {
        off = dns_name_skip(msg, off)?;
        off = off.checked_add(4)?; // qtype + qclass
        if off > msg.len() {
            return None;
        }
    }
    for _ in 0..ancount.min(32) {
        off = dns_name_skip(msg, off)?;
        if off.checked_add(10)? > msg.len() {
            return None;
        }
        let rdlen = u16::from_be_bytes([msg[off + 8], msg[off + 9]]) as usize;
        off = off.checked_add(10 + rdlen)?;
        if off > msg.len() {
            return None;
        }
    }
    Some(DnsResponse {
        txid,
        rcode,
        qdcount,
        ancount,
        src_ip: h.src_ip,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC_A: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const MAC_GW: [u8; 6] = SLIRP_GATEWAY_MAC;

    // RFC 1071 §3 worked example.
    #[test]
    fn ip_checksum_rfc1071_vector() {
        let data = [0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];
        // 0001+f203+f4f5+f6f7 = 0x1DDF0 → fold → 0xDDF2 → ! = 0x220D.
        assert_eq!(ip_checksum(&data), 0x220D);
        // A buffer carrying its own checksum verifies to zero.
        let mut buf = [0u8; 10];
        buf[..8].copy_from_slice(&data);
        buf[8..10].copy_from_slice(&0x220Du16.to_be_bytes());
        assert_eq!(ip_checksum(&buf), 0);
    }

    #[test]
    fn ipv4_header_verifies_real_checksum() {
        let mut f = [0u8; 74];
        f[0..6].copy_from_slice(&MAC_GW);
        f[6..12].copy_from_slice(&MAC_A);
        f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
        write_ipv4_header(&mut f, 14, 1, 60, SLIRP_GUEST_IP, SLIRP_GATEWAY_IP);
        let h = ipv4_header(&f).expect("fresh header parses");
        assert_eq!(h.proto, 1);
        assert_eq!(h.ttl, 64);
        assert_eq!(h.src_ip, SLIRP_GUEST_IP);
        assert_eq!(h.dst_ip, SLIRP_GATEWAY_IP);
        assert_eq!(h.total, 60);
        // Corrupt one header byte → checksum gate refuses.
        f[20] ^= 0xFF;
        assert!(ipv4_header(&f).is_none());
        // Truncated below total_len refuses.
        assert!(ipv4_header(&f[..40]).is_none());
    }

    #[test]
    fn arp_request_roundtrips_and_reply_targets() {
        let req = build_arp_request(&MAC_A, SLIRP_GUEST_IP, SLIRP_GATEWAY_IP);
        assert_eq!(&req[0..6], &[0xFF; 6]);
        assert_eq!(&req[12..14], &ETHERTYPE_ARP.to_be_bytes());
        let p = parse_arp(&req).expect("request parses");
        assert_eq!(p.oper, 1);
        assert_eq!(p.sha, MAC_A);
        assert_eq!(p.spa, SLIRP_GUEST_IP);
        assert_eq!(p.tpa, SLIRP_GATEWAY_IP);
        assert_eq!(p.tha, [0; 6]);
        // Reply built off it: unicast to the requester, oper 2.
        let rep = build_arp_reply(&MAC_GW, SLIRP_GATEWAY_IP, &p.sha, p.spa);
        let rp = parse_arp(&rep).expect("reply parses");
        assert_eq!(rp.oper, 2);
        assert_eq!(rp.spa, SLIRP_GATEWAY_IP);
        assert_eq!(rp.tpa, SLIRP_GUEST_IP);
        assert_eq!(rp.tha, MAC_A);
        assert_eq!(&rep[0..6], &MAC_A);
        // Malformed: non-ARP ethertype / short frame refuse.
        assert!(parse_arp(&req[..30]).is_none());
        let mut bad = req;
        bad[12] = 0x86; // breaks ethertype byte? 0x0806 → 0x8606
        assert!(parse_arp(&bad).is_none());
    }

    #[test]
    fn arp_cache_insert_lookup_evict() {
        let mut c: ArpCache<4> = ArpCache::new();
        assert!(c.is_empty());
        c.insert(SLIRP_GATEWAY_IP, MAC_GW);
        c.insert(SLIRP_DNS_IP, MAC_GW);
        assert_eq!(c.len(), 2);
        assert_eq!(c.lookup(SLIRP_GATEWAY_IP), Some(MAC_GW));
        assert_eq!(c.lookup([10, 0, 2, 99]), None);
        // Refresh in place.
        let mac2 = [0x52, 0x55, 0xAA, 0xBB, 0xCC, 0xDD];
        c.insert(SLIRP_GATEWAY_IP, mac2);
        assert_eq!(c.lookup(SLIRP_GATEWAY_IP), Some(mac2));
        assert_eq!(c.len(), 2);
        // Fill + evict oldest.
        c.insert([10, 0, 2, 4], MAC_A);
        c.insert([10, 0, 2, 5], MAC_A);
        c.insert([10, 0, 2, 6], MAC_A); // overwrites oldest (10.0.2.2)
        assert_eq!(c.len(), 4);
        assert_eq!(c.lookup(SLIRP_GATEWAY_IP), None);
        assert_eq!(c.lookup([10, 0, 2, 6]), Some(MAC_A));
    }

    #[test]
    fn icmp_request_reply_roundtrip() {
        let req = build_icmp_echo_request(&MAC_GW, &MAC_A, SLIRP_GUEST_IP, SLIRP_GATEWAY_IP, 7);
        assert_eq!(req.len(), ICMP_FRAME_LEN);
        // Parses as a valid echo REQUEST addressed to the guest... when
        // dst matches.
        let r = parse_icmp_echo_request(&req, SLIRP_GATEWAY_IP).expect("echo request parses");
        assert_eq!(r.src_ip, SLIRP_GUEST_IP);
        assert_eq!(r.id, ICMP_ECHO_ID);
        assert_eq!(r.seq, 7);
        // Not a reply; not for a different dst.
        assert!(parse_icmp_echo_reply(&req, ICMP_ECHO_ID).is_none());
        assert!(parse_icmp_echo_request(&req, SLIRP_GUEST_IP).is_none());
        // Build the reply a pingable guest emits.
        let mut out = [0u8; ICMP_FRAME_MAX];
        let n = build_icmp_echo_reply(&req, &r, &MAC_GW, SLIRP_GATEWAY_IP, &MAC_A, &mut out)
            .expect("reply builds");
        assert_eq!(n, ICMP_FRAME_LEN);
        let rep = &out[..n];
        let rr = parse_icmp_echo_reply(rep, ICMP_ECHO_ID).expect("reply parses");
        assert_eq!(rr.src_ip, SLIRP_GATEWAY_IP);
        assert_eq!(rr.seq, 7);
        assert_eq!(rr.ttl, 64);
        // Payload echoes verbatim (ramp preserved).
        assert_eq!(&rep[42..44], &req[42..44]);
        assert_eq!(&rep[14 + 20 + 8..], &req[14 + 20 + 8..]);
    }

    #[test]
    fn udp_build_parse_roundtrip() {
        let payload = b"hello veridian udp";
        let mut out = [0u8; 256];
        let n = build_udp_datagram(
            &MAC_GW, &MAC_A, SLIRP_GUEST_IP, SLIRP_DNS_IP, 49152, 53, payload, &mut out,
        )
        .expect("builds");
        assert_eq!(n, 14 + 20 + 8 + payload.len());
        let d = parse_udp(&out[..n]).expect("parses");
        assert_eq!(d.src_ip, SLIRP_GUEST_IP);
        assert_eq!(d.dst_ip, SLIRP_DNS_IP);
        assert_eq!(d.src_port, 49152);
        assert_eq!(d.dst_port, 53);
        assert_eq!(d.payload, payload);
        // Corrupt one payload byte → UDP checksum gate refuses.
        let mut bad = out;
        bad[n - 1] ^= 0xFF;
        assert!(parse_udp(&bad[..n]).is_none());
        // Truncation and empty payload bounds.
        assert!(parse_udp(&out[..n - 2]).is_none());
        let n0 = build_udp_datagram(&MAC_GW, &MAC_A, SLIRP_GUEST_IP, SLIRP_DNS_IP, 1, 2, &[], &mut out)
            .expect("empty payload builds");
        assert_eq!(n0, 14 + 20 + 8);
        assert!(parse_udp(&out[..n0]).is_some());
    }

    #[test]
    fn dns_qname_encode_contract() {
        let mut out = [0u8; DNS_QNAME_MAX];
        let n = dns_encode_qname("example.com", &mut out).unwrap();
        assert_eq!(&out[..n], b"\x07example\x03com\x00");
        // Trailing dot encodes identically.
        let n2 = dns_encode_qname("example.com.", &mut out).unwrap();
        assert_eq!(n2, n);
        // Refusals: empty, empty interior label, non-printable, long label.
        assert!(dns_encode_qname("", &mut out).is_none());
        assert!(dns_encode_qname("a..b", &mut out).is_none());
        assert!(dns_encode_qname("bad name", &mut out).is_none());
        let long = "a".repeat(64);
        assert!(dns_encode_qname(&long, &mut out).is_none());
        // Output-bound refusal.
        let mut tiny = [0u8; 4];
        assert!(dns_encode_qname("ab.cd", &mut tiny).is_none());
    }

    #[test]
    fn dns_query_builds_and_response_parses() {
        let mut out = [0u8; DNS_FRAME_MAX];
        let n = build_dns_query(
            &MAC_GW,
            &MAC_A,
            SLIRP_GUEST_IP,
            SLIRP_DNS_IP,
            DNS_SRC_PORT,
            0x5308,
            "example.com",
            &mut out,
        )
        .expect("query builds");
        // UDP-level parse sees sport 49152 → dport 53.
        let d = parse_udp(&out[..n]).expect("query is a udp datagram");
        assert_eq!(d.src_port, DNS_SRC_PORT);
        assert_eq!(d.dst_port, 53);
        assert_eq!(&d.payload[..2], &0x5308u16.to_be_bytes());
        assert_eq!(d.payload[4..6], 1u16.to_be_bytes()); // qdcount

        // Craft a response: question echoed + one A answer.
        let mut resp = [0u8; 512];
        let mut msg = [0u8; 256];
        // Reuse the question bytes out of the query's DNS message.
        let qmsg = &out[42..n];
        let qlen = qmsg.len();
        msg[..qlen].copy_from_slice(qmsg);
        // flags: QR=1 RD=1 RA=1 rcode=0
        msg[2..4].copy_from_slice(&0x8180u16.to_be_bytes());
        // ancount=1
        msg[6..8].copy_from_slice(&1u16.to_be_bytes());
        // Answer: compression pointer to qname at msg offset 12.
        let mut off = qlen;
        msg[off] = 0xC0;
        msg[off + 1] = 12;
        off += 2;
        msg[off..off + 2].copy_from_slice(&1u16.to_be_bytes()); // type A
        msg[off + 2..off + 4].copy_from_slice(&1u16.to_be_bytes()); // class IN
        msg[off + 4..off + 8].copy_from_slice(&60u32.to_be_bytes()); // ttl
        msg[off + 8..off + 10].copy_from_slice(&4u16.to_be_bytes()); // rdlen
        msg[off + 10..off + 14].copy_from_slice(&[93, 184, 216, 34]);
        off += 14;
        // Wrap in UDP/IP: dns_ip:53 → guest:49152.
        let n2 = build_udp_datagram(
            &MAC_A,
            &MAC_GW,
            SLIRP_DNS_IP,
            SLIRP_GUEST_IP,
            53,
            DNS_SRC_PORT,
            &msg[..off],
            &mut resp,
        )
        .unwrap();
        let r = parse_dns_response(&resp[..n2], 0x5308, DNS_SRC_PORT).expect("response parses");
        assert_eq!(r.txid, 0x5308);
        assert_eq!(r.rcode, 0);
        assert_eq!(r.ancount, 1);
        assert_eq!(r.src_ip, SLIRP_DNS_IP);
        // Wrong txid refuses.
        assert!(parse_dns_response(&resp[..n2], 0xDEAD, DNS_SRC_PORT).is_none());
        // QR=0 refuses: flip the flag byte inside the payload and rebuild
        // the datagram so the UDP checksum stays honest.
        let mut msg2 = msg;
        msg2[2] = 0x01;
        msg2[3] = 0x00;
        let mut resp2 = [0u8; 512];
        let n3 = build_udp_datagram(
            &MAC_A, &MAC_GW, SLIRP_DNS_IP, SLIRP_GUEST_IP, 53, DNS_SRC_PORT,
            &msg2[..off], &mut resp2,
        )
        .unwrap();
        assert!(parse_dns_response(&resp2[..n3], 0x5308, DNS_SRC_PORT).is_none());
    }

    #[test]
    fn dns_response_rejects_malformed() {
        let mut out = [0u8; DNS_FRAME_MAX];
        let n = build_dns_query(
            &MAC_GW, &MAC_A, SLIRP_GUEST_IP, SLIRP_DNS_IP, DNS_SRC_PORT, 0x5308, "example.com", &mut out,
        )
        .unwrap();
        // Our own outbound query (QR=0) is not a response.
        assert!(parse_dns_response(&out[..n], 0x5308, DNS_SRC_PORT).is_none());
        // Truncated garbage never parses.
        for len in [14, 34, 42, 50] {
            assert!(parse_dns_response(&out[..len], 0x5308, DNS_SRC_PORT).is_none());
        }
    }

    #[test]
    fn bounds_never_panic_on_garbage() {
        // Every parser must return None, never panic, on arbitrary input.
        let garbage = [0xABu8; 64];
        assert!(frame_ethertype(&garbage[..8]).is_none());
        assert!(parse_arp(&garbage).is_none());
        assert!(ipv4_header(&garbage).is_none());
        assert!(parse_icmp_echo_request(&garbage, SLIRP_GUEST_IP).is_none());
        assert!(parse_icmp_echo_reply(&garbage, ICMP_ECHO_ID).is_none());
        assert!(parse_udp(&garbage).is_none());
        assert!(parse_dns_response(&garbage, 1, 2).is_none());
        let mut out = [0u8; 8];
        let req = IcmpEchoRequest {
            src_ip: SLIRP_GATEWAY_IP,
            id: 1,
            seq: 1,
            icmp_len: 40,
        };
        assert!(build_icmp_echo_reply(&garbage, &req, &MAC_A, SLIRP_GUEST_IP, &MAC_GW, &mut out)
            .is_none());
    }
}
