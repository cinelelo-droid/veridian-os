//! Behaviour of the netd stack against a real peer (a second smoltcp
//! interface on an in-memory wire) and against hostile frames.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet, SocketStorage};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{tcp, udp};
use smoltcp::time::{Duration, Instant};
use smoltcp::wire::*;
use veridian_net_core::stack::{Buffers, DeviceStats, Event, Stack, MAX_SESSIONS};
use veridian_shared::netd_contract::*;

type Queue = Rc<RefCell<VecDeque<Vec<u8>>>>;

#[derive(Clone)]
struct Port {
    rx: Queue,
    tx: Queue,
}
struct Rx(Vec<u8>);
struct Tx(Queue);
impl RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}
impl TxToken for Tx {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        assert!(len <= NETD_FRAME_MAX, "oversize frame emitted: {len}");
        let mut b = vec![0; len];
        let r = f(&mut b);
        self.0.borrow_mut().push_back(b);
        r
    }
}
impl Device for Port {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx;
    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ethernet;
        c.max_transmission_unit = NETD_FRAME_MAX;
        c
    }
    fn receive(&mut self, _: Instant) -> Option<(Rx, Tx)> {
        let f = self.rx.borrow_mut().pop_front()?;
        Some((Rx(f), Tx(self.tx.clone())))
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx> {
        Some(Tx(self.tx.clone()))
    }
}

const MAC: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
const HOST: u64 = 0x0A00_0202;
const HTTP: u16 = 8000;
const ECHO: u16 = 7;

struct Net {
    now: u64,
    stack: Stack,
    port: Port,
    peer: Interface,
    peer_port: Port,
    peer_socks: SocketSet<'static>,
    http: SocketHandle,
    udp: SocketHandle,
    /// Drop every n-th frame in both directions (0 = lossless).
    lossy: usize,
    seen: usize,
}

fn leak(n: usize) -> &'static mut [u8] {
    Box::leak(vec![0u8; n].into_boxed_slice())
}

fn udp_socket() -> udp::Socket<'static> {
    let buf = || {
        let meta = Box::leak(Box::new([udp::PacketMetadata::EMPTY; 8]));
        udp::PacketBuffer::new(&mut meta[..], leak(4096))
    };
    udp::Socket::new(buf(), buf())
}

impl Net {
    fn bare() -> Self {
        let (a, b): (Queue, Queue) = Default::default();
        let mut port = Port { rx: a.clone(), tx: b.clone() };
        let mut peer_port = Port { rx: b, tx: a };
        let stack = Stack::new(
            &mut port,
            MAC,
            0x1234_5678_9ABC,
            0,
            Box::leak(Box::new(Buffers::new())),
        );
        let mut cfg = Config::new(HardwareAddress::Ethernet(EthernetAddress([2, 0, 0, 0, 0, 1])));
        cfg.random_seed = 7;
        let mut peer = Interface::new(cfg, &mut peer_port, Instant::ZERO);
        peer.update_ip_addrs(|a| {
            a.push(IpCidr::new(IpAddress::v4(10, 0, 2, 2), 24)).unwrap();
        });
        let mut peer_socks = SocketSet::new(&mut Box::leak(Box::new([SocketStorage::EMPTY; 4]))[..]);
        let mut l = tcp::Socket::new(
            tcp::SocketBuffer::new(leak(8192)),
            tcp::SocketBuffer::new(leak(8192)),
        );
        l.listen(HTTP).unwrap();
        let http = peer_socks.add(l);
        let mut u = udp_socket();
        u.bind(ECHO).unwrap();
        let udp = peer_socks.add(u);
        Net { now: 1, stack, port, peer, peer_port, peer_socks, http, udp, lossy: 0, seen: 0 }
    }

    fn up() -> Self {
        let mut n = Self::bare();
        n.stack.set_static(
            Ipv4Cidr::new(Ipv4Address::new(10, 0, 2, 15), 24),
            Some(Ipv4Address::new(10, 0, 2, 2)),
            Ipv4Address::new(10, 0, 2, 3),
        );
        n
    }

    fn step(&mut self) {
        self.now += 1000;
        if self.lossy > 0 {
            for q in [&self.port.rx, &self.port.tx] {
                let mut q = q.borrow_mut();
                let frames: Vec<_> = q.drain(..).collect();
                for f in frames {
                    self.seen += 1;
                    if self.seen % self.lossy != 0 {
                        q.push_back(f);
                    }
                }
            }
        }
        self.stack.poll(&mut self.port, self.now);
        self.peer.poll(
            Instant::from_micros(self.now as i64),
            &mut self.peer_port,
            &mut self.peer_socks,
        );
    }

    fn op(&mut self, tid: u64, w: &[u64]) -> NetReply {
        let mut words = [0u64; 8];
        words[..w.len()].copy_from_slice(w);
        let r = self.stack.dispatch(tid, &words, self.now, DeviceStats::default());
        self.step();
        r
    }

    fn wait(&mut self, tid: u64, w: &[u64]) -> NetReply {
        for _ in 0..60_000 {
            let r = self.op(tid, w);
            if r.status != NET_PENDING {
                return r;
            }
        }
        panic!("still pending: {w:x?}");
    }

    fn connect(&mut self, tid: u64) -> u64 {
        let r = self.op(tid, &[NET_OP_OPEN, NET_KIND_TCP, HOST, HTTP as u64]);
        assert_eq!(r.status, NET_OK);
        assert_eq!(self.wait(tid, &[NET_OP_STATUS, r.word]).status, NET_OK);
        r.word
    }

    fn send_all(&mut self, tid: u64, sock: u64, data: &[u8]) {
        let mut off = 0;
        while off < data.len() {
            let c = &data[off..data.len().min(off + NET_SEND_CHUNK)];
            let d = pack_bytes::<4>(c);
            let r = self.wait(
                tid,
                &[NET_OP_SEND, sock, off as u64, c.len() as u64, d[0], d[1], d[2], d[3]],
            );
            assert_eq!(r.status, NET_OK);
            off = r.word as usize;
        }
    }

    fn ping_ok(&mut self, tid: u64) {
        assert_eq!(self.op(tid, &[NET_OP_HELLO]).status, NET_OK);
        assert_eq!(self.op(tid, &[NET_OP_PING, HOST, 9, 32]).status, NET_OK);
        assert_eq!(self.wait(tid, &[NET_OP_PING_POLL]).status, NET_OK);
        assert_eq!(self.op(tid, &[NET_OP_BYE]).status, NET_OK);
    }
}

#[test]
fn ping_measures_a_real_reply_and_times_out_on_silence() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    n.op(5, &[NET_OP_PING, HOST, 1, 32]);
    let r = n.wait(5, &[NET_OP_PING_POLL]);
    assert_eq!(r.status, NET_OK);
    assert!(r.word > 0 && r.word < 100_000, "rtt {}", r.word);
    // Consumed: nothing outstanding any more.
    assert_eq!(n.op(5, &[NET_OP_PING_POLL]).status, NET_ERR_BAD_REQUEST);
    // Nobody at .99.
    n.op(5, &[NET_OP_PING, 0x0A00_0263, 2, 32]);
    assert_eq!(n.wait(5, &[NET_OP_PING_POLL]).status, NET_ERR_TIMEOUT);
}

#[test]
fn ping_ignores_replies_that_do_not_match() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    // Warm the neighbour cache, then mute the peer.
    n.op(5, &[NET_OP_PING, HOST, 1, 0]);
    n.wait(5, &[NET_OP_PING_POLL]);
    n.stack.dispatch(5, &[NET_OP_PING, HOST, 77, 0, 0, 0, 0, 0], n.now, DeviceStats::default());
    n.stack.poll(&mut n.port, n.now);
    n.port.tx.borrow_mut().clear();
    let reply = |src: [u8; 4], ident: u16, seq: u16| {
        ipv4_frame(src, IpProtocol::Icmp, |cs| {
            let r = Icmpv4Repr::EchoReply { ident, seq_no: seq, data: &[] };
            let mut b = vec![0; r.buffer_len()];
            r.emit(&mut Icmpv4Packet::new_unchecked(&mut b[..]), cs);
            b
        })
    };
    for f in [
        reply([10, 0, 2, 9], 0x5600, 77), // other host
        reply([10, 0, 2, 2], 0x5601, 77), // other session's ident
        reply([10, 0, 2, 2], 0x5600, 76), // other sequence
    ] {
        n.port.rx.borrow_mut().push_back(f);
    }
    assert_eq!(n.op(5, &[NET_OP_PING_POLL]).status, NET_PENDING);
    n.port.rx.borrow_mut().push_back(reply([10, 0, 2, 2], 0x5600, 77));
    n.step();
    assert_eq!(n.op(5, &[NET_OP_PING_POLL]).status, NET_OK);
}

/// The guest answers pings.
#[test]
fn inbound_echo_request_is_answered() {
    let mut n = Net::up();
    n.ping_ok(5);
    n.port.tx.borrow_mut().clear();
    n.port.rx.borrow_mut().push_back(ipv4_frame([10, 0, 2, 2], IpProtocol::Icmp, |cs| {
        let r = Icmpv4Repr::EchoRequest { ident: 1, seq_no: 2, data: b"hi" };
        let mut b = vec![0; r.buffer_len()];
        r.emit(&mut Icmpv4Packet::new_unchecked(&mut b[..]), cs);
        b
    }));
    n.stack.poll(&mut n.port, n.now);
    let out = n.port.tx.borrow_mut().pop_front().expect("no reply");
    let ip = Ipv4Packet::new_checked(&out[14..]).unwrap();
    let icmp = Icmpv4Packet::new_checked(ip.payload()).unwrap();
    assert_eq!(icmp.msg_type(), Icmpv4Message::EchoReply);
}

fn http_roundtrip(lossy: usize) {
    let mut n = Net::up();
    n.lossy = lossy;
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    let req = b"GET /file HTTP/1.0\r\nHost: 10.0.2.2\r\n\r\n";
    n.send_all(5, sock, req);
    let body: Vec<u8> = (0..20_000u32).map(|i| (i * 7 + i / 251) as u8).collect();
    let (mut got_req, mut sent, mut got) = (vec![], 0, vec![]);
    let mut closed = false;
    for _ in 0..400_000 {
        let s = n.peer_socks.get_mut::<tcp::Socket>(n.http);
        if s.can_recv() {
            s.recv(|b| (b.len(), got_req.extend_from_slice(b))).unwrap();
        }
        if got_req.len() == req.len() && s.can_send() && sent < body.len() {
            sent += s.send_slice(&body[sent..]).unwrap();
        }
        if sent == body.len() && !closed {
            s.close();
            closed = true;
        }
        let r = n.op(5, &[NET_OP_RECV, sock, got.len() as u64]);
        match r.status {
            NET_OK => {
                got.extend_from_slice(&r.word.to_le_bytes()[..(r.aux & 0xFF) as usize])
            }
            NET_PENDING => {}
            NET_EOF => break,
            e => panic!("recv failed: {}", net_status_name(e)),
        }
    }
    assert_eq!(got_req, req);
    assert_eq!(got.len(), body.len());
    assert!(got == body);
    assert_eq!(n.op(5, &[NET_OP_CLOSE, sock]).status, NET_OK);
    assert_eq!(n.op(5, &[NET_OP_RECV, sock, 0]).status, NET_ERR_BAD_SOCKET);
    for _ in 0..20_000 {
        n.step();
    }
    assert_eq!(n.peer_socks.get::<tcp::Socket>(n.http).state(), tcp::State::Closed);
}

#[test]
fn tcp_transfer_is_exact_and_closes() {
    http_roundtrip(0);
}

/// Every 9th frame lost in both directions: retransmission must repair it.
#[test]
fn tcp_transfer_survives_loss() {
    http_roundtrip(9);
}

#[test]
fn tcp_connect_failures_are_typed() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let r = n.op(5, &[NET_OP_OPEN, NET_KIND_TCP, HOST, 81]);
    assert_eq!(n.wait(5, &[NET_OP_STATUS, r.word]).status, NET_ERR_REFUSED);
    let t0 = n.now;
    let r = n.op(5, &[NET_OP_OPEN, NET_KIND_TCP, 0x0A00_0263, 80]);
    assert_eq!(n.wait(5, &[NET_OP_STATUS, r.word]).status, NET_ERR_TIMEOUT);
    assert!(n.now - t0 < 30_000_000, "unbounded connect");
}

#[test]
fn peer_reset_is_not_an_orderly_end() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    n.peer_socks.get_mut::<tcp::Socket>(n.http).abort();
    assert_eq!(n.wait(5, &[NET_OP_RECV, sock, 0]).status, NET_ERR_RESET);
}

#[test]
fn recv_redelivers_and_send_is_idempotent() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    let d = pack_bytes::<4>(b"0123456789");
    let send = [NET_OP_SEND, sock, 0, 10, d[0], d[1], d[2], d[3]];
    assert_eq!(n.op(5, &send).word, 10);
    assert_eq!(n.op(5, &send).word, 10, "lost-reply resend must not duplicate");
    assert_eq!(
        n.op(5, &[NET_OP_SEND, sock, 25, 1, 0]).status,
        NET_ERR_BAD_REQUEST,
        "gap"
    );
    for _ in 0..50 {
        n.step();
    }
    let s = n.peer_socks.get_mut::<tcp::Socket>(n.http);
    let mut b = [0; 64];
    assert_eq!(s.recv_slice(&mut b).unwrap(), 10);
    assert_eq!(&b[..10], b"0123456789");
    s.send_slice(b"abcdefghij").unwrap();
    let a = n.wait(5, &[NET_OP_RECV, sock, 0]);
    assert_eq!((a.aux, a.word), (8, u64::from_le_bytes(*b"abcdefgh")));
    assert_eq!(n.op(5, &[NET_OP_RECV, sock, 0]), a, "redelivery");
    let c = n.wait(5, &[NET_OP_RECV, sock, 8]);
    assert_eq!((c.aux, c.word), (2, u64::from_le_bytes(*b"ij\0\0\0\0\0\0")));
    assert_eq!(n.op(5, &[NET_OP_RECV, sock, 0]).status, NET_ERR_BAD_REQUEST);
}

#[test]
fn udp_echo_and_foreign_sources_filtered() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.op(5, &[NET_OP_OPEN, NET_KIND_UDP, HOST, ECHO as u64]).word;
    let msg: Vec<u8> = (0..100u8).collect();
    for (i, c) in msg.chunks(32).enumerate() {
        let d = pack_bytes::<4>(c);
        let more = if (i + 1) * 32 < msg.len() { NET_SEND_MORE } else { 0 };
        let r = n.op(
            5,
            &[NET_OP_SEND, sock, i as u64 * 32, c.len() as u64 | more, d[0], d[1], d[2], d[3]],
        );
        assert_eq!(r.status, NET_OK);
    }
    for _ in 0..50 {
        n.step();
    }
    let u = n.peer_socks.get_mut::<udp::Socket>(n.udp);
    let (data, from) = u.recv().map(|(d, m)| (d.to_vec(), m.endpoint)).unwrap();
    assert_eq!(data, msg);
    // A datagram from another port of the same host must not be seen.
    n.port.rx.borrow_mut().push_back(ipv4_frame([10, 0, 2, 2], IpProtocol::Udp, |cs| {
        let r = UdpRepr { src_port: 9999, dst_port: from.port };
        let mut b = vec![0; 8 + 6];
        r.emit(
            &mut UdpPacket::new_unchecked(&mut b[..]),
            &IpAddress::v4(10, 0, 2, 2),
            &IpAddress::v4(10, 0, 2, 15),
            6,
            |p| p.copy_from_slice(b"forged"),
            cs,
        );
        b
    }));
    assert_eq!(n.op(5, &[NET_OP_RECV, sock, 0]).status, NET_PENDING);
    let u = n.peer_socks.get_mut::<udp::Socket>(n.udp);
    u.send_slice(b"hello world", from).unwrap();
    let a = n.wait(5, &[NET_OP_RECV, sock, 0]);
    let b = n.op(5, &[NET_OP_RECV, sock, 8]);
    assert_eq!((a.aux, a.word), (8, u64::from_le_bytes(*b"hello wo")));
    assert_eq!((b.aux, b.word), (3 | NET_AUX_LAST, u64::from_le_bytes(*b"rld\0\0\0\0\0")));
}

#[test]
fn a_client_cannot_touch_another_clients_socket() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    n.op(6, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    n.peer_socks.get_mut::<tcp::Socket>(n.http).send_slice(b"secret!!").unwrap();
    for _ in 0..20 {
        n.step();
    }
    let unknown = n.op(6, &[NET_OP_RECV, sock + 1, 0]);
    for w in [
        [NET_OP_RECV, sock, 0, 0],
        [NET_OP_SEND, sock, 0, 1],
        [NET_OP_STATUS, sock, 0, 0],
        [NET_OP_CLOSE, sock, 0, 0],
    ] {
        assert_eq!(n.op(6, &w), unknown, "foreign and unknown ids must look alike");
        assert_eq!(n.op(7, &w).status, NET_ERR_NO_SESSION);
    }
    // The owner still has its data.
    assert_eq!(n.op(5, &[NET_OP_RECV, sock, 0]).word, u64::from_le_bytes(*b"secret!!"));
}

/// tids can be reused: HELLO must not inherit the old session, and a stale
/// socket id must not name the slot's next occupant.
#[test]
fn hello_resets_and_generations_retire_ids() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let a = n.op(5, &[NET_OP_OPEN, NET_KIND_UDP, HOST, 7]).word;
    n.op(5, &[NET_OP_HELLO]);
    assert_eq!(n.op(5, &[NET_OP_STATUS, a]).status, NET_ERR_BAD_SOCKET);
    let b = n.op(5, &[NET_OP_OPEN, NET_KIND_UDP, HOST, 7]).word;
    assert_ne!(a, b);
    assert_eq!(a & 0xFF, b & 0xFF, "same slot, new generation");
    assert_eq!(n.op(5, &[NET_OP_STATUS, a]).status, NET_ERR_BAD_SOCKET);
    assert_eq!(n.op(5, &[NET_OP_STATUS, b]).status, NET_OK);
}

#[test]
fn tables_are_bounded_and_idle_sessions_expire() {
    let mut n = Net::up();
    for t in 1..=MAX_SESSIONS as u64 {
        assert_eq!(n.op(t, &[NET_OP_HELLO]).status, NET_OK);
    }
    assert_eq!(n.op(99, &[NET_OP_HELLO]).status, NET_ERR_NO_SLOT);
    for _ in 0..2 {
        assert_eq!(n.op(1, &[NET_OP_OPEN, NET_KIND_UDP, HOST, 7]).status, NET_OK);
    }
    assert_eq!(n.op(1, &[NET_OP_OPEN, NET_KIND_UDP, HOST, 7]).status, NET_ERR_NO_SLOT);
    // tid 0 is what a failed receive would report.
    assert_eq!(n.op(0, &[NET_OP_HELLO]).status, NET_ERR_BAD_REQUEST);
    n.now += 61_000_000;
    n.step();
    assert_eq!(n.op(99, &[NET_OP_HELLO]).status, NET_OK);
    assert_eq!(n.op(1, &[NET_OP_STATUS, 0]).status, NET_ERR_NO_SESSION);
}

#[test]
fn malformed_requests_are_refused() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let max = u64::MAX;
    for w in [
        [0, 0, 0, 0],
        [max, 0, 0, 0],
        [NET_OP_PING, 0, 1, 1],
        [NET_OP_PING, 0xFFFF_FFFF, 1, 1],
        [NET_OP_PING, 0x7F00_0001, 1, 1],
        [NET_OP_PING, max, 1, 1],
        [NET_OP_PING, HOST, 0x1_0000, 1],
        [NET_OP_PING, HOST, 1, 65],
        [NET_OP_RESOLVE, 0, 0, 0],
        [NET_OP_RESOLVE, 49, 0, 0],
        [NET_OP_RESOLVE, max, 0, 0],
        [NET_OP_RESOLVE, 3, 0x20_20_20, 0],
        [NET_OP_OPEN, 3, HOST, 80],
        [NET_OP_OPEN, 1, HOST, 0],
        [NET_OP_OPEN, 1, HOST, 0x1_0050],
        [NET_OP_OPEN, 1, 0xE000_0001, 80],
        [NET_OP_INFO, 99, 0, 0],
    ] {
        assert_eq!(n.op(5, &w).status, NET_ERR_BAD_REQUEST, "{w:x?}");
    }
    for id in [0, 7, 8, 255, max] {
        assert_eq!(n.op(5, &[NET_OP_STATUS, id]).status, NET_ERR_BAD_SOCKET);
    }
    let sock = n.op(5, &[NET_OP_OPEN, NET_KIND_UDP, HOST, 7]).word;
    for len in [0, 33, max, NET_SEND_MORE] {
        assert_eq!(n.op(5, &[NET_OP_SEND, sock, 0, len]).status, NET_ERR_BAD_REQUEST);
    }
    // Staging past the datagram bound is refused, not truncated.
    let mut off = 0;
    let refused = loop {
        let r = n.op(5, &[NET_OP_SEND, sock, off, 32 | NET_SEND_MORE]);
        if r.status != NET_OK {
            break r;
        }
        off = r.word;
    };
    assert_eq!((refused.status, off), (NET_ERR_BAD_REQUEST, NET_UDP_MAX as u64));
}

#[test]
fn nothing_leaves_before_an_address_is_configured() {
    let mut n = Net::bare();
    n.op(5, &[NET_OP_HELLO]);
    for w in [
        [NET_OP_PING, HOST, 1, 1],
        [NET_OP_OPEN, NET_KIND_TCP, HOST, 80],
        [NET_OP_RESOLVE, 1, b'a' as u64, 0],
    ] {
        assert_eq!(n.op(5, &w).status, NET_ERR_UNCONFIGURED);
    }
}

/// A minimal DHCP server on the raw wire.
#[test]
fn dhcp_lease_configures_the_interface() {
    let mut n = Net::bare();
    let mut configured = false;
    let server = Ipv4Address::new(10, 0, 2, 2);
    for _ in 0..30_000 {
        n.now += 1000;
        configured |= n.stack.poll(&mut n.port, n.now) == Some(Event::Configured);
        let frames: Vec<_> = n.port.tx.borrow_mut().drain(..).collect();
        for f in frames {
            let Some((msg, xid, mac)) = dhcp_request(&f) else { continue };
            let kind = match msg {
                DhcpMessageType::Discover => DhcpMessageType::Offer,
                DhcpMessageType::Request => DhcpMessageType::Ack,
                m => panic!("unexpected {m:?}"),
            };
            let mut dns = smoltcp::wire::DhcpRepr {
                message_type: kind,
                transaction_id: xid,
                secs: 0,
                client_hardware_address: mac,
                client_ip: Ipv4Address::UNSPECIFIED,
                your_ip: Ipv4Address::new(10, 0, 2, 15),
                server_ip: server,
                router: Some(server),
                subnet_mask: Some(Ipv4Address::new(255, 255, 255, 0)),
                relay_agent_ip: Ipv4Address::UNSPECIFIED,
                broadcast: false,
                requested_ip: None,
                client_identifier: None,
                server_identifier: Some(server),
                parameter_request_list: None,
                dns_servers: None,
                max_size: None,
                lease_duration: Some(3600),
                renew_duration: None,
                rebind_duration: None,
                additional_options: &[],
            };
            let mut servers = Default::default();
            let v: &mut heapless_vec::Vec4 = &mut servers;
            v.push(Ipv4Address::new(10, 0, 2, 3)).unwrap();
            dns.dns_servers = Some(servers);
            let mut payload = vec![0; dns.buffer_len()];
            dns.emit(&mut DhcpPacket::new_unchecked(&mut payload[..])).unwrap();
            n.port.rx.borrow_mut().push_back(ipv4_frame_to(
                [10, 0, 2, 2],
                [255, 255, 255, 255],
                IpProtocol::Udp,
                |cs| {
                    let r = UdpRepr { src_port: 67, dst_port: 68 };
                    let mut b = vec![0; 8 + payload.len()];
                    r.emit(
                        &mut UdpPacket::new_unchecked(&mut b[..]),
                        &IpAddress::v4(10, 0, 2, 2),
                        &IpAddress::v4(255, 255, 255, 255),
                        payload.len(),
                        |p| p.copy_from_slice(&payload),
                        cs,
                    );
                    b
                },
            ));
        }
        if configured {
            break;
        }
    }
    assert!(configured);
    let info = |n: &mut Net, f| n.stack.dispatch(1, &[NET_OP_INFO, f, 0, 0, 0, 0, 0, 0], n.now, DeviceStats::default()).word;
    assert_eq!(info(&mut n, NET_INFO_IP), 0x0A00_020F);
    assert_eq!(info(&mut n, NET_INFO_PREFIX), 24);
    assert_eq!(info(&mut n, NET_INFO_GATEWAY), HOST);
    assert_eq!(info(&mut n, NET_INFO_DNS), 0x0A00_0203);
    assert_eq!(info(&mut n, NET_INFO_MAC), 0x5254_0012_3456);
    assert_eq!(info(&mut n, NET_INFO_STATE), NET_STATE_CONFIGURED);
}

mod heapless_vec {
    pub type Vec4 = heapless::Vec<smoltcp::wire::Ipv4Address, 3>;
}

fn dhcp_request(f: &[u8]) -> Option<(DhcpMessageType, u32, EthernetAddress)> {
    let eth = EthernetFrame::new_checked(f).ok()?;
    if eth.ethertype() != EthernetProtocol::Ipv4 {
        return None;
    }
    let ip = Ipv4Packet::new_checked(eth.payload()).ok()?;
    let udp = UdpPacket::new_checked(ip.payload()).ok()?;
    if udp.dst_port() != 67 {
        return None;
    }
    let p = DhcpPacket::new_checked(udp.payload()).ok()?;
    let r = DhcpRepr::parse(&p).ok()?;
    Some((r.message_type, r.transaction_id, r.client_hardware_address))
}

fn dns_answer(query: &[u8], rcode: u8, answers: u16, rdata: &[u8]) -> Vec<u8> {
    let mut a = query.to_vec();
    a[2] = 0x81;
    a[3] = 0x80 | rcode;
    a[6..8].copy_from_slice(&answers.to_be_bytes());
    a.extend_from_slice(rdata);
    a
}

/// Resolve `name` while a fake server at 10.0.2.3 answers with `reply`.
fn resolve_with(name: &[u8], reply: impl Fn(&[u8]) -> Vec<u8>) -> NetReply {
    let mut n = Net::up();
    n.peer.update_ip_addrs(|a| {
        a.clear();
        a.push(IpCidr::new(IpAddress::v4(10, 0, 2, 3), 24)).unwrap();
    });
    let mut u = udp_socket();
    u.bind(53).unwrap();
    let h = n.peer_socks.add(u);
    n.op(5, &[NET_OP_HELLO]);
    let w = pack_bytes::<6>(name);
    let r = n.op(
        5,
        &[NET_OP_RESOLVE, name.len() as u64, w[0], w[1], w[2], w[3], w[4], w[5]],
    );
    assert_eq!(r.status, NET_OK);
    for _ in 0..60_000 {
        let s = n.peer_socks.get_mut::<udp::Socket>(h);
        if let Ok((q, m)) = s.recv().map(|(q, m)| (q.to_vec(), m)) {
            let _ = s.send_slice(&reply(&q), m.endpoint);
        }
        let r = n.op(5, &[NET_OP_RESOLVE_POLL]);
        if r.status != NET_PENDING {
            return r;
        }
    }
    panic!("resolver never gave up");
}

const A_RR: &[u8] = &[0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34];

#[test]
fn dns_resolves_and_reports_failures() {
    let ok = resolve_with(b"example.com", |q| dns_answer(q, 0, 1, A_RR));
    assert_eq!((ok.status, ok.word), (NET_OK, 0x5DB8_D822));
    let nx = resolve_with(b"nope.example", |q| dns_answer(q, 3, 0, &[]));
    assert_eq!(nx.status, NET_ERR_NOT_FOUND);
}

#[test]
fn dns_wrong_id_and_garbage_answers_never_resolve() {
    // A spoofed transaction id.
    let r = resolve_with(b"example.com", |q| {
        let mut a = dns_answer(q, 0, 1, A_RR);
        a[0] ^= 0xFF;
        a
    });
    assert_eq!(r.status, NET_ERR_NOT_FOUND);
    // Answer count without answers; rdata length past the end; a
    // compression pointer to itself.
    for rdata in [
        &[][..],
        &[0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0xFF, 0xFF, 1][..],
        &[0xC0, 29, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 1, 2, 3, 4][..],
    ] {
        let r = resolve_with(b"example.com", |q| dns_answer(q, 0, 0xFFFF, rdata));
        assert_ne!(r.status, NET_OK, "{rdata:x?}");
    }
}

// ── hostile frames ────────────────────────────────────────────────────

fn ipv4_frame(
    src: [u8; 4],
    proto: IpProtocol,
    body: impl FnOnce(&smoltcp::phy::ChecksumCapabilities) -> Vec<u8>,
) -> Vec<u8> {
    ipv4_frame_to(src, [10, 0, 2, 15], proto, body)
}

fn ipv4_frame_to(
    src: [u8; 4],
    dst: [u8; 4],
    proto: IpProtocol,
    body: impl FnOnce(&smoltcp::phy::ChecksumCapabilities) -> Vec<u8>,
) -> Vec<u8> {
    let cs = smoltcp::phy::ChecksumCapabilities::default();
    let body = body(&cs);
    let mut f = vec![0; 14 + 20 + body.len()];
    let dst_mac = if dst == [255; 4] { [255; 6] } else { MAC };
    EthernetRepr {
        src_addr: EthernetAddress([2, 0, 0, 0, 0, 1]),
        dst_addr: EthernetAddress(dst_mac),
        ethertype: EthernetProtocol::Ipv4,
    }
    .emit(&mut EthernetFrame::new_unchecked(&mut f[..]));
    Ipv4Repr {
        src_addr: Ipv4Address::from(src),
        dst_addr: Ipv4Address::from(dst),
        next_header: proto,
        payload_len: body.len(),
        hop_limit: 64,
    }
    .emit(&mut Ipv4Packet::new_unchecked(&mut f[14..]), &cs);
    f[34..].copy_from_slice(&body);
    f
}

/// xorshift: the corpus is reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Recompute the IPv4 header and L4 checksums, so mutations reach the
/// parsers behind the checksum instead of dying at it.
fn fix_checksums(f: &mut [u8]) {
    if f.len() < 34 || f[12..14] != [8, 0] {
        return;
    }
    let ihl = ((f[14] & 15) as usize * 4).max(20);
    if f.len() < 14 + ihl {
        return;
    }
    let sum = |b: &[u8], init: u32| {
        let mut s = init;
        for c in b.chunks(2) {
            s += u32::from(c[0]) << 8 | u32::from(*c.get(1).unwrap_or(&0));
        }
        while s >> 16 != 0 {
            s = (s & 0xFFFF) + (s >> 16);
        }
        s
    };
    f[24..26].fill(0);
    let c = !(sum(&f[14..14 + ihl], 0) as u16);
    f[24..26].copy_from_slice(&c.to_be_bytes());
    let total = u16::from_be_bytes([f[16], f[17]]) as usize;
    if total < ihl || f.len() < 14 + total {
        return;
    }
    let (proto, l4_len) = (f[23], total - ihl);
    let pseudo = sum(&f[26..34], u32::from(proto) + l4_len as u32);
    let l4 = &mut f[14 + ihl..14 + total];
    let (at, init) = match proto {
        1 => (2, 0),
        6 => (16, pseudo),
        17 => (6, pseudo),
        _ => return,
    };
    if l4.len() < at + 2 {
        return;
    }
    l4[at..at + 2].fill(0);
    let c = !(sum(l4, init) as u16);
    l4[at..at + 2].copy_from_slice(&c.to_be_bytes());
}

/// Truncated, oversize, bit-flipped, wrong-length and repeated-option
/// variants of real traffic, with and without repaired checksums, injected
/// into a stack with live sockets. It must not panic, and must still work.
#[test]
fn mutated_traffic_never_breaks_the_stack() {
    // Record genuine frames of every protocol the stack speaks.
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    n.send_all(5, sock, b"GET / HTTP/1.0\r\n\r\n");
    n.op(5, &[NET_OP_OPEN, NET_KIND_UDP, HOST, ECHO as u64]);
    n.op(5, &[NET_OP_PING, HOST, 1, 32]);
    let name = pack_bytes::<6>(b"example.com");
    n.op(5, &[NET_OP_RESOLVE, 11, name[0], name[1]]);
    let mut corpus = vec![
        // ARP reply claiming to be the gateway.
        {
            let r = ArpRepr::EthernetIpv4 {
                operation: ArpOperation::Reply,
                source_hardware_addr: EthernetAddress([2, 0, 0, 0, 0, 1]),
                source_protocol_addr: Ipv4Address::new(10, 0, 2, 2),
                target_hardware_addr: EthernetAddress(MAC),
                target_protocol_addr: Ipv4Address::new(10, 0, 2, 15),
            };
            let mut f = vec![0; 14 + r.buffer_len()];
            EthernetRepr {
                src_addr: EthernetAddress([2, 0, 0, 0, 0, 1]),
                dst_addr: EthernetAddress(MAC),
                ethertype: EthernetProtocol::Arp,
            }
            .emit(&mut EthernetFrame::new_unchecked(&mut f[..]));
            r.emit(&mut ArpPacket::new_unchecked(&mut f[14..]));
            f
        },
        // DNS-shaped and DHCP-shaped datagrams.
        ipv4_frame([10, 0, 2, 3], IpProtocol::Udp, |_| {
            let mut b = vec![0, 53, 0xC0, 1, 0, 45, 0, 0];
            b.extend_from_slice(&[0; 37]);
            b
        }),
        ipv4_frame([10, 0, 2, 2], IpProtocol::Udp, |_| {
            let mut b = vec![0, 67, 0, 68, 1, 44, 0, 0, 2, 1, 6, 0];
            b.resize(300, 0);
            b[244..248].copy_from_slice(&[99, 130, 83, 99]);
            b[248..251].copy_from_slice(&[53, 1, 2]);
            b
        }),
        // TCP with stacked options: MSS twice, overlapping SACK, bad length.
        ipv4_frame([10, 0, 2, 2], IpProtocol::Tcp, |_| {
            let mut b = vec![0x1F, 0x40, 0xC0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0xF0, 0x12, 16, 0, 0, 0, 0, 0];
            b.extend_from_slice(&[2, 4, 5, 180, 2, 4, 0, 0, 3, 3, 255, 5, 18]);
            b.extend_from_slice(&[0; 16]);
            b.extend_from_slice(&[8, 200, 1, 1, 0, 2, 40, 1, 1, 0, 0]);
            b
        }),
    ];
    for _ in 0..400 {
        n.now += 1000;
        n.stack.poll(&mut n.port, n.now);
        let instant = Instant::from_micros(n.now as i64);
        n.peer.poll(instant, &mut n.peer_port, &mut n.peer_socks);
        let s = n.peer_socks.get_mut::<tcp::Socket>(n.http);
        let _ = s.send_slice(&[b'x'; 40]);
        corpus.extend(n.port.rx.borrow().iter().cloned());
    }
    assert!(corpus.len() > 10, "corpus too small: {}", corpus.len());

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for round in 0..150_000 {
        let mut f = corpus[rng.below(corpus.len())].clone();
        for _ in 0..rng.below(4) {
            match rng.below(6) {
                0 => f.truncate(rng.below(f.len() + 1)),
                1 => {
                    let n = f.len() + rng.below(NETD_FRAME_MAX + 600 - f.len());
                    f.resize(n, rng.next() as u8);
                }
                2 if !f.is_empty() => {
                    let i = rng.below(f.len());
                    f[i] ^= 1 << rng.below(8);
                }
                3 if f.len() > 14 => {
                    // Headers are where the lengths live.
                    let i = 14 + rng.below((f.len() - 14).min(60));
                    f[i] = [0, 1, 0x7F, 0x80, 0xFF, 0x4F, 0x40][rng.below(7)];
                }
                4 if f.len() > 60 => {
                    // Duplicate a run onto its neighbour (overlapping options).
                    let (a, l) = (34 + rng.below(20), 1 + rng.below(6));
                    f.copy_within(a..(a + l), a + rng.below(6));
                }
                _ => {}
            }
        }
        if rng.below(3) > 0 {
            fix_checksums(&mut f);
        }
        n.port.rx.borrow_mut().push_back(f);
        n.now += 50;
        n.stack.poll(&mut n.port, n.now);
        n.port.tx.borrow_mut().clear();
        if round % 512 == 0 {
            // Keep live sockets in play whatever the garbage did to them.
            n.stack.dispatch(5, &[NET_OP_HELLO, 0, 0, 0, 0, 0, 0, 0], n.now, DeviceStats::default());
            for w in [
                [NET_OP_OPEN, NET_KIND_TCP, HOST, HTTP as u64, 0, 0, 0, 0],
                [NET_OP_OPEN, NET_KIND_UDP, HOST, ECHO as u64, 0, 0, 0, 0],
                [NET_OP_RESOLVE, 11, name[0], name[1], 0, 0, 0, 0],
            ] {
                n.stack.dispatch(5, &w, n.now, DeviceStats::default());
            }
        }
    }
    // Poisoned neighbour entries age out within a minute.
    n.now += 120_000_000;
    n.stack.poll(&mut n.port, n.now);
    n.port.tx.borrow_mut().clear();
    // A mutated DHCP offer may legitimately not have been accepted; the
    // address is still ours to assert.
    n.ping_ok(6);
}

/// Bad checksums must be dropped, not merely survived.
#[test]
fn bad_checksums_are_dropped() {
    let mut n = Net::up();
    n.ping_ok(5);
    let good = ipv4_frame([10, 0, 2, 2], IpProtocol::Icmp, |cs| {
        let r = Icmpv4Repr::EchoRequest { ident: 1, seq_no: 2, data: b"payload" };
        let mut b = vec![0; r.buffer_len()];
        r.emit(&mut Icmpv4Packet::new_unchecked(&mut b[..]), cs);
        b
    });
    let mut answered = |f: Vec<u8>| {
        n.port.tx.borrow_mut().clear();
        n.port.rx.borrow_mut().push_back(f);
        n.stack.poll(&mut n.port, n.now);
        !n.port.tx.borrow().is_empty()
    };
    assert!(answered(good.clone()));
    let mut ip = good.clone();
    ip[24] ^= 1;
    assert!(!answered(ip), "IPv4 header checksum");
    let mut icmp = good.clone();
    *icmp.last_mut().unwrap() ^= 1;
    assert!(!answered(icmp), "ICMP checksum");
    let mut long = good.clone();
    long[16..18].copy_from_slice(&1400u16.to_be_bytes());
    fix_checksums(&mut long);
    assert!(!answered(long), "total length past the frame");
    assert!(answered(good));
}

#[test]
fn retransmission_is_bounded() {
    let mut n = Net::up();
    n.op(5, &[NET_OP_HELLO]);
    let sock = n.connect(5);
    n.op(5, &[NET_OP_SEND, sock, 0, 4, 0x41414141]);
    // The peer vanishes: a bounded number of retries, then a typed error.
    let mut frames = 0;
    let mut end = None;
    for _ in 0..40_000 {
        n.now += 1000;
        n.stack.poll(&mut n.port, n.now);
        frames += n.port.tx.borrow_mut().drain(..).count();
        let w = [NET_OP_RECV, sock, 0, 0, 0, 0, 0, 0];
        let r = n.stack.dispatch(5, &w, n.now, DeviceStats::default());
        if r.status != NET_PENDING {
            end = Some(r.status);
            break;
        }
    }
    assert_eq!(end, Some(NET_ERR_RESET));
    assert!((2..40).contains(&frames), "{frames} frames");
    let _ = Duration::ZERO;
}
