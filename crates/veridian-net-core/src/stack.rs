//! One smoltcp interface shared by a fixed number of client sessions.
//!
//! Isolation: a session is keyed by the kernel-stamped sender tid, sockets
//! carry the owning session plus a generation, and a foreign id answers
//! exactly like an unknown one. All buffers are static and fixed-size, so a
//! client or a peer can only fill its own.

use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet, SocketStorage};
use smoltcp::phy::{ChecksumCapabilities, Device};
use smoltcp::socket::{dhcpv4, dns, icmp, tcp, udp};
use smoltcp::time::{Duration, Instant};
use smoltcp::wire::{
    DnsQueryType, EthernetAddress, HardwareAddress, Icmpv4Packet, Icmpv4Repr, IpAddress, IpCidr,
    IpEndpoint, Ipv4Address, Ipv4Cidr,
};
use veridian_shared::netd_contract::*;

pub const MAX_SESSIONS: usize = 4;
/// TCP and UDP sockets shared by all sessions, and the per-session cap.
pub const MAX_TCP: usize = 4;
pub const MAX_UDP: usize = 4;
pub const MAX_SOCKS_PER_SESSION: usize = 2;
const MAX_SOCKS: usize = MAX_TCP + MAX_UDP;

pub const TCP_RX: usize = 4096;
pub const TCP_TX: usize = 2048;
pub const UDP_RX: usize = 2048;
pub const UDP_TX: usize = 1024;
const UDP_META: usize = 4;
const ICMP_BUF: usize = 256;
const ICMP_META: usize = 2;
/// DHCP + DNS + one ICMP per session + the TCP/UDP pool.
const SOCKET_SLOTS: usize = 2 + MAX_SESSIONS + MAX_SOCKS;

/// smoltcp aborts a connection whose data (or SYN) stays unacknowledged
/// this long; retransmission backs off exponentially until then.
const TCP_TIMEOUT_US: u64 = 15_000_000;
/// How long a closed socket may finish its FIN exchange.
const DRAIN_US: u64 = 5_000_000;
/// A session silent this long is dropped, live client or not.
const SESSION_IDLE_US: u64 = 60_000_000;
const PING_TIMEOUT_US: u64 = 3_000_000;
const PING_IDENT_BASE: u16 = 0x5600;

/// Every buffer the stack uses; netd keeps one in `.bss`.
pub struct Buffers {
    sockets: [SocketStorage<'static>; SOCKET_SLOTS],
    tcp_rx: [[u8; TCP_RX]; MAX_TCP],
    tcp_tx: [[u8; TCP_TX]; MAX_TCP],
    udp_rx: [[u8; UDP_RX]; MAX_UDP],
    udp_tx: [[u8; UDP_TX]; MAX_UDP],
    udp_rx_meta: [[udp::PacketMetadata; UDP_META]; MAX_UDP],
    udp_tx_meta: [[udp::PacketMetadata; UDP_META]; MAX_UDP],
    udp_stage: [[u8; NET_UDP_MAX]; MAX_UDP],
    icmp_rx: [[u8; ICMP_BUF]; MAX_SESSIONS],
    icmp_tx: [[u8; ICMP_BUF]; MAX_SESSIONS],
    icmp_rx_meta: [[icmp::PacketMetadata; ICMP_META]; MAX_SESSIONS],
    icmp_tx_meta: [[icmp::PacketMetadata; ICMP_META]; MAX_SESSIONS],
    dns: [Option<dns::DnsQuery>; MAX_SESSIONS],
}

impl Default for Buffers {
    fn default() -> Self {
        Self::new()
    }
}

impl Buffers {
    pub const fn new() -> Self {
        Self {
            sockets: [SocketStorage::EMPTY; SOCKET_SLOTS],
            tcp_rx: [[0; TCP_RX]; MAX_TCP],
            tcp_tx: [[0; TCP_TX]; MAX_TCP],
            udp_rx: [[0; UDP_RX]; MAX_UDP],
            udp_tx: [[0; UDP_TX]; MAX_UDP],
            udp_rx_meta: [[udp::PacketMetadata::EMPTY; UDP_META]; MAX_UDP],
            udp_tx_meta: [[udp::PacketMetadata::EMPTY; UDP_META]; MAX_UDP],
            udp_stage: [[0; NET_UDP_MAX]; MAX_UDP],
            icmp_rx: [[0; ICMP_BUF]; MAX_SESSIONS],
            icmp_tx: [[0; ICMP_BUF]; MAX_SESSIONS],
            icmp_rx_meta: [[icmp::PacketMetadata::EMPTY; ICMP_META]; MAX_SESSIONS],
            icmp_tx_meta: [[icmp::PacketMetadata::EMPTY; ICMP_META]; MAX_SESSIONS],
            dns: [const { None }; MAX_SESSIONS],
        }
    }
}

#[derive(Clone, Copy)]
struct Ping {
    ip: Ipv4Address,
    seq: u16,
    sent_us: u64,
    /// Set once the matching reply arrived.
    rtt_us: Option<u64>,
}

struct Session {
    tid: u64,
    last_us: u64,
    ping: Option<Ping>,
    query: Option<dns::QueryHandle>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Free,
    /// Owned by session index.
    Owned(usize),
    /// Released by its client; the FIN exchange may still run until then.
    Draining(u64),
}

struct Sock {
    handle: SocketHandle,
    is_tcp: bool,
    used: Use,
    generation: u32,
    peer: IpEndpoint,
    opened_us: u64,
    /// TCP reached Established at least once.
    established: bool,
    tx_off: u64,
    rx_off: u64,
    /// Last chunk handed out, kept for redelivery.
    last_word: u64,
    last_aux: u32,
    last_len: u64,
    /// Bytes of the current datagram already delivered.
    dgram_off: usize,
    /// Outgoing datagram being staged (UDP only).
    stage: &'static mut [u8],
    stage_len: usize,
}

/// Interface facts for `NET_OP_INFO` that only the driver knows.
#[derive(Clone, Copy, Default, Debug)]
pub struct DeviceStats {
    pub link_up: bool,
    pub rx_frames: u64,
    pub tx_frames: u64,
    pub rx_dropped: u64,
}

/// Interface events worth a line on the console.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Configured,
    Deconfigured,
}

pub struct Stack {
    iface: Interface,
    sockets: SocketSet<'static>,
    /// Gone once static addressing was chosen.
    dhcp: Option<SocketHandle>,
    dns: SocketHandle,
    icmp: [SocketHandle; MAX_SESSIONS],
    sessions: [Option<Session>; MAX_SESSIONS],
    socks: [Sock; MAX_SOCKS],
    mac: [u8; 6],
    dns_server: u32,
    next_port: u16,
}

fn instant(us: u64) -> Instant {
    Instant::from_micros(us as i64)
}

const fn ip_u32(ip: Ipv4Address) -> u32 {
    ip.to_bits()
}

/// A destination a client may name: a real unicast host.
fn unicast(word: u64) -> Option<Ipv4Address> {
    let ip = Ipv4Address::from_bits(u32::try_from(word).ok()?);
    let bad = ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() || ip.is_loopback();
    (!bad).then_some(ip)
}

impl Stack {
    /// `seed` feeds TCP initial sequence numbers, DNS ids and local ports.
    pub fn new<D: Device>(
        device: &mut D,
        mac: [u8; 6],
        seed: u64,
        now_us: u64,
        buffers: &'static mut Buffers,
    ) -> Self {
        let mut config = Config::new(HardwareAddress::Ethernet(EthernetAddress(mac)));
        config.random_seed = seed;
        let iface = Interface::new(config, device, instant(now_us));
        let mut sockets = SocketSet::new(&mut buffers.sockets[..]);

        let dhcp = sockets.add(dhcpv4::Socket::new());
        let dns = sockets.add(dns::Socket::new(&[], &mut buffers.dns[..]));

        let mut icmp_bufs = buffers
            .icmp_rx
            .iter_mut()
            .zip(buffers.icmp_tx.iter_mut())
            .zip(buffers.icmp_rx_meta.iter_mut().zip(buffers.icmp_tx_meta.iter_mut()));
        let icmp = core::array::from_fn(|i| {
            // The arrays all have MAX_SESSIONS entries.
            let ((rx, tx), (rx_meta, tx_meta)) = icmp_bufs.next().expect("icmp buffers");
            let mut socket = icmp::Socket::new(
                icmp::PacketBuffer::new(&mut rx_meta[..], &mut rx[..]),
                icmp::PacketBuffer::new(&mut tx_meta[..], &mut tx[..]),
            );
            let _ = socket.bind(icmp::Endpoint::Ident(PING_IDENT_BASE + i as u16));
            sockets.add(socket)
        });

        let mut tcp_bufs = buffers.tcp_rx.iter_mut().zip(buffers.tcp_tx.iter_mut());
        let mut udp_bufs = buffers
            .udp_rx
            .iter_mut()
            .zip(buffers.udp_tx.iter_mut())
            .zip(buffers.udp_rx_meta.iter_mut().zip(buffers.udp_tx_meta.iter_mut()));
        let mut stages = buffers.udp_stage.iter_mut();
        let socks = core::array::from_fn(|i| {
            let is_tcp = i < MAX_TCP;
            let stage = if is_tcp {
                &mut []
            } else {
                &mut stages.next().expect("udp stages")[..]
            };
            let handle = if is_tcp {
                let (rx, tx) = tcp_bufs.next().expect("tcp buffers");
                let mut socket = tcp::Socket::new(
                    tcp::SocketBuffer::new(&mut rx[..]),
                    tcp::SocketBuffer::new(&mut tx[..]),
                );
                socket.set_timeout(Some(Duration::from_micros(TCP_TIMEOUT_US)));
                sockets.add(socket)
            } else {
                let ((rx, tx), (rx_meta, tx_meta)) = udp_bufs.next().expect("udp buffers");
                sockets.add(udp::Socket::new(
                    udp::PacketBuffer::new(&mut rx_meta[..], &mut rx[..]),
                    udp::PacketBuffer::new(&mut tx_meta[..], &mut tx[..]),
                ))
            };
            Sock {
                handle,
                is_tcp,
                used: Use::Free,
                generation: 0,
                peer: IpEndpoint::new(IpAddress::Ipv4(Ipv4Address::UNSPECIFIED), 0),
                opened_us: 0,
                established: false,
                tx_off: 0,
                rx_off: 0,
                last_word: 0,
                last_aux: 0,
                last_len: 0,
                dgram_off: 0,
                stage,
                stage_len: 0,
            }
        });

        Self {
            iface,
            sockets,
            dhcp: Some(dhcp),
            dns,
            icmp,
            sessions: [const { None }; MAX_SESSIONS],
            socks,
            mac,
            dns_server: 0,
            next_port: 49152 + (seed >> 17) as u16 % 16000,
        }
    }

    pub fn configured(&self) -> bool {
        self.iface.ipv4_addr().is_some()
    }

    /// Fixed addressing instead of DHCP (host tests).
    pub fn set_static(&mut self, ip: Ipv4Cidr, gateway: Option<Ipv4Address>, dns: Ipv4Address) {
        if let Some(h) = self.dhcp.take() {
            self.sockets.remove(h);
        }
        self.apply_config(Some((ip, gateway, Some(dns))));
    }

    fn apply_config(&mut self, cfg: Option<(Ipv4Cidr, Option<Ipv4Address>, Option<Ipv4Address>)>) {
        let (addr, gateway, server) = match cfg {
            Some((a, g, d)) => (Some(a), g, d),
            None => (None, None, None),
        };
        self.iface.update_ip_addrs(|addrs| {
            addrs.clear();
            if let Some(a) = addr {
                let _ = addrs.push(IpCidr::Ipv4(a));
            }
        });
        match gateway {
            Some(g) => {
                let _ = self.iface.routes_mut().add_default_ipv4_route(g);
            }
            None => {
                self.iface.routes_mut().remove_default_ipv4_route();
            }
        }
        self.dns_server = server.map_or(0, ip_u32);
        let servers = server.map(IpAddress::Ipv4);
        self.sockets
            .get_mut::<dns::Socket>(self.dns)
            .update_servers(servers.as_slice());
    }

    /// Move packets and timers. Call before every dispatch and on idle ticks.
    pub fn poll<D: Device>(&mut self, device: &mut D, now_us: u64) -> Option<Event> {
        self.iface.poll(instant(now_us), device, &mut self.sockets);

        let lease = match self.dhcp.and_then(|h| self.sockets.get_mut::<dhcpv4::Socket>(h).poll()) {
            None => None,
            Some(dhcpv4::Event::Configured(c)) => Some(Some((
                c.address,
                c.router,
                c.dns_servers.first().copied(),
            ))),
            Some(dhcpv4::Event::Deconfigured) => Some(None),
        };
        let event = match lease {
            None => None,
            Some(cfg) => {
                let was = self.configured();
                self.apply_config(cfg);
                match (cfg.is_some(), was) {
                    (true, _) => Some(Event::Configured),
                    (false, true) => Some(Event::Deconfigured),
                    (false, false) => None,
                }
            }
        };

        for i in 0..MAX_SESSIONS {
            self.collect_ping(i, now_us);
            let idle = match &self.sessions[i] {
                Some(s) => now_us.saturating_sub(s.last_us) > SESSION_IDLE_US,
                None => false,
            };
            if idle {
                self.drop_session(i, now_us);
            }
        }
        for i in 0..MAX_SOCKS {
            self.maintain_sock(i, now_us);
        }
        event
    }

    /// Microseconds until the stack needs another poll, if it knows.
    pub fn poll_delay_us(&mut self, now_us: u64) -> Option<u64> {
        self.iface
            .poll_delay(instant(now_us), &self.sockets)
            .map(|d| d.total_micros())
    }

    /// Any session open: the caller should tick faster.
    pub fn busy(&self) -> bool {
        self.sessions.iter().any(Option::is_some)
    }

    /// Tids holding sessions, for the caller's liveness oracle.
    pub fn session_tids(&self) -> [u64; MAX_SESSIONS] {
        core::array::from_fn(|i| self.sessions[i].as_ref().map_or(0, |s| s.tid))
    }

    pub fn drop_tid(&mut self, tid: u64, now_us: u64) {
        if let Some(i) = self.session_of(tid) {
            self.drop_session(i, now_us);
        }
    }

    /// No free session: a HELLO would be refused.
    pub fn sessions_full(&self) -> bool {
        self.sessions.iter().all(Option::is_some)
    }

    // ── op dispatch ───────────────────────────────────────────────────

    /// Serve one request from thread `tid`. Never blocks. Call [`poll`]
    /// afterwards so queued data leaves promptly.
    ///
    /// [`poll`]: Self::poll
    pub fn dispatch(&mut self, tid: u64, w: &[u64; 8], now_us: u64, stats: DeviceStats) -> NetReply {
        match w[0] {
            NET_OP_INFO => return self.info(w[1], stats),
            NET_OP_HELLO => return self.hello(tid, now_us),
            _ => {}
        }
        let Some(si) = self.session_of(tid) else {
            return NetReply::err(NET_ERR_NO_SESSION);
        };
        if let Some(s) = &mut self.sessions[si] {
            s.last_us = now_us;
        }
        match w[0] {
            NET_OP_BYE => {
                self.drop_session(si, now_us);
                NetReply::ok(0)
            }
            NET_OP_PING => self.ping(si, w[1], w[2], w[3], now_us),
            NET_OP_PING_POLL => self.ping_poll(si, now_us),
            NET_OP_RESOLVE => self.resolve(si, w),
            NET_OP_RESOLVE_POLL => self.resolve_poll(si),
            NET_OP_OPEN => self.open(si, w[1], w[2], w[3], now_us),
            NET_OP_STATUS => self.with_sock(si, w[1], |st, i| st.status(i, now_us)),
            NET_OP_SEND => self.with_sock(si, w[1], |st, i| st.send(i, w)),
            NET_OP_RECV => self.with_sock(si, w[1], |st, i| st.recv(i, w[2], now_us)),
            NET_OP_CLOSE => self.with_sock(si, w[1], |st, i| {
                st.release_sock(i, now_us);
                NetReply::ok(0)
            }),
            _ => NetReply::err(NET_ERR_BAD_REQUEST),
        }
    }

    /// One `NET_OP_INFO` field.
    pub fn info(&self, field: u64, stats: DeviceStats) -> NetReply {
        let addr = self.iface.ipv4_addr();
        let word = match field {
            NET_INFO_STATE => {
                let mut v = 0;
                if stats.link_up {
                    v |= NET_STATE_LINK;
                }
                if addr.is_some() {
                    v |= NET_STATE_CONFIGURED;
                }
                v
            }
            NET_INFO_MAC => self.mac.iter().fold(0u64, |a, b| (a << 8) | *b as u64),
            NET_INFO_IP => addr.map_or(0, |a| ip_u32(a) as u64),
            NET_INFO_PREFIX => match self.iface.ip_addrs().first() {
                Some(IpCidr::Ipv4(c)) => c.prefix_len() as u64,
                _ => 0,
            },
            NET_INFO_GATEWAY => match self.iface.routes().get_default_ipv4_route() {
                Some(r) => match r.via_router {
                    IpAddress::Ipv4(g) => ip_u32(g) as u64,
                },
                None => 0,
            },
            NET_INFO_DNS => self.dns_server as u64,
            NET_INFO_RX_FRAMES => stats.rx_frames,
            NET_INFO_TX_FRAMES => stats.tx_frames,
            NET_INFO_RX_DROPPED => stats.rx_dropped,
            NET_INFO_SESSIONS => self.sessions.iter().flatten().count() as u64,
            _ => return NetReply::err(NET_ERR_BAD_REQUEST),
        };
        NetReply::ok(word)
    }

    // ── sessions ──────────────────────────────────────────────────────

    fn session_of(&self, tid: u64) -> Option<usize> {
        if tid == 0 {
            return None;
        }
        self.sessions
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.tid == tid))
    }

    fn hello(&mut self, tid: u64, now_us: u64) -> NetReply {
        if tid == 0 {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        // A tid saying HELLO again starts clean: whatever a previous
        // thread with that tid left behind is not inherited.
        self.drop_tid(tid, now_us);
        let Some(i) = self.sessions.iter().position(Option::is_none) else {
            return NetReply::err(NET_ERR_NO_SLOT);
        };
        self.sessions[i] = Some(Session {
            tid,
            last_us: now_us,
            ping: None,
            query: None,
        });
        NetReply::ok(0)
    }

    fn drop_session(&mut self, si: usize, now_us: u64) {
        let Some(session) = self.sessions[si].take() else {
            return;
        };
        if let Some(q) = session.query {
            self.sockets.get_mut::<dns::Socket>(self.dns).cancel_query(q);
        }
        for i in 0..MAX_SOCKS {
            if self.socks[i].used == Use::Owned(si) {
                self.release_sock(i, now_us);
            }
        }
    }

    // ── ping ──────────────────────────────────────────────────────────

    fn ping(&mut self, si: usize, ip: u64, seq: u64, len: u64, now_us: u64) -> NetReply {
        let (Some(ip), Ok(seq)) = (unicast(ip), u16::try_from(seq)) else {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        if len > NET_PING_PAYLOAD_MAX as u64 {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        if !self.configured() {
            return NetReply::err(NET_ERR_UNCONFIGURED);
        }
        let mut payload = [0u8; NET_PING_PAYLOAD_MAX];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = b'a' + (i % 26) as u8;
        }
        let repr = Icmpv4Repr::EchoRequest {
            ident: PING_IDENT_BASE + si as u16,
            seq_no: seq,
            data: &payload[..len as usize],
        };
        let socket = self.sockets.get_mut::<icmp::Socket>(self.icmp[si]);
        while socket.recv().is_ok() {}
        let Ok(buf) = socket.send(repr.buffer_len(), IpAddress::Ipv4(ip)) else {
            return NetReply::err(NET_ERR_NO_SLOT);
        };
        repr.emit(
            &mut Icmpv4Packet::new_unchecked(buf),
            &ChecksumCapabilities::default(),
        );
        if let Some(s) = &mut self.sessions[si] {
            s.ping = Some(Ping { ip, seq, sent_us: now_us, rtt_us: None });
        }
        NetReply::ok(0)
    }

    /// Match queued echo replies against the session's outstanding ping, so
    /// the RTT is stamped when the reply is seen, not when it is asked for.
    fn collect_ping(&mut self, si: usize, now_us: u64) {
        let socket = self.sockets.get_mut::<icmp::Socket>(self.icmp[si]);
        while let Ok((bytes, from)) = socket.recv() {
            let Some(p) = self.sessions[si].as_mut().and_then(|s| s.ping.as_mut()) else {
                continue;
            };
            let Ok(packet) = Icmpv4Packet::new_checked(bytes) else {
                continue;
            };
            let Ok(repr) = Icmpv4Repr::parse(&packet, &ChecksumCapabilities::default()) else {
                continue;
            };
            if let Icmpv4Repr::EchoReply { ident, seq_no, .. } = repr {
                if ident == PING_IDENT_BASE + si as u16
                    && seq_no == p.seq
                    && from == IpAddress::Ipv4(p.ip)
                    && p.rtt_us.is_none()
                {
                    p.rtt_us = Some(now_us.saturating_sub(p.sent_us));
                }
            }
        }
    }

    fn ping_poll(&mut self, si: usize, now_us: u64) -> NetReply {
        let Some(s) = &mut self.sessions[si] else {
            return NetReply::err(NET_ERR_NO_SESSION);
        };
        let Some(p) = s.ping else {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        if let Some(rtt) = p.rtt_us {
            s.ping = None;
            return NetReply::ok(rtt);
        }
        if now_us.saturating_sub(p.sent_us) > PING_TIMEOUT_US {
            s.ping = None;
            return NetReply::err(NET_ERR_TIMEOUT);
        }
        NetReply::err(NET_PENDING)
    }

    // ── DNS ───────────────────────────────────────────────────────────

    fn resolve(&mut self, si: usize, w: &[u64; 8]) -> NetReply {
        let len = w[1];
        if len == 0 || len > NET_NAME_MAX as u64 {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        let mut raw = [0u8; NET_NAME_MAX];
        for (chunk, word) in raw.chunks_exact_mut(8).zip(&w[2..8]) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        let name = &raw[..len as usize];
        if !name.iter().all(|b| crate::http::is_host_byte(*b)) {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        let Ok(name) = core::str::from_utf8(name) else {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        if self.dns_server == 0 || !self.configured() {
            return NetReply::err(NET_ERR_UNCONFIGURED);
        }
        let Some(s) = &mut self.sessions[si] else {
            return NetReply::err(NET_ERR_NO_SESSION);
        };
        let socket = self.sockets.get_mut::<dns::Socket>(self.dns);
        if let Some(q) = s.query.take() {
            socket.cancel_query(q);
        }
        match socket.start_query(self.iface.context(), name, DnsQueryType::A) {
            Ok(q) => {
                s.query = Some(q);
                NetReply::ok(0)
            }
            Err(dns::StartQueryError::NoFreeSlot) => NetReply::err(NET_ERR_NO_SLOT),
            Err(_) => NetReply::err(NET_ERR_BAD_REQUEST),
        }
    }

    fn resolve_poll(&mut self, si: usize) -> NetReply {
        let Some(s) = &mut self.sessions[si] else {
            return NetReply::err(NET_ERR_NO_SESSION);
        };
        let Some(q) = s.query else {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        let socket = self.sockets.get_mut::<dns::Socket>(self.dns);
        match socket.get_query_result(q) {
            Err(dns::GetQueryResultError::Pending) => NetReply::err(NET_PENDING),
            Err(dns::GetQueryResultError::Failed) => {
                s.query = None;
                NetReply::err(NET_ERR_NOT_FOUND)
            }
            Ok(addrs) => {
                s.query = None;
                match addrs.first() {
                    Some(IpAddress::Ipv4(ip)) => NetReply::ok(ip_u32(*ip) as u64),
                    None => NetReply::err(NET_ERR_NOT_FOUND),
                }
            }
        }
    }

    // ── sockets ───────────────────────────────────────────────────────

    fn sock_id(&self, i: usize) -> u64 {
        ((self.socks[i].generation as u64) << 8) | i as u64
    }

    /// Run `f` on a socket the session owns; anything else is BAD_SOCKET.
    fn with_sock(
        &mut self,
        si: usize,
        id: u64,
        f: impl FnOnce(&mut Self, usize) -> NetReply,
    ) -> NetReply {
        let i = (id & 0xFF) as usize;
        if i >= MAX_SOCKS || self.sock_id(i) != id || self.socks[i].used != Use::Owned(si) {
            return NetReply::err(NET_ERR_BAD_SOCKET);
        }
        f(self, i)
    }

    fn local_port(&mut self) -> u16 {
        // Ports in use by the pool are skipped; the pool is far smaller
        // than the range, so this ends.
        loop {
            self.next_port = if self.next_port >= 65535 { 49152 } else { self.next_port + 1 };
            let port = self.next_port;
            let taken = self.socks.iter().any(|s| {
                if s.is_tcp {
                    self.sockets
                        .get::<tcp::Socket>(s.handle)
                        .local_endpoint()
                        .is_some_and(|e| e.port == port)
                } else {
                    self.sockets.get::<udp::Socket>(s.handle).endpoint().port == port
                }
            });
            if !taken {
                return port;
            }
        }
    }

    fn open(&mut self, si: usize, kind: u64, ip: u64, port: u64, now_us: u64) -> NetReply {
        let (Some(ip), Ok(port)) = (unicast(ip), u16::try_from(port)) else {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        let is_tcp = match kind {
            NET_KIND_TCP => true,
            NET_KIND_UDP => false,
            _ => return NetReply::err(NET_ERR_BAD_REQUEST),
        };
        if port == 0 {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        if !self.configured() {
            return NetReply::err(NET_ERR_UNCONFIGURED);
        }
        let owned = self.socks.iter().filter(|s| s.used == Use::Owned(si)).count();
        if owned >= MAX_SOCKS_PER_SESSION {
            return NetReply::err(NET_ERR_NO_SLOT);
        }
        let Some(i) = self.free_sock(is_tcp) else {
            return NetReply::err(NET_ERR_NO_SLOT);
        };
        let local = self.local_port();
        let peer = IpEndpoint::new(IpAddress::Ipv4(ip), port);
        let handle = self.socks[i].handle;
        let started = if is_tcp {
            self.sockets
                .get_mut::<tcp::Socket>(handle)
                .connect(self.iface.context(), peer, local)
                .is_ok()
        } else {
            self.sockets.get_mut::<udp::Socket>(handle).bind(local).is_ok()
        };
        if !started {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        let s = &mut self.socks[i];
        s.used = Use::Owned(si);
        // 24 bits keep the id clear of the index byte and of u32 wrap.
        s.generation = (s.generation + 1) & 0x00FF_FFFF;
        s.peer = peer;
        s.opened_us = now_us;
        s.established = false;
        s.tx_off = 0;
        s.rx_off = 0;
        s.last_word = 0;
        s.last_aux = 0;
        s.last_len = 0;
        s.dgram_off = 0;
        s.stage_len = 0;
        NetReply::ok(self.sock_id(i))
    }

    /// A free pool slot, else a released one that only waits in TIME-WAIT
    /// (it guards a 4-tuple whose local port is not reused soon).
    fn free_sock(&mut self, is_tcp: bool) -> Option<usize> {
        let free = |s: &Sock| s.is_tcp == is_tcp && s.used == Use::Free;
        if let Some(i) = self.socks.iter().position(free) {
            return Some(i);
        }
        for (i, s) in self.socks.iter().enumerate() {
            if s.is_tcp && is_tcp && matches!(s.used, Use::Draining(_)) {
                let socket = self.sockets.get_mut::<tcp::Socket>(s.handle);
                if socket.state() == tcp::State::TimeWait {
                    socket.abort();
                    return Some(i);
                }
            }
        }
        None
    }

    fn release_sock(&mut self, i: usize, now_us: u64) {
        let s = &mut self.socks[i];
        s.stage_len = 0;
        s.last_word = 0;
        s.last_len = 0;
        if s.is_tcp {
            self.sockets.get_mut::<tcp::Socket>(s.handle).close();
            s.used = Use::Draining(now_us.saturating_add(DRAIN_US));
        } else {
            self.sockets.get_mut::<udp::Socket>(s.handle).close();
            s.used = Use::Free;
        }
    }

    fn maintain_sock(&mut self, i: usize, now_us: u64) {
        let s = &mut self.socks[i];
        if !s.is_tcp {
            return;
        }
        let socket = self.sockets.get_mut::<tcp::Socket>(s.handle);
        match s.used {
            Use::Free => {}
            Use::Owned(_) => {
                if socket.may_send() || socket.may_recv() {
                    s.established = true;
                }
            }
            Use::Draining(deadline) => {
                // Nobody will read what still arrives.
                let _ = socket.recv(|b| (b.len(), ()));
                match socket.state() {
                    tcp::State::Closed => s.used = Use::Free,
                    // Ends by itself; `free_sock` may take it earlier.
                    tcp::State::TimeWait => {}
                    _ if now_us < deadline => {}
                    _ => socket.abort(),
                }
            }
        }
    }

    /// Why a TCP socket is closed without an orderly end.
    fn tcp_failure(s: &Sock, now_us: u64) -> NetReply {
        let timed_out = now_us.saturating_sub(s.opened_us) >= TCP_TIMEOUT_US;
        NetReply::err(match (s.established, timed_out) {
            (true, _) => NET_ERR_RESET,
            (false, true) => NET_ERR_TIMEOUT,
            (false, false) => NET_ERR_REFUSED,
        })
    }

    fn status(&mut self, i: usize, now_us: u64) -> NetReply {
        let s = &self.socks[i];
        if !s.is_tcp {
            return NetReply::ok(0);
        }
        match self.sockets.get::<tcp::Socket>(s.handle).state() {
            tcp::State::SynSent | tcp::State::SynReceived => NetReply::err(NET_PENDING),
            tcp::State::Closed => Self::tcp_failure(s, now_us),
            _ => NetReply::ok(0),
        }
    }

    fn send(&mut self, i: usize, w: &[u64; 8]) -> NetReply {
        let s = &mut self.socks[i];
        let (offset, more, len) = (w[2], w[3] & NET_SEND_MORE != 0, w[3] & !NET_SEND_MORE);
        if len == 0 || len > NET_SEND_CHUNK as u64 {
            return NetReply::err(NET_ERR_BAD_REQUEST);
        }
        if offset != s.tx_off {
            // A resend of the chunk just accepted is acknowledged again;
            // anything else is out of step.
            return if offset < s.tx_off && offset + len >= s.tx_off {
                NetReply::ok(s.tx_off)
            } else {
                NetReply::err(NET_ERR_BAD_REQUEST)
            };
        }
        let mut data = [0u8; NET_SEND_CHUNK];
        for (chunk, word) in data.chunks_exact_mut(8).zip(&w[4..8]) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        let data = &data[..len as usize];
        if s.is_tcp {
            let socket = self.sockets.get_mut::<tcp::Socket>(s.handle);
            if matches!(socket.state(), tcp::State::SynSent | tcp::State::SynReceived) {
                return NetReply::err(NET_PENDING);
            }
            return match socket.send_slice(data) {
                Ok(0) => NetReply::err(NET_PENDING),
                Ok(n) => {
                    s.tx_off += n as u64;
                    NetReply::ok(s.tx_off)
                }
                Err(_) => NetReply::err(NET_ERR_NOT_CONNECTED),
            };
        }
        let end = s.stage_len + data.len();
        let Some(dst) = s.stage.get_mut(s.stage_len..end) else {
            s.stage_len = 0;
            return NetReply::err(NET_ERR_BAD_REQUEST);
        };
        dst.copy_from_slice(data);
        if !more {
            let socket = self.sockets.get_mut::<udp::Socket>(s.handle);
            if socket.send_slice(&s.stage[..end], s.peer).is_err() {
                // Transmit queue full: keep the stage, let the client resend.
                return NetReply::err(NET_PENDING);
            }
            s.stage_len = 0;
        } else {
            s.stage_len = end;
        }
        s.tx_off += len;
        NetReply::ok(s.tx_off)
    }

    fn recv(&mut self, i: usize, offset: u64, now_us: u64) -> NetReply {
        let s = &mut self.socks[i];
        if offset != s.rx_off {
            return if s.last_len > 0 && offset == s.rx_off - s.last_len {
                NetReply::new(NET_OK, s.last_aux, s.last_word)
            } else {
                NetReply::err(NET_ERR_BAD_REQUEST)
            };
        }
        let mut chunk = [0u8; NET_RECV_CHUNK];
        let mut last = false;
        let n = if s.is_tcp {
            let socket = self.sockets.get_mut::<tcp::Socket>(s.handle);
            if matches!(socket.state(), tcp::State::SynSent | tcp::State::SynReceived) {
                return NetReply::err(NET_PENDING);
            }
            match socket.recv_slice(&mut chunk) {
                Ok(0) => return NetReply::err(NET_PENDING),
                Ok(n) => n,
                Err(tcp::RecvError::Finished) => return NetReply::err(NET_EOF),
                Err(tcp::RecvError::InvalidState) => return Self::tcp_failure(s, now_us),
            }
        } else {
            let socket = self.sockets.get_mut::<udp::Socket>(s.handle);
            // Only the named peer is heard.
            loop {
                match socket.peek() {
                    Ok((_, meta)) if meta.endpoint != s.peer => {
                        let _ = socket.recv();
                    }
                    Ok(_) => break,
                    Err(_) => return NetReply::err(NET_PENDING),
                }
            }
            let Ok((bytes, _)) = socket.peek() else {
                return NetReply::err(NET_PENDING);
            };
            let rest = bytes.get(s.dgram_off..).unwrap_or(&[]);
            let n = rest.len().min(NET_RECV_CHUNK);
            chunk[..n].copy_from_slice(&rest[..n]);
            last = n == rest.len();
            if last {
                s.dgram_off = 0;
                let _ = socket.recv();
            } else {
                s.dgram_off += n;
            }
            n
        };
        s.last_word = u64::from_le_bytes(chunk);
        s.last_aux = n as u32 | if last { NET_AUX_LAST } else { 0 };
        s.last_len = n as u64;
        s.rx_off += n as u64;
        NetReply::new(NET_OK, s.last_aux, s.last_word)
    }
}
