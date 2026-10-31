//! Wire-format parsers and encoders (Ethernet, ARP, IPv4, ICMP, UDP,
//! TCP headers). Every parser is total: arbitrary bytes in, a typed
//! [`WireError`] out, never a panic, never an unbounded loop, never a
//! slice that escapes its input. Offsets and lengths are validated
//! BEFORE any field is trusted, and every read is bounds-checked
//! explicitly (the fuzz corpus exercises exactly these paths).

use crate::checksum;
use crate::limits;

pub type WireResult<T> = Result<T, WireError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// Frame shorter than the header being parsed.
    TooShort,
    /// Frame longer than the profile's MTU bound.
    TooLarge,
    /// Ethertype this profile does not carry (only IPv4/ARP).
    Ethertype,
    /// ARP: wrong hardware/protocol/type sizes for Ethernet+IPv4.
    ArpShape,
    /// IPv4: version, IHL or total-length disagree with the frame.
    Ipv4Shape,
    /// IPv4: fragmented datagram (MF set or offset ≠ 0) — not supported.
    Ipv4Fragmented,
    /// IPv4: header checksum mismatch.
    Ipv4Checksum,
    /// UDP: length field disagrees with the datagram.
    UdpShape,
    /// UDP: checksum mismatch (a zero checksum is legal for IPv4 UDP).
    UdpChecksum,
    /// TCP: header length outside 20..=60 or exceeding the segment.
    TcpShape,
    /// TCP: checksum mismatch.
    TcpChecksum,
    /// ICMP: type/code/length outside the echo subset this stack serves.
    IcmpShape,
    /// ICMP: checksum mismatch.
    IcmpChecksum,
}

// ── Ethernet ────────────────────────────────────────────────────────

pub const ETHERTYPE_IPV4: u16 = 0x0800;
pub const ETHERTYPE_ARP: u16 = 0x0806;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EthHdr {
    pub dst: [u8; 6],
    pub src: [u8; 6],
    pub ethertype: u16,
}

impl EthHdr {
    pub fn parse(frame: &[u8]) -> WireResult<(Self, &[u8])> {
        if frame.len() < limits::ETH_HDR {
            return Err(WireError::TooShort);
        }
        if frame.len() > limits::ETH_FRAME_MAX {
            return Err(WireError::TooLarge);
        }
        let mut dst = [0u8; 6];
        dst.copy_from_slice(&frame[0..6]);
        let mut src = [0u8; 6];
        src.copy_from_slice(&frame[6..12]);
        let ethertype = u16::from_be_bytes([frame[12], frame[13]]);
        if ethertype != ETHERTYPE_IPV4 && ethertype != ETHERTYPE_ARP {
            return Err(WireError::Ethertype);
        }
        Ok((Self { dst, src, ethertype }, &frame[limits::ETH_HDR..]))
    }

    /// Write the header into `out` and return the header length.
    pub fn emit(&self, out: &mut [u8]) -> usize {
        out[0..6].copy_from_slice(&self.dst);
        out[6..12].copy_from_slice(&self.src);
        out[12..14].copy_from_slice(&self.ethertype.to_be_bytes());
        limits::ETH_HDR
    }
}

// ── ARP (RFC 826, Ethernet + IPv4 only) ─────────────────────────────

pub const ARP_HTYPE_ETHER: u16 = 1;
pub const ARP_PTYPE_IPV4: u16 = 0x0800;
pub const ARP_OP_REQUEST: u16 = 1;
pub const ARP_OP_REPLY: u16 = 2;
pub const ARP_PKT_LEN: usize = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpPkt {
    pub op: u16,
    pub sha: [u8; 6],
    pub spa: [u8; 4],
    pub tha: [u8; 6],
    pub tpa: [u8; 4],
}

impl ArpPkt {
    pub fn parse(payload: &[u8]) -> WireResult<Self> {
        if payload.len() < ARP_PKT_LEN {
            return Err(WireError::TooShort);
        }
        let htype = u16::from_be_bytes([payload[0], payload[1]]);
        let ptype = u16::from_be_bytes([payload[2], payload[3]]);
        let hlen = payload[4];
        let plen = payload[5];
        let op = u16::from_be_bytes([payload[6], payload[7]]);
        if htype != ARP_HTYPE_ETHER || ptype != ARP_PTYPE_IPV4 || hlen != 6 || plen != 4 {
            return Err(WireError::ArpShape);
        }
        if op != ARP_OP_REQUEST && op != ARP_OP_REPLY {
            return Err(WireError::ArpShape);
        }
        let mut pkt = Self {
            op,
            sha: [0; 6],
            spa: [0; 4],
            tha: [0; 6],
            tpa: [0; 4],
        };
        pkt.sha.copy_from_slice(&payload[8..14]);
        pkt.spa.copy_from_slice(&payload[14..18]);
        pkt.tha.copy_from_slice(&payload[18..24]);
        pkt.tpa.copy_from_slice(&payload[24..28]);
        Ok(pkt)
    }

    pub fn emit(&self, out: &mut [u8]) -> usize {
        out[0..2].copy_from_slice(&ARP_HTYPE_ETHER.to_be_bytes());
        out[2..4].copy_from_slice(&ARP_PTYPE_IPV4.to_be_bytes());
        out[4] = 6;
        out[5] = 4;
        out[6..8].copy_from_slice(&self.op.to_be_bytes());
        out[8..14].copy_from_slice(&self.sha);
        out[14..18].copy_from_slice(&self.spa);
        out[18..24].copy_from_slice(&self.tha);
        out[24..28].copy_from_slice(&self.tpa);
        ARP_PKT_LEN
    }
}

// ── IPv4 (RFC 791; no reassembly) ───────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Hdr {
    pub total_len: u16,
    pub id: u16,
    pub ttl: u8,
    pub proto: u8,
    pub src: [u8; 4],
    pub dst: [u8; 4],
    /// Header length in bytes (validated 20..=60).
    pub hdr_len: usize,
}

impl Ipv4Hdr {
    pub const PROTO_ICMP: u8 = 1;
    pub const PROTO_TCP: u8 = 6;
    pub const PROTO_UDP: u8 = 17;

    pub fn parse(seg: &[u8]) -> WireResult<(Self, &[u8])> {
        if seg.len() < 20 {
            return Err(WireError::TooShort);
        }
        let version = seg[0] >> 4;
        if version != 4 {
            return Err(WireError::Ipv4Shape);
        }
        let ihl = (seg[0] & 0x0F) as usize;
        if ihl < 5 || ihl > 15 {
            return Err(WireError::Ipv4Shape);
        }
        let hdr_len = ihl * 4;
        if seg.len() < hdr_len {
            return Err(WireError::TooShort);
        }
        let total_len = u16::from_be_bytes([seg[2], seg[3]]);
        if total_len < hdr_len as u16 || total_len as usize > seg.len() {
            // Truncated frame or a length lying past the buffer — both
            // are malformed for our purposes (Ethernet already bounded
            // the frame; padding may make seg longer than total_len,
            // which is legal, but never shorter).
            return Err(WireError::Ipv4Shape);
        }
        if total_len > limits::IPV4_MAX_TOTAL {
            return Err(WireError::TooLarge);
        }
        let flags_frag = u16::from_be_bytes([seg[6], seg[7]]);
        if flags_frag & 0x3FFF != 0 {
            // MF set (0x2000) or nonzero offset — no reassembly here.
            return Err(WireError::Ipv4Fragmented);
        }
        if !checksum::verify_with_field(0, &seg[..hdr_len], 10) {
            return Err(WireError::Ipv4Checksum);
        }
        let hdr = Self {
            total_len,
            id: u16::from_be_bytes([seg[4], seg[5]]),
            ttl: seg[8],
            proto: seg[9],
            src: [seg[12], seg[13], seg[14], seg[15]],
            dst: [seg[16], seg[17], seg[18], seg[19]],
            hdr_len,
        };
        let end = total_len as usize;
        Ok((hdr, &seg[hdr_len..end]))
    }

    /// Emit a 20-byte header (no options — senders here never use them)
    /// with a freshly computed header checksum. `payload_len` is the
    /// upper-layer length; `id` rides for duplicate detection.
    pub fn emit(
        out: &mut [u8],
        src: [u8; 4],
        dst: [u8; 4],
        proto: u8,
        payload_len: usize,
        id: u16,
    ) -> usize {
        let total = 20 + payload_len;
        out[0] = 0x45;
        out[1] = 0; // DSCP/ECN
        out[2..4].copy_from_slice(&(total as u16).to_be_bytes());
        out[4..6].copy_from_slice(&id.to_be_bytes());
        out[6..8].copy_from_slice(&0u16.to_be_bytes()); // no flags, no frag
        out[8] = limits::IPV4_TTL_DEFAULT;
        out[9] = proto;
        out[10..12].copy_from_slice(&0u16.to_be_bytes()); // checksum slot
        out[12..16].copy_from_slice(&src);
        out[16..20].copy_from_slice(&dst);
        let c = checksum::checksum(&out[..20]);
        out[10..12].copy_from_slice(&c.to_be_bytes());
        20
    }
}

// ── UDP ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpHdr {
    pub src: u16,
    pub dst: u16,
    pub len: u16,
    pub checksum: u16,
}

impl UdpHdr {
    /// Parse within `datagram` (the exact IPv4 payload slice) and return
    /// the header plus the payload slice. `pseudo` is the pre-computed
    /// pseudo-header sum for checksum validation.
    pub fn parse(datagram: &[u8], pseudo: u32, validate_csum: bool) -> WireResult<(Self, &[u8])> {
        if datagram.len() < 8 {
            return Err(WireError::TooShort);
        }
        let hdr = Self {
            src: u16::from_be_bytes([datagram[0], datagram[1]]),
            dst: u16::from_be_bytes([datagram[2], datagram[3]]),
            len: u16::from_be_bytes([datagram[4], datagram[5]]),
            checksum: u16::from_be_bytes([datagram[6], datagram[7]]),
        };
        if hdr.len < 8 || hdr.len as usize > datagram.len() {
            return Err(WireError::UdpShape);
        }
        if hdr.len as usize > limits::IPV4_MAX_TOTAL as usize - 28 {
            return Err(WireError::TooLarge);
        }
        let payload = &datagram[8..hdr.len as usize];
        if validate_csum && hdr.checksum != 0 {
            let ok = checksum::verify_with_field(pseudo, &datagram[..hdr.len as usize], 6);
            if !ok {
                return Err(WireError::UdpChecksum);
            }
        }
        Ok((hdr, payload))
    }

    /// Emit header + payload into `out`; returns total written. UDP
    /// checksum is always computed (never 0) on emit — receivers in the
    /// wild expect it and our own parser accepts both.
    pub fn emit(
        out: &mut [u8],
        src: u16,
        dst: u16,
        payload: &[u8],
        ip_src: [u8; 4],
        ip_dst: [u8; 4],
    ) -> usize {
        let total = 8 + payload.len();
        out[0..2].copy_from_slice(&src.to_be_bytes());
        out[2..4].copy_from_slice(&dst.to_be_bytes());
        out[4..6].copy_from_slice(&(total as u16).to_be_bytes());
        out[6..8].copy_from_slice(&0u16.to_be_bytes());
        out[8..8 + payload.len()].copy_from_slice(payload);
        let pseudo =
            checksum::pseudo_header_sum(ip_src, ip_dst, Ipv4Hdr::PROTO_UDP, total as u16);
        let c = checksum::fold(checksum::sum_bytes(pseudo, &out[..total]));
        out[6..8].copy_from_slice(&c.to_be_bytes());
        total
    }
}

// ── TCP (RFC 9293 subset) ───────────────────────────────────────────

pub const TCP_FLAG_FIN: u8 = 0x01;
pub const TCP_FLAG_SYN: u8 = 0x02;
pub const TCP_FLAG_RST: u8 = 0x04;
pub const TCP_FLAG_PSH: u8 = 0x08;
pub const TCP_FLAG_ACK: u8 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpHdr {
    pub src: u16,
    pub dst: u16,
    pub seq: u32,
    pub ack: u32,
    pub flags: u8,
    pub window: u16,
    pub hdr_len: usize,
}

impl TcpHdr {
    /// Parse within `segment` (the exact IPv4 payload slice).
    pub fn parse(segment: &[u8], pseudo: u32) -> WireResult<(Self, &[u8])> {
        if segment.len() < 20 {
            return Err(WireError::TooShort);
        }
        let data_off = segment[12] >> 4;
        if data_off < 5 || data_off > 15 {
            return Err(WireError::TcpShape);
        }
        let hdr_len = data_off as usize * 4;
        if hdr_len > segment.len() {
            return Err(WireError::TcpShape);
        }
        let hdr = Self {
            src: u16::from_be_bytes([segment[0], segment[1]]),
            dst: u16::from_be_bytes([segment[2], segment[3]]),
            seq: u32::from_be_bytes([segment[4], segment[5], segment[6], segment[7]]),
            ack: u32::from_be_bytes([segment[8], segment[9], segment[10], segment[11]]),
            flags: segment[13] & 0x3F,
            window: u16::from_be_bytes([segment[14], segment[15]]),
            hdr_len,
        };
        if !checksum::verify_with_field(pseudo, &segment[..segment.len()], 16) {
            return Err(WireError::TcpChecksum);
        }
        Ok((hdr, &segment[hdr_len..]))
    }

    /// Emit a header (with an MSS option when `mss` is `Some`) plus
    /// payload into `out`; returns bytes written. The pseudo-header
    /// inputs are the IPv4 addresses and the TOTAL TCP length.
    pub fn emit(
        out: &mut [u8],
        src: u16,
        dst: u16,
        seq: u32,
        ack: u32,
        flags: u8,
        window: u16,
        payload: &[u8],
        mss: Option<u16>,
        ip_src: [u8; 4],
        ip_dst: [u8; 4],
    ) -> usize {
        let mut hdr_len = 20;
        out[0..2].copy_from_slice(&src.to_be_bytes());
        out[2..4].copy_from_slice(&dst.to_be_bytes());
        out[4..8].copy_from_slice(&seq.to_be_bytes());
        out[8..12].copy_from_slice(&ack.to_be_bytes());
        out[12] = 0;
        out[13] = flags & 0x3F;
        out[14..16].copy_from_slice(&window.to_be_bytes());
        out[16..18].copy_from_slice(&0u16.to_be_bytes()); // checksum slot
        out[18..20].copy_from_slice(&0u16.to_be_bytes()); // urgent
        if let Some(m) = mss {
            out[20] = 2; // KIND
            out[21] = 4; // LEN
            out[22..24].copy_from_slice(&m.to_be_bytes());
            hdr_len = 24;
        }
        out[12] = ((hdr_len / 4) as u8) << 4;
        out[hdr_len..hdr_len + payload.len()].copy_from_slice(payload);
        let total = hdr_len + payload.len();
        let pseudo = checksum::pseudo_header_sum(
            ip_src,
            ip_dst,
            Ipv4Hdr::PROTO_TCP,
            total as u16,
        );
        let c = checksum::fold(checksum::sum_bytes(pseudo, &out[..total]));
        out[16..18].copy_from_slice(&c.to_be_bytes());
        total
    }
}

// ── ICMP (echo subset) ──────────────────────────────────────────────

pub const ICMP_ECHO_REPLY: u8 = 0;
pub const ICMP_ECHO_REQUEST: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IcmpEcho {
    pub id: u16,
    pub seq: u16,
}

impl IcmpEcho {
    /// Parse an echo request/reply message (RFC 792: type, code=0,
    /// checksum, id, seq, data). Returns the echo fields and data.
    pub fn parse(msg: &[u8]) -> WireResult<(u8, Self, &[u8])> {
        if msg.len() < 8 {
            return Err(WireError::TooShort);
        }
        let typ = msg[0];
        if (typ != ICMP_ECHO_REQUEST && typ != ICMP_ECHO_REPLY) || msg[1] != 0 {
            return Err(WireError::IcmpShape);
        }
        if !checksum::verify_with_field(0, msg, 2) {
            return Err(WireError::IcmpChecksum);
        }
        Ok((
            typ,
            Self {
                id: u16::from_be_bytes([msg[4], msg[5]]),
                seq: u16::from_be_bytes([msg[6], msg[7]]),
            },
            &msg[8..],
        ))
    }

    /// Emit an echo request or reply with `data` as payload.
    pub fn emit(out: &mut [u8], typ: u8, id: u16, seq: u16, data: &[u8]) -> usize {
        out[0] = typ;
        out[1] = 0;
        out[2..4].copy_from_slice(&0u16.to_be_bytes());
        out[4..6].copy_from_slice(&id.to_be_bytes());
        out[6..8].copy_from_slice(&seq.to_be_bytes());
        out[8..8 + data.len()].copy_from_slice(data);
        let c = checksum::checksum(&out[..8 + data.len()]);
        out[2..4].copy_from_slice(&c.to_be_bytes());
        8 + data.len()
    }
}

// ── Address helpers ─────────────────────────────────────────────────

pub const IPV4_BROADCAST: [u8; 4] = [255, 255, 255, 255];

pub fn ipv4_is_broadcast(a: [u8; 4]) -> bool {
    a == IPV4_BROADCAST
}

pub fn ipv4_is_multicast(a: [u8; 4]) -> bool {
    a[0] & 0xF0 == 0xE0
}

pub fn ipv4_is_unspecified(a: [u8; 4]) -> bool {
    a == [0, 0, 0, 0]
}

/// `addr & mask` — prefix mask assumed contiguous (config-checked).
pub fn ipv4_mask_apply(addr: [u8; 4], mask: [u8; 4]) -> [u8; 4] {
    [
        addr[0] & mask[0],
        addr[1] & mask[1],
        addr[2] & mask[2],
        addr[3] & mask[3],
    ]
}

pub fn ipv4_same_subnet(a: [u8; 4], b: [u8; 4], mask: [u8; 4]) -> bool {
    ipv4_mask_apply(a, mask) == ipv4_mask_apply(b, mask)
}

/// Sequence-number comparators (RFC 793 §3.3 with 2^31 arithmetic
/// serial number space). SNLT = "a strictly before b".
pub const fn seq_lt(a: u32, b: u32) -> bool {
    let d = b.wrapping_sub(a);
    d != 0 && d < 0x8000_0000
}

pub const fn seq_le(a: u32, b: u32) -> bool {
    let d = b.wrapping_sub(a);
    d < 0x8000_0000
}

/// Segment fits in window `win` starting at `win_start`?
pub const fn seq_in_window(seq: u32, win_start: u32, win: u16) -> bool {
    let off = seq.wrapping_sub(win_start);
    off < win as u32
}

/// u16 window arithmetic with the RFC 793 scaling-free bound.
pub fn uadd16(a: u16, b: u32) -> u16 {
    let v = a as u32 + b;
    if v > 0xFFFF {
        0xFFFF
    } else {
        v as u16
    }
}

/// Format helpers (diagnostics only; no core::fmt dependency).
pub fn fmt_ipv4(out: &mut [u8; 16], a: [u8; 4]) -> usize {
    let mut n = 0;
    for (i, oct) in a.iter().enumerate() {
        if i > 0 {
            out[n] = b'.';
            n += 1;
        }
        n += fmt_u8_dec(&mut out[n..], *oct);
    }
    n
}

pub fn fmt_u8_dec(out: &mut [u8], mut v: u8) -> usize {
    let mut buf = [0u8; 3];
    let mut i = 0;
    loop {
        buf[i] = b'0' + v % 10;
        v /= 10;
        i += 1;
        if v == 0 {
            break;
        }
    }
    for k in 0..i {
        out[k] = buf[i - 1 - k];
    }
    i
}

/// Parse dotted-quad (config surface; bounded, total).
pub fn parse_ipv4(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut octet = 0u32;
    let mut idx = 0usize;
    let mut digits = 0;
    for &c in s {
        match c {
            b'0'..=b'9' => {
                octet = octet * 10 + (c - b'0') as u32;
                if octet > 255 || digits >= 3 {
                    return None;
                }
                digits += 1;
            }
            b'.' => {
                if digits == 0 || idx >= 3 {
                    return None;
                }
                out[idx] = octet as u8;
                idx += 1;
                octet = 0;
                digits = 0;
            }
            _ => return None,
        }
    }
    if digits == 0 || idx != 3 {
        return None;
    }
    out[3] = octet as u8;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eth_parse_rejects_short_and_wrong_type() {
        let mut f = [0u8; 20];
        f[12] = 0x08;
        f[13] = 0x00;
        assert!(matches!(EthHdr::parse(&f[..13]), Err(WireError::TooShort)));
        f[13] = 0x06; // ARP
        let (h, _) = EthHdr::parse(&f).unwrap();
        assert_eq!(h.ethertype, ETHERTYPE_ARP);
        f[12] = 0x81;
        f[13] = 0x00; // VLAN tag
        assert!(matches!(EthHdr::parse(&f), Err(WireError::Ethertype)));
    }

    #[test]
    fn arp_roundtrip() {
        let p = ArpPkt {
            op: ARP_OP_REQUEST,
            sha: [2, 3, 4, 5, 6, 7],
            spa: [10, 1, 2, 3],
            tha: [0; 6],
            tpa: [10, 1, 2, 99],
        };
        let mut buf = [0u8; 64];
        let n = p.emit(&mut buf);
        assert_eq!(n, 28);
        assert_eq!(ArpPkt::parse(&buf[..n]).unwrap(), p);
        // Bad htype refused.
        let mut bad = buf;
        bad[0] = 0;
        assert!(matches!(ArpPkt::parse(&bad[..n]), Err(WireError::ArpShape)));
    }

    fn build_ipv4(payload_len: usize, mf: bool, frag_off: u16, corrupt: bool) -> Vec<u8> {
        let total = 20 + payload_len;
        let mut p = vec![0u8; total];
        p[0] = 0x45;
        p[2..4].copy_from_slice(&(total as u16).to_be_bytes());
        let ff = (u16::from(mf) << 13) | (frag_off & 0x1FFF);
        p[6..8].copy_from_slice(&ff.to_be_bytes());
        p[8] = 64;
        p[9] = 17;
        p[12..16].copy_from_slice(&[10, 0, 0, 1]);
        p[16..20].copy_from_slice(&[10, 0, 0, 2]);
        let mut c = checksum::checksum(&p[..20]);
        if corrupt {
            c = !c;
        }
        p[10..12].copy_from_slice(&c.to_be_bytes());
        p
    }

    #[test]
    fn ipv4_parse_validates_shape_fragments_checksum() {
        assert!(Ipv4Hdr::parse(&build_ipv4(8, false, 0, false)).is_ok());
        assert!(matches!(
            Ipv4Hdr::parse(&build_ipv4(8, true, 0, false)),
            Err(WireError::Ipv4Fragmented)
        ));
        assert!(matches!(
            Ipv4Hdr::parse(&build_ipv4(8, false, 1, false)),
            Err(WireError::Ipv4Fragmented)
        ));
        assert!(matches!(
            Ipv4Hdr::parse(&build_ipv4(8, false, 0, true)),
            Err(WireError::Ipv4Checksum)
        ));
        let mut short = build_ipv4(8, false, 0, false);
        short[2..4].copy_from_slice(&100u16.to_be_bytes()); // len > buffer
        assert!(matches!(Ipv4Hdr::parse(&short), Err(WireError::Ipv4Shape)));
    }

    #[test]
    fn ipv4_emit_header_checksums() {
        let mut out = [0u8; 64];
        let n = Ipv4Hdr::emit(&mut out, [1, 2, 3, 4], [5, 6, 7, 8], 17, 12, 0x1234);
        assert_eq!(n, 20);
        let (h, rest) = Ipv4Hdr::parse(&out[..32]).unwrap();
        assert_eq!(h.total_len, 32);
        assert_eq!(rest.len(), 12);
    }

    #[test]
    fn udp_emit_parse_roundtrip_with_checksum() {
        let mut out = [0u8; 64];
        let payload = b"veridian!";
        let n = UdpHdr::emit(&mut out, 1111, 2222, payload, [10, 0, 0, 1], [10, 0, 0, 2]);
        let pseudo = checksum::pseudo_header_sum(
            [10, 0, 0, 1],
            [10, 0, 0, 2],
            Ipv4Hdr::PROTO_UDP,
            n as u16,
        );
        let (h, rest) = UdpHdr::parse(&out[..n], pseudo, true).unwrap();
        assert_eq!((h.src, h.dst), (1111, 2222));
        assert_eq!(rest, payload);
        // Corrupt one payload byte → checksum failure.
        let mut bad = out;
        bad[9] ^= 1;
        assert!(matches!(
            UdpHdr::parse(&bad[..n], pseudo, true),
            Err(WireError::UdpChecksum)
        ));
        // A lying length field is refused.
        let mut lying = out;
        lying[4..6].copy_from_slice(&999u16.to_be_bytes());
        assert!(matches!(
            UdpHdr::parse(&lying[..n], pseudo, true),
            Err(WireError::UdpShape)
        ));
    }

    #[test]
    fn tcp_emit_parse_roundtrip_with_options() {
        let mut out = [0u8; 64];
        let payload = b"hello-tcp";
        let n = TcpHdr::emit(
            &mut out, 1000, 80, 100, 200, TCP_FLAG_ACK | TCP_FLAG_PSH, 4096, payload, Some(1460),
            [10, 0, 0, 1], [10, 0, 0, 2],
        );
        assert_eq!(n, 24 + payload.len());
        let pseudo = checksum::pseudo_header_sum(
            [10, 0, 0, 1],
            [10, 0, 0, 2],
            Ipv4Hdr::PROTO_TCP,
            n as u16,
        );
        let (h, rest) = TcpHdr::parse(&out[..n], pseudo).unwrap();
        assert_eq!(h.hdr_len, 24);
        assert_eq!(rest, payload);
        assert_eq!(h.flags, TCP_FLAG_ACK | TCP_FLAG_PSH);
        let mut bad = out;
        bad[4] ^= 0x80; // seq change without checksum fix
        assert!(matches!(
            TcpHdr::parse(&bad[..n], pseudo),
            Err(WireError::TcpChecksum)
        ));
    }

    #[test]
    fn icmp_echo_roundtrip_and_checksum() {
        let mut out = [0u8; 64];
        let data = b"abcd";
        let n = IcmpEcho::emit(&mut out, ICMP_ECHO_REQUEST, 7, 3, data);
        let (t, e, d) = IcmpEcho::parse(&out[..n]).unwrap();
        assert_eq!(t, ICMP_ECHO_REQUEST);
        assert_eq!((e.id, e.seq), (7, 3));
        assert_eq!(d, data);
        out[8] ^= 1;
        assert!(matches!(
            IcmpEcho::parse(&out[..n]),
            Err(WireError::IcmpChecksum)
        ));
    }

    #[test]
    fn seq_comparators_wrap() {
        // 0xFFFFFFF0 < 5 across the wrap.
        assert!(seq_lt(0xFFFF_FFF0, 5));
        assert!(!seq_lt(5, 0xFFFF_FFF0));
        assert!(seq_le(5, 5));
        // Half-space boundary: exactly 2^31 apart is NOT less (ambiguous).
        assert!(!seq_lt(0, 0x8000_0000));
        assert!(!seq_lt(0x8000_0000, 0));
        assert!(seq_in_window(0xFFFF_FFFE, 0xFFFF_FFFC, 8));
        assert!(!seq_in_window(5, 0xFFFF_FFFC, 8));
    }

    #[test]
    fn ipv4_parse_text_and_format() {
        assert_eq!(parse_ipv4(b"10.1.2.3"), Some([10, 1, 2, 3]));
        assert_eq!(parse_ipv4(b"255.255.255.255"), Some([255, 255, 255, 255]));
        assert_eq!(parse_ipv4(b"256.1.1.1"), None);
        assert_eq!(parse_ipv4(b"1.2.3"), None);
        assert_eq!(parse_ipv4(b"1.2.3.4.5"), None);
        assert_eq!(parse_ipv4(b"1..2.3"), None);
        let mut buf = [0u8; 16];
        let n = fmt_ipv4(&mut buf, [10, 20, 30, 40]);
        assert_eq!(&buf[..n], b"10.20.30.40");
    }
}
