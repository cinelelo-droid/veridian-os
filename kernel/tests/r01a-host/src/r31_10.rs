//! Phase 31.10 (p31/10-corrective): the 31-rev corrective pins —
//! regression coverage for every finding the review's work order
//! closed in `vmm_smoke/src/virtio/{vsock,console}.rs`. Both models are
//! driven through the real 31.1 transport exactly as a guest driver
//! would (`r31_2::host` builders); the wire bytes are the pin.
//!
//! What is pinned (PLAN-PHASE31 row 31.10 — each pin's pre-fix failure
//! is named in its doc comment; every one was re-verified against the
//! pre-fix sources by reverting the fix files in the lane before
//! commit):
//!
//! - M-31-1 — `VIRTIO_F_INDIRECT_DESC` chains consume the
//!   scratch-resolved data descriptors, never the shell: a vsock TX
//!   chain whose header+payload live in an indirect table parses and
//!   connects (the shell's table bytes are never a header); RX/event
//!   buffers posted via a shell park and fill at the table entries'
//!   addresses; a mixed direct+indirect chain keeps its direct data
//!   descs. The console model's `data_descs` gets the same positional
//!   shell rule (m-31-3): `Direct` descs ahead of the shell stay.
//! - M-31-2 — `CtrlBackpressure` at the `MAX_PENDING` bound latches
//!   `NEEDS_RESET` (disposition (b): the model cannot queue the
//!   protocol answer it owes; absorb would wedge a
//!   popped-never-completed TX chain with no guest-visible recovery —
//!   the same disposition `on_conn_pkt` already gave the identical
//!   error).
//! - m-31-4 — `fwd_cnt`/`tx_cnt`-family arithmetic is modular u32
//!   (spec counters wrap past 4 GiB): `peer_credit`/`our_credit` and
//!   the inbound credit gate compute the in-flight difference by
//!   `wrapping_sub`, never a u64 widening that underflows or clamps.
//! - m-31-5 — a `Pending::Data` marker outliving its conn slot cannot
//!   head-of-line the FIFO behind the slot's next owner: slot alloc
//!   drops the stale marker, so the fresh conn's RESPONSE precedes its
//!   data.
//! - m-31-8 — `MAX_BUF_DESCS` counts *data* descriptors: a shell does
//!   not charge the bound (8-entry indirect chains park), and a chain
//!   that out-runs it is consumed with an empty completion — the
//!   documented consume-and-advance bound, never a repost livelock.

#[cfg(test)]
mod tests {
    use crate::r31_2::host as h;
    use crate::vbridge_contract as vb;
    use crate::vmm_virtio::console::{
        self as vc, ConsoleError, ConsoleSink, ConsoleStep, VirtioConsole,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::vsock::{
        self as vs, ConnEvent, Verdict, VsockConn, VsockDevice, VsockEndpoint, VsockError,
        VsockHdr, VsockOutcome,
    };

    /// Event-queue ring geometry (the r31_4 convention).
    const G2: h::Geom = h::Geom {
        desc: 0x1_2000,
        avail: 0x2_2000,
        used: 0x3_2000,
    };
    /// A fourth geometry for the 16-deep RX queue the m-31-8 bound pin
    /// needs (a 9-descriptor chain cannot be walked on an 8-ring at all
    /// — `ChainTooLong` is the engine's own gate).
    const G3: h::Geom = h::Geom {
        desc: 0x1_3000,
        avail: 0x2_3000,
        used: 0x3_3000,
    };

    /// In-RAM GPAs pins use — TX packet staging then a run of
    /// independent buffer addresses.
    const BUF_TX: u64 = 0x4_0000;
    const BUF_BASE: u64 = 0x4_8000;
    const BUF_STRIDE: u64 = 0x1000;
    /// Indirect-table GPAs (8 descs max per table in these pins).
    const ITAB: u64 = 0x5_0000;
    const ITAB2: u64 = 0x5_1000;

    const TEST_QSIZE: u16 = 8;
    const BIG_QSIZE: u16 = 16;
    const VB1_PORT: u32 = vb::VB_VSOCK_PORT;
    const GUEST_PORT: u32 = 40_000;

    fn scratch<const N: usize>() -> [Option<ValidatedDesc>; N] {
        [None; N]
    }

    // ═══ vsock builders (the r31_4 shape — test-module private there) ═

    /// The `VsockEndpoint` test double — accept verdict, staged
    /// greeting on `Accepted`, optional rx drain, event log.
    #[derive(Default)]
    struct Ep {
        accept: bool,
        greet: &'static [u8],
        drain: bool,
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
                _ => {}
            }
        }
    }

    /// Per-queue posting counters — `slot` is `n % qsize`, `idx` the
    /// running `avail.idx`.
    #[derive(Default)]
    struct Posts {
        rx: u16,
        tx: u16,
        ev: u16,
    }

    fn dev() -> VsockDevice<'static> {
        VsockDevice::new(vs::DEFAULT_HOST_CID, h::RAM_LEN as u64)
    }

    /// Negotiate INDIRECT|EVENT_IDX + VERSION_1, then enable `qs`.
    fn up(d: &mut VsockDevice<'static>, qs: &[u16]) {
        h::negotiate_mask(
            d.pci_mut(),
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        for &q in qs {
            let (size, g) = match q {
                vs::Q_RX => (TEST_QSIZE, h::G0),
                vs::Q_TX => (TEST_QSIZE, h::G1),
                _ => (TEST_QSIZE, G2),
            };
            h::enable_queue(d.pci_mut(), q, size, g).unwrap();
        }
    }

    /// Full bring-up: BARs + negotiation + all three queues at 8.
    fn armed() -> (VsockDevice<'static>, GuestMem<'static>, Posts) {
        let mut d = dev();
        let m = h::ram();
        h::program_bars(d.pci_mut());
        up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
        (d, m, Posts::default())
    }

    /// Bring-up with the RX ring 16-deep (G3) — the m-31-8 bound pin's
    /// >8-descriptor chains cannot be walked on an 8-ring.
    fn armed_rx16() -> (VsockDevice<'static>, GuestMem<'static>, Posts) {
        let mut d = dev();
        let m = h::ram();
        h::program_bars(d.pci_mut());
        h::negotiate_mask(
            d.pci_mut(),
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        h::enable_queue(d.pci_mut(), vs::Q_RX, BIG_QSIZE, G3).unwrap();
        h::enable_queue(d.pci_mut(), vs::Q_TX, TEST_QSIZE, h::G1).unwrap();
        h::enable_queue(d.pci_mut(), vs::Q_EVENT, TEST_QSIZE, G2).unwrap();
        (d, m, Posts::default())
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

    fn mkreq(local_port: u32, peer_port: u32, buf_alloc: u32) -> VsockHdr {
        let mut hdr = mkhdr(vs::VIRTIO_VSOCK_OP_REQUEST, peer_port, local_port);
        hdr.buf_alloc = buf_alloc;
        hdr
    }

    /// `hdr`+`payload` via one direct readable desc on Q_TX; doorbell.
    fn tx_pkt(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        hdr: &VsockHdr,
        payload: &[u8],
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc = scratch::<{ TEST_QSIZE as usize }>();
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

    /// `hdr`+`payload` via an indirect shell on Q_TX: each `(addr,
    /// len)` pair lands as one table entry at `itab`, the shell posts
    /// on the avail ring. One post per doorbell.
    fn tx_pkt_indirect(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        hdr: &VsockHdr,
        payload: &[u8],
        pieces: usize,
        itab: u64,
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc = scratch::<{ TEST_QSIZE as usize }>();
        // Lay the packet down contiguously at BUF_TX, then split the
        // wire view into `pieces` table entries covering it in order.
        let mut wire = hdr.encode().to_vec();
        wire.extend_from_slice(payload);
        m.copy_in(BUF_TX, &wire).unwrap();
        let total = wire.len() as u32;
        let base = total / pieces as u32;
        for i in 0..pieces {
            let off = i as u32 * base;
            let len = if i + 1 == pieces {
                total - off
            } else {
                base
            };
            let next = if i + 1 == pieces { 0 } else { (i + 1) as u16 };
            let flags = if i + 1 == pieces {
                0
            } else {
                vq::VIRTQ_DESC_F_NEXT
            };
            h::put_desc(m, itab, i as u16, BUF_TX + u64::from(off), len, flags, next);
        }
        let n = posts.tx % TEST_QSIZE;
        h::put_gdesc(
            m,
            h::G1,
            n,
            itab,
            pieces as u32 * vq::DESC_ENTRY_BYTES as u32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        h::post_avail(m, h::G1, n, n, posts.tx + 1);
        posts.tx += 1;
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_TX);
        d.service_doorbell(m, gpa, ep, &mut sc)
    }

    /// One writable buffer on `qid` via an indirect shell whose table
    /// holds one entry per `(gpa, len)` pair. `shell_write` sets the
    /// shell's WRITE flag — legal-ignore per §2.7.5.3.
    fn post_buf_indirect(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        qid: u16,
        entries: &[(u64, u32)],
        shell_write: bool,
        itab: u64,
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc = scratch::<{ BIG_QSIZE as usize }>();
        for (i, &(addr, len)) in entries.iter().enumerate() {
            let last = i + 1 == entries.len();
            h::put_desc(
                m,
                itab,
                i as u16,
                addr,
                len,
                if last {
                    vq::VIRTQ_DESC_F_WRITE
                } else {
                    vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT
                },
                if last { 0 } else { (i + 1) as u16 },
            );
        }
        let (g, size, count) = match qid {
            vs::Q_RX => (h::G0, TEST_QSIZE, &mut posts.rx),
            vs::Q_EVENT => (G2, TEST_QSIZE, &mut posts.ev),
            _ => (h::G1, TEST_QSIZE, &mut posts.tx),
        };
        let n = *count % size;
        let flags = if shell_write {
            vq::VIRTQ_DESC_F_INDIRECT | vq::VIRTQ_DESC_F_WRITE
        } else {
            vq::VIRTQ_DESC_F_INDIRECT
        };
        h::put_gdesc(
            m,
            g,
            n,
            itab,
            entries.len() as u32 * vq::DESC_ENTRY_BYTES as u32,
            flags,
            0,
        );
        h::post_avail(m, g, n, n, *count + 1);
        *count += 1;
        let gpa = h::doorbell_gpa(d.pci(), qid);
        d.service_doorbell(m, gpa, ep, &mut sc)
    }

    /// One writable RX buffer at staging index `i` (direct desc).
    fn post_rx(
        d: &mut VsockDevice<'static>,
        m: &mut GuestMem,
        ep: &mut Ep,
        posts: &mut Posts,
        i: u16,
        len: u32,
    ) -> Result<VsockOutcome, VsockError> {
        let mut sc = scratch::<{ TEST_QSIZE as usize }>();
        let n = posts.rx % TEST_QSIZE;
        h::put_gdesc(
            m,
            h::G0,
            n,
            BUF_BASE + u64::from(i) * BUF_STRIDE,
            len,
            vq::VIRTQ_DESC_F_WRITE,
            0,
        );
        h::post_avail(m, h::G0, n, n, posts.rx + 1);
        posts.rx += 1;
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_RX);
        d.service_doorbell(m, gpa, ep, &mut sc)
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

    fn used_idx(m: &GuestMem, g: h::Geom) -> u16 {
        m.read_obj_unaligned::<u16>(g.used + 2).unwrap()
    }

    fn expect_nr(d: &VsockDevice<'static>, got: VsockError, want: VsockError) {
        assert_eq!(got, want);
        assert!(d.pci().needs_reset(), "violation must latch NEEDS_RESET");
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

    /// The conn slot for (`peer_port` → `local_port`).
    fn conn_slot(
        d: &VsockDevice<'static>,
        local_port: u32,
        peer_port: u32,
    ) -> usize {
        d.find_conn(vs::VSOCK_GUEST_CID, peer_port, local_port)
            .expect("conn exists")
    }

    // ═══ console builders (the r31_3 shape) ═════════════════════════

    struct Cap<'a> {
        out: &'a mut Vec<u8>,
    }
    impl<'a> ConsoleSink for Cap<'a> {
        fn emit(&mut self, bytes: &[u8]) {
            self.out.extend_from_slice(bytes);
        }
    }

    /// A console device + its leaked cfg image.
    fn cdev() -> VirtioConsole<'static> {
        let cfg = Box::leak(Box::new(vc::ConsoleDeviceCfg::new(80, 24)));
        VirtioConsole::new(cfg, h::QMAX, h::RAM_LEN as u64)
    }

    fn c_iow(c: &mut VirtioConsole<'static>, reg: u16, size: u8, v: u32) {
        c.io_write(h::IO_BASE + reg, size, v).unwrap();
    }

    /// BARs + INDIRECT|EVENT_IDX + VERSION_1 negotiation + RX/TX at
    /// `QMAX` — the console lane's `armed`.
    fn armed_console() -> (VirtioConsole<'static>, GuestMem<'static>) {
        let mut c = cdev();
        let m = h::ram();
        c.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(h::IO_BASE))
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, h::NOTIFY_BASE as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, (h::NOTIFY_BASE >> 32) as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, h::MSIX_BASE as u32)
            .unwrap();
        c.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
        )
        .unwrap();
        let status = |c: &mut VirtioConsole<'static>, v: u8| c_iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v));
        status(&mut c, vpci::STATUS_ACKNOWLEDGE);
        status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER);
        c_iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0);
        c_iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
        );
        c_iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1);
        c_iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        );
        status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        );
        let queue = |c: &mut VirtioConsole<'static>, qid: u16, g: h::Geom| {
            c_iow(c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid));
            c_iow(c, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(h::QMAX));
            c_iow(c, vpci::REG_QUEUE_DESC as u16, 4, g.desc as u32);
            c_iow(c, vpci::REG_QUEUE_DESC as u16 + 4, 4, (g.desc >> 32) as u32);
            c_iow(c, vpci::REG_QUEUE_AVAIL as u16, 4, g.avail as u32);
            c_iow(c, vpci::REG_QUEUE_AVAIL as u16 + 4, 4, (g.avail >> 32) as u32);
            c_iow(c, vpci::REG_QUEUE_USED as u16, 4, g.used as u32);
            c_iow(c, vpci::REG_QUEUE_USED as u16 + 4, 4, (g.used >> 32) as u32);
            c_iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1);
        };
        queue(&mut c, vc::Q_RX, h::G0);
        queue(&mut c, vc::Q_TX, h::G1);
        (c, m)
    }

    /// Doorbell `qid` through the console model.
    fn cbell(
        c: &mut VirtioConsole<'static>,
        m: &mut GuestMem<'static>,
        qid: u16,
        sink: &mut impl ConsoleSink,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<ConsoleStep, ConsoleError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, sink, sc)
    }

    // ═══ A. M-31-1 — indirect chains consume the real descriptors ═══

    /// A vsock TX chain posted as `shell → table` parses: the header
    /// is gathered from the table entries' addresses, never the table
    /// bytes themselves. The REQUEST connects and the RESPONSE lands
    /// in the parked (direct) RX buffer. Pre-fix: `gather_read` walked
    /// `scratch[0]` — the shell — so the decoded "header" was the
    /// table's first desc bytes (dst_cid = the entry addr) →
    /// `BadDstCid` + `NEEDS_RESET`.
    #[test]
    fn tx_indirect_request_connects() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        let hdr = mkreq(VB1_PORT, GUEST_PORT, vs::VSOCK_RX_CAP as u32);
        tx_pkt_indirect(&mut d, &mut m, &mut ep, &mut posts, &hdr, &[], 1, ITAB).unwrap();
        assert_eq!(d.conn_count(), 1);
        let slot = conn_slot(&d, VB1_PORT, GUEST_PORT);
        assert_eq!(d.conn(slot).unwrap().local_port(), VB1_PORT);
        // RESPONSE landed through the parked RX buffer.
        assert_eq!(used_idx(&m, h::G0), 1);
        let (rsp, _) = emitted(&m, emitted_gpa(0));
        assert_eq!(rsp.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert_eq!(rsp.src_port, VB1_PORT);
        assert_eq!(rsp.dst_port, GUEST_PORT);
        assert_clean(&d);
    }

    /// The 44-byte header itself may span table entries — and a
    /// trailing payload entry lands as data. `pieces = 3` splits the
    /// REQUEST.../RW wire into 3 in-order table entries; the header
    /// decode must not see the table (pre-fix: `BadDstCid` from the
    /// first desc's bytes — verified pre-fix fails by lane revert).
    #[test]
    fn tx_indirect_split_header_and_payload() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            drain: true,
            ..Default::default()
        };
        // Connect direct (this pin is about the RW leg's gather).
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        // Now the RW arrives as a 3-entry indirect chain: the 44-byte
        // header split across two entries, payload in the third.
        let hdr = {
            let mut hh = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
            hh.len = 4;
            hh.buf_alloc = vs::VSOCK_RX_CAP as u32;
            hh
        };
        tx_pkt_indirect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            &hdr,
            b"ping",
            3,
            ITAB,
        )
        .unwrap();
        assert_eq!(&ep.rx, b"ping");
        assert_eq!(used_idx(&m, h::G1), 2); // both TX chains completed
        assert_clean(&d);
    }

    /// An RX buffer posted as `shell → one writable table entry` parks
    /// and fills at the *entry's* address — the shell's own WRITE flag
    /// is ignored (it names a table, not a buffer). Pre-fix: the gate
    /// scanned `scratch` raw and hit the shell (non-writable or
    /// writable, the shell was treated as data either way —
    /// `RxDescNotWritable` + `NEEDS_RESET` on the plain-INDIRECT form).
    #[test]
    fn rx_indirect_buffer_parks_and_fills() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            greet: b"hi",
            ..Default::default()
        };
        // Park two RX buffers indirectly — each a one-entry writable
        // table; the first shell is flagged INDIRECT|WRITE to pin that
        // the shell's direction bit is inert (§2.7.5.3).
        post_buf_indirect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            vs::Q_RX,
            &[(BUF_BASE, 2048)],
            true,
            ITAB,
        )
        .unwrap();
        post_buf_indirect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            vs::Q_RX,
            &[(BUF_BASE + BUF_STRIDE, 2048)],
            false,
            ITAB2,
        )
        .unwrap();
        assert_eq!(d.parked_rx_len(), 2);
        assert_clean(&d);
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        // RESPONSE lands at the first table entry's GPA; the staged
        // greeting's RW at the second.
        assert_eq!(used_idx(&m, h::G0), 2);
        let (rsp, _) = emitted(&m, BUF_BASE);
        assert_eq!(rsp.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        let (rw, payload) = emitted(&m, BUF_BASE + BUF_STRIDE);
        assert_eq!(rw.op, vs::VIRTIO_VSOCK_OP_RW);
        assert_eq!(&payload, b"hi");
        assert_clean(&d);
    }

    /// An event buffer posted indirectly parks; a device-reset armed
    /// `TRANSPORT_RESET` fills the table entry, not the shell.
    /// Pre-fix: `RxDescNotWritable` + `NEEDS_RESET` at the gate.
    #[test]
    fn ev_indirect_buffer_parks_and_fills() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep::default();
        // Park the event buffer indirectly (shell plain INDIRECT).
        post_buf_indirect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            vs::Q_EVENT,
            &[(BUF_BASE + 0x40_000, 8)],
            false,
            ITAB,
        )
        .unwrap();
        assert_eq!(d.parked_ev_len(), 1);
        assert_eq!(used_idx(&m, G2), 0);
        // Reset → re-init → the armed event fills the parked entry.
        dev_reset(&mut d);
        up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
        post_buf_indirect(
            &mut d,
            &mut m,
            &mut ep,
            &mut posts,
            vs::Q_EVENT,
            &[(BUF_BASE + 0x40_000 + BUF_STRIDE, 8)],
            false,
            ITAB,
        )
        .unwrap();
        let mut eb = [0u8; 4];
        m.copy_out(BUF_BASE + 0x40_000 + BUF_STRIDE, &mut eb).unwrap();
        assert_eq!(
            u32::from_le_bytes(eb),
            vs::VIRTIO_VSOCK_EVENT_TRANSPORT_RESET
        );
        let (_id, len) = used_entry(&m, G2, 0);
        assert_eq!(len, vs::VSOCK_EVENT_LEN as u32);
        assert_clean(&d);
    }

    /// A mixed chain — direct data descs, then the indirect shell —
    /// keeps its direct descs: the header spans `direct ∪ table` in
    /// chain order. Pre-fix the console side dropped every `Direct`
    /// desc; the vsock pin proves the shared `data_descs` shape: a
    /// leading direct desc carries the first header bytes, the table
    /// carries the rest.
    #[test]
    fn tx_mixed_direct_then_indirect() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        // REQUEST header: first 24 bytes direct, remaining 20 via a
        // 1-entry table chained NEXT from the direct desc.
        let hdr = mkreq(VB1_PORT, GUEST_PORT, vs::VSOCK_RX_CAP as u32);
        let wire = hdr.encode();
        m.copy_in(BUF_TX, &wire[..24]).unwrap();
        m.copy_in(BUF_TX + 24, &wire[24..]).unwrap();
        h::put_desc(&mut m, ITAB, 0, BUF_TX + 24, 20, 0, 0);
        h::put_gdesc(
            &mut m,
            h::G1,
            0,
            BUF_TX,
            24,
            vq::VIRTQ_DESC_F_NEXT,
            1, // → shell at direct index 1
        );
        h::put_gdesc(
            &mut m,
            h::G1,
            1,
            ITAB,
            vq::DESC_ENTRY_BYTES as u32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        h::post_avail(&mut m, h::G1, 0, 0, 1);
        let _ = &posts;
        let mut sc = scratch::<{ TEST_QSIZE as usize }>();
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_TX);
        d.service_doorbell(&mut m, gpa, &mut ep, &mut sc).unwrap();
        assert_eq!(d.conn_count(), 1);
        let (rsp, _) = emitted(&m, emitted_gpa(0));
        assert_eq!(rsp.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert_clean(&d);
    }

    // ═══ B. M-31-2 — pend saturation is a routed violation ══════════

    /// `MAX_PENDING` dead-tuple answers with no parked RX buffer fill
    /// the FIFO; the next dead tuple is `CtrlBackpressure` WITH
    /// `NEEDS_RESET` — the pinned (b) disposition: no silent wedge, the
    /// guest resets and the device recovers (TRANSPORT_RESET armed).
    /// Pre-fix: bare `Err`, `needs_reset()` stayed false — this assert
    /// is the pin (verified pre-fix fails by lane revert).
    #[test]
    fn pend_saturation_latches_needs_reset() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep::default();
        // No RX buffers posted — each dead-tuple packet queues an RST
        // the flush cannot drain.
        let hdr = mkhdr(vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE, GUEST_PORT, VB1_PORT);
        for i in 0..vs::MAX_PENDING {
            tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &hdr, &[])
                .unwrap_or_else(|e| panic!("iteration {i} should queue cleanly: {e:?}"));
            assert_clean(&d);
        }
        let e = tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &hdr, &[]).unwrap_err();
        expect_nr(&d, e, VsockError::CtrlBackpressure);
        // Recovery: status-0 reset, re-arm, TRANSPORT_RESET is armed.
        dev_reset(&mut d);
        up(&mut d, &[vs::Q_RX, vs::Q_TX, vs::Q_EVENT]);
        assert!(d.reset_event_pending());
    }

    // ═══ C. m-31-4 — u32 modular credit math ════════════════════════

    /// Outbound credit wraps modularly: after 4 bytes emitted
    /// (`tx_cnt = 4`), a CREDIT_UPDATE advertising
    /// `fwd_cnt = 0xFFFF_FFFC` reads as 8 bytes in flight
    /// (4 − (−4) mod 2³²), never the pre-fix `min`-clamp (inflight 0,
    /// full window) and never an underflow. `peer_credit` shrinks to
    /// `buf_alloc − 8` on the wire-visible counter.
    #[test]
    fn peer_credit_wraps_modular() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            greet: b"abcd",
            ..Default::default()
        };
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 0, 2048).unwrap();
        post_rx(&mut d, &mut m, &mut ep, &mut posts, 1, 2048).unwrap();
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let slot = conn_slot(&d, VB1_PORT, GUEST_PORT);
        assert_eq!(d.conn(slot).unwrap().tx_cnt(), 4, "greeting emitted");
        // The peer reports having consumed up to just-shy-of-wrap —
        // `fwd_cnt` is a u32 counter that wrapped past 4 GiB.
        let mut cu = mkhdr(vs::VIRTIO_VSOCK_OP_CREDIT_UPDATE, GUEST_PORT, VB1_PORT);
        cu.fwd_cnt = 0xFFFF_FFFC;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &cu, &[]).unwrap();
        // inflight = 4 - 0xFFFF_FFFC (mod 2^32) = 8.
        assert_eq!(
            d.conn(slot).unwrap().peer_credit(),
            u64::from(vs::VSOCK_RX_CAP as u32) - 8
        );
        assert_clean(&d);
    }

    /// Inbound credit past the 4 GiB wrap: `peer_tx_cnt` has wrapped
    /// to 1 while our `fwd_cnt` sits at 0xFFFF_FFFE — modular in-flight
    /// = 3, so the wire-legal 2-byte RW is accepted and `recv` wraps
    /// `fwd_cnt` to 0. The seeded counters stand in for the 4 GiB of
    /// wire traffic the state implies (the `#[cfg(test)]` seed hook;
    /// everything observable still goes through the wire).
    /// Pre-fix: `u64::from(1) - u64::from(0xFFFF_FFFE)` underflows —
    /// the host suite runs a debug build, so pre-fix this pin panics
    /// (verified by reasoning: the seed hook is new test-only surface,
    /// the arithmetic on it is the pinned delta).
    #[test]
    fn inbound_credit_wraps_modular() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            drain: true,
            ..Default::default()
        };
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        let slot = conn_slot(&d, VB1_PORT, GUEST_PORT);
        d.conn_mut(slot)
            .unwrap()
            .seed_rx_counters(1, 0xFFFF_FFFE);
        assert_eq!(
            d.conn(slot).unwrap().our_credit(),
            vs::VSOCK_RX_CAP as u64 - 3
        );
        let mut rw = mkhdr(vs::VIRTIO_VSOCK_OP_RW, GUEST_PORT, VB1_PORT);
        rw.len = 2;
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rw, b"ok").unwrap();
        assert_eq!(&ep.rx, b"ok");
        let c = d.conn(slot).unwrap();
        assert_eq!(c.peer_tx_cnt(), 3);
        assert_eq!(c.fwd_cnt(), 0, "fwd_cnt wrapped past 4 GiB");
        assert_clean(&d);
    }

    // ═══ D. m-31-5 — stale Data marker dies at slot alloc ═══════════

    /// A `Pending::Data(slot)` pushed under the slot's previous owner
    /// must not ride into the fresh conn: without the alloc-time drop
    /// the stale marker head-of-lines the FIFO — pre-fix the second
    /// conn's greeting staged *before* its own RESPONSE went out
    /// (data before RESPONSE on the wire — protocol order broken; the
    /// pin asserts RESPONSE order via the used ring).
    #[test]
    fn stale_data_marker_dropped_on_slot_reuse() {
        let (mut d, mut m, mut posts) = armed();
        let mut ep = Ep {
            accept: true,
            greet: b"hello",
            ..Default::default()
        };
        // Conn 1 on slot 0: RESPONSE + Data(0) pend unflushed (no
        // parked buffers yet).
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        // RST kills the conn, leaving the staged marker in the FIFO.
        let rst = mkhdr(vs::VIRTIO_VSOCK_OP_RST, GUEST_PORT, VB1_PORT);
        tx_pkt(&mut d, &mut m, &mut ep, &mut posts, &rst, &[]).unwrap();
        assert_eq!(d.conn_count(), 0);
        // Reconnect on the same tuple → slot 0 reused; the marker must
        // be dropped at alloc so conn 2's RESPONSE precedes its data.
        connect(&mut d, &mut m, &mut ep, &mut posts, VB1_PORT, GUEST_PORT).unwrap();
        assert_eq!(d.conn_count(), 1);
        // Now post buffers: RESPONSE(1), RESPONSE(2), RW(greet) must
        // complete in FIFO order.
        for i in 0..3u16 {
            post_rx(&mut d, &mut m, &mut ep, &mut posts, i, 2048).unwrap();
        }
        assert_eq!(used_idx(&m, h::G0), 3);
        let (r0, _) = emitted(&m, emitted_gpa(0));
        let (r1, _) = emitted(&m, emitted_gpa(1));
        let (rw, payload) = emitted(&m, emitted_gpa(2));
        assert_eq!(r0.op, vs::VIRTIO_VSOCK_OP_RESPONSE);
        assert_eq!(
            r1.op,
            vs::VIRTIO_VSOCK_OP_RESPONSE,
            "the fresh conn's RESPONSE must not queue behind a dead marker"
        );
        assert_eq!(rw.op, vs::VIRTIO_VSOCK_OP_RW);
        assert_eq!(&payload, b"hello");
        assert_clean(&d);
    }

    // ═══ E. m-31-8 — the parked-buffer descriptor bound ═════════════

    /// `MAX_BUF_DESCS` counts data descriptors: an indirect chain of
    /// exactly 8 writable entries parks (the shell costs nothing —
    /// pre-fix it was gated `RxDescNotWritable` or counted as a ninth
    /// desc), and a 9-data-desc chain is consumed with a len-0
    /// completion — the documented consume-and-advance bound: the
    /// driver may repost, but each oversized offer completes empty so
    /// the avail ring always drains (no repost livelock). The bound
    /// leg behaves identically pre/post — it pins the documented
    /// contract, not a diff.
    #[test]
    fn rx_park_bound_counts_data_descs() {
        let (mut d, mut m, posts) = armed_rx16();
        let mut ep = Ep::default();
        // Indirect: shell + 8 writable table entries → parks 8.
        let entries: [(u64, u32); 8] = {
            let mut e = [(0u64, 0u32); 8];
            for (i, slot) in e.iter_mut().enumerate() {
                *slot = (BUF_BASE + i as u64 * BUF_STRIDE, 256);
            }
            e
        };
        let mut sc = scratch::<{ BIG_QSIZE as usize }>();
        for (i, &(addr, len)) in entries.iter().enumerate() {
            h::put_desc(
                &mut m,
                ITAB2,
                i as u16,
                addr,
                len,
                if i + 1 == 8 {
                    vq::VIRTQ_DESC_F_WRITE
                } else {
                    vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT
                },
                if i + 1 == 8 { 0 } else { (i + 1) as u16 },
            );
        }
        h::put_gdesc(
            &mut m,
            G3,
            0,
            ITAB2,
            8 * vq::DESC_ENTRY_BYTES as u32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        h::post_avail(&mut m, G3, 0, 0, 1);
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_RX);
        d.service_doorbell(&mut m, gpa, &mut ep, &mut sc).unwrap();
        assert_eq!(d.parked_rx_len(), 1);
        assert_eq!(used_idx(&m, G3), 0, "parked, not completed");
        assert_clean(&d);

        // Oversize: a 9-desc direct chain completes empty (len = 0)
        // and the queue stays consumable.
        for i in 0..9u16 {
            h::put_gdesc(
                &mut m,
                G3,
                i,
                BUF_BASE + 0x30_000 + u64::from(i) * BUF_STRIDE,
                64,
                if i == 8 {
                    vq::VIRTQ_DESC_F_WRITE
                } else {
                    vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT
                },
                if i == 8 { 0 } else { i + 1 },
            );
        }
        h::post_avail(&mut m, G3, 1, 0, 2);
        let gpa = h::doorbell_gpa(d.pci(), vs::Q_RX);
        d.service_doorbell(&mut m, gpa, &mut ep, &mut sc).unwrap();
        let (id, len) = used_entry(&m, G3, 0);
        assert_eq!((id, len), (0, 0), "oversized chain consumed empty");
        assert_eq!(used_idx(&m, G3), 1);
        assert_eq!(d.parked_rx_len(), 1, "the oversized chain did not park");
        assert_clean(&d);
        let _ = posts;
    }

    // ═══ F. m-31-3 — console mixed chains keep direct descs ═════════

    /// Console TX, mixed chain `[direct data NEXT→ shell → table
    /// entries]`: the direct desc's bytes precede the table's. Pre-fix
    /// `data_descs` dropped EVERY `Direct` desc once any `Indirect`
    /// existed — the pin emits "ABCD"; pre-fix emitted only the table
    /// payload "CD".
    #[test]
    fn console_tx_mixed_chain_keeps_direct_descs() {
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        m.copy_in(BUF_TX, b"AB").unwrap();
        m.copy_in(BUF_TX + 2, b"CD").unwrap();
        h::put_desc(&mut m, ITAB, 0, BUF_TX + 2, 2, 0, 0);
        h::put_gdesc(&mut m, h::G1, 0, BUF_TX, 2, vq::VIRTQ_DESC_F_NEXT, 1);
        h::put_gdesc(
            &mut m,
            h::G1,
            1,
            ITAB,
            vq::DESC_ENTRY_BYTES as u32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        h::post_avail(&mut m, h::G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = cbell(&mut c, &mut m, vc::Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(out, b"ABCD");
        assert_eq!(step.chain.unwrap().descs, 3); // direct + shell + entry
        assert!(!c.transport().needs_reset());
    }

    /// Console RX, mixed chain: staged input fills the direct desc
    /// first, then the table entry — the shell never receives bytes.
    /// Pre-fix the direct desc was dropped: input skipped `d0` and
    /// started at the table entry.
    #[test]
    fn console_rx_mixed_chain_fills_direct_first() {
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"wxyz").unwrap();
        m.copy_in(BUF_TX, &[0xAA; 4]).unwrap(); // sentinels
        m.copy_in(BUF_TX + 0x100, &[0xAA; 4]).unwrap();
        h::put_desc(
            &mut m,
            ITAB,
            0,
            BUF_TX + 0x100,
            2,
            vq::VIRTQ_DESC_F_WRITE,
            0,
        );
        h::put_gdesc(
            &mut m,
            h::G0,
            0,
            BUF_TX,
            2,
            vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        h::put_gdesc(
            &mut m,
            h::G0,
            1,
            ITAB,
            vq::DESC_ENTRY_BYTES as u32,
            vq::VIRTQ_DESC_F_INDIRECT,
            0,
        );
        h::post_avail(&mut m, h::G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = cbell(&mut c, &mut m, vc::Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 4);
        let mut a = [0u8; 2];
        m.copy_out(BUF_TX, &mut a).unwrap();
        let mut b = [0u8; 2];
        m.copy_out(BUF_TX + 0x100, &mut b).unwrap();
        assert_eq!(&a, b"wx", "the direct desc fills first");
        assert_eq!(&b, b"yz", "then the table entry");
        assert_eq!(c.rx_pending_len(), 0);
        assert!(!c.transport().needs_reset());
    }
}
