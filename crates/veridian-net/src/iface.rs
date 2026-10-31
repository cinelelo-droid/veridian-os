//! Interface facade: the single owner of the whole stack state for one
//! network device, plus the bounded output sinks every protocol module
//! writes through (`FrameSink` for frames, `EventSink` for service
//! events). No allocation; the caller drives `recv_frame`/`poll` from
//! one context (the net service's single-threaded engine loop).
//!
//! Borrow discipline: protocol sub-engines never call back into
//! `Iface` — anything that must be emitted from a timer (ICMP answers,
//! DHCP messages, DNS queries) comes back as an outbox item that
//! `Iface::poll` materializes through `send_ip`.

use crate::limits;
use crate::wire::{self, EthHdr, Ipv4Hdr};

/// Bounded ready-frame queue. Push policy: drop-newest + counted
/// (`overflow_drops`) — the driver drains this every poll tick, so a
/// full sink means the device TX path is saturated; bulk data backs
/// off via TCP while small control frames retrigger naturally.
pub struct FrameSink {
    frames: [[u8; limits::ETH_FRAME_MAX]; limits::TX_FRAME_QUEUE],
    lens: [usize; limits::TX_FRAME_QUEUE],
    count: usize,
    pub overflow_drops: u64,
    mac: [u8; 6],
    ip: [u8; 4],
}

impl FrameSink {
    pub fn new() -> Self {
        Self {
            frames: [[0; limits::ETH_FRAME_MAX]; limits::TX_FRAME_QUEUE],
            lens: [0; limits::TX_FRAME_QUEUE],
            count: 0,
            overflow_drops: 0,
            mac: [0; 6],
            ip: [0; 0; 0; 0],
        }
    }

    pub fn set_addrs(&mut self, mac: [u8; 6], ip: [u8; 4]) {
        self.mac = mac;
        self.ip = ip;
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    /// Frame `i` (0..len) — the driver copies from here.
    pub fn frame(&self, i: usize) -> &[u8] {
        &self.frames[i][..self.lens[i]]
    }

    pub fn push(&mut self, frame: &[u8]) -> bool {
        if frame.len() > limits::ETH_FRAME_MAX || self.count == limits::TX_FRAME_QUEUE {
            self.overflow_drops += 1;
            return false;
        }
        let i = self.count;
        self.frames[i][..frame.len()].copy_from_slice(frame);
        self.lens[i] = frame.len();
        self.count += 1;
        true
    }

    /// Raw pre-built frame (park-drain path).
    pub fn raw(&mut self, frame: &[u8]) -> bool {
        self.push(frame)
    }

    /// ARP request for `ip` using the current interface addresses.
    pub fn arp_request(&mut self, ip: [u8; 4]) {
        let mut buf = [0u8; limits::ETH_FRAME_MAX];
        let n = crate::arp::Arp::build_request(self.mac, self.ip, ip, &mut buf);
        self.push(&buf[..n]);
    }

    /// ARP request with explicit addresses (retry path).
    pub fn arp_request_with(&mut self, ip: [u8; 4], mac: [u8; 6], our_ip: [u8; 4]) {
        let mut buf = [0u8; limits::ETH_FRAME_MAX];
        let n = crate::arp::Arp::build_request(mac, our_ip, ip, &mut buf);
        self.push(&buf[..n]);
    }
}

/// Bounded event queue for the service loop (drop-newest, counted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// UDP socket has datagrams readable.
    UdpReadable { slot: usize },
    /// TCP connection became ESTABLISHED (active or passive).
    TcpEstablished { slot: usize },
    /// TCP connection has bytes readable.
    TcpReadable { slot: usize },
    /// Listener has a completed connection in its backlog.
    TcpAcceptReady { listener: usize },
    /// TCP connection closed (with reason).
    TcpClosed { slot: usize, reason: ClosedReason },
    /// ARP resolution completed.
    ArpResolved { ip: [u8; 4] },
    /// ARP resolution failed (retry budget exhausted).
    ArpFailed { ip: [u8; 4] },
    /// DHCP bound (address configuration now live).
    DhcpBound,
    /// DHCP failed after its bounded retry budget.
    DhcpFailed,
    /// Lease renewal (T1) started — diagnostics.
    DhcpRenewing,
    /// ICMP echo reply parked for the diagnostic client.
    IcmpEchoReply { from: [u8; 4], id: u16, seq: u16, data_len: usize },
    /// DNS answer parked for the resolver client.
    DnsAnswered { id: u16, answers: u8 },
    /// DNS query failed (timeout / malformed / mismatch).
    DnsFailed { id: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosedReason {
    /// Orderly close (FIN exchange complete).
    Closed,
    /// Peer sent RST.
    Reset,
    /// Retry budget exhausted (peer stopped responding).
    Timeout,
    /// Local close with data outstanding (abort).
    Aborted,
    /// Table/backlog pressure refused the connection.
    Refused,
}

pub struct EventSink {
    events: [Option<Event>; limits::EVENT_QUEUE],
    count: usize,
    pub overflow_drops: u64,
}

impl EventSink {
    pub fn new() -> Self {
        Self {
            events: [None; limits::EVENT_QUEUE],
            count: 0,
            overflow_drops: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn iter(&self) -> impl Iterator<Item = &Event> {
        self.events[..self.count].iter().flatten()
    }

    pub fn push(&mut self, ev: Event) {
        if self.count == limits::EVENT_QUEUE {
            self.overflow_drops += 1;
            return;
        }
        self.events[self.count] = Some(ev);
        self.count += 1;
    }

    pub fn clear(&mut self) {
        self.count = 0;
        self.events = [None; limits::EVENT_QUEUE];
    }

    pub fn arp_failed(&mut self, ip: [u8; 4]) {
        self.push(Event::ArpFailed { ip });
    }
}

/// One network interface: MAC + optional IPv4 configuration + every
/// protocol table.
pub struct Iface {
    pub mac: [u8; 6],
    /// Live address (static or DHCP-bound).
    pub ip: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub configured: bool,
    pub arp: crate::arp::Arp,
    pub icmp: crate::icmp::IcmpTracker,
    pub udp: crate::udp::UdpTable,
    pub tcp: crate::tcp::Tcp,
    pub dhcp: crate::dhcp::DhcpClient,
    pub dns: crate::dns::Resolver,
    ip_id: u16,
    /// Inbound drop accounting (diagnostics).
    pub drops: DropCounters,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DropCounters {
    pub eth: u64,
    pub ipv4: u64,
    pub icmp: u64,
    pub udp: u64,
    pub tcp: u64,
    pub not_for_us: u64,
}

impl Iface {
    pub fn new(mac: [u8; 6]) -> Self {
        Self {
            mac,
            ip: [0; 4],
            netmask: [255, 255, 255, 0],
            gateway: [0; 4],
            configured: false,
            arp: crate::arp::Arp::new(),
            icmp: crate::icmp::IcmpTracker::new(),
            udp: crate::udp::UdpTable::new(),
            tcp: crate::tcp::Tcp::new(),
            dhcp: crate::dhcp::DhcpClient::new(),
            dns: crate::dns::Resolver::new(),
            ip_id: 1,
            drops: DropCounters::default(),
        }
    }

    /// Static configuration (profile B). Fails closed on the
    /// unspecified address, non-contiguous masks and off-subnet
    /// gateways.
    pub fn set_static(
        &mut self,
        ip: [u8; 4],
        netmask: [u8; 4],
        gateway: [u8; 4],
    ) -> Result<(), &'static str> {
        if wire::ipv4_is_unspecified(ip) || wire::ipv4_is_multicast(ip) || wire::ipv4_is_broadcast(ip) {
            return Err("invalid address");
        }
        if !mask_is_contiguous(netmask) {
            return Err("invalid mask");
        }
        if !wire::ipv4_is_unspecified(gateway) && !wire::ipv4_same_subnet(ip, gateway, netmask) {
            return Err("gateway not on subnet");
        }
        self.ip = ip;
        self.netmask = netmask;
        self.gateway = gateway;
        self.configured = true;
        Ok(())
    }

    /// Feed one received Ethernet frame (driver header/padding already
    /// stripped). Every parse failure fails soft and is counted.
    pub fn recv_frame(&mut self, now: u64, frame: &[u8], out: &mut FrameSink, ev: &mut EventSink) {
        let (eth, payload) = match EthHdr::parse(frame) {
            Ok(v) => v,
            Err(_) => {
                self.drops.eth += 1;
                return;
            }
        };
        out.set_addrs(self.mac, self.ip);
        match eth.ethertype {
            wire::ETHERTYPE_ARP => self.recv_arp(now, payload, out, ev),
            wire::ETHERTYPE_IPV4 => self.recv_ipv4(now, eth.src, payload, out, ev),
            _ => unreachable!("ethertype filtered at parse"),
        }
    }

    fn recv_arp(&mut self, now: u64, payload: &[u8], out: &mut FrameSink, ev: &mut EventSink) {
        let pkt = match crate::wire::ArpPkt::parse(payload) {
            Ok(p) => p,
            Err(_) => {
                self.drops.eth += 1;
                return;
            }
        };
        match self.arp.on_packet(&pkt, self.ip, self.mac, now) {
            crate::arp::ArpAction::Reply { tha, tpa } => {
                let mut buf = [0u8; limits::ETH_FRAME_MAX];
                let n = crate::arp::Arp::build_reply(self.mac, self.ip, tha, tpa, &mut buf);
                let _ = out.push(&buf[..n]);
            }
            crate::arp::ArpAction::Resolved { ip, mac } => {
                self.arp.drain_parked(ip, mac, out);
                ev.push(Event::ArpResolved { ip });
            }
            crate::arp::ArpAction::None => {}
        }
    }

    fn recv_ipv4(
        &mut self,
        now: u64,
        eth_src: [u8; 6],
        payload: &[u8],
        out: &mut FrameSink,
        ev: &mut EventSink,
    ) {
        let _ = eth_src; // L2 source not trusted for L3 decisions
        let (hdr, seg) = match Ipv4Hdr::parse(payload) {
            Ok(v) => v,
            Err(_) => {
                self.drops.ipv4 += 1;
                return;
            }
        };
        if hdr.ttl == 0 {
            self.drops.ipv4 += 1;
            return;
        }
        // Address filter: our unicast, our directed broadcast, or the
        // pre-configuration DHCP broadcast pass-through.
        let for_us = hdr.dst == self.ip
            || (self.configured
                && !wire::ipv4_is_broadcast(self.ip)
                && hdr.dst == broadcast_of(self.ip, self.netmask))
            || (!self.configured && wire::ipv4_is_broadcast(hdr.dst))
            || wire::ipv4_is_broadcast(hdr.dst);
        if !for_us {
            self.drops.not_for_us += 1;
            return;
        }
        let pseudo =
            crate::checksum::pseudo_header_sum(hdr.src, hdr.dst, hdr.proto, seg.len() as u16);
        match hdr.proto {
            Ipv4Hdr::PROTO_ICMP => {
                self.icmp.on_packet(now, hdr.src, seg, &mut self.drops.icmp, ev)
            }
            Ipv4Hdr::PROTO_UDP => self.recv_udp(now, hdr, seg, pseudo, out, ev),
            Ipv4Hdr::PROTO_TCP => {
                let cfg = self.ip_cfg();
                let mut eg = Egress {
                    now,
                    cfg,
                    arp: &mut self.arp,
                    ip_id: &mut self.ip_id,
                    sink: out,
                };
                self.tcp.on_segment(hdr.src, seg, pseudo, &mut eg, ev, &mut self.drops.tcp)
            }
            _ => {
                self.drops.ipv4 += 1;
            }
        }
    }

    fn recv_udp(
        &mut self,
        now: u64,
        ip_hdr: Ipv4Hdr,
        seg: &[u8],
        pseudo: u32,
        out: &mut FrameSink,
        ev: &mut EventSink,
    ) {
        let _ = out;
        let (udp, payload) = match crate::wire::UdpHdr::parse(seg, pseudo, true) {
            Ok(v) => v,
            Err(_) => {
                self.drops.udp += 1;
                return;
            }
        };
        let from = (ip_hdr.src, udp.src);
        // DHCP first (server→client on 67→68 while the FSM is armed).
        if udp.dst == limits::DHCP_CLIENT_PORT
            && udp.src == limits::DHCP_SERVER_PORT
            && self.dhcp.is_active()
        {
            if let Some(cfg) = self.dhcp.on_packet(now, ip_hdr.src, payload, ev) {
                self.apply_dhcp(&cfg);
            }
            return;
        }
        // DNS replies: the resolver owns one bound ephemeral socket.
        if self.dns.owns_socket(from, udp.dst) {
            self.dns.on_packet(now, payload, ev);
            return;
        }
        match self.udp.on_packet(from, udp.dst, payload) {
            Ok(slot) => ev.push(Event::UdpReadable { slot }),
            Err(_) => {
                self.drops.udp += 1;
            }
        }
    }

    fn apply_dhcp(&mut self, cfg: &crate::dhcp::DhcpConfig) {
        self.ip = cfg.yiaddr;
        self.netmask = cfg.netmask;
        self.gateway = cfg.gateway;
        self.configured = true;
        // Learn the server's MAC immediately (it just talked to us).
        self.arp.invalidate(cfg.gateway);
    }

    /// Timer pass: run every protocol's timers, drain outboxes through
    /// the outbound path, and run the TCP segmenter.
    pub fn poll(&mut self, now: u64, out: &mut FrameSink, ev: &mut EventSink) {
        out.set_addrs(self.mac, self.ip);
        self.arp.expire(now);
        self.arp.poll(now, self.mac, self.ip, ev, out);
        // ICMP: drain pending answers through the real egress path.
        self.icmp.expire_slots(now);
        while let Some(p) = self.icmp.take_pending() {
            let mut payload = [0u8; limits::MTU];
            let n = crate::wire::IcmpEcho::emit(
                &mut payload,
                crate::wire::ICMP_ECHO_REPLY,
                p.id,
                p.seq,
                &p.data[..p.data_len],
            );
            let _ = self.send_ip(now, p.to, Ipv4Hdr::PROTO_ICMP, &payload[..n], out);
        }
        // DHCP: outbox (DISCOVER/REQUEST/RELEASE are UDP broadcasts).
        while let Some(msg) = self.dhcp.take_outbox() {
            let mut buf = [0u8; 600];
            let n = crate::wire::UdpHdr::emit(
                &mut buf,
                limits::DHCP_CLIENT_PORT,
                limits::DHCP_SERVER_PORT,
                &msg.bytes[..msg.len],
                [0, 0, 0, 0],
                [255, 255, 255, 255],
            );
            let _ = self.send_ip(now, [255, 255, 255, 255], Ipv4Hdr::PROTO_UDP, &buf[..n], out);
        }
        // DNS: outbox (query to the configured resolver).
        if let Some(q) = self.dns.take_outbox() {
            let mut buf = [0u8; 600];
            let n = crate::wire::UdpHdr::emit(
                &mut buf,
                q.local_port,
                53,
                &q.bytes[..q.len],
                self.ip,
                q.server,
            );
            let _ = self.send_ip(now, q.server, Ipv4Hdr::PROTO_UDP, &buf[..n], out);
        }
        self.dhcp.poll(now, ev);
        self.dns.poll(now, ev);
        {
            let cfg = self.ip_cfg();
            let mut eg = Egress {
                now,
                cfg,
                arp: &mut self.arp,
                ip_id: &mut self.ip_id,
                sink: out,
            };
            self.tcp.poll(&mut eg, ev);
        }
    }

    pub fn ip_cfg(&self) -> IpCfg {
        IpCfg {
            mac: self.mac,
            ip: self.ip,
            netmask: self.netmask,
            gateway: self.gateway,
            configured: self.configured,
        }
    }

    /// Next IPv4 datagram id (monotonic, wrap-safe).
    pub fn next_ip_id(&mut self) -> u16 {
        self.ip_id = self.ip_id.wrapping_add(1);
        self.ip_id
    }

    /// Route and emit one IPv4 packet (L3 payload given) — the single
    /// outbound path, shared with `Egress::send_l4`.
    pub fn send_ip(
        &mut self,
        now: u64,
        dst: [u8; 4],
        proto: u8,
        payload: &[u8],
        out: &mut FrameSink,
    ) -> SendStatus {
        out.set_addrs(self.mac, self.ip);
        let cfg = self.ip_cfg();
        let mut eg = Egress {
            now,
            cfg,
            arp: &mut self.arp,
            ip_id: &mut self.ip_id,
            sink: out,
        };
        eg.send_l4(dst, proto, payload)
    }

    // ── UDP socket operations (service surface) ──────────────────────

    pub fn udp_bind(&mut self, port: u16) -> Result<usize, &'static str> {
        self.udp.bind(port)
    }

    pub fn udp_unbind(&mut self, slot: usize) {
        self.udp.unbind(slot);
    }

    /// Send a datagram from `slot` to `remote:port`. Returns the send
    /// status (ARP-parked datagrams still count as accepted).
    pub fn udp_send(
        &mut self,
        now: u64,
        slot: usize,
        remote: [u8; 4],
        remote_port: u16,
        data: &[u8],
        out: &mut FrameSink,
    ) -> Result<SendStatus, &'static str> {
        let local_port = self.udp.port_of(slot)?;
        if data.len() > limits::UDP_PAYLOAD_MAX {
            return Err("payload too large");
        }
        let mut buf = [0u8; limits::MTU];
        let n = crate::wire::UdpHdr::emit(&mut buf, local_port, remote_port, data, self.ip, remote);
        Ok(self.send_ip(now, remote, Ipv4Hdr::PROTO_UDP, &buf[..n], out))
    }

    /// Take one datagram from `slot`'s receive ring.
    pub fn udp_recv(&mut self, slot: usize, out_buf: &mut [u8]) -> Option<([u8; 4], u16, usize)> {
        self.udp.recv(slot, out_buf)
    }

    // ── ICMP client (diagnostics) ────────────────────────────────────

    pub fn icmp_ping(
        &mut self,
        now: u64,
        dst: [u8; 4],
        id: u16,
        seq: u16,
        data: &[u8],
        out: &mut FrameSink,
    ) -> Result<(), &'static str> {
        self.icmp.send_echo(self, now, dst, id, seq, data, out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendStatus {
    Sent,
    ArpPending,
    QueueFull,
    NoRoute,
    Unconfigured,
    TooLarge,
}

/// Immutable address snapshot handed to protocol engines.
#[derive(Debug, Clone, Copy)]
pub struct IpCfg {
    pub mac: [u8; 6],
    pub ip: [u8; 4],
    pub netmask: [u8; 4],
    pub gateway: [u8; 4],
    pub configured: bool,
}

/// Outbound path for engines that live inside `Iface` but must emit
/// L4 payloads with their own identity (TCP): the ARP table, the IP id
/// counter and the frame sink are borrowed disjointly from the owner.
pub struct Egress<'a> {
    pub now: u64,
    pub cfg: IpCfg,
    pub arp: &'a mut crate::arp::Arp,
    pub ip_id: &'a mut u16,
    pub sink: &'a mut FrameSink,
}

impl Egress<'_> {
    /// Route and emit one L4 payload (single outbound path, shared with
    /// `Iface::send_ip`).
    pub fn send_l4(&mut self, dst: [u8; 4], proto: u8, payload: &[u8]) -> SendStatus {
        if !self.cfg.configured {
            return SendStatus::Unconfigured;
        }
        let direct = wire::ipv4_same_subnet(dst, self.cfg.ip, self.cfg.netmask)
            || wire::ipv4_is_broadcast(dst);
        let next_hop = if direct {
            dst
        } else if !wire::ipv4_is_unspecified(self.cfg.gateway) {
            self.cfg.gateway
        } else {
            return SendStatus::NoRoute;
        };
        if payload.len() + 20 > limits::MTU {
            return SendStatus::TooLarge;
        }
        *self.ip_id = self.ip_id.wrapping_add(1);
        let id = *self.ip_id;
        let mut buf = [0u8; limits::ETH_FRAME_MAX];
        let mut off = EthHdr {
            dst: [0xFF; 6],
            src: self.cfg.mac,
            ethertype: wire::ETHERTYPE_IPV4,
        }
        .emit(&mut buf);
        off += Ipv4Hdr::emit(&mut buf[off..], self.cfg.ip, dst, proto, payload.len(), id);
        buf[off..off + payload.len()].copy_from_slice(payload);
        off += payload.len();
        let frame = &buf[..off];
        if wire::ipv4_is_broadcast(next_hop) {
            return if self.sink.push(frame) {
                SendStatus::Sent
            } else {
                SendStatus::QueueFull
            };
        }
        match self.arp.lookup(next_hop, self.now) {
            Some(mac) => {
                let mut f2 = [0u8; limits::ETH_FRAME_MAX];
                f2[..frame.len()].copy_from_slice(frame);
                f2[0..6].copy_from_slice(&mac);
                if self.sink.push(&f2[..frame.len()]) {
                    SendStatus::Sent
                } else {
                    SendStatus::QueueFull
                }
            }
            None => {
                if self.arp.park_or_request(next_hop, frame, self.now, self.sink) {
                    SendStatus::ArpPending
                } else {
                    SendStatus::QueueFull
                }
            }
        }
    }
}

pub fn broadcast_of(ip: [u8; 4], mask: [u8; 4]) -> [u8; 4] {
    [
        ip[0] | !mask[0],
        ip[1] | !mask[1],
        ip[2] | !mask[2],
        ip[3] | !mask[3],
    ]
}

/// Contiguous-netmask check (config surface).
pub fn mask_is_contiguous(mask: [u8; 4]) -> bool {
    let mut seen_zero = false;
    for oct in mask {
        for bit in (0..8).rev() {
            if oct & (1 << bit) != 0 {
                if seen_zero {
                    return false;
                }
            } else {
                seen_zero = true;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_sink_bounds_and_drop_counting() {
        let mut fs = FrameSink::new();
        for i in 0..limits::TX_FRAME_QUEUE {
            let f = [i as u8; 64];
            assert!(fs.push(&f));
        }
        assert!(!fs.push(&[9u8; 64]));
        assert_eq!(fs.overflow_drops, 1);
        assert_eq!(fs.frame(0)[0], 0);
        assert_eq!(fs.frame(7)[0], 7);
    }

    #[test]
    fn event_sink_bounds() {
        let mut es = EventSink::new();
        for _ in 0..limits::EVENT_QUEUE {
            es.push(Event::DhcpBound);
        }
        es.push(Event::DhcpFailed);
        assert_eq!(es.overflow_drops, 1);
        assert_eq!(es.len(), limits::EVENT_QUEUE);
    }

    #[test]
    fn mask_contiguity() {
        assert!(mask_is_contiguous([255, 255, 255, 0]));
        assert!(mask_is_contiguous([255, 255, 0, 0]));
        assert!(mask_is_contiguous([255, 255, 255, 255]));
        assert!(!mask_is_contiguous([255, 0, 255, 0]));
        assert!(!mask_is_contiguous([0, 255, 255, 0]));
    }

    #[test]
    fn broadcast_of_masks_correctly() {
        assert_eq!(broadcast_of([10, 1, 2, 5], [255, 255, 255, 0]), [10, 1, 2, 255]);
        assert_eq!(broadcast_of([10, 1, 2, 5], [255, 255, 0, 0]), [10, 1, 255, 255]);
    }

    #[test]
    fn static_config_validation() {
        let mut ifc = Iface::new([0x52, 0x54, 0, 0, 0, 1]);
        assert!(ifc.set_static([10, 1, 2, 5], [255, 255, 255, 0], [10, 1, 2, 1]).is_ok());
        assert!(ifc.set_static([0, 0, 0, 0], [255, 255, 255, 0], [10, 1, 2, 1]).is_err());
        assert!(ifc.set_static([10, 1, 2, 5], [255, 0, 255, 0], [10, 1, 2, 1]).is_err());
        assert!(ifc.set_static([10, 1, 2, 5], [255, 255, 255, 0], [10, 9, 9, 1]).is_err());
    }
}
