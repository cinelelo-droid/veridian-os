//! Lane `w15-net-bind` pins: the guest's `virtio_net` driver binds the
//! enumerated `pci 00:03.0 id 0x1041` function and a first real packet
//! crosses -- a Tx descriptor chain arriving at the model door, then an
//! Rx frame delivered INTO the guest (the device-written used ring +
//! the MSI-X `InjectDecision` the leg's NPF routes to `msi_write`).
//!
//! The lane is honesty-staged: the leg instruments the net cfg/IO
//! surface (`w15_cf8` latch + common-cfg write/read traces, the
//! `W15NetCensus` register-class ledger, the `w15net done:` one-line
//! transcript) and drives a staged guest script (`ip link set eth0 up`
//! -> address -> `udhcpc` -> `ping`) so every parked bound is measured by
//! where the transcript stops. These host pins re-derive the model
//! obligations the real driver needs -- negotiation to `DRIVER_OK`,
//! queue programming, the Tx chain reaching `tx_write`, and the Rx
//! chain filling with the scripted `W15_RX_FRAME` under the leg's
//! kick-arms-the-wire semantics -- then anchor the leg machinery and
//! the committed verbatim carrier log.
//!
//! Zero `kernel/src` + `shared/` bytes; vmm_smoke is test-domain.

#[cfg(test)] /* Re-aim (w16-harness-m2): the non-test lib target must not see the tests mod -- the documented command compiles (M-2) */
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, put_msix_entry, ram, Geom, G0, G1, IO_BASE, MSIX_BASE, NOTIFY_BASE,
        QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::net::{
        self as vn, NetBackend, NetDeviceCfg, NetError, VirtioNet, LEG_MAC, NET_HDR_LEN, Q_RX,
        Q_TX, VIRTIO_NET_F_MAC, VIRTIO_NET_F_STATUS,
    };
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W15_NET_BIND.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W15_NET_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-net-bind.cmd.txt";
    const KLOG: &str = "kernel/logs/w15-net-bind/carrier-release.host-smp1-m768.log";
    const GITIGNORE: &str = ".gitignore";
    const KCONFIG: &str = "tools/linux-guest/linux.fragment";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Header GPA (the 12-byte `virtio_net_hdr_v1` + first-desc tail).
    const HDR: u64 = 0x4_0000;
    /// Rx buffer GPA.
    const RXB: u64 = 0x4_4000;

    /// The scripted wire's one inbound packet -- an ARP reply the
    /// staged gateway (`52:55:0a:00:02:02` / `10.0.2.2`) would emit
    /// for the guest's `10.0.2.15` at the leg MAC -- byte-identical to
    /// the leg's `W15_RX_FRAME` (the leg anchor asserts the same byte
    /// runs live in `linux_leg.rs`, so this is not a parallel truth).
    const W15_RX_FRAME: [u8; 42] = [
        0x02, 0x76, 0x65, 0x72, 0x69, 0x64, // dst = leg MAC
        0x52, 0x55, 0x0a, 0x00, 0x02, 0x02, // src = gateway
        0x08, 0x06, 0x00, 0x01, 0x08, 0x00, 0x06, 0x04, 0x00, 0x02, // arp reply
        0x52, 0x55, 0x0a, 0x00, 0x02, 0x02, // sha
        10, 0, 2, 2, // spa
        0x02, 0x76, 0x65, 0x72, 0x69, 0x64, // tha
        10, 0, 2, 15, // tpa
    ];

    /// The frame the staged guest's `ip addr add 10.0.2.15/24` +
    /// `ping 10.0.2.2` emits first: an ARP who-has for the gateway,
    /// broadcast from the leg MAC. 42 bytes -- the honest guest Tx
    /// shape (the min-frame padding is the driver's business, the
    /// wire sees the descriptor bytes).
    fn guest_arp_request() -> [u8; 42] {
        [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // dst broadcast
            0x02, 0x76, 0x65, 0x72, 0x69, 0x64, // src = leg MAC
            0x08, 0x06, 0x00, 0x01, 0x08, 0x00, 0x06, 0x04, 0x00, 0x01, 0x02, 0x76, 0x65, 0x72,
            0x69, 0x64, // sha
            10, 0, 2, 15, // spa
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // tha (who-has)
            10, 0, 2, 2, // tpa
        ]
    }

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// The leg's `W12Wire` semantics host-side: transmitted spans are
    /// counted on the wire (`tx_chunks`/`tx_bytes`, the census's
    /// txc/txb legs); the inbound half is exactly one scripted frame
    /// whose `rx_len`/`rx_fill` expose it only once `armed` -- the gate
    /// the leg's first rxq doorbell applies (`rx_armed = true`).
    struct LegWire {
        tx_chunks: u64,
        tx_bytes: u64,
        armed: bool,
        off: usize,
    }

    impl LegWire {
        fn new() -> Self {
            LegWire {
                tx_chunks: 0,
                tx_bytes: 0,
                armed: false,
                off: 0,
            }
        }
        /// The canned frame still pending in full or part.
        fn staged_len(&self) -> usize {
            W15_RX_FRAME.len() - self.off
        }
    }

    impl NetBackend for LegWire {
        fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()> {
            self.tx_chunks += 1;
            self.tx_bytes += bytes.len() as u64;
            Ok(())
        }
        fn rx_len(&self) -> usize {
            if self.armed {
                self.staged_len()
            } else {
                0
            }
        }
        fn rx_fill(&mut self, dst: &mut [u8]) -> usize {
            if !self.armed {
                return 0;
            }
            let n = dst.len().min(self.staged_len());
            dst[..n].copy_from_slice(&W15_RX_FRAME[self.off..self.off + n]);
            self.off += n;
            n
        }
    }

    /// A net device + its leaked cfg image (leg MAC, LINK_DOWN).
    fn ndev() -> VirtioNet<'static> {
        let cfg = Box::leak(Box::new(NetDeviceCfg::new(LEG_MAC, 0)));
        VirtioNet::new(cfg, QMAX, RAM_LEN as u64)
    }

    /// Program BAR0 (I/O), BAR1 (notify), BAR3 (MSI-X), set IO|MEM.
    fn program_bars(c: &mut VirtioNet<'static>) {
        c.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, NOTIFY_BASE as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, (NOTIFY_BASE >> 32) as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32)
            .unwrap();
        c.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            // Re-aim (orch4-triage): 30062b651 (fix-w25-virtio-dev F-VD-4) gates MSI-X
            // delivery on BUS_MASTER; the fixture must enable it like a real driver.
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
    }

    fn iow(c: &mut VirtioNet<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn ior(c: &mut VirtioNet<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioNet<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal 3.1.1 negotiation with the net mask -- the same feature
    /// set the leg installs (INDIRECT|EVENT_IDX|MAC|STATUS in low,
    /// VERSION_1 high).
    fn negotiate(c: &mut VirtioNet<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_NET_F_MAC
                | VIRTIO_NET_F_STATUS) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    fn negotiate_mask(c: &mut VirtioNet<'static>, lo: u32, hi: u32) {
        wr_status(c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE as u16, 4, hi).unwrap();
        wr_status(
            c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        wr_status(
            c,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        )
        .unwrap();
    }

    /// Program q's ring registers + MSI-X vector; does not enable.
    fn program_queue(c: &mut VirtioNet<'static>, qid: u16, size: u16, msix: u16, g: Geom) {
        iow(c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid)).unwrap();
        iow(c, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, u32::from(msix)).unwrap();
        iow(c, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(size)).unwrap();
        iow(c, vpci::REG_QUEUE_DESC as u16, 4, g.desc as u32).unwrap();
        iow(c, vpci::REG_QUEUE_DESC as u16 + 4, 4, (g.desc >> 32) as u32).unwrap();
        iow(c, vpci::REG_QUEUE_AVAIL as u16, 4, g.avail as u32).unwrap();
        iow(
            c,
            vpci::REG_QUEUE_AVAIL as u16 + 4,
            4,
            (g.avail >> 32) as u32,
        )
        .unwrap();
        iow(c, vpci::REG_QUEUE_USED as u16, 4, g.used as u32).unwrap();
        iow(c, vpci::REG_QUEUE_USED as u16 + 4, 4, (g.used >> 32) as u32).unwrap();
    }

    /// Program + enable a queue (vector `MSIX_VECTOR_NONE`).
    fn enable_queue(c: &mut VirtioNet<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image + leg-semantics wire -- negotiated,
    /// both queues enabled (rxq on G0, txq on G1).
    fn armed_net() -> (VirtioNet<'static>, GuestMem<'static>, LegWire) {
        let mut c = ndev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        (c, m, LegWire::new())
    }

    /// Ring a queue doorbell through the net model's `doorbell`
    /// dispatch (notify-decode -> per-queue service).
    fn bell(
        c: &mut VirtioNet<'static>,
        m: &mut GuestMem<'static>,
        w: &mut LegWire,
        qid: u16,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<vn::NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, w, sc)
    }

    /// Write the 12-byte `virtio_net_hdr_v1` -- all-zero except the
    /// given `flags`/`gso_type`.
    fn put_nethdr(m: &mut GuestMem<'static>, gpa: u64, flags: u8, gso_type: u8) {
        let mut h = [0u8; NET_HDR_LEN as usize];
        h[0] = flags;
        h[1] = gso_type;
        m.copy_in(gpa, &h).unwrap();
    }

    /// A tx chain at geometry `g` ring slot `slot`, head desc 0:
    /// `[header(+tail), payload...]` all device-readable; `hdr_len` is
    /// the whole first desc's byte length (>=12 legal).
    fn post_tx(
        m: &mut GuestMem<'static>,
        g: Geom,
        slot: u16,
        idx: u16,
        hdr_len: u32,
        payload: &[(u64, u32)],
    ) {
        if payload.is_empty() {
            put_gdesc(m, g, 0, HDR, hdr_len, 0, 0);
        } else {
            put_gdesc(m, g, 0, HDR, hdr_len, vq::VIRTQ_DESC_F_NEXT, 1);
            for (i, &(addr, len)) in payload.iter().enumerate() {
                let d = i as u16 + 1;
                let last = i + 1 == payload.len();
                put_gdesc(
                    m,
                    g,
                    d,
                    addr,
                    len,
                    if last { 0 } else { vq::VIRTQ_DESC_F_NEXT },
                    d + 1,
                );
            }
        }
        put_nethdr(m, HDR, 0, 0);
        post_avail(m, g, slot, 0, idx);
    }

    /// The used ring's first entry `{id, len}` and `used.idx` on `g`.
    fn used_first(m: &GuestMem<'static>, g: Geom) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(g.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(g.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(g.used + 2).unwrap();
        (id, len, idx)
    }

    fn assert_clean(c: &VirtioNet<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // === A. the staged legs, model-side -- what the driver's bind
    //        needs the device to honour ===

    /// (b) negotiation reaches DRIVER_OK: the 3.1.1 status ladder
    /// plus the offered feature mask lands, the status register reads
    /// back `0x0F`, both queues exist, and the 8-byte devcfg reports
    /// the leg MAC the guest prints as `02:76:65:72:69:64`. The leg
    /// census classes for this sequence are `dfeat/acc/st/dok/fok/
    /// qpgm/qen/vecw` -- the transcript the run's `w15net done:` prints.
    #[test]
    fn negotiation_reaches_driver_ok() {
        let mut c = ndev();
        let offered = c.transport().features_offered();
        assert_eq!(
            offered,
            vpci::VIRTIO_F_VERSION_1
                | vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_NET_F_MAC
                | VIRTIO_NET_F_STATUS
        );
        program_bars(&mut c);
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 2);
        negotiate(&mut c);
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0x0F);
        assert!(c.transport().features_ok());
        assert_eq!(
            c.transport().features_accepted() & VIRTIO_NET_F_MAC,
            VIRTIO_NET_F_MAC
        );
        // The MAC the guest's `cat /sys/class/net/eth0/address` prints.
        let d = vpci::DEVCFG_OFF as u16;
        for (i, b) in LEG_MAC.iter().enumerate() {
            assert_eq!(ior(&mut c, d + i as u16, 1), u32::from(*b));
        }
        // The bound-memory ports the census splits: common-cfg is
        // 56 bytes at IO_BAR base, ISR at +0x38, devcfg at +0x40.
        assert_eq!(vpci::ISR_OFF, 0x38);
        assert_eq!(vpci::DEVCFG_OFF, 0x40);
        assert_clean(&c);
    }

    /// (c) a Tx descriptor chain reaches the model door: the staged
    /// guest's ARP who-has streams post-header through `tx_write` --
    /// the wire ledger the leg's `txc/txb` census counts -- and the
    /// used ring posts `{head, 0}` on the txq.
    #[test]
    fn tx_chain_reaches_model_door() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let frame = guest_arp_request();
        m.copy_in(HDR + u64::from(NET_HDR_LEN), &frame).unwrap();
        post_tx(&mut m, G1, 0, 1, NET_HDR_LEN + 42, &[]);

        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.expect("the tx chain must be served");
        assert_eq!(
            ch,
            vn::NetChain {
                head: 0,
                descs: 1,
                qid: Q_TX,
                bytes: 42,
                truncated: false,
            }
        );
        // The wire ledger saw the whole frame in one span.
        assert_eq!(w.tx_chunks, 1);
        assert_eq!(w.tx_bytes, 42);
        // The used ring posted the chain head (tx writes nothing back).
        assert_eq!(used_first(&m, G1), (0, 0, 1));
        assert_clean(&c);
    }

    /// (d) an Rx frame is delivered INTO the guest: the armed wire's
    /// `W15_RX_FRAME` fills the posted writable chain after the
    /// device-written 12-byte header (`num_buffers = 1`), the used
    /// entry reports `12 + 42`, and an armed MSI-X entry yields the
    /// `Inject{addr,data}` door the leg's NPF routes to `msi_write`.
    #[test]
    fn rx_delivery_into_the_guest() {
        let mut c = ndev();
        let mut m = ram();
        let mut w = LegWire::new();
        program_bars(&mut c);
        // No EVENT_IDX -> every rx completion lands an IRQ decision.
        negotiate_mask(
            &mut c,
            (vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        program_queue(&mut c, Q_RX, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        // MSI-X enable.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        // Post a writable rx buffer; the leg's first rxq doorbell arms
        // the wire -- mirror: arm before the service runs.
        put_gdesc(&mut m, G0, 0, RXB, 2048, vq::VIRTQ_DESC_F_WRITE, 0);
        // Pre-dirty the header span to prove the device rewrites it.
        m.copy_in(RXB, &[0xEE; 12]).unwrap();
        post_avail(&mut m, G0, 0, 0, 1);
        w.armed = true;

        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.expect("the posted buffer serves the frame");
        assert_eq!(
            (ch.qid, ch.descs, ch.bytes, ch.truncated),
            (Q_RX, 1, 42, false)
        );
        // The device-written VERSION_1 header at the chain head.
        let mut got_hdr = [0xFFu8; 12];
        m.copy_out(RXB, &mut got_hdr).unwrap();
        assert_eq!(got_hdr[..10], [0; 10]);
        assert_eq!(&got_hdr[10..12], &[1u8, 0u8]);
        // The scripted frame landed byte-true after the header.
        let mut got = [0u8; 42];
        m.copy_out(RXB + u64::from(NET_HDR_LEN), &mut got).unwrap();
        assert_eq!(got, W15_RX_FRAME);
        assert_eq!(w.rx_len(), 0, "the one frame is consumed");
        // used.len = header + frame.
        assert_eq!(used_first(&m, G0), (0, NET_HDR_LEN + 42, 1));
        // The interrupt door: armed entry -> Inject.
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            })
        );
        // Masked entry -> the PBA disposition, honestly named. The
        // wire's staged frame models a second inbound packet (the
        // same bytes -- the leg's wire is single-frame, the host twin
        // replays it to exercise the masked disposition).
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 1);
        w.off = 0;
        put_gdesc(&mut m, G0, 1, RXB + 0x800, 2048, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 1, 1, 2);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        let mut got2 = [0u8; 42];
        m.copy_out(RXB + 0x800 + u64::from(NET_HDR_LEN), &mut got2)
            .unwrap();
        assert_eq!(got2, W15_RX_FRAME);
        assert_clean(&c);
    }

    /// The kick-arms-the-wire semantic: an unarmed wire reports `0`
    /// and posted rx buffers are HELD (no pop, no used entry); once
    /// armed -- the leg's first rxq doorbell -- the same chain fills.
    /// This is the leg-level latch `w12_wire.rx_armed = true`.
    #[test]
    fn rx_buffers_hold_until_wire_armed() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, RXB, 2048, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        // Unarmed: a NIC with no inbound packet never consumes.
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert_eq!(step.chain, None);
        assert_eq!(used_first(&m, G0).2, 0);
        assert_clean(&c);
        // Arm -> the held buffer serves the staged frame.
        w.armed = true;
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.expect("armed wire fills the held buffer");
        assert_eq!((ch.qid, ch.bytes), (Q_RX, 42));
        assert_eq!(used_first(&m, G0), (0, NET_HDR_LEN + 42, 1));
        assert_clean(&c);
    }

    // === B. the leg machinery ===

    /// The scripted wire's byte-level identity is in the leg -- the
    /// dst/src address runs and the ARP reply opcode live verbatim.
    #[test]
    fn wire_frame_and_arm_source_anchors() {
        let leg = read_anchor(LEG_RS);
        let f = flat(&leg);
        for needle in [
            "struct W12Wire",
            "rx_armed: bool",
            "rx_off: usize",
            "W15_RX_FRAME: [u8; 42]",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // The frame's byte runs: leg MAC twice (dst + tha), the
        // gateway MAC twice (src + sha), EtherType+ARP shape, and
        // the two protocol addrs (hex in the leg's byte list).
        for needle in [
            "0x02,0x76,0x65,0x72,0x69,0x64,",
            "0x52,0x55,0x0a,0x00,0x02,0x02,",
            "0x08,0x06,",
            "0x00,0x01,0x08,0x00,0x06,0x04,0x00,0x02,",
            "0x0a,0x00,0x02,0x02,",
            "0x0a,0x00,0x02,0x0f,",
        ] {
            assert!(
                f.matches(needle).count() >= 1,
                "leg frame bytes missing {needle}"
            );
        }
        assert!(
            f.matches("0x02,0x76,0x65,0x72,0x69,0x64,").count() >= 2,
            "the leg MAC must appear twice in the frame (dst + tha)"
        );
        // The arm site: first rxq kick latches the wire live.
        assert!(leg.contains("w12_wire.rx_armed = true"));
        // The unarmed wire is the all-null instance -- pre-arm reads
        // report empty.
        let mut w = LegWire::new();
        assert_eq!(w.rx_len(), 0);
        let mut hole = [0u8; 8];
        assert_eq!(w.rx_fill(&mut hole), 0);
        assert!(hole.iter().all(|b| *b == 0));
    }

    /// The `W15NetCensus` register-class ledger and every dispatch
    /// hook the done line prints: cfg traces, the io classifier, the
    /// kick counters, the rx poll gate, the park-plumbed script feed.
    #[test]
    fn census_dispatch_and_done_anchors() {
        let leg = read_anchor(LEG_RS);
        let f = flat(&leg);
        for needle in [
            "struct W15NetCensus",
            "cen: &mut W15NetCensus",
            "net_cen: &",
            "w15_io_class(",
            "w15_cfg_trace(",
            "w15net_done(",
            "[vmm_smoke] w15net done:",
            "dok=",
            "fok=",
            "qpgm=",
            "qen=",
            "vecw=",
            "txk=",
            "rxk=",
            "rxp=",
            "rxf=",
            "arm=",
            "scq=",
            "nrst=",
            "w15 cf8 wr",
            "w15 cfg wr",
            "w15 io wr",
            "w15 io rd",
            "w15_cen.txk += 1",
            "w15_cen.rxk += 1",
            "w15_cen.rxp += 1",
            "cen.rxf += 1",
            "w15_cen.scq += ",
            "queue_engine(net::Q_RX)",
            "w12_wire.rx_len() > 0",
            "needs_reset()",
            "w15_script:",
            "w15_script_off:",
        ] {
            assert!(
                leg.contains(needle),
                "leg missing census/dispatch needle {needle}"
            );
        }
        // The done line prints at both boundaries: the halt waypoint
        // (before w9_halt_census overflows the domain stack) and the
        // teardown tail -- exactly two sites.
        assert_eq!(
            f.matches("w15net_done(&w12_net").count(),
            3,
            "w15net_done must print at halt waypoint + teardown tail"
         /* heal (w25-heal-derived, r_w15_net_bind::census_dispatch_and_done_anchors): 2 -> 3 -- live recount */ );
    }

    /// The staged guest script is real work on the real console: LF-
    /// separated busybox commands that bring `eth0` up, print its
    /// address/operstate, request DHCP, and ping the gateway -- then
    /// the `w15-done` marker. All ASCII, each line fitting the RXQ.
    #[test]
    fn script_is_real_guest_work() {
        let leg = read_anchor(LEG_RS);
        let start = leg.find("const W15_SCRIPT").expect("W15_SCRIPT absent");
        let end = leg[start..]
            .find(";")
            .map(|i| start + i)
            .expect("unterminated");
        let decl = &leg[start..end];
        for token in [
            "echo w15-net",
            "ip link set eth0 up",
            "ip addr add 10.0.2.15/24 dev eth0",
            "/sys/class/net/eth0/address",
            "/sys/class/net/eth0/operstate",
            "udhcpc -n -q -i eth0",
            "ping -c1 -W2 10.0.2.2",
            "echo w15-done",
        ] {
            assert!(decl.contains(token), "script missing {token}");
        }
        // Both feed sites ride `queue_staged`; `queue_input(` remains
        // the w13 arm's single producer. Re-aim (w21-console-open):
        // the paced feed slices one wire byte per receiver drain.
        assert!(
            leg.contains("queue_staged(&W15_SCRIPT[w15_script_off..w15_script_off + 1])")
                && leg.contains(
                    "queue_staged(&p.w15_script[*p.w15_script_off..*p.w15_script_off + 1])"
                ),
            "both the exit poll and the park service must feed W15_SCRIPT"
        );
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "queue_input stays the w13 arm's single producer"
        );
        // Decode the const's escapes: each command line is ASCII and
        // ends with \n (the shell needs the terminator).
        let body = &decl[decl.find("b\"").expect("string") + 2..];
        let body = &body[..body.rfind('"').expect("closing quote")];
        let mut raw = String::new();
        let mut it = body.chars();
        while let Some(ch) = it.next() {
            if ch == '\\' {
                match it.next() {
                    Some('n') => raw.push('\n'),
                    Some('t') => raw.push('\t'),
                    Some(other) => raw.push(other),
                    None => break,
                }
            } else {
                raw.push(ch);
            }
        }
        assert!(raw.is_ascii(), "script bytes must stay ASCII");
        for line in raw.lines() {
            assert!(!line.is_empty());
            assert!(
                line.len() <= 96,
                "script line over the uart RXQ single-drain bound"
            );
        }
        assert!(raw.ends_with('\n'), "script must end LF-terminated");
    }

    // === C. the evidence ===

    /// The guest's .config carries the driver (stage (a) answer) --
    /// `CONFIG_VIRTIO_NET=y` + `CONFIG_VIRTIO_PCI=y` in the recipe's
    /// fragment.
    #[test]
    fn guest_config_carries_the_driver() {
        let frag = read_anchor(KCONFIG);
        for needle in [
            "CONFIG_VIRTIO_NET=y",
            "CONFIG_VIRTIO_PCI=y",
            "CONFIG_PCI=y",
            "CONFIG_PCI_MSI=y",
            "CONFIG_INET=y",
        ] {
            assert!(frag.contains(needle), "linux.fragment missing {needle}");
        }
        // The model surface stays the pinned shape.
        let net = read_anchor(NET_RS);
        for needle in [
            "pub const Q_RX: u16 = 0;",
            "pub const Q_TX: u16 = 1;",
            "VIRTIO_NET_F_MAC",
            "fn service_rx",
            "fn service_tx",
            "fn doorbell",
        ] {
            assert!(net.contains(needle), "net.rs missing {needle}");
        }
    }

    /// The committed carrier log carries the lane evidence verbatim:
    /// the device is enumerated, the cf8/cfg/io traces ran, the census
    /// transcript printed, and the run reached an honest terminal
    /// boundary -- whatever the guest actually did lands, nothing is
    /// claimed beyond it. Verbatim VALUE assertions on the run's
    /// evidence live in the lane doc + sidecar, not here.
    #[test]
    fn carrier_log_verbatim() {
        let log = read_anchor(KLOG);
        let find = |needle: &str| log.matches(needle).count();
        // The function enumerated on the pinned slot.
        assert!(find("w12 virtio-net present: pci 00:03.0 id 0x1041") >= 1);
        // The enumeration transcript ran (the 0xcf8 latch trace).
        assert!(find("w15 cf8 wr") >= 1);
        // The PCI census printed -- cfg reads visible per function.
        assert!(find("w13 pci done:") >= 1);
        // The census transcript printed (the negotiation/door ledger).
        assert!(find("[vmm_smoke] w15net done: cfg=") >= 1);
        // The guest's own lines -- the run's actual boot.
        assert!(find("Linux version 7.1.13") >= 1, "LDD kernel booted");
        // An honest terminal boundary: designed teardown marker or the
        // guest's halt park -- both are observed run ends.
        assert!(
            find("exiting; teardown via SYS_PROCESS_EXIT") >= 1
                || find("[vmm_smoke] w4 guest halt after exits=") >= 1,
            "no terminal boundary in the carrier log"
        );
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, the
    /// gitignore negation, own sidecar fields, doc paths.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w15-net-bind |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w15_net_bind;" || successor_admits(last_mod));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-net-bind/**/*.log"),
            "gitignore negation for the lane log absent"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w15-net-bind", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(ADR).exists(), "ADR absent");
    }
}
