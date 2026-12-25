//! # Ring-3 `netd` contract
//!
//! Ported from lane-19 (`f045f8db31`) and reworked for the claimed-PCI
//! driver-domain model. Single source of truth for:
//!
//! * the **PCI claim record** netd's `DRIVER_DOMAINS` spec names;
//! * the **DMA window** the kernel authorizes on the NIC's own IOMMU
//!   domain and netd maps with `SYS_VIRTIO_DMA_MAP` (IOVA == user VA);
//! * the **split-ring layout** inside that window;
//! * the **`net` service wire**: every request is one `SYS_CALL` of up to
//!   eight words, every reply is `(label, word0)`. The label is tagged,
//!   so a data word can never be confused with a kernel IPC error code.
//!
//! netd never blocks a client: long operations (ping, DNS, connect) are
//! started by one op and polled by another.

/// PCI-BDF record id of the NIC (`bus<<16|dev<<11|fn<<8`): 00:04.0, the
/// slot `check-boot-smoke.sh --net` pins. Like virtio-blk at 00:03.0 the
/// claim names a slot; netd then verifies vendor/device before driving it.
pub const NETD_PCI_RECORD_ID: u64 = 0x2000;
pub const NETD_PCI_VENDOR: u16 = 0x1AF4;
/// Modern (`disable-legacy=on`) virtio-net device id.
pub const NETD_PCI_DEVICE: u16 = 0x1041;

/// Service name netd registers on the naming registry.
pub const NETD_SERVICE_NAME: &str = "net";

// ── DMA window ────────────────────────────────────────────────────────

/// IOVA base of the window; also its user VA in netd.
pub const NETD_DMA_IOVA_BASE: u64 = 0x4010_0000;
/// One ring page plus sixteen 2 KiB frame buffers.
pub const NETD_DMA_WINDOW_LEN: u64 = 0x9000;

pub const NETD_QUEUE_SIZE: u16 = 8;
/// VirtIO 5.1.2: receiveq1 = 0, transmitq1 = 1.
pub const NETD_RX_QUEUE: u16 = 0;
pub const NETD_TX_QUEUE: u16 = 1;

pub const NETD_RX_DESC_OFF: u64 = 0x000; // 8 * 16 = 128 B
pub const NETD_RX_AVAIL_OFF: u64 = 0x080; // 22 B
pub const NETD_RX_USED_OFF: u64 = 0x0A0; // 70 B
pub const NETD_TX_DESC_OFF: u64 = 0x100; // 128 B
pub const NETD_TX_AVAIL_OFF: u64 = 0x180; // 22 B
pub const NETD_TX_USED_OFF: u64 = 0x1A0; // 70 B

pub const NETD_BUF_LEN: u64 = 2048;
pub const NETD_RX_BUF_BASE: u64 = 0x1000;
pub const NETD_TX_BUF_BASE: u64 = NETD_RX_BUF_BASE + NETD_QUEUE_SIZE as u64 * NETD_BUF_LEN;

/// virtio-net header length on a VERSION_1 device (VirtIO 5.1.6).
pub const NETD_VIRTIO_NET_HDR_LEN: u64 = 12;
/// Largest ethernet frame accepted or emitted (no VLAN, no FCS).
pub const NETD_FRAME_MAX: usize = 1514;
/// An ethernet header; anything shorter is dropped.
pub const NETD_FRAME_MIN: usize = 14;

/// Every region sits inside the window and none overlap.
pub const fn netd_layout_valid() -> bool {
    let used_len = 6 + (NETD_QUEUE_SIZE as u64) * 8;
    let avail_len = 6 + (NETD_QUEUE_SIZE as u64) * 2;
    let desc_len = (NETD_QUEUE_SIZE as u64) * 16;
    let bufs = NETD_QUEUE_SIZE as u64 * NETD_BUF_LEN;
    NETD_RX_DESC_OFF + desc_len <= NETD_RX_AVAIL_OFF
        && NETD_RX_AVAIL_OFF + avail_len <= NETD_RX_USED_OFF
        && NETD_RX_USED_OFF + used_len <= NETD_TX_DESC_OFF
        && NETD_TX_DESC_OFF + desc_len <= NETD_TX_AVAIL_OFF
        && NETD_TX_AVAIL_OFF + avail_len <= NETD_TX_USED_OFF
        && NETD_TX_USED_OFF + used_len <= NETD_RX_BUF_BASE
        && NETD_RX_BUF_BASE + bufs <= NETD_TX_BUF_BASE
        && NETD_TX_BUF_BASE + bufs <= NETD_DMA_WINDOW_LEN
        && NETD_VIRTIO_NET_HDR_LEN + NETD_FRAME_MAX as u64 <= NETD_BUF_LEN
        && NETD_RX_DESC_OFF % 16 == 0
        && NETD_TX_DESC_OFF % 16 == 0
        && NETD_RX_AVAIL_OFF % 2 == 0
        && NETD_TX_AVAIL_OFF % 2 == 0
        && NETD_RX_USED_OFF % 4 == 0
        && NETD_TX_USED_OFF % 4 == 0
        && NETD_DMA_IOVA_BASE % 4096 == 0
        && NETD_DMA_WINDOW_LEN % 4096 == 0
}
const _: () = assert!(netd_layout_valid());

// ── `net` service wire: requests (word0) ──────────────────────────────

/// `[INFO, field]` -> `word = value`. Needs no session.
pub const NET_OP_INFO: u64 = 0x4E45_0001;
/// Open (or reset) the calling thread's session.
pub const NET_OP_HELLO: u64 = 0x4E45_0002;
/// Drop the session and everything it owns.
pub const NET_OP_BYE: u64 = 0x4E45_0003;
/// `[PING, ipv4, seq, payload_len]`: send one ICMP echo request.
pub const NET_OP_PING: u64 = 0x4E45_0010;
/// `[PING_POLL]` -> OK: `word = rtt_us`.
pub const NET_OP_PING_POLL: u64 = 0x4E45_0011;
/// `[RESOLVE, len, name bytes (6 words)]`: start an A query.
pub const NET_OP_RESOLVE: u64 = 0x4E45_0020;
/// `[RESOLVE_POLL]` -> OK: `word = ipv4`.
pub const NET_OP_RESOLVE_POLL: u64 = 0x4E45_0021;
/// `[OPEN, kind, ipv4, port]` -> OK: `word = socket id`. TCP starts
/// connecting; UDP fixes its only peer.
pub const NET_OP_OPEN: u64 = 0x4E45_0030;
/// `[STATUS, sock]` -> PENDING while connecting, OK once usable.
pub const NET_OP_STATUS: u64 = 0x4E45_0031;
/// `[SEND, sock, offset, len, data (4 words)]` -> OK: `word` = bytes
/// accepted so far. `offset` must equal the accepted count, so a resent
/// request is recognised instead of duplicated. On UDP `len | NET_SEND_MORE`
/// stages; the first chunk without the flag sends the datagram.
pub const NET_OP_SEND: u64 = 0x4E45_0032;
/// `[RECV, sock, offset]` -> OK: `aux & 0xFF` bytes in `word`. Asking
/// again for the previous offset redelivers the previous chunk.
pub const NET_OP_RECV: u64 = 0x4E45_0033;
/// `[CLOSE, sock]`.
pub const NET_OP_CLOSE: u64 = 0x4E45_0034;

pub const NET_KIND_TCP: u64 = 1;
pub const NET_KIND_UDP: u64 = 2;
pub const NET_SEND_MORE: u64 = 1 << 32;
/// `aux` flag on a UDP `RECV`: this chunk ends the datagram.
pub const NET_AUX_LAST: u32 = 1 << 8;
/// Bytes per `SEND` / `RECV`.
pub const NET_SEND_CHUNK: usize = 32;
pub const NET_RECV_CHUNK: usize = 8;
/// Longest host name (six words).
pub const NET_NAME_MAX: usize = 48;
/// Largest staged UDP datagram.
pub const NET_UDP_MAX: usize = 512;
/// Largest ping payload.
pub const NET_PING_PAYLOAD_MAX: usize = 64;

// `NET_OP_INFO` fields.
/// bit 0 link up, bit 1 address configured.
pub const NET_INFO_STATE: u64 = 0;
pub const NET_INFO_MAC: u64 = 1;
pub const NET_INFO_IP: u64 = 2;
pub const NET_INFO_PREFIX: u64 = 3;
pub const NET_INFO_GATEWAY: u64 = 4;
pub const NET_INFO_DNS: u64 = 5;
pub const NET_INFO_RX_FRAMES: u64 = 6;
pub const NET_INFO_TX_FRAMES: u64 = 7;
pub const NET_INFO_RX_DROPPED: u64 = 8;
pub const NET_INFO_SESSIONS: u64 = 9;

pub const NET_STATE_LINK: u64 = 1;
pub const NET_STATE_CONFIGURED: u64 = 2;

// ── replies ───────────────────────────────────────────────────────────

pub const NET_OK: u16 = 0;
pub const NET_PENDING: u16 = 1;
/// Orderly end of stream.
pub const NET_EOF: u16 = 2;
pub const NET_ERR_BAD_REQUEST: u16 = 16;
pub const NET_ERR_NO_SESSION: u16 = 17;
pub const NET_ERR_NO_SLOT: u16 = 18;
/// Unknown socket id, or one owned by another client (never told apart).
pub const NET_ERR_BAD_SOCKET: u16 = 19;
pub const NET_ERR_UNCONFIGURED: u16 = 20;
pub const NET_ERR_REFUSED: u16 = 21;
pub const NET_ERR_RESET: u16 = 22;
pub const NET_ERR_TIMEOUT: u16 = 23;
pub const NET_ERR_NOT_FOUND: u16 = 24;
pub const NET_ERR_NOT_CONNECTED: u16 = 25;
/// Client side only: the call never got a tagged reply.
pub const NET_ERR_TRANSPORT: u16 = 0xFFFF;

const REPLY_TAG: u64 = 0x4E52;

/// `(status, aux, word)` as a client sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetReply {
    pub status: u16,
    pub aux: u32,
    pub word: u64,
}

impl NetReply {
    pub const fn new(status: u16, aux: u32, word: u64) -> Self {
        Self { status, aux, word }
    }
    pub const fn ok(word: u64) -> Self {
        Self::new(NET_OK, 0, word)
    }
    pub const fn err(status: u16) -> Self {
        Self::new(status, 0, 0)
    }
    pub const fn label(&self) -> u64 {
        (REPLY_TAG << 48) | ((self.status as u64) << 32) | self.aux as u64
    }
    /// Decode a reply; an untagged label is a transport failure whatever
    /// the word says.
    pub const fn from_wire(label: u64, word: u64) -> Self {
        if label >> 48 != REPLY_TAG {
            return Self::new(NET_ERR_TRANSPORT, 0, word);
        }
        Self::new((label >> 32) as u16, label as u32, word)
    }
}

/// Printable reason for a status.
pub const fn net_status_name(status: u16) -> &'static str {
    match status {
        NET_OK => "ok",
        NET_PENDING => "pending",
        NET_EOF => "end-of-stream",
        NET_ERR_BAD_REQUEST => "bad-request",
        NET_ERR_NO_SESSION => "no-session",
        NET_ERR_NO_SLOT => "no-free-slot",
        NET_ERR_BAD_SOCKET => "bad-socket",
        NET_ERR_UNCONFIGURED => "interface-unconfigured",
        NET_ERR_REFUSED => "connection-refused",
        NET_ERR_RESET => "connection-reset",
        NET_ERR_TIMEOUT => "timed-out",
        NET_ERR_NOT_FOUND => "name-not-found",
        NET_ERR_NOT_CONNECTED => "not-connected",
        _ => "transport-error",
    }
}

/// Pack up to `8 * N` bytes little-endian into words, zero padded.
pub fn pack_bytes<const N: usize>(bytes: &[u8]) -> [u64; N] {
    let mut words = [0u64; N];
    for (i, b) in bytes.iter().enumerate() {
        if let Some(w) = words.get_mut(i / 8) {
            *w |= (*b as u64) << ((i % 8) * 8);
        }
    }
    words
}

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
