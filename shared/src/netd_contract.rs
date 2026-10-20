//! # Ring-3 `netd` contract (lane-19)
//!
//! Single source of truth for the first ring-3 network driver:
//!
//! * the **device handoff slot** the kernel registers the virtio-net BDF
//!   under (`VIRTIO_DEVICES` index [`NETD_HANDOFF_SLOT`]) — the loader
//!   hands that exact handle to `SYS_VIRTIO_BIND`, decoupling netd from
//!   blk's registration order;
//! * the **DMA window** netd's `SYS_VIRTIO_DMA_MAP` call maps, placed by
//!   `crates/veridian-netd/netd.ld` at [`NETD_DMA_IOVA_BASE`] with the
//!   kernel net domain's already-authorized range length;
//! * the **split-ring layout** inside that window (rx0/tx1, queue size 8,
//!   four posted rx buffers, one serialized tx buffer);
//! * the **`net` service wire** the shell's `ping`/`nc` verbs speak
//!   through init's spawn-srv bridge — bounded words only (8-u64 IPC
//!   messages, no shared data page on this leg; the svc page carries the
//!   rendered reply back to the shell, L02/L03 convention).
//!
//! Everything here is pure arithmetic and `const` — the kernel handoff,
//! netd, init and the host suites compile against the same numbers.

#![allow(dead_code)]

/// `VIRTIO_DEVICES` index the kernel's net handoff arm registers under.
/// Fixed (not "first free"): the loader must know the handle before the
/// device exists, and blk's registration order must not move it.
pub const NETD_HANDOFF_SLOT: u64 = 1;

/// Service name netd registers on the naming registry.
pub const NETD_SERVICE_NAME: &str = "net";

// ── DMA window (identity IOVA, mirrors kernel/src/virtio/net.rs) ──────

/// IOVA base of the net DMA window; also the window's user VA (identity
/// contract — `SYS_VIRTIO_DMA_MAP` returns the VA as the IOVA).
pub const NETD_DMA_IOVA_BASE: u64 = 0x6000_0000;
/// Window length: 16 KiB, exactly the kernel net domain authority range.
pub const NETD_DMA_WINDOW_LEN: u64 = 0x4000;

/// Split-ring size programmed on both queues.
pub const NETD_QUEUE_SIZE: u16 = 8;
/// rx queue index (VirtIO §5.1.2: rxq0 = 0, txq0 = 1).
pub const NETD_RX_QUEUE: u16 = 0;
/// tx queue index.
pub const NETD_TX_QUEUE: u16 = 1;

// Ring offsets inside the window (desc 16B-aligned, avail 2B, used 4B).
pub const NETD_RX_DESC_OFF: u64 = 0x000; // 8 × 16 = 128 B
pub const NETD_RX_AVAIL_OFF: u64 = 0x080; // 22 B
pub const NETD_RX_USED_OFF: u64 = 0x0A0; // 70 B
pub const NETD_TX_DESC_OFF: u64 = 0x100; // 8 × 16 = 128 B
pub const NETD_TX_AVAIL_OFF: u64 = 0x180; // 22 B
pub const NETD_TX_USED_OFF: u64 = 0x1A0; // 70 B

/// First posted rx buffer; buffers are `NETD_RX_BUF_LEN` apart.
pub const NETD_RX_BUF_BASE: u64 = 0x1000;
pub const NETD_RX_BUF_LEN: u64 = 2048;
pub const NETD_RX_POSTED: u16 = 4;

/// Serialized tx buffer (one frame in flight — every netd send waits for
/// its used-ring completion before the next submission).
pub const NETD_TX_BUF_OFF: u64 = 0x3000;
pub const NETD_TX_BUF_LEN: u64 = 2048;

/// Byte length of the no-offload virtio-net header on a VERSION_1 device
/// (VirtIO 1.0+ §5.1.6.2.2 — the legacy 10-byte header gains a trailing
/// `num_buffers` le16; QEMU empirically uses 12 under VERSION_1).
pub const NETD_VIRTIO_NET_HDR_LEN: u64 = 12;

/// Maximum ethernet frame netd emits or accepts (1514 wire bytes).
pub const NETD_FRAME_MAX: usize = 1514;

/// IOVA of rx buffer `i` (0-based).
pub const fn netd_rx_buf_iova(i: u16) -> u64 {
    NETD_DMA_IOVA_BASE + NETD_RX_BUF_BASE + (i as u64) * NETD_RX_BUF_LEN
}

/// `true` when every region sits inside the window and no two overlap.
pub const fn netd_layout_valid() -> bool {
    NETD_RX_USED_OFF + 4 + (NETD_QUEUE_SIZE as u64) * 8 <= NETD_TX_DESC_OFF
        && NETD_TX_USED_OFF + 4 + (NETD_QUEUE_SIZE as u64) * 8 <= NETD_RX_BUF_BASE
        && NETD_RX_BUF_BASE + (NETD_RX_POSTED as u64) * NETD_RX_BUF_LEN <= NETD_TX_BUF_OFF
        && NETD_TX_BUF_OFF + NETD_TX_BUF_LEN <= NETD_DMA_WINDOW_LEN
        && NETD_RX_POSTED <= NETD_QUEUE_SIZE
        && NETD_RX_DESC_OFF % 16 == 0
        && NETD_TX_DESC_OFF % 16 == 0
        && NETD_RX_AVAIL_OFF % 2 == 0
        && NETD_TX_AVAIL_OFF % 2 == 0
        && NETD_RX_USED_OFF % 4 == 0
        && NETD_TX_USED_OFF % 4 == 0
}

const _: () = assert!(netd_layout_valid());

// ── `net` service wire ────────────────────────────────────────────────
//
// Ops and replies are ASCII magic constants: they can never collide with
// the kernel's u64::MAX-class IPC error sentinels, and a stray word is
// readable in a hex dump.

/// Client → netd: deposit the client receive endpoint (`cap_slots[0]`).
pub const NETD_OP_HELLO: u64 = 0x4E45_5448; // "NETH"
/// Client → netd: `[op, ip_u32, seq, timeout_ms]` — send one ICMP echo.
pub const NETD_OP_PING: u64 = 0x4E45_5450; // "NETP"
/// Client → netd: `[op, ip_u32, port|len<<32, up to 32 text bytes]`.
pub const NETD_OP_NC: u64 = 0x4E45_544E; // "NETN"

/// netd → client: ping answered.
pub const NETD_REPLY_PONG: u64 = 0x504F_4E47; // "PONG"
/// netd → client: UDP datagram sent (and any bounded reply captured).
pub const NETD_REPLY_NC: u64 = 0x4E43_4F4B; // "NCOK"
/// netd → client: request refused; word1 names the reason.
pub const NETD_REPLY_ERR: u64 = 0x4E45_5252; // "NERR"

/// `nc` text bound: 32 bytes ride words 3..7 of the request.
pub const NETD_NC_TEXT_MAX: usize = 32;
/// `nc` reply preview bound: 32 bytes ride words 4..8 of the reply.
pub const NETD_NC_REPLY_PREVIEW: usize = 32;
/// Ping payload size (the echo request body netd fills).
pub const NETD_PING_PAYLOAD: usize = 32;
/// ICMP identifier netd stamps on its echo requests.
pub const NETD_ICMP_ID: u16 = 0x4E45;

// Error reasons (`NETD_REPLY_ERR` word1).
pub const NETD_ERR_BAD_REQUEST: u64 = 1;
pub const NETD_ERR_NO_ARP: u64 = 2;
pub const NETD_ERR_TX: u64 = 3;
pub const NETD_ERR_TIMEOUT: u64 = 4;
pub const NETD_ERR_NO_CLIENT: u64 = 5;
pub const NETD_ERR_BAD_PAYLOAD: u64 = 6;

/// Dotted-quad text → the u32 numeric form used on the wire
/// (`10.0.2.2` → `0x0A00_0202`). `None` for anything not exactly four
/// 1-3 digit decimal octets in range.
pub fn parse_ipv4_text(text: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    let mut octets = 0u32;
    let mut digits = 0u32;
    let mut part = 0u32;
    for &b in text {
        if b == b'.' {
            if digits == 0 || octets >= 3 {
                return None;
            }
            value = (value << 8) | part;
            octets += 1;
            digits = 0;
            part = 0;
        } else if b.is_ascii_digit() {
            if digits >= 3 {
                return None;
            }
            part = part * 10 + (b - b'0') as u32;
            digits += 1;
            if part > 255 {
                return None;
            }
        } else {
            return None;
        }
    }
    if digits == 0 || octets != 3 {
        return None;
    }
    Some((value << 8) | part)
}

/// u32 numeric form → dotted-quad octets.
pub fn ipv4_octets(ip: u32) -> [u8; 4] {
    [
        ((ip >> 24) & 0xFF) as u8,
        ((ip >> 16) & 0xFF) as u8,
        ((ip >> 8) & 0xFF) as u8,
        (ip & 0xFF) as u8,
    ]
}

/// `[u64; 8]` request words for `ping <ip> [timeout_ms]`.
pub fn encode_ping_request(ip: u32, seq: u32, timeout_ms: u32) -> [u64; 8] {
    let mut w = [0u64; 8];
    w[0] = NETD_OP_PING;
    w[1] = ip as u64;
    w[2] = seq as u64;
    w[3] = timeout_ms as u64;
    w
}

/// Decoded ping request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingRequest {
    pub ip: u32,
    pub seq: u32,
    pub timeout_ms: u32,
}

pub fn decode_ping_request(words: &[u64; 8]) -> Option<PingRequest> {
    if words[0] != NETD_OP_PING || words[1] > u32::MAX as u64 {
        return None;
    }
    Some(PingRequest {
        ip: words[1] as u32,
        seq: words[2] as u32,
        timeout_ms: words[3] as u32,
    })
}

/// `[u64; 8]` reply words for a completed ping.
pub fn encode_ping_reply(
    ip: u32,
    seq: u32,
    rtt_tsc: u64,
    rtt_us: u32,
    ttl: u8,
    src_ip: u32,
) -> [u64; 8] {
    let mut w = [0u64; 8];
    w[0] = NETD_REPLY_PONG;
    w[1] = ip as u64;
    w[2] = seq as u64;
    w[3] = rtt_tsc;
    w[4] = rtt_us as u64;
    w[5] = ttl as u64;
    w[6] = src_ip as u64;
    w
}

/// Decoded ping reply (reply words are echoed verbatim into `RecvOutput`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingReply {
    pub ip: u32,
    pub seq: u32,
    pub rtt_tsc: u64,
    pub rtt_us: u32,
    pub ttl: u8,
    pub src_ip: u32,
}

pub fn decode_ping_reply(words: &[u64; 8]) -> Option<PingReply> {
    if words[0] != NETD_REPLY_PONG {
        return None;
    }
    Some(PingReply {
        ip: words[1] as u32,
        seq: words[2] as u32,
        rtt_tsc: words[3],
        rtt_us: words[4] as u32,
        ttl: words[5] as u8,
        src_ip: words[6] as u32,
    })
}

/// `[u64; 8]` request words for `nc <ip> <port> <text>`.
pub fn encode_nc_request(ip: u32, port: u16, text: &[u8]) -> Option<[u64; 8]> {
    if text.len() > NETD_NC_TEXT_MAX {
        return None;
    }
    let mut w = [0u64; 8];
    w[0] = NETD_OP_NC;
    w[1] = ip as u64;
    w[2] = (port as u64) | ((text.len() as u64) << 32);
    let mut chunk = [0u8; NETD_NC_TEXT_MAX];
    chunk[..text.len()].copy_from_slice(text);
    for i in 0..4 {
        let mut word = [0u8; 8];
        word.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
        w[3 + i] = u64::from_le_bytes(word);
    }
    Some(w)
}

/// Decoded nc request.
#[derive(Debug, Clone, Copy)]
pub struct NcRequest {
    pub ip: u32,
    pub port: u16,
    pub text: [u8; NETD_NC_TEXT_MAX],
    pub text_len: usize,
}

pub fn decode_nc_request(words: &[u64; 8]) -> Option<NcRequest> {
    if words[0] != NETD_OP_NC || words[1] > u32::MAX as u64 {
        return None;
    }
    let port = (words[2] & 0xFFFF) as u16;
    let len = (words[2] >> 32) as usize;
    if len > NETD_NC_TEXT_MAX || port == 0 {
        return None;
    }
    let mut text = [0u8; NETD_NC_TEXT_MAX];
    for i in 0..4 {
        let bytes = words[3 + i].to_le_bytes();
        text[i * 8..i * 8 + 8].copy_from_slice(&bytes);
    }
    Some(NcRequest {
        ip: words[1] as u32,
        port,
        text,
        text_len: len,
    })
}

/// `[u64; 8]` reply words for a UDP send (plus a bounded reply preview).
pub fn encode_nc_reply(sent_len: u16, reply_len: u16, peer_port: u16, preview: &[u8]) -> [u64; 8] {
    let mut w = [0u64; 8];
    w[0] = NETD_REPLY_NC;
    w[1] = sent_len as u64;
    w[2] = reply_len as u64;
    w[3] = peer_port as u64;
    let n = core::cmp::min(preview.len(), NETD_NC_REPLY_PREVIEW);
    let mut chunk = [0u8; NETD_NC_REPLY_PREVIEW];
    chunk[..n].copy_from_slice(&preview[..n]);
    for i in 0..4 {
        let mut word = [0u8; 8];
        word.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
        w[4 + i] = u64::from_le_bytes(word);
    }
    w
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NcReply {
    pub sent_len: u16,
    pub reply_len: u16,
    pub peer_port: u16,
    pub preview: [u8; NETD_NC_REPLY_PREVIEW],
}

pub fn decode_nc_reply(words: &[u64; 8]) -> Option<NcReply> {
    if words[0] != NETD_REPLY_NC {
        return None;
    }
    let mut preview = [0u8; NETD_NC_REPLY_PREVIEW];
    for i in 0..4 {
        preview[i * 8..i * 8 + 8].copy_from_slice(&words[4 + i].to_le_bytes());
    }
    Some(NcReply {
        sent_len: words[1] as u16,
        reply_len: words[2] as u16,
        peer_port: words[3] as u16,
        preview,
    })
}

/// `[NETD_REPLY_ERR, reason, ip]` shape.
pub fn encode_error(reason: u64, ip: u32) -> [u64; 8] {
    let mut w = [0u64; 8];
    w[0] = NETD_REPLY_ERR;
    w[1] = reason;
    w[2] = ip as u64;
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_inside_window_and_disjoint() {
        assert!(netd_layout_valid());
        assert!(NETD_TX_BUF_OFF + NETD_TX_BUF_LEN <= NETD_DMA_WINDOW_LEN);
    }

    #[test]
    fn ipv4_text_roundtrip() {
        for (text, ip, octets) in [
            (&b"10.0.2.2"[..], 0x0A00_0202u32, [10, 0, 2, 2]),
            (&b"10.0.2.3"[..], 0x0A00_0203, [10, 0, 2, 3]),
            (&b"0.0.0.0"[..], 0, [0, 0, 0, 0]),
            (&b"255.255.255.255"[..], 0xFFFF_FFFF, [255, 255, 255, 255]),
            (&b"192.168.100.1"[..], 0xC0A8_6401, [192, 168, 100, 1]),
        ] {
            assert_eq!(parse_ipv4_text(text), Some(ip));
            assert_eq!(ipv4_octets(ip), octets);
        }
    }

    #[test]
    fn ipv4_text_rejects_malformed() {
        for text in [
            &b""[..], &b"1.2.3"[..], &b"1.2.3.4.5"[..], &b"1.2.3.256"[..],
            &b"1..3.4"[..], &b"1.2.3." [..], &b".1.2.3"[..], &b"a.b.c.d"[..],
            &b"1.2.3.-4"[..], &b"1234.1.1.1"[..],
        ] {
            assert_eq!(parse_ipv4_text(text), None, "accepted {:?}", text);
        }
    }

    #[test]
    fn ping_wire_roundtrip() {
        let w = encode_ping_request(0x0A00_0202, 7, 1500);
        let req = decode_ping_request(&w).expect("decode");
        assert_eq!(req.ip, 0x0A00_0202);
        assert_eq!(req.seq, 7);
        assert_eq!(req.timeout_ms, 1500);

        let r = encode_ping_reply(0x0A00_0202, 7, 123_456, 4321, 64, 0x0A00_0202);
        let reply = decode_ping_reply(&r).expect("decode reply");
        assert_eq!(reply.rtt_tsc, 123_456);
        assert_eq!(reply.rtt_us, 4321);
        assert_eq!(reply.ttl, 64);
        assert_eq!(reply.src_ip, 0x0A00_0202);
    }

    #[test]
    fn ping_wire_rejects_wrong_op_and_wide_ip() {
        let mut w = encode_ping_request(1, 1, 1);
        w[0] = NETD_OP_NC;
        assert_eq!(decode_ping_request(&w), None);
        let mut w = encode_ping_request(1, 1, 1);
        w[1] = u64::MAX;
        assert_eq!(decode_ping_request(&w), None);
    }

    #[test]
    fn nc_wire_roundtrip_and_bounds() {
        let text = b"hello netd";
        let w = encode_nc_request(0x0A00_0202, 9, text).expect("encode");
        let req = decode_nc_request(&w).expect("decode");
        assert_eq!(req.ip, 0x0A00_0202);
        assert_eq!(req.port, 9);
        assert_eq!(req.text_len, text.len());
        assert_eq!(&req.text[..req.text_len], text);

        assert!(encode_nc_request(1, 1, &[0u8; NETD_NC_TEXT_MAX + 1]).is_none());
        let mut bad = w;
        bad[2] = (NETD_NC_TEXT_MAX as u64 + 1) << 32;
        assert!(decode_nc_request(&bad).is_none());
        let mut bad = w;
        bad[2] = 0; // port 0 + len 0
        assert!(decode_nc_request(&bad).is_none());

        let r = encode_nc_reply(11, 29, 53, b"DNS-RESPONSE");
        let reply = decode_nc_reply(&r).expect("decode reply");
        assert_eq!(reply.sent_len, 11);
        assert_eq!(reply.reply_len, 29);
        assert_eq!(reply.peer_port, 53);
        assert_eq!(&reply.preview[..12], b"DNS-RESPONSE");
    }

    #[test]
    fn error_shape() {
        let e = encode_error(NETD_ERR_NO_ARP, 0x0A00_0202);
        assert_eq!(e[0], NETD_REPLY_ERR);
        assert_eq!(e[1], NETD_ERR_NO_ARP);
        assert_eq!(e[2], 0x0A00_0202);
    }
}
