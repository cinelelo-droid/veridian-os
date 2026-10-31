//! Bounded-resource profile of the VeridianOS IPv4 stack (net-e1).
//!
//! Every table, buffer and retry bound the stack may consume lives here
//! as a named constant. The profile is deliberately small and fixed:
//! no allocator exists in the net service, so unbounded growth is
//! structurally impossible — every queue is a fixed slab and the
//! documented drop policy decides what gives under pressure.
//!
//! Documented protocol limits (see docs/net/NET-PROFILE.md):
//! * MTU 1500, no VLAN tags (ethertype must be IPv4 or ARP).
//! * IPv4: no fragmentation reassembly — a datagram with MF set or a
//!   nonzero fragment offset is DROPPED, never half-processed.
//! * TCP: receive side is strictly in-order (a reordered segment is
//!   counted and dropped, producing a duplicate ACK); no SACK, no
//!   timestamps, no window scaling, MSS ≤ 1460.
//! * DNS: A records only, one in-flight query, ≤512-byte messages,
//!   no EDNS, no TCP fallback.
//! * DHCPv4: bounded FSM (INIT→SELECTING→REQUESTING→BOUND and the
//!   T1/T2 renewal legs); a declined lease returns to INIT.

/// Maximum IP payload carried in one Ethernet frame (MTU).
pub const MTU: usize = 1500;
/// Ethernet header size (dst, src, ethertype).
pub const ETH_HDR: usize = 14;
/// Largest Ethernet frame the stack parses or emits (no VLAN, no jumbo).
pub const ETH_FRAME_MAX: usize = ETH_HDR + MTU;
/// Smallest Ethernet frame we accept (header + nothing) — smaller is noise.
pub const ETH_FRAME_MIN: usize = ETH_HDR + 20; // eth + minimal IPv4 header
/// Ethernet minimum frame size on the wire (padding domain of the driver).
pub const ETH_ZMIN: usize = 60;
/// Pad frames below this to the 802.3 minimum before TX (driver-side).
pub const PAD_TO_ZMIN: bool = true;

// ── ARP ─────────────────────────────────────────────────────────────
/// Bounded neighbour table.
pub const ARP_TABLE_MAX: usize = 8;
/// In-flight resolutions (one request per entry, others fail-fast).
pub const ARP_PENDING_MAX: usize = 4;
/// Retransmits of an unresolved request before giving up.
pub const ARP_RETRIES: u32 = 3;
/// Interval between ARP retries.
pub const ARP_RETRY_MS: u64 = 1000;
/// A resolved entry expires and is re-verified after this.
pub const ARP_ENTRY_TTL_MS: u64 = 60_000;
/// Packets queued while resolving one neighbour (drop policy: newest).
pub const ARP_QUEUE_PER_PENDING: usize = 2;

// ── IPv4 ────────────────────────────────────────────────────────────
/// Incoming datagrams whose total length exceeds MTU are dropped.
pub const IPV4_MAX_TOTAL: u16 = MTU as u16;
/// Largest accepted IPv4 header (IHL ≤ 15 → 60 bytes).
pub const IPV4_HDR_MAX: usize = 60;
/// Default TTL stamped on emitted datagrams.
pub const IPV4_TTL_DEFAULT: u8 = 64;

// ── ICMP ────────────────────────────────────────────────────────────
/// Concurrent echo identifiers tracked for reply correlation.
pub const ICMP_ECHO_SLOTS: usize = 4;
/// Echo requests queued for the diagnostic client.
pub const ICMP_ECHO_QUEUE: usize = 8;
/// Unanswered echo entries expire.
pub const ICMP_ECHO_TTL_MS: u64 = 10_000;

// ── UDP ─────────────────────────────────────────────────────────────
/// Bounded UDP socket table.
pub const UDP_SOCKETS_MAX: usize = 8;
/// Per-socket receive ring.
pub const UDP_RECV_RING: usize = 2048;
/// Largest datagram payload accepted at once (larger send = refused).
pub const UDP_PAYLOAD_MAX: usize = 1472; // 1500 - 20 - 8

// ── TCP ─────────────────────────────────────────────────────────────
/// Bounded TCP connection table (all states, including TIME_WAIT).
pub const TCP_CONNS_MAX: usize = 6;
/// Bounded listener table.
pub const TCP_LISTENERS_MAX: usize = 2;
/// Backlog per listener (completed connections awaiting accept).
pub const TCP_BACKLOG_MAX: usize = 2;
/// SYN-RECEIVED half-open per listener (flood bound).
pub const TCP_SYN_RCVD_MAX: usize = 2;
/// Per-connection send ring (unsegmented application bytes).
pub const TCP_SEND_RING: usize = 2048;
/// Per-connection receive ring (in-order application bytes).
pub const TCP_RECV_RING: usize = 2048;
/// Retransmit queue: outstanding unacked segments kept verbatim.
pub const TCP_RTX_SLOTS: usize = 4;
/// Per-slot segment capacity (header + MSS).
pub const TCP_RTX_SEG: usize = 1520;
/// Maximum segment size we advertise and emit (IPv4, no options).
pub const TCP_MSS: usize = 1460;
/// Initial RTO (RFC 6298 leaves this implementation-chosen).
pub const TCP_RTO_INIT_MS: u64 = 300;
/// RTO floor and ceiling.
pub const TCP_RTO_MIN_MS: u64 = 200;
pub const TCP_RTO_MAX_MS: u64 = 6000;
/// Data retransmissions before the connection is declared dead.
pub const TCP_RTX_LIMIT: u32 = 8;
/// SYN retransmissions before active open fails.
pub const TCP_SYN_RTX_LIMIT: u32 = 3;
/// Duplicate-ACK threshold for fast retransmit.
pub const TCP_DUPACK_THRESH: u32 = 3;
/// TIME_WAIT sojourn (2·MSL with MSL shortened for the test profile).
pub const TCP_TIME_WAIT_MS: u64 = 15_000;
/// Zero-window persist probe interval.
pub const TCP_PERSIST_MS: u64 = 2000;
/// FIN_WAIT_2 abandonment timer (peer that never FINs).
pub const TCP_FIN_WAIT2_MS: u64 = 60_000;
/// SYN-RECEIVED timeout.
pub const TCP_SYN_RCVD_MS: u64 = 10_000;

// ── DHCPv4 ──────────────────────────────────────────────────────────
/// Client UDP port.
pub const DHCP_CLIENT_PORT: u16 = 68;
/// Server UDP port.
pub const DHCP_SERVER_PORT: u16 = 67;
/// DISCOVER/REQUEST retries before the FSM reports failure.
pub const DHCP_RETRIES: u32 = 3;
/// Retry interval.
pub const DHCP_RETRY_MS: u64 = 3000;
/// Bound option area the client parses.
pub const DHCP_OPTIONS_MAX: usize = 312;
/// Renewal at lease·1/2, rebinding at lease·7/8 (computed, bounded).

// ── DNS ─────────────────────────────────────────────────────────────
/// One in-flight query (serialized resolver).
pub const DNS_INFLIGHT: usize = 1;
/// Retries per query.
pub const DNS_RETRIES: u32 = 2;
/// Retry interval.
pub const DNS_RETRY_MS: u64 = 2000;
/// Largest DNS message parsed or emitted.
pub const DNS_MSG_MAX: usize = 512;
/// Maximum name length on the wire (compressed form, RFC 1035 §2.3.4).
pub const DNS_NAME_MAX: usize = 255;
/// Pointer-following budget while decompressing.
pub const DNS_POINTER_HOPS: usize = 16;
/// A-record answers retained per query.
pub const DNS_ANSWERS_MAX: usize = 2;

// ── Socket service (IPC-facing) ─────────────────────────────────────
/// Total bounded socket handles handed to IPC clients.
pub const SOCKETS_MAX: usize = 12;
/// Handle generation bits (stale-reuse protection).
pub const SOCKET_GEN_BITS: u32 = 8;

// ── Output scheduling ───────────────────────────────────────────────
/// Frames the stack may hold ready for the driver between polls.
pub const TX_FRAME_QUEUE: usize = 8;
/// Events retained for the service loop between drains.
pub const EVENT_QUEUE: usize = 32;
