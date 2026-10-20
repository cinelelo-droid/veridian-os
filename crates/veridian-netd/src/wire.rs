//! Ethernet / ARP / IPv4 / ICMP / UDP / DHCP byte arithmetic.
//!
//! Every builder emits a complete frame starting at the ethernet header;
//! every parser takes such a frame and validates lengths + checksums
//! before returning a borrowed view. `None` means malformed — never an
//! optimistic default.

pub const ETHERTYPE_IPV4: u16 = 0x0800;
pub const ETHERTYPE_ARP: u16 = 0x0806;
pub const ETH_BROADCAST: [u8; 6] = [0xFF; 6];
pub const ETH_HDR: usize = 14;
pub const IPV4_HDR: usize = 20;
pub const ICMP_HDR: usize = 8;
pub const UDP_HDR: usize = 8;
pub const ARP_FRAME_LEN: usize = 42;

pub const BOOTP_FIXED: usize = 236;
pub const DHCP_FRAME_LEN: usize = ETH_HDR + IPV4_HDR + UDP_HDR + BOOTP_FIXED + 4 + 10;
const DHCP_UDP_LEN: u16 = (UDP_HDR + BOOTP_FIXED + 4 + 10) as u16;
const DHCP_IP_LEN: u16 = IPV4_HDR as u16 + DHCP_UDP_LEN;

pub const ICMP_PAYLOAD_LEN: usize = 32;
pub const ICMP_FRAME_LEN: usize = ETH_HDR + IPV4_HDR + ICMP_HDR + ICMP_PAYLOAD_LEN;

// ── Checksums ─────────────────────────────────────────────────────────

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

fn csum_fold(mut sum: u32) -> u16 {
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    sum as u16
}

/// RFC 1071 ones-complement checksum. A correct datagram including its
/// checksum field folds to zero.
pub fn ip_checksum(bytes: &[u8]) -> u16 {
    !csum_fold(csum_words(0, bytes))
}

/// RFC 768 UDP checksum over the IPv4 pseudo-header + whole datagram.
/// The builder computes it with the checksum field zeroed; a receiver
/// validates by folding the wire field to zero. A transmitted 0x0000
/// means "no checksum" (legal for IPv4).
pub fn udp_checksum(src_ip: [u8; 4], dst_ip: [u8; 4], udp: &[u8]) -> u16 {
    let mut sum = csum_words(0, &src_ip);
    sum = csum_words(sum, &dst_ip);
    sum = sum.wrapping_add(0x0011); // zero + proto 17
    sum = sum.wrapping_add(udp.len() as u32);
    sum = csum_words(sum, udp);
    !csum_fold(sum)
}

// ── ARP ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpPacket {
    /// 1 = request, 2 = reply.
    pub oper: u16,
    pub sha: [u8; 6],
    pub spa: [u8; 4],
    pub tha: [u8; 6],
    pub tpa: [u8; 4],
}

pub fn frame_ethertype(frame: &[u8]) -> Option<u16> {
    if frame.len() < ETH_HDR {
        return None;
    }
    Some(u16::from_be_bytes([frame[12], frame[13]]))
}

pub fn build_arp_request(src_mac: [u8; 6], spa: [u8; 4], tpa: [u8; 4]) -> [u8; ARP_FRAME_LEN] {
    let mut f = [0u8; ARP_FRAME_LEN];
    f[0..6].copy_from_slice(&ETH_BROADCAST);
    f[6..12].copy_from_slice(&src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_ARP.to_be_bytes());
    f[14..16].copy_from_slice(&1u16.to_be_bytes()); // ethernet
    f[16..18].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    f[18] = 6;
    f[19] = 4;
    f[20..22].copy_from_slice(&1u16.to_be_bytes()); // request
    f[22..28].copy_from_slice(&src_mac);
    f[28..32].copy_from_slice(&spa);
    f[38..42].copy_from_slice(&tpa);
    f
}

pub fn build_arp_reply(
    src_mac: [u8; 6],
    spa: [u8; 4],
    dst_mac: [u8; 6],
    tpa: [u8; 4],
) -> [u8; ARP_FRAME_LEN] {
    let mut f = build_arp_request(src_mac, spa, tpa);
    f[0..6].copy_from_slice(&dst_mac);
    f[20..22].copy_from_slice(&2u16.to_be_bytes()); // reply
    f[32..38].copy_from_slice(&dst_mac);
    f
}

pub fn parse_arp(frame: &[u8]) -> Option<ArpPacket> {
    if frame.len() < ARP_FRAME_LEN || frame_ethertype(frame) != Some(ETHERTYPE_ARP) {
        return None;
    }
    if u16::from_be_bytes([frame[14], frame[15]]) != 1
        || u16::from_be_bytes([frame[16], frame[17]]) != ETHERTYPE_IPV4
        || frame[18] != 6
        || frame[19] != 4
    {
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

// ── IPv4 ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4View {
    pub header_len: usize,
    pub proto: u8,
    pub ttl: u8,
    pub src: [u8; 4],
    pub dst: [u8; 4],
    pub total_len: usize,
    pub payload_off: usize,
}

/// Validate an ethernet-framed IPv4 header (version/IHL, length bound,
/// header checksum) and return a view. `frame` starts at the ethernet
/// header.
pub fn parse_ipv4(frame: &[u8]) -> Option<Ipv4View> {
    if frame.len() < ETH_HDR + IPV4_HDR || frame_ethertype(frame) != Some(ETHERTYPE_IPV4) {
        return None;
    }
    let ip = ETH_HDR;
    if frame[ip] >> 4 != 4 {
        return None;
    }
    let ihl = ((frame[ip] & 0x0F) as usize) * 4;
    if ihl < IPV4_HDR || frame.len() < ip + ihl {
        return None;
    }
    let total = u16::from_be_bytes([frame[ip + 2], frame[ip + 3]]) as usize;
    if total < ihl || frame.len() < ip + total {
        return None;
    }
    if ip_checksum(&frame[ip..ip + ihl]) != 0 {
        return None;
    }
    Some(Ipv4View {
        header_len: ihl,
        proto: frame[ip + 9],
        ttl: frame[ip + 8],
        src: [frame[ip + 12], frame[ip + 13], frame[ip + 14], frame[ip + 15]],
        dst: [frame[ip + 16], frame[ip + 17], frame[ip + 18], frame[ip + 19]],
        total_len: total,
        payload_off: ip + ihl,
    })
}

fn write_ipv4_header(
    f: &mut [u8],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    proto: u8,
    total_len: u16,
) {
    let ip = ETH_HDR;
    f[ip] = 0x45;
    f[ip + 1] = 0;
    f[ip + 2..ip + 4].copy_from_slice(&total_len.to_be_bytes());
    f[ip + 8] = 64; // TTL
    f[ip + 9] = proto;
    f[ip + 12..ip + 16].copy_from_slice(&src_ip);
    f[ip + 16..ip + 20].copy_from_slice(&dst_ip);
    let csum = ip_checksum(&f[ip..ip + IPV4_HDR]);
    f[ip + 10..ip + 12].copy_from_slice(&csum.to_be_bytes());
}

// ── ICMP ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IcmpEchoReply {
    pub src_ip: [u8; 4],
    pub seq: u16,
    pub ttl: u8,
}

pub fn build_icmp_echo_request(
    dst_mac: [u8; 6],
    src_mac: [u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    id: u16,
    seq: u16,
) -> [u8; ICMP_FRAME_LEN] {
    let mut f = [0u8; ICMP_FRAME_LEN];
    f[0..6].copy_from_slice(&dst_mac);
    f[6..12].copy_from_slice(&src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(
        &mut f,
        src_ip,
        dst_ip,
        1,
        (IPV4_HDR + ICMP_HDR + ICMP_PAYLOAD_LEN) as u16,
    );
    let ic = ETH_HDR + IPV4_HDR;
    f[ic] = 8; // echo request
    f[ic + 4..ic + 6].copy_from_slice(&id.to_be_bytes());
    f[ic + 6..ic + 8].copy_from_slice(&seq.to_be_bytes());
    for (i, b) in f[ic + ICMP_HDR..ic + ICMP_HDR + ICMP_PAYLOAD_LEN]
        .iter_mut()
        .enumerate()
    {
        *b = 0x10 + (i as u8 & 0x2F);
    }
    let csum = ip_checksum(&f[ic..ic + ICMP_HDR + ICMP_PAYLOAD_LEN]);
    f[ic + 2..ic + 4].copy_from_slice(&csum.to_be_bytes());
    f
}

pub fn parse_icmp_echo_reply(frame: &[u8], want_id: u16) -> Option<IcmpEchoReply> {
    let v = parse_ipv4(frame)?;
    if v.proto != 1 || v.total_len < v.header_len + ICMP_HDR {
        return None;
    }
    let ic = v.payload_off;
    if frame[ic] != 0 || frame[ic + 1] != 0 {
        return None;
    }
    if u16::from_be_bytes([frame[ic + 4], frame[ic + 5]]) != want_id {
        return None;
    }
    if ip_checksum(&frame[ic..ETH_HDR + v.total_len]) != 0 {
        return None;
    }
    Some(IcmpEchoReply {
        src_ip: v.src,
        seq: u16::from_be_bytes([frame[ic + 6], frame[ic + 7]]),
        ttl: v.ttl,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IcmpEchoRequest {
    pub src_ip: [u8; 4],
    pub src_mac: [u8; 6],
    pub id: u16,
    pub seq: u16,
    pub payload_len: usize,
}

pub fn parse_icmp_echo_request(frame: &[u8], our_ip: [u8; 4]) -> Option<IcmpEchoRequest> {
    let v = parse_ipv4(frame)?;
    if v.proto != 1 || v.dst != our_ip || v.total_len < v.header_len + ICMP_HDR {
        return None;
    }
    let ic = v.payload_off;
    if frame[ic] != 8 || frame[ic + 1] != 0 {
        return None;
    }
    if ip_checksum(&frame[ic..ETH_HDR + v.total_len]) != 0 {
        return None;
    }
    let mut src_mac = [0u8; 6];
    src_mac.copy_from_slice(&frame[6..12]);
    Some(IcmpEchoRequest {
        src_ip: v.src,
        src_mac,
        id: u16::from_be_bytes([frame[ic + 4], frame[ic + 5]]),
        seq: u16::from_be_bytes([frame[ic + 6], frame[ic + 7]]),
        payload_len: v.total_len - v.header_len - ICMP_HDR,
    })
}

/// Build the echo reply for a request frame, into `out`. Returns the
/// frame length. Only the canonical 20-byte IPv4 header is accepted.
pub fn build_icmp_echo_reply(
    request: &[u8],
    our_mac: [u8; 6],
    our_ip: [u8; 4],
    out: &mut [u8],
) -> Option<usize> {
    let v = parse_ipv4(request)?;
    if v.proto != 1 || v.header_len != IPV4_HDR || v.dst != our_ip {
        return None;
    }
    let ic = v.payload_off;
    if request[ic] != 8 || request[ic + 1] != 0 {
        return None;
    }
    let icmp_len = v.total_len - IPV4_HDR;
    let len = ETH_HDR + IPV4_HDR + icmp_len;
    if out.len() < len {
        return None;
    }
    out[..len].copy_from_slice(&request[..len]);
    out[0..6].copy_from_slice(&request[6..12]); // dst = requester
    out[6..12].copy_from_slice(&our_mac);
    out[ETH_HDR + 12..ETH_HDR + 16].copy_from_slice(&our_ip);
    out[ETH_HDR + 16..ETH_HDR + 20].copy_from_slice(&v.src);
    out[ETH_HDR + 8] = 64;
    out[ETH_HDR + 10..ETH_HDR + 12].fill(0);
    let csum = ip_checksum(&out[ETH_HDR..ETH_HDR + IPV4_HDR]);
    out[ETH_HDR + 10..ETH_HDR + 12].copy_from_slice(&csum.to_be_bytes());
    let ric = ETH_HDR + IPV4_HDR;
    out[ric] = 0; // echo reply
    out[ric + 2..ric + 4].fill(0);
    let csum = ip_checksum(&out[ric..ric + icmp_len]);
    out[ric + 2..ric + 4].copy_from_slice(&csum.to_be_bytes());
    Some(len)
}

// ── UDP ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct UdpDatagram<'a> {
    pub src_ip: [u8; 4],
    pub dst_ip: [u8; 4],
    pub src_port: u16,
    pub dst_port: u16,
    pub payload: &'a [u8],
}

pub fn parse_udp(frame: &[u8], verify_checksum: bool) -> Option<UdpDatagram<'_>> {
    let v = parse_ipv4(frame)?;
    if v.proto != 17 || v.total_len < v.header_len + UDP_HDR {
        return None;
    }
    let udp = v.payload_off;
    let src_port = u16::from_be_bytes([frame[udp], frame[udp + 1]]);
    let dst_port = u16::from_be_bytes([frame[udp + 2], frame[udp + 3]]);
    let udp_len = u16::from_be_bytes([frame[udp + 4], frame[udp + 5]]) as usize;
    if udp_len < UDP_HDR || udp_len > v.total_len - v.header_len {
        return None;
    }
    if verify_checksum {
        let field = u16::from_be_bytes([frame[udp + 6], frame[udp + 7]]);
        if field != 0 && udp_checksum(v.src, v.dst, &frame[udp..udp + udp_len]) != 0 {
            return None;
        }
    }
    Some(UdpDatagram {
        src_ip: v.src,
        dst_ip: v.dst,
        src_port,
        dst_port,
        payload: &frame[udp + UDP_HDR..udp + udp_len],
    })
}

/// Build a UDP/IPv4 frame into `out`; returns the frame length. A zero
/// computed checksum is transmitted as 0xFFFF (0x0000 means "none").
pub fn build_udp_frame(
    dst_mac: [u8; 6],
    src_mac: [u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    src_port: u16,
    dst_port: u16,
    payload: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    let len = ETH_HDR + IPV4_HDR + UDP_HDR + payload.len();
    if out.len() < len || payload.len() > u16::MAX as usize - UDP_HDR {
        return None;
    }
    out[..len].fill(0);
    out[0..6].copy_from_slice(&dst_mac);
    out[6..12].copy_from_slice(&src_mac);
    out[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(
        out,
        src_ip,
        dst_ip,
        17,
        (IPV4_HDR + UDP_HDR + payload.len()) as u16,
    );
    let udp = ETH_HDR + IPV4_HDR;
    out[udp..udp + 2].copy_from_slice(&src_port.to_be_bytes());
    out[udp + 2..udp + 4].copy_from_slice(&dst_port.to_be_bytes());
    out[udp + 4..udp + 6].copy_from_slice(&((UDP_HDR + payload.len()) as u16).to_be_bytes());
    out[udp + UDP_HDR..udp + UDP_HDR + payload.len()].copy_from_slice(payload);
    let mut csum = udp_checksum(src_ip, dst_ip, &out[udp..udp + UDP_HDR + payload.len()]);
    if csum == 0 {
        csum = 0xFFFF;
    }
    out[udp + 6..udp + 8].copy_from_slice(&csum.to_be_bytes());
    Some(len)
}

// ── DHCP (DISCOVER → OFFER) ───────────────────────────────────────────

pub fn build_dhcp_discover(src_mac: [u8; 6], xid: u32) -> [u8; DHCP_FRAME_LEN] {
    let mut f = [0u8; DHCP_FRAME_LEN];
    f[0..6].copy_from_slice(&ETH_BROADCAST);
    f[6..12].copy_from_slice(&src_mac);
    f[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    write_ipv4_header(&mut f, [0; 4], [255, 255, 255, 255], 17, DHCP_IP_LEN);
    let udp = ETH_HDR + IPV4_HDR;
    f[udp..udp + 2].copy_from_slice(&68u16.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&67u16.to_be_bytes());
    f[udp + 4..udp + 6].copy_from_slice(&DHCP_UDP_LEN.to_be_bytes());
    // UDP checksum 0 is legal for IPv4 (kernel net MVP parity).
    let b = udp + UDP_HDR;
    f[b] = 1; // BOOTREQUEST
    f[b + 1] = 1; // ethernet
    f[b + 2] = 6; // hlen
    f[b + 4..b + 8].copy_from_slice(&xid.to_be_bytes());
    f[b + 10..b + 12].copy_from_slice(&0x8000u16.to_be_bytes()); // broadcast
    f[b + 28..b + 34].copy_from_slice(&src_mac);
    let o = b + BOOTP_FIXED;
    f[o..o + 4].copy_from_slice(&[99, 130, 83, 99]);
    // 53 discover; 55 PRL {subnet, router, dns}; end.
    f[o + 4..o + 14].copy_from_slice(&[53, 1, 1, 55, 3, 1, 3, 6, 255, 0]);
    f
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DhcpOffer {
    pub yiaddr: [u8; 4],
    pub gateway: [u8; 4],
}

pub fn parse_dhcp_offer(frame: &[u8], want_xid: u32) -> Option<DhcpOffer> {
    let udp = parse_udp(frame, false)?;
    if udp.src_port != 67 || udp.dst_port != 68 {
        return None;
    }
    let b = udp.payload;
    if b.len() < BOOTP_FIXED || b[0] != 2 {
        return None; // BOOTREPLY
    }
    if u32::from_be_bytes([b[4], b[5], b[6], b[7]]) != want_xid {
        return None;
    }
    let yiaddr = [b[16], b[17], b[18], b[19]];
    if yiaddr == [0; 4] {
        return None;
    }
    let siaddr = [b[20], b[21], b[22], b[23]];
    let mut router: Option<[u8; 4]> = None;
    let mut i = BOOTP_FIXED;
    if b.len() >= BOOTP_FIXED + 4 && b[BOOTP_FIXED..BOOTP_FIXED + 4] == [99, 130, 83, 99] {
        i += 4;
        while i < b.len() {
            let opt = b[i];
            if opt == 255 {
                break;
            }
            if opt == 0 {
                i += 1;
                continue;
            }
            if i + 1 >= b.len() {
                break;
            }
            let l = b[i + 1] as usize;
            if i + 2 + l > b.len() {
                break;
            }
            if opt == 53 && l >= 1 && b[i + 2] != 2 {
                return None; // not an OFFER
            }
            if opt == 3 && l >= 4 && router.is_none() {
                router = Some([b[i + 2], b[i + 3], b[i + 4], b[i + 5]]);
            }
            i += 2 + l;
        }
    }
    let gateway = match router {
        Some(r) => r,
        None if siaddr != [0; 4] => siaddr,
        None => udp.src_ip,
    };
    Some(DhcpOffer { yiaddr, gateway })
}

// ── Host tests ────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const MAC_A: [u8; 6] = [0x02, 1, 2, 3, 4, 5];
    const MAC_B: [u8; 6] = [0x02, 6, 7, 8, 9, 10];
    const IP_A: [u8; 4] = [10, 0, 2, 15];
    const IP_B: [u8; 4] = [10, 0, 2, 2];

    #[test]
    fn checksum_known_value_and_self_fold() {
        // RFC 1071 example header-ish bytes: a valid checksum folds to 0.
        let mut hdr = [0u8; 20];
        hdr[0] = 0x45;
        hdr[2] = 0; hdr[3] = 20;
        hdr[8] = 64;
        hdr[9] = 1;
        hdr[12..16].copy_from_slice(&IP_A);
        hdr[16..20].copy_from_slice(&IP_B);
        let c = ip_checksum(&hdr);
        hdr[10..12].copy_from_slice(&c.to_be_bytes());
        assert_eq!(ip_checksum(&hdr), 0);
        assert_ne!(c, 0);
    }

    #[test]
    fn arp_request_and_reply_shapes() {
        let req = build_arp_request(MAC_A, IP_A, IP_B);
        assert_eq!(&req[0..6], &ETH_BROADCAST);
        assert_eq!(u16::from_be_bytes([req[12], req[13]]), ETHERTYPE_ARP);
        let p = parse_arp(&req).expect("parse request");
        assert_eq!(p.oper, 1);
        assert_eq!(p.sha, MAC_A);
        assert_eq!(p.spa, IP_A);
        assert_eq!(p.tpa, IP_B);
        assert_eq!(p.tha, [0; 6]);

        let rep = build_arp_reply(MAC_B, IP_B, MAC_A, IP_A);
        let p = parse_arp(&rep).expect("parse reply");
        assert_eq!(p.oper, 2);
        assert_eq!(p.sha, MAC_B);
        assert_eq!(p.tha, MAC_A);
        assert_eq!(p.tpa, IP_A);
        assert_eq!(&rep[0..6], &MAC_A);
    }

    #[test]
    fn arp_rejects_wrong_ethertype_and_short_frames() {
        let mut req = build_arp_request(MAC_A, IP_A, IP_B);
        req[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
        assert!(parse_arp(&req).is_none());
        assert!(parse_arp(&build_arp_request(MAC_A, IP_A, IP_B)[..40]).is_none());
    }

    #[test]
    fn ipv4_udp_roundtrip_with_checksum() {
        let payload = b"hello-netd";
        let mut out = [0u8; 128];
        let len = build_udp_frame(MAC_B, MAC_A, IP_A, IP_B, 49152, 9, payload, &mut out)
            .expect("build");
        assert_eq!(len, ETH_HDR + IPV4_HDR + UDP_HDR + payload.len());
        let v = parse_ipv4(&out[..len]).expect("ipv4");
        assert_eq!(v.proto, 17);
        assert_eq!(v.src, IP_A);
        assert_eq!(v.dst, IP_B);
        let udp = parse_udp(&out[..len], true).expect("udp");
        assert_eq!(udp.src_port, 49152);
        assert_eq!(udp.dst_port, 9);
        assert_eq!(udp.payload, payload);
    }

    #[test]
    fn ipv4_rejects_bad_checksum_and_truncation() {
        let mut out = [0u8; 128];
        let len = build_udp_frame(MAC_B, MAC_A, IP_A, IP_B, 1, 2, b"x", &mut out).expect("build");
        assert!(parse_ipv4(&out[..len]).is_some());
        out[ETH_HDR + 10] ^= 0xFF;
        assert!(parse_ipv4(&out[..len]).is_none());
        out[ETH_HDR + 10] ^= 0xFF;
        assert!(parse_ipv4(&out[..len - 1]).is_none());
    }

    #[test]
    fn udp_checksum_mismatch_rejected_when_verified() {
        let mut out = [0u8; 128];
        let len = build_udp_frame(MAC_B, MAC_A, IP_A, IP_B, 1, 2, b"payload", &mut out)
            .expect("build");
        let udp = ETH_HDR + IPV4_HDR;
        out[udp + 8] ^= 0x01; // corrupt payload
        // IPv4 header checksum is still valid; UDP verification must fail.
        assert!(parse_ipv4(&out[..len]).is_some());
        assert!(parse_udp(&out[..len], true).is_none());
        assert!(parse_udp(&out[..len], false).is_some());
    }

    #[test]
    fn icmp_request_reply_and_parse() {
        let req = build_icmp_echo_request(MAC_B, MAC_A, IP_A, IP_B, 0x1234, 7);
        let parsed = parse_icmp_echo_request(&req, IP_B).expect("request");
        assert_eq!(parsed.src_ip, IP_A);
        assert_eq!(parsed.src_mac, MAC_A);
        assert_eq!(parsed.id, 0x1234);
        assert_eq!(parsed.seq, 7);
        assert_eq!(parsed.payload_len, ICMP_PAYLOAD_LEN);
        assert!(parse_icmp_echo_request(&req, IP_A).is_none());

        let mut out = [0u8; ICMP_FRAME_LEN];
        let len = build_icmp_echo_reply(&req, MAC_B, IP_B, &mut out).expect("reply");
        assert_eq!(len, ICMP_FRAME_LEN);
        let reply = parse_icmp_echo_reply(&out[..len], 0x1234).expect("parse reply");
        assert_eq!(reply.src_ip, IP_B);
        assert_eq!(reply.seq, 7);
        assert_eq!(reply.ttl, 64);
        assert!(parse_icmp_echo_reply(&out[..len], 0x4321).is_none());
        // A request is not a reply (type gate).
        assert!(parse_icmp_echo_reply(&req, 0x1234).is_none());
    }

    #[test]
    fn dhcp_discover_shape_and_offer_parse() {
        let discover = build_dhcp_discover(MAC_A, 0xDEAD_BEEF);
        assert_eq!(discover.len(), DHCP_FRAME_LEN);
        let v = parse_ipv4(&discover).expect("ipv4");
        assert_eq!(v.proto, 17);
        assert_eq!(v.src, [0; 4]);
        assert_eq!(v.dst, [255; 4]);
        let udp = parse_udp(&discover, false).expect("udp");
        assert_eq!(udp.src_port, 68);
        assert_eq!(udp.dst_port, 67);

        // Build a synthetic OFFER from the DISCOVER's header, reversing
        // ports and filling BOOTREPLY + yiaddr + router option.
        let mut offer = [0u8; 300];
        let len = ETH_HDR + IPV4_HDR + UDP_HDR + BOOTP_FIXED + 4 + 10;
        offer[..len].copy_from_slice(&discover[..len]);
        offer[0..6].copy_from_slice(&MAC_A);
        offer[6..12].copy_from_slice(&MAC_B);
        offer[ETH_HDR + 12..ETH_HDR + 16].copy_from_slice(&IP_B);
        offer[ETH_HDR + 16..ETH_HDR + 20].copy_from_slice(&[255; 4]);
        offer[ETH_HDR + 8] = 64;
        offer[ETH_HDR + 10..ETH_HDR + 12].fill(0);
        let c = ip_checksum(&offer[ETH_HDR..ETH_HDR + IPV4_HDR]);
        offer[ETH_HDR + 10..ETH_HDR + 12].copy_from_slice(&c.to_be_bytes());
        let udp = ETH_HDR + IPV4_HDR;
        offer[udp..udp + 2].copy_from_slice(&67u16.to_be_bytes());
        offer[udp + 2..udp + 4].copy_from_slice(&68u16.to_be_bytes());
        let b = udp + UDP_HDR;
        offer[b] = 2; // BOOTREPLY
        offer[b + 16..b + 20].copy_from_slice(&IP_A); // yiaddr
        offer[b + 20..b + 24].copy_from_slice(&IP_B); // siaddr
        let o = b + BOOTP_FIXED;
        offer[o..o + 4].copy_from_slice(&[99, 130, 83, 99]);
        offer[o + 4..o + 14].copy_from_slice(&[53, 1, 2, 3, 4, 10, 0, 2, 2, 255]);
        let parsed = parse_dhcp_offer(&offer[..len], 0xDEAD_BEEF).expect("offer");
        assert_eq!(parsed.yiaddr, IP_A);
        assert_eq!(parsed.gateway, IP_B);
        assert!(parse_dhcp_offer(&offer[..len], 0xDEAD_BEEE).is_none());
        offer[b] = 1;
        assert!(parse_dhcp_offer(&offer[..len], 0xDEAD_BEEF).is_none());
    }
}
