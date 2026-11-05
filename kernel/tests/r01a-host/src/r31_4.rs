//! Phase 31.4 (p31/4-vsock): host pins for the virtio-vsock device
//! model — `vmm_smoke/src/virtio/vsock.rs` mounted via
//! `crate::vmm_virtio::vsock` and driven through the real 31.1
//! transport exactly as a guest driver would (`r31_2::host` builders:
//! BAR programming, §3.1.1 negotiation, queue enable, avail posts,
//! notify-BAR doorbells). Emitted packets are read back out of the
//! guest-RAM buffers they were parked into — the wire bytes are the
//! pin, not the model's internals.
//!
//! What is pinned (PLAN-PHASE31 row 31.4 + the P31-R8 gate):
//!
//! - identity — PCI 0x1AF4:0x1053, the QEMU-`OTHERS` class triple,
//!   `num_queues` = 3, `queue_notify_off` = qid, device cfg =
//!   `guest_cid` 3 LE at `DEVCFG_OFF`, and the `vbridge_contract`
//!   consts the model's values pin against;
//! - features — no device bits offered (`VIRTIO_VSOCK_F_STREAM` is
//!   implied per §5.10.2); a driver asking for `F_SEQPACKET` /
//!   `F_NO_IMPLIED_STREAM` draws `FeaturesRejected`, never a grant;
//! - the connect state machine — accept → RESPONSE + live conn;
//!   refuse → RST + no conn; table-full → RST; duplicate REQUEST →
//!   `DupRequest` + `NEEDS_RESET`;
//! - teardown races — out-of-order/duplicate RST absorbed on a dead
//!   tuple; SHUTDOWN/RW/CREDIT_* on a dead tuple answered RST;
//!   partial SHUTDOWN → `Closing`; both-directions → conn freed;
//! - credit accounting — inbound RW over the advertised `buf_alloc`
//!   window → `CreditExceeded` + `NEEDS_RESET`; outbound with
//!   `buf_alloc = 0` head-of-line stalls and resumes on the guest's
//!   `CREDIT_UPDATE`; `recv` drains arm `CREDIT_UPDATE` emissions;
//! - packet vs buffer bounds — `hdr.len` over the chain payload →
//!   `LenMismatch`; a parked RX buffer under the pending packet →
//!   `RxBufTooSmall`; an event buffer < 4 → `EventBufTooSmall`;
//! - the malformed-header battery — short chain, non-stream `type`,
//!   illegal/direction-illegal ops, out-of-mask flags, `len` on a
//!   control op, bogus CIDs, port 0 — each the named `VsockError` +
//!   `DEVICE_NEEDS_RESET`, device alive + resettable;
//! - descriptor direction — TX desc device-writable →
//!   `TxDescWritable`; RX/event buffer desc non-writable →
//!   `RxDescNotWritable`;
//! - event-queue semantics — posted buffers park untouched; a device
//!   reset (the status-0 write) drops every conn and arms
//!   `TRANSPORT_RESET` (id 0), delivered into the next posted event
//!   buffer after re-init;
//! - MSI-X — an emitted packet's completion carries the programmed
//!   `{addr, data}` through `VsockOutcome.injects` (P31-R3);
//! - the error taxonomy — the closed `VsockError` enum and its
//!   redacted `Display` strings.

#[cfg(test)]
mod tests {
    use crate::r31_2::host as h;
    use crate::vbridge_contract as vb;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::vsock::{
        self as vs, ConnEvent, ConnState, Verdict, VsockConn, VsockDevice, VsockEndpoint,
        VsockError, VsockHdr, VsockOutcome,
    };

    /// Event-queue ring geometry (disjoint from `r31_2::host` G0/G1).
    const G2: h::Geom = h::Geom {
        desc: 0x1_2000,
        avail: 0x2_2000,
        used: 0x3_2000,
    };

    /// In-RAM GPAs pins use — TX packet staging then a run of
    /// independent buffer addresses.
    const BUF_TX: u64 = 0x4_0000;
    const BUF_BASE: u64 = 0x4_8000;
    /// Stride between parked-buffer target GPAs.
    const BUF_STRIDE: u64 = 0x1000;

    const TEST_QSIZE: u16 = 8;
    /// The port the VB1 accepter will bind (the contract's
    /// `VB_VSOCK_PORT`).
    const VB1_PORT: u32 = vb::VB_VSOCK_PORT;
    const GUEST_PORT: u32 = 40_000;

    // ── endpoint double ─────────────────────────────────────────────

    /// The `VsockEndpoint` test double: a verdict policy, a greeting
    /// staged on `Accepted`, an optional rx drain + peer-shutdown echo,
    /// and an event log the pins assert on — the same verbs the VB1
    /// accepter binds at the K phase.
    #[derive(Default)]
    struct Ep {
        accept: bool,
        greet: &'static [u8],
        drain: bool,
        shutdown_on_peer: bool,
        connects: Vec<(u32, u64, u32)>,
        events: Vec<ConnEvent>,
        rx: Vec<u8>,
    }

    impl VsockEndpoint for Ep {
        fn on_connect(&mut self, local_port: u32, peer_cid: u64, peer_port: u32) -> Verdict {
            self.connects.push((local_port, peer_cid, peer_port));
            if self.accept {
                Verdict::Accept
            } else {
                Verdict::Refuse
            }
        }

        fn on_conn(&mut self, conn: &mut VsockConn, ev: ConnEvent) {
            self.events.push(ev);
            match ev {
                ConnEvent::Accepted => {
                    let n = conn.send(self.greet);
                    assert_eq!(n, self.greet.len(), "the greeting stages whole");
                }
                ConnEvent::Data => {
                    if self.drain {
                        let mut b = [0u8; 256];
                        loop {
                            let n = conn.recv(&mut b);
                            if n == 0 {
                                break;
                            }
                            self.rx.extend_from_slice(&b[..n]);
                        }
                    }
                }
                ConnEvent::PeerShutdown { .. } => {
                    if self.shutdown_on_peer {
                        conn.shutdown(vs::VIRTIO_VSOCK_SHUTDOWN_BOTH as u8);
                    }
                }
                _ => {}
            }
        }
    }

    /// Per-queue posting counters — `slot` is `n % qsize`, `idx` is the
    /// running `avail.idx`.
    #[derive(Default)]
    struct Posts {
        rx: u16,
        tx: u16,
        ev: u16,
    }

    // ── builders ────────────────────────────────────────────────────

    fn dev() -> VsockDevice<'static> {
        VsockDevice::new(vs::DEFAULT_HOST_CID, h::RAM_LEN as u64)
    }

    /// BARs + negotiation; enables the listed queues (8-deep each).
    fn up(d: &mut VsockDevice<'static>, qs: &[u16]) {
        h::negotiate_mask(
            d.pci_mut(),
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        for &q in qs {
            let g = match q {
                vs::Q_RX => h::G0,
                vs::Q_TX => h::G1,
                _ => G2,
            };
            h::enable_queue(d.pci_mut(), q, TEST_QSIZE, g).unwrap();
        }
    }

    /// Full bring-up: BARs + negotiation + all three queues.
    fn armed() -> (VsockDevice<'static>, GuestMem<'static>, Posts) {
        let mut d = dev();
        let m = h::ram();
        h::program_bars(d.pci_mut());
        up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
        (d, m, Posts::default())
    }

    /// A legal inbound packet header — the caller mutates whichever
    /// field the case is about.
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

    /// A REQUEST for (`peer_port` → `local_port`) advertising
    /// `buf_alloc`.
    fn mkreq(local_port: u32, peer_port: u32, buf_alloc: u32) -> VsockHdr {
        let mut hdr = mkhdr(vs::VIRTIO_VSOCK_OP_REQUEST, peer_port, local_port);
        hdr.buf_alloc = buf_alloc;
        hdr
    }

    /// Write `hdr`+`payload` at `BUF_TX`, post one readable desc on the
    /// TX queue, ring the doorbell. One post per doorbell.
    fn tx_pkt(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        hdr: &VsockHdr,
        payload: &[u8],
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc: [Option<ValidatedDesc>; TEST_QSIZE as usize] = [None; TEST_QSIZE as usize];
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

    /// Post one device-writable `len`-byte buffer at `addr` on queue
    /// `qid`'s geometry, ring the doorbell. One post per doorbell.
    fn post_buf(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        qid: u16,
        addr: u64,
        len: u32,
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc: [Option<ValidatedDesc>; TEST_QSIZE as usize] = [None; TEST_QSIZE as usize];
        let (g, count) = match qid {
            vs::Q_RX => (h::G0, &mut posts.rx),
            vs::Q_EVENT => (G2, &mut posts.ev),
            _ => (h::G1, &mut posts.tx),
        };
        let n = *count % TEST_QSIZE;
        h::put_gdesc(m, g, n, addr, len, vq::VIRTQ_DESC_F_WRITE, 0);
        h::post_avail(m, g, n, n, *count + 1);
        *count += 1;
        let gpa = h::doorbell_gpa(d.pci(), qid);
        d.service_doorbell(m, gpa, ep, &mut sc)
    }

    /// Post an RX packet buffer at the `i`th staging GPA.
    fn post_rx(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        i: u16,
        len: u32,
    ) -> Result<VsockOutcome, VsockError> {
        post_buf(
            d,
            m,
            ep,
            posts,
            vs::Q_RX,
            BUF_BASE + u64::from(i) * BUF_STRIDE,
            len,
        )
    }

    /// Post an event buffer at the `i`th staging GPA.
    fn post_ev(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        i: u16,
        len: u32,
    ) -> Result<VsockOutcome, VsockError> {
        post_buf(
            d,
            m,
            ep,
            posts,
            vs::Q_EVENT,
            BUF_BASE + 0x40_000 + u64::from(i) * BUF_STRIDE,
            len,
        )
    }

    /// The GPA an emitted packet landed at for post index `i`.
    fn emitted_gpa(i: u16) -> u64 {
        BUF_BASE + u64::from(i) * BUF_STRIDE
    }

    /// Read the packet the device wrote into a posted buffer at `gpa`.
    fn emitted(m: &GuestMem, gpa: u64) -> (VsockHdr, Vec<u8>) {
        let mut hb = [0u8; vs::VSOCK_HDR_LEN as usize];
        m.copy_out(gpa, &mut hb).unwrap();
        let hdr = VsockHdr::decode(&hb);
        let mut p = vec![0u8; hdr.len as usize];
        if hdr.len > 0 {
            m.copy_out(gpa + vs::VSOCK_HDR_LEN, &mut p).unwrap();
        }
        (hdr, p)
    }

    /// used-ring entry `i` of geometry `g` → `(id, written)`.
    fn used_entry(m: &GuestMem, g: h::Geom, i: u16) -> (u32, u32) {
        let base = g.used + 4 + u64::from(i) * 8;
        (
            m.read_obj_unaligned::<u32>(base).unwrap(),
            m.read_obj_unaligned::<u32>(base + 4).unwrap(),
        )
    }

    /// `used.idx` of geometry `g`.
    fn used_idx(m: &GuestMem, g: h::Geom) -> u16 {
        m.read_obj_unaligned::<u16>(g.used + 2).unwrap()
    }

    /// Routed violation: exact error + `NEEDS_RESET` latched.
    fn expect_nr(d: &VsockDevice<'static>, got: VsockError, want: VsockError) {
        assert_eq!(got, want);
        assert!(d.pci().needs_reset(), "violation must latch NEEDS_RESET");
    }

    /// The status byte still reads back through the I/O BAR — model
    /// alive under a latched violation.
    fn assert_alive(d: &mut VsockDevice<'static>) {
        let rd = d
            .io_read(h::IO_BASE + vpci::REG_DEVICE_STATUS as u16, 1)
            .unwrap() as u8;
        assert_eq!(rd, d.pci().device_status());
    }

    fn assert_clean(d: &VsockDevice<'static>) {
        assert!(!d.pci().needs_reset(), "device must stay clean");
    }

    /// Status-0 reset through the model's own `io_write` (the delegate
    /// is what arms `TRANSPORT_RESET`).
    fn dev_reset(d: &mut VsockDevice<'static>) {
        d.io_write(h::IO_BASE + vpci::REG_DEVICE_STATUS as u16, 1, 0)
            .unwrap();
        assert_eq!(d.pci().device_status(), 0);
        assert!(!d.pci().features_ok());
        assert!(d.pci().queue_engine(0).is_none(), "reset tears engines");
    }

    /// Drive a connect. Caller parks RX buffers first if it wants the
    /// RESPONSE/RST emitted.
    fn connect(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        local_port: u32,
        peer_port: u32,
    ) -> Result<VsockOutcome, VsockError> {
        let hdr = mkreq(local_port, peer_port, vs::VSOCK_RX_CAP as u32);
        tx_pkt(d, m, ep, posts, &hdr, &[])
    }

    // ═══ A. identity + device cfg ═══════════════════════════════════

    /// PCI 0x1AF4:0x1053, class `{0x00, 0xff, 0x00}` (QEMU `OTHERS`),
    /// the 8-byte `guest_cid = 3` device cfg, `num_queues` = 3,
    /// `queue_notify_off` == qid on each queue — and the model's
    /// constants pinned against the frozen contract's.
    #[test]
    fn device_identity() {
        let (mut d, _m, _p) = armed();
        // PCI cfg space goes through `cfg_read`; the common-cfg and
        // device-cfg regions go through the I/O BAR's `io_read`.
        let cfgr =
            |d: &VsockDevice<'static>, off: u16, size: u8| d.pci().cfg_read(off, size).unwrap();
        let rd = |d: &mut VsockDevice<'static>, off: u16, size: u8| {
            d.io_read(h::IO_BASE + off, size).unwrap()
        };
        assert_eq!(
            cfgr(&d, vpci::CFG_VENDOR as u16, 2),
            u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(
            cfgr(&d, vpci::CFG_DEVICE_ID as u16, 2),
            u32::from(vs::VSOCK_PCI_ID)
        );
        assert_eq!(vs::VSOCK_PCI_ID, 0x1053);
        assert_eq!(cfgr(&d, vpci::CFG_CLASS as u16, 1), 0x00);
        assert_eq!(cfgr(&d, vpci::CFG_CLASS as u16 + 1, 1), 0xff);
        assert_eq!(cfgr(&d, vpci::CFG_CLASS as u16 + 2, 1), 0x00);
        // device cfg — `virtio_vsock_config { le64 guest_cid }`.
        for i in 0..8u16 {
            let want = (vs::VSOCK_GUEST_CID >> (i * 8)) & 0xFF;
            assert_eq!(
                rd(&mut d, vpci::DEVCFG_OFF as u16 + i, 1),
                want as u32,
                "devcfg byte {i} is guest_cid LE"
            );
        }
        // Past the 8-byte image the BAR hole reads zeros.
        assert_eq!(rd(&mut d, vpci::DEVCFG_OFF as u16 + 8, 1), 0);
        assert_eq!(rd(&mut d, vpci::DEVCFG_OFF as u16 + 16, 1), 0);
        assert_eq!(d.host_cid(), vs::DEFAULT_HOST_CID);
        assert_eq!(d.guest_cid(), vs::VSOCK_GUEST_CID);
        // num_queues + the notify mapping the K legs ring.
        assert_eq!(
            rd(&mut d, vpci::REG_NUM_QUEUES as u16, 2),
            vs::VSOCK_NQ as u32
        );
        for q in 0..vs::VSOCK_NQ as u16 {
            h::iow(d.pci_mut(), vpci::REG_QUEUE_SELECT as u16, 2, u32::from(q)).unwrap();
            assert_eq!(
                rd(&mut d, vpci::REG_QUEUE_NOTIFY_OFF as u16, 2),
                u32::from(q)
            );
        }
        // The frozen-contract values the model is pinned against.
        assert_eq!(vs::VSOCK_GUEST_CID, u64::from(vb::VB_VSOCK_GUEST_CID));
        assert_eq!(vs::DEFAULT_HOST_CID, u64::from(vb::VB_VSOCK_HOST_CID));
        assert_eq!(VB1_PORT, 1024);
    }

    // ═══ B. feature negotiation ═════════════════════════════════════

    /// No vsock device bits are offered (stream is implied): the
    /// offered set is exactly the transport's. A driver mask carrying
    /// `F_SEQPACKET` or `F_NO_IMPLIED_STREAM` draws `FeaturesRejected`
    /// and `FEATURES_OK` is never latched — the stream-only posture
    /// is enforced at negotiation, not at packet time.
    #[test]
    fn seqpacket_never_offered() {
        {
            let d = dev();
            let offered = d.pci().features_offered();
            assert_eq!(offered & vs::VIRTIO_VSOCK_F_STREAM, 0);
            assert_eq!(offered & vs::VIRTIO_VSOCK_F_SEQPACKET, 0);
            assert_eq!(offered & vs::VIRTIO_VSOCK_F_NO_IMPLIED_STREAM, 0);
            assert_eq!(offered, vpci::TRANSPORT_FEATURES);
        }
        for extra in [
            vs::VIRTIO_VSOCK_F_SEQPACKET,
            vs::VIRTIO_VSOCK_F_NO_IMPLIED_STREAM,
        ] {
            let mut d = dev();
            let _m = h::ram();
            h::program_bars(d.pci_mut());
            let lo = (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | extra) as u32;
            let hi = (vpci::VIRTIO_F_VERSION_1 >> 32) as u32;
            h::wr_status(d.pci_mut(), vpci::STATUS_ACKNOWLEDGE).unwrap();
            h::wr_status(d.pci_mut(), vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE as u16, 4, hi).unwrap();
            let e = h::wr_status(
                d.pci_mut(),
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
            assert!(!d.pci().features_ok());
            // Spec rejection — the device stays clean (no NEEDS_RESET).
            assert_clean(&d);
        }
        // And a STREAM bit in the mask is likewise rejected — nothing
        // device-side is on offer to accept.
        {
            let mut d = dev();
            let _m = h::ram();
            h::program_bars(d.pci_mut());
            let lo = (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32 | 1;
            h::wr_status(d.pci_mut(), vpci::STATUS_ACKNOWLEDGE).unwrap();
            h::wr_status(d.pci_mut(), vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
            h::iow(d.pci_mut(), vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            h::iow(
                d.pci_mut(),
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
            )
            .unwrap();
            let e = h::wr_status(
                d.pci_mut(),
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
        }
    }

    // ═══ C. buffer parking + doorbell gating ════════════════════════

    /// Posted RX buffers park; once the park ring is full the overflow
    /// buffer completes EMPTY (`len = 0`) rather than being held.
    /// Doorbell gating keeps its transport-level semantics: an
    /// unconfigured queue is a routed violation; an out-of-window GPA
    /// is unroutable and the device stays clean.
    #[test]
    fn buffer_parking_and_gating() {
        // Doorbell on an unconfigured queue → NotifyUnconfiguredQueue
        // + NEEDS_RESET, model still alive.
        {
            let mut d = dev();
            let mut m = h::ram();
            let mut ep = Ep::default();
            h::program_bars(d.pci_mut());
            let mut sc = [None; 8];
            let e = d
                .service_doorbell(&mut m, h::doorbell_gpa(d.pci(), 0), &mut ep, &mut sc)
                .unwrap_err();
            expect_nr(
                &d,
                e,
                VsockError::Transport(VirtioPciError::NotifyUnconfiguredQueue { qid: 0 }),
            );
            assert_alive(&mut d);
            dev_reset(&mut d);
        }
        // Doorbell GPA outside the notify window → unroutable, clean.
        {
            let mut d = dev();
            let mut m = h::ram();
            let mut ep = Ep::default();
            h::program_bars(d.pci_mut());
            let mut sc = [None; 8];
            let bad = h::NOTIFY_BASE + 0x10_0000;
            let e = d
                .service_doorbell(&mut m, bad, &mut ep, &mut sc)
                .unwrap_err();
            assert_eq!(
                e,
                VsockError::Transport(VirtioPciError::NotifyGpaOutOfRange { gpa: bad })
            );
            assert_clean(&d);
        }
        // Park up to MAX_PARKED_RX; the overflow buffer completes empty.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            for i in 0..vs::MAX_PARKED_RX {
                let o = post_rx(&mut d, &mut m, &mut ep, &mut posts, i as u16, 2048).unwrap();
                assert_eq!(o.chains, 1);
            }
            assert_eq!(d.parked_rx_len(), vs::MAX_PARKED_RX);
            assert_eq!(used_idx(&m, h::G0), 0, "parked buffers are not completed");
            let before = used_idx(&m, h::G0);
            let o = post_rx(&mut d, &mut m, &mut ep, &mut posts, 9, 2048).unwrap();
            assert_eq!(o.completed, 1);
            assert_eq!(d.parked_rx_len(), vs::MAX_PARKED_RX);
            let (_id, len) = used_entry(&m, h::G0, before);
            assert_eq!(len, 0, "overflow buffer completes empty");
            assert_eq!(used_idx(&m, h::G0), before + 1);
            assert_clean(&d);
        }
    }

    // ═══ D. connect accept / refuse ═════════════════════════════════

    /// REQUEST → RESPONSE emitted into the parked RX buffer —
    /// src=host, dst=guest, type=STREAM, op=RESPONSE, our buf_alloc —
    /// and the conn is live + `Established`.
    #[test]
    fn connect_accept_path() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        assert_eq!(d.parked_rx_len(), 1);
        let o = connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        assert_eq!(o.completed, 2, "tx chain + rx fill both complete");
        assert_eq!(ep.connects, [(VB1_PORT, vs::VSOCK_GUEST_CID, GUEST_PORT)]);
        assert_eq!(ep.events, [ConnEvent::Accepted]);
        let (h2, p) = emitted(&m, emitted_gpa(0));
        assert!(p.is_empty());
        assert_eq!(h2.src_cid, vs::DEFAULT_HOST_CID);
        assert_eq!(h2.dst_cid, vs::VSOCK_GUEST_CID);
        assert_eq!(h2.src_port, VB1_PORT);
        assert_eq!(h2.dst_port, GUEST_PORT);
        assert_eq!(h2.ty, vs::VIRTIO_VSOCK_TYPE_STREAM);
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert_eq!(h2.len, 0);
        assert_eq!(h2.buf_alloc, vs::VSOCK_RX_CAP as u32);
        assert_eq!(h2.fwd_cnt, 0);
        assert_eq!(d.conn_count(), 1);
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        let c = d.conn(slot).unwrap();
        assert_eq!(c.state(), ConnState::Established);
        assert_eq!(c.peer_port(), GUEST_PORT);
        assert_eq!(c.local_port(), VB1_PORT);
        assert_eq!(c.peer_credit(), vs::VSOCK_RX_CAP as u64);
        assert_eq!(c.our_credit(), vs::VSOCK_RX_CAP as u64);
        assert_clean(&d);
    }

    /// Endpoint refuse → RST on the wire, no conn, device clean.
    #[test]
    fn connect_refuse_path() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep::default(); // accept: false
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let (h2, p) = emitted(&m, emitted_gpa(0));
        assert!(p.is_empty());
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RST);
        assert_eq!(h2.src_cid, vs::DEFAULT_HOST_CID);
        assert_eq!(h2.src_port, VB1_PORT);
        assert_eq!(h2.dst_port, GUEST_PORT);
        assert_eq!(d.conn_count(), 0);
        assert!(
            ep.events.is_empty(),
            "a refused connect fires no conn event"
        );
        assert_clean(&d);
    }

    /// The table-full connect is refused with RST — bounded capacity
    /// is a protocol answer, not a fault — and a guest re-REQUEST on a
    /// live tuple is `DupRequest` + `NEEDS_RESET`.
    #[test]
    fn connect_table_bounds() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        for i in 0..vs::MAX_CONNS {
            post_rx(&mut d, &mut m, &mut ep, &mut posts, i as u16, 2048).unwrap();
            connect(
                &mut d,
                &mut m,
                &mut ep,
                &mut posts,
                VB1_PORT,
                GUEST_PORT + i as u32,
            )
            .unwrap();
        }
        assert_eq!(d.conn_count(), vs::MAX_CONNS);
        // Ninth connect — endpoint accepts, table is full → RST.
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 20, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, 99_999).unwrap();
        let (h2, _) = emitted(&m, emitted_gpa(20));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RST);
        assert_eq!(h2.dst_port, 99_999);
        assert_eq!(d.conn_count(), vs::MAX_CONNS);
        assert_clean(&d);
        // A re-REQUEST on a live tuple is not a race — it is a
        // protocol violation.
        let e = connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap_err();
        expect_nr(&mut d, e, VsockError::DupRequest);
        assert_alive(&mut d);
        dev_reset(&mut d);
        assert_eq!(d.conn_count(), 0, "reset clears the table");
    }

    // ═══ E. data path + credit ══════════════════════════════════════

    /// Inbound RW: payload lands in `conn.rx`, the endpoint's `recv`
    /// drain advances `fwd_cnt`, and the flush emits a `CREDIT_UPDATE`
    /// carrying the refreshed window — the per-connection
    /// `buf_alloc`/`fwd_cnt` accounting is honoured exactly.
    #[test]
    fn rw_inbound_and_credit_update() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            drain: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 1, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        // RESPONSE consumed buffer 0; buffer 1 stays parked.
        assert_eq!(d.parked_rx_len(), 1);
        let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
        rw.len = 5;
        rw.buf_alloc = 1024;
        rw.fwd_cnt = 0;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, b"hello").unwrap();
        assert_eq!(ep.rx, b"hello");
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        let c = d.conn(slot).unwrap();
        assert_eq!(c.rx_avail(), 0, "endpoint drained");
        assert_eq!(c.fwd_cnt(), 5);
        assert_eq!(c.peer_tx_cnt(), 5);
        assert_eq!(c.our_credit(), vs::VSOCK_RX_CAP as u64);
        // The CREDIT_UPDATE went out on the parked buffer.
        let (h2, p) = emitted(&m, emitted_gpa(1));
        assert!(p.is_empty());
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE);
        assert_eq!(h2.src_port, VB1_PORT);
        assert_eq!(h2.dst_port, GUEST_PORT);
        assert_eq!(h2.fwd_cnt, 5);
        assert_eq!(h2.buf_alloc, vs::VSOCK_RX_CAP as u32);
        assert_clean(&d);
    }

    /// `buf_alloc = 0` on the connect stalls the endpoint's staged
    /// bytes head-of-line — nothing is emitted — until the guest's
    /// `CREDIT_UPDATE` refreshes the window; the RW then carries the
    /// staged payload plus our current `fwd_cnt`/`buf_alloc`.
    /// A mid-flight window also chops the payload across buffers.
    #[test]
    fn rw_outbound_credit_stall_and_chop() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            greet: b"PING",
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 1, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 2, 2048).unwrap();
        // Guest connects advertising a closed window.
        let mut req = mkreq(VB1_PORT, GUEST_PORT, 0);
        req.fwd_cnt = 0;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &req, &[]).unwrap();
        // RESPONSE filled buffer 0; the PING stalled — buffer 1 and 2
        // stay parked, nothing else completed.
        let (h2, _) = emitted(&m, emitted_gpa(0));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert_eq!(d.parked_rx_len(), 2);
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        assert_eq!(d.conn(slot).unwrap().peer_credit(), 0);
        assert_clean(&d);
        // The CREDIT_UPDATE opens the window — the staged PING emits.
        let mut cu = mkhdr(vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE, GUEST_PORT, VB1_PORT);
        cu.buf_alloc = 4;
        cu.fwd_cnt = 0;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &cu, &[]).unwrap();
        let (h2, p) = emitted(&m, emitted_gpa(1));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RW);
        assert_eq!(h2.len, 4);
        assert_eq!(p, b"PING");
        assert_eq!(h2.src_cid, vs::DEFAULT_HOST_CID);
        assert_eq!(d.conn(slot).unwrap().tx_cnt(), 4);
        // A second stage larger than the remaining window chops across
        // buffers: window 4, tx_cnt 4 → stall until fwd_cnt moves.
        {
            let c = d.conn_mut(slot).unwrap();
            assert_eq!(c.send(&[0xAB; 16]), 16);
        }
        d.pump(&mut m).unwrap();
        assert_eq!(d.parked_rx_len(), 1, "no credit — buffer untouched");
        let mut cu = mkhdr(vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE, GUEST_PORT, VB1_PORT);
        cu.buf_alloc = 4 + 8; // the guest grants a 12-byte window
        cu.fwd_cnt = 4; // it consumed the PING
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &cu, &[]).unwrap();
        // inflight = tx_cnt(4) - fwd(4) = 0 → the full 12-byte window
        // emits 12 of the 16 staged bytes into buffer 2.
        let (h2, p) = emitted(&m, emitted_gpa(2));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RW);
        assert_eq!(h2.len, 12);
        assert_eq!(p, vec![0xAB; 12]);
        // The rest rides the next parked buffer once the guest's
        // fwd_cnt moves: inflight = tx_cnt(16) - fwd(12) = 4 → 8
        // remaining credit emits the last 4 bytes.
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 3, 2048).unwrap();
        let mut cu = mkhdr(vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE, GUEST_PORT, VB1_PORT);
        cu.buf_alloc = 12;
        cu.fwd_cnt = 12;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &cu, &[]).unwrap();
        let (h2, p) = emitted(&m, emitted_gpa(3));
        assert_eq!(h2.len, 4);
        assert_eq!(p, vec![0xAB; 4]);
        assert_eq!(d.conn(slot).unwrap().tx_cnt(), 4 + 16);
        assert_clean(&d);
    }

    /// Inbound `RW` beyond the advertised receive window is a credit
    /// violation — `CreditExceeded` + `NEEDS_RESET`.
    #[test]
    fn credit_violation() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            drain: false,
            ..Default::default()
        };
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
        rw.len = 3000;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, &vec![0x55; 3000]).unwrap();
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        assert_eq!(
            d.conn(slot).unwrap().our_credit(),
            (vs::VSOCK_RX_CAP - 3000) as u64
        );
        // 3000 in flight, 2000 more → would = 5000 > 4096.
        let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
        rw.len = 2000;
        let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, &vec![0x55; 2000]).unwrap_err();
        expect_nr(
            &d,
            e,
            VsockError::CreditExceeded {
                have: 5000,
                window: vs::VSOCK_RX_CAP as u64,
            },
        );
        assert_alive(&mut d);
        dev_reset(&mut d);
    }

    // ═══ F. teardown races ══════════════════════════════════════════

    /// The out-of-order/duplicate matrix:
    /// - RST on a live conn → `PeerReset` to the endpoint, conn freed,
    ///   nothing emitted;
    /// - RST on a dead tuple → absorbed (no error, nothing emitted);
    /// - SHUTDOWN / RW / CREDIT_UPDATE on a dead tuple → RST answer;
    /// - partial SHUTDOWN → `Closing`, peer_shut accumulates;
    /// - a duplicate SHUTDOWN is idempotent;
    /// - once our side shuts both directions too, the conn frees.
    #[test]
    fn teardown_race_matrix() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        // The RESPONSE consumes buffer 0 — the teardown legs' emitted
        // packets ride freshly posted buffers after it.
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        assert_eq!(d.conn_count(), 1);
        // RST on the live conn → teardown, no reply.
        let rst = mkhdr(vs::VIRTIO_VSOCK_OP_RST, GUEST_PORT, VB1_PORT);
        let rx_before = used_idx(&m, h::G0);
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rst, &[]).unwrap();
        assert_eq!(ep.events[1], ConnEvent::PeerReset);
        assert_eq!(d.conn_count(), 0);
        assert_eq!(used_idx(&m, h::G0), rx_before, "no reply to RST");
        assert_clean(&d);
        // The duplicate RST — absorbed clean.
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rst, &[]).unwrap();
        assert_eq!(used_idx(&m, h::G0), rx_before, "dup RST absorbed");
        assert_clean(&d);
        // SHUTDOWN and RW on the dead tuple → RST answers.
        for op in [
            vs::VIRTIO_VSOCK_OP_SHUTDOWN,
            vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE,
            vs::VIRTIO_VSOCK_OP_RW,
        ] {
            post_rx(&mut d, &mut m, &mut ep, &mut posts, op, 2048).unwrap();
            let mut h0 = mkhdr(op, GUEST_PORT, VB1_PORT);
            if op == vs::VIRTIO_VSOCK_OP_SHUTDOWN {
                h0.flags = 1;
            }
            tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap();
            let (h2, _) = emitted(&m, emitted_gpa(op));
            assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RST, "dead tuple answered RST");
        }
        // Fresh conn on the same tuple — the cleared slot re-accepts.
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        // Partial SHUTDOWN → Closing; the direction bit accumulates.
        let mut sd = mkhdr(vs::VIRTIO_VSOCK_OP_SHUTDOWN, GUEST_PORT, VB1_PORT);
        sd.flags = vs::VIRTIO_VSOCK_SHUTDOWN_SEND;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &sd, &[]).unwrap();
        let c = d.conn(slot).unwrap();
        assert_eq!(c.state(), ConnState::Closing);
        assert_eq!(c.peer_shut(), vs::VIRTIO_VSOCK_SHUTDOWN_SEND as u8);
        // Duplicate SHUTDOWN{SEND} — idempotent absorb.
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &sd, &[]).unwrap();
        assert_eq!(d.conn(slot).unwrap().peer_shut(), 2);
        // RW after the peer said it will not send → InboundShut + NR.
        let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
        rw.len = 4;
        let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, b"nope").unwrap_err();
        expect_nr(&d, e, VsockError::InboundShut);
        dev_reset(&mut d);
    }

    /// Full teardown: both directions shut → conn freed, and the
    /// endpoint-driven `shutdown()` emits the SHUTDOWN header.
    #[test]
    fn shutdown_full_close() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            shutdown_on_peer: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 1, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        // Guest shuts both directions; the endpoint echoes — the conn
        // frees after our SHUTDOWN is queued.
        let mut sd = mkhdr(vs::VIRTIO_VSOCK_OP_SHUTDOWN, GUEST_PORT, VB1_PORT);
        sd.flags = vs::VIRTIO_VSOCK_SHUTDOWN_BOTH;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &sd, &[]).unwrap();
        assert_eq!(d.conn_count(), 0, "both-direction shutdown frees the conn");
        let (h2, _) = emitted(&m, emitted_gpa(1));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_SHUTDOWN, "our SHUTDOWN emitted");
        assert_eq!(h2.flags, vs::VIRTIO_VSOCK_SHUTDOWN_BOTH);
        assert_eq!(h2.src_port, VB1_PORT);
        assert_eq!(h2.dst_port, GUEST_PORT);
        assert_clean(&d);
    }

    /// Endpoint-initiated abort: `conn.rst()` queues RST and frees the
    /// slot; the wire order keeps any staged ctrl behind prior emits.
    #[test]
    fn endpoint_rst_abort() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 1, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let slot = d
            .find_conn(vs::VSOCK_GUEST_CID, GUEST_PORT, VB1_PORT)
            .unwrap();
        d.conn_mut(slot).unwrap().rst();
        d.pump(&mut m).unwrap();
        assert_eq!(d.conn_count(), 0);
        let (h2, _) = emitted(&m, emitted_gpa(1));
        assert_eq!(h2.op, vs::VIRTIO_VSOCK_OP_RST);
        assert_clean(&d);
    }

    // ═══ G. malformed headers + bogus fields ════════════════════════

    /// The malformed-header battery — every structural lie is the
    /// named `VsockError` + `NEEDS_RESET`, device alive + resettable.
    #[test]
    fn malformed_header_battery() {
        // Chain shorter than the 44-byte header.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut sc = [None; 8];
            h::put_gdesc(&mut m, h::G1, 0, BUF_TX, 20, 0, 0);
            h::post_avail(&mut m, h::G1, 0, 0, 1);
            let e = d
                .service_doorbell(&mut m, h::doorbell_gpa(d.pci(), vs::Q_TX), &mut ep, &mut sc)
                .unwrap_err();
            expect_nr(&d, e, VsockError::ShortPacket { have: 20 });
            assert_alive(&mut d);
            dev_reset(&mut d);
        }
        // `hdr.len` over the chain payload.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
            rw.len = 100;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, &[0; 8]).unwrap_err();
            expect_nr(
                &d,
                e,
                VsockError::LenMismatch {
                    claimed: 100,
                    have: 8,
                },
            );
        }
        // `hdr.len` over the per-packet payload bound.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
            rw.len = vs::VSOCK_RX_CAP as u32 + 1;
            let payload = vec![0u8; vs::VSOCK_RX_CAP + 1];
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, &payload).unwrap_err();
            expect_nr(&d, e, VsockError::PacketTooLarge { len: rw.len });
        }
        // Non-stream type — the "stream ops on a non-stream device"
        // pin (seqpacket/dgram are never offered).
        for ty in [vs::VIRTIO_VSOCK_TYPE_SEQPACKET, 0, 9] {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkreq(VB1_PORT, GUEST_PORT, 1024);
            h0.ty = ty;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(&d, e, VsockError::BadType { ty });
            assert_alive(&mut d);
        }
        // Illegal ops: INVALID, out of range, and direction-illegal
        // (RESPONSE is host→guest only).
        for op in [
            vs::VIRTIO_VSOCK_OP_INVALID,
            vs::VIRTIO_VSOCK_OP_RESPONSE,
            8,
            99,
        ] {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let h0 = mkhdr(op, GUEST_PORT, VB1_PORT);
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(&d, e, VsockError::BadOp { op });
        }
        // Flags outside the op's legal set.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
            h0.flags = 1;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(
                &d,
                e,
                VsockError::BadFlags {
                    op: vs::VIRTIO_VSOCK_OP_RW,
                    flags: 1,
                },
            );
        }
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkhdr(vs::VIRTIO_VSOCK_OP_SHUTDOWN, GUEST_PORT, VB1_PORT);
            h0.flags = 8;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(
                &d,
                e,
                VsockError::BadFlags {
                    op: vs::VIRTIO_VSOCK_OP_SHUTDOWN,
                    flags: 8,
                },
            );
        }
        // `len` on a control op (only RW bears payload).
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkreq(VB1_PORT, GUEST_PORT, 1024);
            h0.len = 4;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[0; 4]).unwrap_err();
            expect_nr(&d, e, VsockError::LenOnCtrl { op: 1 });
        }
    }

    /// Bogus CIDs and port 0 — the wire claims the device refuses
    /// before any dispatch.
    #[test]
    fn bogus_cids_and_ports() {
        for (dst, src, case) in [
            (vs::DEFAULT_HOST_CID + 1, vs::VSOCK_GUEST_CID, "dst"),
            (vs::VMADDR_CID_ANY, vs::VSOCK_GUEST_CID, "dst-any"),
            (vs::VMADDR_CID_LOCAL, vs::VSOCK_GUEST_CID, "dst-local"),
            (vs::VMADDR_CID_HYPERVISOR, vs::VSOCK_GUEST_CID, "dst-hv"),
        ] {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkreq(VB1_PORT, GUEST_PORT, 1024);
            h0.dst_cid = dst;
            h0.src_cid = src;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(&d, e, VsockError::BadDstCid { cid: dst });
            assert_alive(&mut d);
        }
        // src_cid lies — including a guest claiming the host CID.
        for src in [vs::DEFAULT_HOST_CID, 9, vs::VMADDR_CID_ANY] {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut h0 = mkreq(VB1_PORT, GUEST_PORT, 1024);
            h0.src_cid = src;
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(&d, e, VsockError::BadSrcCid { cid: src });
        }
        // Port 0 on either end.
        for (sport, dport) in [(0u32, VB1_PORT), (GUEST_PORT, 0u32)] {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let h0 = mkhdr(vs::VIRTIO_VSOCK_OP_REQUEST, sport, dport);
            let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &h0, &[]).unwrap_err();
            expect_nr(&d, e, VsockError::BadPort { port: 0 });
        }
    }

    // ═══ H. descriptor direction ════════════════════════════════════

    /// Direction discipline: a device-writable desc inside a TX chain
    /// is `TxDescWritable`; a non-writable desc in an RX or event
    /// buffer post is `RxDescNotWritable` — each +`NEEDS_RESET`.
    #[test]
    fn descriptor_direction() {
        // TX chain carrying a writable desc.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            let mut sc = [None; 8];
            let hdr = mkreq(VB1_PORT, GUEST_PORT, 1024);
            m.copy_in(BUF_TX, &hdr.encode()).unwrap();
            h::put_gdesc(
                &mut m,
                h::G1,
                0,
                BUF_TX,
                vs::VSOCK_HDR_LEN as u32,
                vq::VIRTQ_DESC_F_WRITE,
                0,
            );
            h::post_avail(&mut m, h::G1, 0, 0, 1);
            let e = d
                .service_doorbell(&mut m, h::doorbell_gpa(d.pci(), vs::Q_TX), &mut ep, &mut sc)
                .unwrap_err();
            expect_nr(&d, e, VsockError::TxDescWritable { index: 0 });
            assert_alive(&mut d);
        }
        // RX buffer post carrying a readable (non-WRITE) desc.
        {
            let (mut d, mut m, _posts) = armed();
            let mut ep = Ep::default();
            let mut sc = [None; 8];
            h::put_gdesc(&mut m, h::G0, 0, BUF_BASE, 2048, 0, 0);
            h::post_avail(&mut m, h::G0, 0, 0, 1);
            let e = d
                .service_doorbell(&mut m, h::doorbell_gpa(d.pci(), vs::Q_RX), &mut ep, &mut sc)
                .unwrap_err();
            expect_nr(&d, e, VsockError::RxDescNotWritable { index: 0 });
            assert_alive(&mut d);
        }
        // Event queue — same direction rule.
        {
            let (mut d, mut m, _posts) = armed();
            let mut ep = Ep::default();
            let mut sc = [None; 8];
            h::put_gdesc(&mut m, G2, 0, BUF_BASE, 8, 0, 0);
            h::post_avail(&mut m, G2, 0, 0, 1);
            let e = d
                .service_doorbell(
                    &mut m,
                    h::doorbell_gpa(d.pci(), vs::Q_EVENT),
                    &mut ep,
                    &mut sc,
                )
                .unwrap_err();
            expect_nr(&d, e, VsockError::RxDescNotWritable { index: 0 });
        }
    }

    // ═══ I. packet-vs-buffer bounds ══════════════════════════════════

    /// A parked RX buffer under the pending packet's size is a named
    /// violation (`RxBufTooSmall` + `NEEDS_RESET`) — never a truncated
    /// write.
    #[test]
    fn packet_vs_buffer_bounds() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep::default();
        // A 32-byte buffer parks fine — the violation only fires when
        // a packet must be written into it.
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 32).unwrap();
        assert_eq!(d.parked_rx_len(), 1);
        // Refused REQUEST queues the RST — the 32-byte buffer cannot
        // hold a 44-byte header.
        let e = connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap_err();
        expect_nr(
            &d,
            e,
            VsockError::RxBufTooSmall {
                need: vs::VSOCK_HDR_LEN,
                have: 32,
            },
        );
        assert_alive(&mut d);
    }

    // ═══ J. event queue + transport reset ═══════════════════════════

    /// Event-queue semantics: posted buffers park untouched while no
    /// event is armed; a device reset (the status-0 write through the
    /// model's `io_write` delegate) drops every conn and arms
    /// `TRANSPORT_RESET`, delivered into the next event buffer after
    /// re-init — `{id = 0}`, len 4, used completion on queue 2.
    /// An undersized event buffer is `EventBufTooSmall` + `NEEDS_RESET`.
    #[test]
    fn event_queue_semantics() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        // No event armed — buffers park, nothing completes on queue 2.
        post_ev(&mut d, &mut m, &mut ep, &mut posts, 0, 8).unwrap();
        assert_eq!(d.parked_ev_len(), 1);
        assert_eq!(used_idx(&m, G2), 0);
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        assert_eq!(d.conn_count(), 1);
        assert!(!d.reset_event_pending());
        // Device reset — drops the conn, clears parked buffers, arms
        // the TRANSPORT_RESET event.
        dev_reset(&mut d);
        assert_eq!(d.conn_count(), 0);
        assert_eq!(d.parked_rx_len(), 0);
        assert_eq!(d.parked_ev_len(), 0);
        assert!(d.reset_event_pending());
        // Re-init, then post the event buffer — it fills now.
        up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
        let o = post_ev(&mut d, &mut m, &mut ep, &mut posts, 1, 8).unwrap();
        assert_eq!(o.completed, 1);
        assert!(!d.reset_event_pending());
        let mut eb = [0u8; 4];
        m.copy_out(BUF_BASE + 0x40_000 + 1 * BUF_STRIDE, &mut eb)
            .unwrap();
        assert_eq!(
            u32::from_le_bytes(eb),
            vs::VIRTIO_VSOCK_EVENT_TRANSPORT_RESET
        );
        let (_id, len) = used_entry(&m, G2, 0);
        assert_eq!(len, vs::VSOCK_EVENT_LEN as u32);
        assert_clean(&d);
        // An undersized event buffer is a named violation.
        {
            let (mut d, mut m, mut posts) = armed();
            let mut ep = Ep::default();
            dev_reset(&mut d);
            up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
            let e = post_ev(&mut d, &mut m, &mut ep, &mut posts, 0, 2).unwrap_err();
            expect_nr(&d, e, VsockError::EventBufTooSmall { have: 2 });
            assert_alive(&mut d);
        }
    }

    // ═══ K. MSI-X plumbing (P31-R3 surface) ══════════════════════════

    /// A completed emission routes the programmed MSI-X
    /// `{addr, data}` through `VsockOutcome.injects` — the VMM's
    /// `SYS_VM_INJECT_INTERRUPT` input.
    #[test]
    fn msix_injection_path() {
        // The msix_vector write must land before queue_enable —
        // program the queues by hand with the vector set per queue.
        let mut d = dev();
        let mut m = h::ram();
        let mut posts = Posts::default();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        h::program_bars(d.pci_mut());
        d.pci_mut()
            .cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(
                    vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER,
                ),
            )
            .unwrap();
        h::negotiate_mask(
            d.pci_mut(),
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        for (q, g) in [(vs::Q_RX, h::G0), (vs::Q_TX, h::G1), (vs::Q_EVENT, G2)] {
            h::program_queue(d.pci_mut(), q, TEST_QSIZE, g);
            h::iow(
                d.pci_mut(),
                vpci::REG_QUEUE_MSIX_VECTOR as u16,
                2,
                u32::from(q),
            )
            .unwrap();
            h::iow(d.pci_mut(), vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        }
        h::msix_on(d.pci_mut(), false);
        h::put_msix_entry(&mut m, h::MSIX_BASE, 0, 0xFEE0_0000, 0x51, 0);
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        let o = connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let fx: Vec<InjectDecision> = o.inject_list().iter().filter_map(|d| *d).collect();
        assert!(
            fx.contains(&InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x51
            }),
            "the RX completion injects the programmed MSI-X message: {fx:?}"
        );
        assert_clean(&d);
    }

    // ═══ L. error taxonomy ══════════════════════════════════════════

    /// The `VsockError` enum is closed and every variant's `Display`
    /// is a stable, redacted string — no guest-controlled values ever
    /// reach the message (the suite's taxonomy pin).
    #[test]
    fn error_taxonomy() {
        use crate::vmm_virtio::guestmem::MemError;
        let cases: [VsockError; 20] = [
            VsockError::Transport(VirtioPciError::FeaturesRejected),
            VsockError::Mem {
                source: MemError::OutOfRange {
                    gpa: 0,
                    len: 0,
                    ram_len: 0,
                },
            },
            VsockError::ShortPacket { have: 0 },
            VsockError::LenMismatch {
                claimed: 0,
                have: 0,
            },
            VsockError::PacketTooLarge { len: 0 },
            VsockError::BadType { ty: 0 },
            VsockError::BadOp { op: 0 },
            VsockError::BadFlags { op: 0, flags: 0 },
            VsockError::BadDstCid { cid: 0 },
            VsockError::BadSrcCid { cid: 0 },
            VsockError::BadPort { port: 0 },
            VsockError::DupRequest,
            VsockError::LenOnCtrl { op: 0 },
            VsockError::InboundShut,
            VsockError::CreditExceeded { have: 0, window: 0 },
            VsockError::RxDescNotWritable { index: 0 },
            VsockError::TxDescWritable { index: 0 },
            VsockError::RxBufTooSmall { need: 0, have: 0 },
            VsockError::EventBufTooSmall { have: 0 },
            VsockError::CtrlBackpressure,
        ];
        for e in cases {
            let s = format!("{}", e);
            assert!(!s.is_empty());
            assert!(!s.contains("0x"), "display is redacted: {s}");
            assert!(!s.chars().any(|c| c.is_ascii_digit()), "{s}");
        }
        // Distinct variants stay distinct on the discriminant — the
        // enum is closed and comparable end to end.
        assert_ne!(VsockError::BadType { ty: 2 }, VsockError::BadOp { op: 2 });
        assert_ne!(
            VsockError::ShortPacket { have: 1 },
            VsockError::ShortPacket { have: 2 }
        );
    }
}
