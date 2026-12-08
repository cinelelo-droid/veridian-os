//! Lane 5 (linux-bridge): host pins for the VB1-over-vsock K-phase
//! adapter — `vmm_smoke/src/vb1_vsock.rs` (`VbVsockEndpoint`, the
//! `VsockEndpoint` binding of the VB1 accepter session) mounted
//! verbatim and driven through the real virtio-vsock device model
//! (`crate::vmm_virtio::vsock`) exactly as a guest driver would,
//! with the VB1 connector double (`crate::vmm_vb1::connector`, the
//! in-guest `vbridge` role) on the far side of the wire.
//!
//! What is pinned:
//!
//! - **verdicts** — `REQUEST` at the contract port (1024) from the
//!   guest CID accepts (RESPONSE + live conn); the wrong port
//!   refuses (RST); a second guest connection while a VB1 session
//!   is live refuses (RST, device stays clean — never queued);
//! - **the full conversation over stream packets** — HELLO →
//!   HELLO_ACK (epoch 1), EXPORT → EXPORT_ACK, endpoint ATTACH →
//!   ATTACH_ACK, endpoint FUNC_REQ → connector FUNC_RESP surfaced
//!   to the ep consumer as `Event::FuncResp`, BYE → BYE_ACK →
//!   session Closed + our `SHUTDOWN_BOTH`, epoch absorbed;
//! - **epoch threading across reconnects** — after the guest shuts
//!   its direction and the device frees the slot, a fresh REQUEST
//!   is accepted and the next HELLO_ACK carries epoch 2;
//! - **hostile guest bytes** — bad-magic stream bytes draw the
//!   typed `VB_ERR_MALFORMED` ERR frame on the wire, close the
//!   session, and shut the connection (never a panic, never a
//!   silent drop);
//! - **peer reset mid-session** — an in-flight PING abandoned by
//!   RST surfaces locally as `VB_ERR_FAULT` (§3.6), the epoch is
//!   absorbed, and the next connect is accepted.
//!
//! Evidence class H (host pins over the real device + session
//! models). No guest runs here: the K leg (a real Linux `vbridge`
//! daemon in the guest, Lane 4's boot) is the remaining wiring —
//! `linux_leg` instantiating the vsock device in its PCI topology
//! and calling `flush` from its doorbell loop.

// The adapter file addresses its two sibling trees as
// `super::vb1` / `super::virtio` (in `vmm_smoke` those are the
// crate-root modules). Re-export the host mounts under those names
// so the file mounts verbatim here too.
pub use crate::vmm_vb1 as vb1;
pub use crate::vmm_virtio as virtio;

#[path = "../../../../vmm_smoke/src/vb1_vsock.rs"]
pub mod vb1_vsock;

#[cfg(test)]
mod tests {
    use crate::r_lane5_vbvsock::vb1_vsock::VbVsockEndpoint;
    use crate::r31_2::host as h;
    use crate::vmm_vb1::codec::{Decode, Emit, Event, try_decode};
    use crate::vmm_vb1::connector::Connector;
    use crate::vmm_vb1::contract as vb;
    use crate::vmm_vb1::pipe::Q;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::vsock::{
        self as vs, ConnState, VsockDevice, VsockEndpoint, VsockError, VsockHdr, VsockOutcome,
    };

    const WIRE: usize = 8192;
    const TEST_QSIZE: u16 = 16;
    /// In-RAM GPAs (inside the 2 MiB `r31_2::host` image, clear of
    /// the queue geoms at 0x1_0000/0x2_0000/0x3_0000 and the MSI-X
    /// BAR at 0x6_0000): TX staging + RX buffers.
    const BUF_TX: u64 = 0x8_0000;
    const BUF_BASE: u64 = 0x8_1000;
    const BUF_STRIDE: u64 = 0x3000;
    const LOCAL_PORT: u32 = vb::VB_VSOCK_PORT;
    const PEER_PORT: u32 = 40_000;

    #[derive(Default)]
    struct Posts {
        rx: u16,
        tx: u16,
    }

    fn dev() -> VsockDevice<'static> {
        VsockDevice::new(vs::DEFAULT_HOST_CID, h::RAM_LEN as u64)
    }

    fn armed(ep: &mut VbVsockEndpoint) -> (VsockDevice<'static>, GuestMem<'static>, Posts) {
        let mut d = dev();
        let mut m = h::ram();
        h::program_bars(d.pci_mut());
        h::negotiate_mask(
            d.pci_mut(),
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        for q in [vs::Q_RX, vs::Q_TX] {
            let g = if q == vs::Q_RX { h::G0 } else { h::G1 };
            h::enable_queue(d.pci_mut(), q, TEST_QSIZE, g).unwrap();
        }
        let mut posts = Posts::default();
        // Park a run of RX buffers up front (distinct GPAs per post).
        for i in 0..12 {
            post_rx(&mut d, &mut m, ep, &mut posts, i).unwrap();
        }
        (d, m, posts)
    }

    fn mkhdr(op: u16, src_port: u32, dst_port: u32) -> VsockHdr {
        VsockHdr {
            src_cid: vs::VSOCK_GUEST_CID,
            dst_cid: vs::DEFAULT_HOST_CID,
            src_port,
            dst_port,
            len: 0,
            ty: vs::VIRTIO_VSOCK_TYPE_STREAM,
            op,
            flags: 0,
            buf_alloc: vs::VSOCK_RX_CAP as u32,
            fwd_cnt: 0,
        }
    }

    fn tx_pkt<E: VsockEndpoint>(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut E,
        posts: &mut Posts,
        hdr: &VsockHdr,
        payload: &[u8],
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc: [Option<ValidatedDesc>; TEST_QSIZE as usize] =
            [const { None }; TEST_QSIZE as usize];
        m.copy_in(BUF_TX, &hdr.encode()).unwrap();
        if !payload.is_empty() {
            m.copy_in(BUF_TX + vs::VSOCK_HDR_LEN, payload).unwrap();
        }
        let n = posts.tx % TEST_QSIZE;
        h::put_gdesc(
            m,
            h::G1,
            n,
            BUF_TX,
            (vs::VSOCK_HDR_LEN + payload.len() as u64) as u32,
            0,
            0,
        );
        h::post_avail(m, h::G1, n, n, posts.tx + 1);
        posts.tx += 1;
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_TX);
        d.service_doorbell(m, gpa, ep, &mut sc)
    }

    fn post_rx<E: VsockEndpoint>(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut E,
        posts: &mut Posts,
        i: u16,
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc: [Option<ValidatedDesc>; TEST_QSIZE as usize] =
            [const { None }; TEST_QSIZE as usize];
        let n = posts.rx % TEST_QSIZE;
        h::put_gdesc(
            m,
            h::G0,
            n,
            BUF_BASE + u64::from(i) * BUF_STRIDE,
            BUF_STRIDE as u32,
            vq::VIRTQ_DESC_F_WRITE,
            0,
        );
        h::post_avail(m, h::G0, n, n, posts.rx + 1);
        posts.rx += 1;
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_RX);
        d.service_doorbell(m, gpa, ep, &mut sc)
    }

    fn emitted(m: &GuestMem, seq: u16) -> (VsockHdr, Vec<u8>) {
        let gpa = BUF_BASE + u64::from(seq) * BUF_STRIDE;
        let mut hb = [0u8; vs::VSOCK_HDR_LEN as usize];
        m.copy_out(gpa, &mut hb).unwrap();
        let hdr = VsockHdr::decode(&hb);
        let mut p = vec![0u8; hdr.len as usize];
        if hdr.len > 0 {
            m.copy_out(gpa + vs::VSOCK_HDR_LEN, &mut p).unwrap();
        }
        (hdr, p)
    }

    /// Read emitted packets until one carries `want_op`; control
    /// packets in between (CREDIT_UPDATE) are stepped over.
    fn collect(m: &GuestMem, seq: &mut u16, want_op: u16) -> Vec<u8> {
        for _ in 0..40 {
            let (hdr, p) = emitted(m, *seq);
            *seq += 1;
            if hdr.op == want_op {
                return p;
            }
        }
        panic!("no emitted packet with op {want_op} in 40");
    }

    fn enc(e: &Emit) -> Vec<u8> {
        let mut b = vec![0u8; vb::VB_HDR_LEN as usize + 512];
        let n = e.encode(&mut b);
        b.truncate(n);
        b
    }

    /// Feed wire bytes to the connector double; return its emitted
    /// bytes (the guest→host stream the test then packetizes).
    fn guest_feed(c: &mut Connector, bytes: &[u8]) -> Vec<u8> {
        let mut rx: Q<WIRE> = Q::new();
        let mut tx: Q<WIRE> = Q::new();
        assert!(rx.push(bytes).is_ok(), "guest stimulus fits the wire queue");
        c.feed_wire(&mut rx, &mut tx);
        tx.as_slice().to_vec()
    }

    /// Park the next RX buffer — every emitting stage (guest RW,
    /// connect, endpoint flush) can produce a data packet plus a
    /// CREDIT_UPDATE, so buffer supply must stay ahead of demand.
    fn park_next<E: VsockEndpoint>(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut E,
        posts: &mut Posts,
    ) {
        let i = posts.rx;
        post_rx(d, m, ep, posts, i).unwrap();
    }

    fn guest_rw(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut VbVsockEndpoint,
        posts: &mut Posts,
        peer_port: u32,
        payload: &[u8],
    ) {
        park_next(d, m, ep, posts);
        let mut hdr = mkhdr(vs::VIRTIO_VSOCK_OP_RW, peer_port, LOCAL_PORT);
        hdr.len = payload.len() as u32;
        tx_pkt(d, m, ep, posts, &hdr, payload).unwrap();
    }

    fn connect(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut VbVsockEndpoint,
        posts: &mut Posts,
        local_port: u32,
        peer_port: u32,
    ) {
        park_next(d, m, ep, posts);
        let mut hdr = mkhdr(vs::VIRTIO_VSOCK_OP_REQUEST, peer_port, local_port);
        hdr.buf_alloc = vs::VSOCK_RX_CAP as u32;
        tx_pkt(d, m, ep, posts, &hdr, &[]).unwrap();
    }

    /// Flush the endpoint's staged bytes into the device and carry
    /// them onto the wire (the leg-loop posture).
    fn flush_ep(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut VbVsockEndpoint,
        posts: &mut Posts,
        peer_port: u32,
    ) -> usize {
        park_next(d, m, ep, posts);
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, peer_port, LOCAL_PORT)
            .expect("live conn");
        let n = ep.flush(d.conn_mut(slot).unwrap());
        d.pump(m).unwrap();
        n
    }

    fn parse_one(bytes: &[u8]) -> (vb::VbHeader, Vec<u8>) {
        match try_decode(bytes) {
            Decode::Frame { consumed, hdr } => (hdr, bytes[vb::VB_HDR_LEN..consumed].to_vec()),
            other => panic!("expected one whole VB frame, got {other:?}"),
        }
    }

    fn drain_ep(ep: &mut VbVsockEndpoint) -> Vec<Event> {
        let mut v = Vec::new();
        while let Some(e) = ep.poll_event() {
            v.push(e);
        }
        v
    }

    // ═══ verdicts ═══════════════════════════════════════════════════

    #[test]
    fn verdicts_accept_refuse_and_busy() {
        let mut ep = VbVsockEndpoint::new();
        let (mut d, mut m, mut posts) = armed(&mut ep);
        let mut seq = 0u16;

        // Wrong local port: refused on the wire (RST), no conn.
        connect(&mut d, &mut m, &mut ep, &mut posts, 1025, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RST);
        assert!(d.find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, 1025).is_none());
        assert!(!ep.alive());
        assert!(!d.pci().needs_reset());

        // Contract port from the guest CID: accepted (RESPONSE).
        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, LOCAL_PORT)
            .expect("accepted conn is live");
        assert_eq!(d.conn(slot).unwrap().state(), ConnState::Established);
        assert!(ep.alive(), "accept mints the VB1 session");
        assert_eq!(ep.epoch(), 0, "epoch advances only at HELLO");

        // A second guest connection while the session is live:
        // refused (RST), device clean, first session untouched.
        connect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            LOCAL_PORT,
            PEER_PORT + 1,
        );
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RST);
        assert!(
            d.find_conn(vs::VSOCK_GUEST_CID, PEER_PORT + 1, LOCAL_PORT)
                .is_none()
        );
        assert!(ep.alive());
        assert!(!d.pci().needs_reset());
    }

    // ═══ the full conversation over vsock packets ══════════════════

    #[test]
    fn full_vb1_conversation_over_vsock_packets() {
        let mut ep = VbVsockEndpoint::new();
        let (mut d, mut m, mut posts) = armed(&mut ep);
        let mut seq = 0u16;
        let mut guest = Connector::new();

        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);

        // HELLO (guest -> host as RW payload).
        let hello = enc(&guest.connect(1, 1, 0).unwrap());
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &hello);
        let ack_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, pay) = parse_one(&ack_bytes);
        assert_eq!((hdr.class, hdr.op), (vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK));
        assert_eq!(u16::from_le_bytes(pay[0..2].try_into().unwrap()), 1);
        assert_eq!(
            u16::from_le_bytes(pay[2..4].try_into().unwrap()),
            0,
            "reserved"
        );
        assert_eq!(
            u32::from_le_bytes(pay[8..12].try_into().unwrap()),
            1,
            "epoch 1"
        );
        let _ = guest_feed(&mut guest, &ack_bytes);
        assert_eq!(
            ep.session().map(|s| s.epoch()),
            Some(1),
            "live session carries epoch 1"
        );
        assert_eq!(ep.epoch(), 0, "accepter absorbs only at teardown");
        assert!(drain_ep(&mut ep).contains(&Event::HelloDone { epoch: 1 }));

        // EXPORT a block function from the guest daemon.
        let exp = enc(&guest
            .send_export(vb::VB_FUNC_CLASS_BLK, b"appdisk")
            .unwrap());
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &exp);
        let ack_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, pay) = parse_one(&ack_bytes);
        assert_eq!(
            (hdr.class, hdr.op),
            (vb::VB_CLASS_CTL, vb::VB_OP_EXPORT_ACK)
        );
        let export_id = u32::from_le_bytes(pay[0..4].try_into().unwrap());
        assert_eq!(export_id, 1);
        let _ = guest_feed(&mut guest, &ack_bytes);

        // Endpoint ATTACH (host-initiated), flushed leg-loop style:
        // the ATTACH frame lands in a guest RX buffer, the guest
        // connector answers ATTACH_ACK, and that answer rides back
        // as guest TX payload into the session.
        ep.send_attach(export_id).unwrap();
        assert!(ep.pending_bytes() > 0, "ATTACH staged, not yet sent");
        flush_ep(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT);
        assert_eq!(ep.pending_bytes(), 0, "flush staged the whole frame");
        let att_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, pay) = parse_one(&att_bytes);
        assert_eq!((hdr.class, hdr.op), (vb::VB_CLASS_CTL, vb::VB_OP_ATTACH));
        assert_eq!(u32::from_le_bytes(pay[0..4].try_into().unwrap()), export_id);
        let ack_bytes = guest_feed(&mut guest, &att_bytes);
        let (hdr, pay) = parse_one(&ack_bytes);
        assert_eq!(
            (hdr.class, hdr.op),
            (vb::VB_CLASS_CTL, vb::VB_OP_ATTACH_ACK)
        );
        let fh = u32::from_le_bytes(pay[0..4].try_into().unwrap());
        assert_eq!(fh, 1);
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &ack_bytes);
        assert!(
            drain_ep(&mut ep).contains(&Event::Attached { fh, export_id }),
            "ATTACH completion surfaces locally"
        );

        // FUNC_REQ: one real invocation of the guest function.
        ep.send_func_req(fh, 7, b"run-app-args").unwrap();
        flush_ep(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT);
        let req_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, pay) = parse_one(&req_bytes);
        assert_eq!((hdr.class, hdr.op), (vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ));
        assert_eq!(u32::from_le_bytes(pay[0..4].try_into().unwrap()), fh);
        assert_eq!(u32::from_le_bytes(pay[4..8].try_into().unwrap()), 7);
        assert_eq!(&pay[8..], b"run-app-args");

        // The guest function answers (connector double: status 0,
        // args echoed) and the accepter surfaces the completion.
        let resp_bytes = guest_feed(&mut guest, &req_bytes);
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &resp_bytes);
        let events = drain_ep(&mut ep);
        assert!(
            events.contains(&Event::FuncResp {
                fh,
                status: 0,
                body_len: 12,
            }),
            "FUNC_RESP completion surfaces with status + body: {events:?}"
        );

        // BYE handshake closes session and vsock connection.
        ep.send_bye(vb::VB_BYE_SHUTDOWN).unwrap();
        flush_ep(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT);
        let bye_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, _) = parse_one(&bye_bytes);
        assert_eq!((hdr.class, hdr.op), (vb::VB_CLASS_CTL, vb::VB_OP_BYE));
        let ack_bytes = guest_feed(&mut guest, &bye_bytes);
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &ack_bytes);
        assert!(!ep.alive(), "BYE_ACK closes the VB1 session");
        assert!(drain_ep(&mut ep).contains(&Event::Closed));
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, LOCAL_PORT)
            .expect("conn closing, not yet freed");
        assert_eq!(
            d.conn(slot).unwrap().our_shut(),
            vs::VIRTIO_VSOCK_SHUTDOWN_BOTH as u8,
            "adapter SHUTDOWN_BOTHs after BYE completes"
        );
        assert_eq!(ep.epoch(), 1, "epoch absorbed at teardown");

        // Guest shuts its direction too: the device frees the slot.
        let mut shut = mkhdr(vs::VIRTIO_VSOCK_OP_SHUTDOWN, PEER_PORT, LOCAL_PORT);
        shut.flags = vs::VIRTIO_VSOCK_SHUTDOWN_BOTH;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &shut, &[]).unwrap();
        assert!(
            d.find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, LOCAL_PORT)
                .is_none(),
            "both-direction shutdown frees the conn"
        );

        // Reconnect: accepted again, next HELLO_ACK carries epoch 2.
        // (Park the next run of RX buffers first — the first run is
        // spent on the conversation above plus its CREDIT_UPDATEs.)
        for i in 12..20 {
            post_rx(&mut d, &mut m, &mut ep, &mut posts, i).unwrap();
        }
        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);
        let mut guest2 = Connector::new();
        let hello2 = enc(&guest2.connect(1, 1, 0).unwrap());
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &hello2);
        let ack_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (_, pay) = parse_one(&ack_bytes);
        assert_eq!(
            u32::from_le_bytes(pay[8..12].try_into().unwrap()),
            2,
            "epoch threads across reconnects"
        );
        assert!(!d.pci().needs_reset());
    }

    // ═══ hostile guest bytes ═══════════════════════════════════════

    #[test]
    fn garbage_bytes_draw_typed_err_and_close() {
        let mut ep = VbVsockEndpoint::new();
        let (mut d, mut m, mut posts) = armed(&mut ep);
        let mut seq = 0u16;

        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);

        // Bad magic: the framing-fatal path (ERR MALFORMED on the
        // wire, then the stream dies — contract §2/§6).
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &[0u8; 16]);
        let err_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let (hdr, pay) = parse_one(&err_bytes);
        assert_eq!((hdr.class, hdr.op), (vb::VB_CLASS_CTL, vb::VB_OP_ERR));
        assert_eq!(
            u32::from_le_bytes(pay[0..4].try_into().unwrap()),
            vb::VB_ERR_MALFORMED
        );
        assert!(!ep.alive(), "framing fatal closes the session");
        assert!(drain_ep(&mut ep).contains(&Event::Closed));
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, LOCAL_PORT)
            .expect("closing conn");
        assert_ne!(d.conn(slot).unwrap().our_shut(), 0);
        assert!(
            !d.pci().needs_reset(),
            "adapter close is not a device fault"
        );
    }

    // ═══ peer reset mid-session ════════════════════════════════════

    #[test]
    fn peer_reset_abandons_inflight_as_fault() {
        let mut ep = VbVsockEndpoint::new();
        let (mut d, mut m, mut posts) = armed(&mut ep);
        let mut seq = 0u16;
        let mut guest = Connector::new();

        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);
        let hello = enc(&guest.connect(1, 1, 0).unwrap());
        guest_rw(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT, &hello);
        let ack_bytes = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);
        let _ = guest_feed(&mut guest, &ack_bytes);
        let _ = drain_ep(&mut ep);

        // One PING in flight when the guest resets the vsock conn.
        ep.send_ping(0xAB).unwrap();
        flush_ep(&mut d, &mut m, &mut ep, &mut posts, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RW);

        let rst = mkhdr(vs::VIRTIO_VSOCK_OP_RST, PEER_PORT, LOCAL_PORT);
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rst, &[]).unwrap();

        assert!(!ep.alive(), "reset closes the session");
        let events = drain_ep(&mut ep);
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::Err { code, orig_op: vb::VB_OP_PING, .. } if *code == vb::VB_ERR_FAULT
            )),
            "abandoned PING surfaces VB_ERR_FAULT (§3.6): {events:?}"
        );
        assert!(events.contains(&Event::Closed));
        assert_eq!(ep.epoch(), 1, "epoch absorbed on reset");
        assert!(
            d.find_conn(vs::VSOCK_GUEST_CID, PEER_PORT, LOCAL_PORT)
                .is_none(),
            "device frees the reset slot"
        );
        assert!(!d.pci().needs_reset());

        // The endpoint accepts the next connection at epoch 2.
        connect(&mut d, &mut m, &mut ep, &mut posts, LOCAL_PORT, PEER_PORT);
        let _ = collect(&m, &mut seq, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert!(ep.alive());
    }
}
