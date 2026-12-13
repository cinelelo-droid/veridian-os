//! Lane `w12-virtio-net`: host pins for the virtio-net device model
//! (`crate::vmm_virtio::net`, spec §5.1; ADR `docs/adr/W12_VIRTIO_NET.md`)
//! — built on `r31_2::host` (the device-model lane's reuse surface:
//! `GuestMem` image, `Geom` queue geometry, `put_desc`/`post_avail`/
//! `put_msix_entry`), same construction as `r_w11_virtio_blk`.
//!
//! Coverage (lane row `w12-virtio-net`):
//!
//! - **identity + §5.1.4 device-cfg surface** — PCI id `0x1041`,
//!   network class, two queues (`NUM_QUEUES == 2`), the 8-byte cfg
//!   image with `mac`/`status` live, past-end reads zero, device-cfg
//!   writes the transport's defined no-op.
//! - **negotiated feature set** — offered = `TRANSPORT | MAC | STATUS`
//!   exactly; a driver requesting an unoffered bit (e.g. `CSUM`) gets
//!   spec-rejection — FEATURES_OK withheld, device clean.
//! - **transmit state machine** — all-readable chains, the 12-byte
//!   `virtio_net_hdr_v1` in the first desc (VERSION_1 is transport-
//!   mandatory), post-header payload streamed
//!   to the backend chunked, `used.len = 0`; multi-descriptor and
//!   indirect-table packets route through the shared engine.
//! - **receive state machine** — posted buffers are HELD while
//!   `rx_len() == 0` (never consumed, never zero-completed); a
//!   pending packet fills writable descs behind the VERSION_1
//!   header (`num_buffers = 1`),
//!   `used.len = 12 + filled`, truncation flagged when the packet
//!   outlives the offered space.
//! - **error paths** — every directed violation is a named
//!   [`NetError`] + `DEVICE_NEEDS_RESET` latched: writable tx desc,
//!   readable rx desc, header desc short/wrong-direction, offload
//!   flags or gso_type without negotiation, `MemGap` overlap,
//!   engine `Queue(..)` passthrough. Backend `tx` failure completes
//!   the chain silently — a completion, not a violation.
//! - **MSI-X delivery** — armed entry → `Inject{addr,data}`; masked →
//!   `Masked`.
//! - **reset recovery** — status-0 clears NEEDS_RESET; the device
//!   re-negotiates and serves.
//!
//! Evidence class H — no guest instruction ran. The K leg (guest
//! `virtio_net`/`ethN` probe line) is attempted verbatim under
//! `kernel/logs/w12-virtio-net/` or parked with its blocker named in
//! `docs/tracku/W12_VIRTIO_NET.md`.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_desc, put_gdesc, put_msix_entry, ram, Geom, G0, G1, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::net::{
        self as vn, NetBackend, NetDeviceCfg, NetError, VirtioNet, LEG_MAC, NET_CFG_LEN,
        NET_HDR_LEN, NET_PCI_ID, Q_RX, Q_TX, VIRTIO_NET_F_MAC, VIRTIO_NET_F_STATUS,
    };
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/virtio/mod.rs";
    const ADR: &str = "docs/adr/W12_VIRTIO_NET.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W12_VIRTIO_NET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w12-virtio-net.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Header GPA (the 12-byte `virtio_net_hdr_v1` + first-desc tail).
    const HDR: u64 = 0x4_0000;
    /// Second tx-payload GPA (multi-desc frames).
    const DATA2: u64 = 0x4_2000;
    /// Rx buffer GPA.
    const RXB: u64 = 0x4_4000;
    /// Indirect-table GPA.
    const ITAB: u64 = 0x5_0000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Scripted wire: transmitted spans accumulate in `tx` (fail flag
    /// turns `tx_write` into `Err(())`); `rx` is the one pending
    /// packet — `rx_len` reports its length, `rx_fill` drains it.
    /// The leg's `W12Wire` is the all-null instance of this shape.
    struct SinkNet {
        tx: &'static mut Vec<u8>,
        fail: bool,
        rx: &'static mut Vec<u8>,
    }

    impl SinkNet {
        fn new() -> Self {
            SinkNet {
                tx: Box::leak(Box::new(Vec::new())),
                fail: false,
                rx: Box::leak(Box::new(Vec::new())),
            }
        }
    }

    impl NetBackend for SinkNet {
        fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            self.tx.extend_from_slice(bytes);
            Ok(())
        }
        fn rx_len(&self) -> usize {
            self.rx.len()
        }
        fn rx_fill(&mut self, dst: &mut [u8]) -> usize {
            let n = dst.len().min(self.rx.len());
            dst[..n].copy_from_slice(&self.rx[..n]);
            self.rx.drain(..n);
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

    /// Legal §3.1.1 negotiation with the net mask (INDIRECT|EVENT_IDX|
    /// MAC|STATUS in low, VERSION_1 high) — the same feature set the
    /// leg installs.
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

    /// Armed device + RAM image + null-wire backend — negotiated,
    /// both queues enabled (rxq on G0, txq on G1).
    fn armed_net() -> (VirtioNet<'static>, GuestMem<'static>, SinkNet) {
        let mut c = ndev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        (c, m, SinkNet::new())
    }

    /// Ring a queue doorbell through the net model's `doorbell`
    /// dispatch (notify-decode → per-queue service).
    fn bell(
        c: &mut VirtioNet<'static>,
        m: &mut GuestMem<'static>,
        w: &mut SinkNet,
        qid: u16,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<vn::NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, w, sc)
    }

    /// Write the 12-byte `virtio_net_hdr_v1` — all-zero except the
    /// given `flags`/`gso_type` (`num_buffers` is TX-ignored here;
    /// `MRG_RXBUF` never offered).
    fn put_nethdr(m: &mut GuestMem<'static>, gpa: u64, flags: u8, gso_type: u8) {
        let mut h = [0u8; NET_HDR_LEN as usize];
        h[0] = flags;
        h[1] = gso_type;
        m.copy_in(gpa, &h).unwrap();
    }

    /// A clean tx chain at geometry `g` ring slot 0, head desc 0:
    /// `[header(+tail), payload...]` all device-readable.
    /// `hdr_len` is the whole first desc's byte length (≥12 legal).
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

    /// Assert a routed violation: exact error + NEEDS_RESET latched.
    fn expect_nr(c: &VirtioNet<'static>, got: NetError, want: NetError) {
        assert_eq!(got, want);
        assert!(
            c.transport().needs_reset(),
            "violation must latch NEEDS_RESET"
        );
    }

    fn assert_clean(c: &VirtioNet<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // ═══ A. identity + the §5.1.4 device-cfg surface ═══

    /// PCI identity (0x1041, network class 0x02, subsys 0x0041), two
    /// queues, and the 8-byte cfg image: `mac` = the leg's LAA,
    /// `status` = 0 (LINK_DOWN), nothing else — every gated field is
    /// absent because its feature bit is never offered.
    #[test]
    fn identity_and_devcfg() {
        let mut c = ndev();
        program_bars(&mut c);

        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(NET_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        // class 0x02 (network), subclass 0x00 (ethernet), prog_if 0.
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 1, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0x02);
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vn::VIRTIO_DEV_NET)
        );
        // rxq + txq — no controlq.
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 2);
        assert_eq!(
            c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(),
            NET_CFG_LEN as u32
        );

        let d = vpci::DEVCFG_OFF as u16;
        // mac[0..6] byte-true: the LAA 02:76:65:72:69:64 ("verid").
        for (i, b) in LEG_MAC.iter().enumerate() {
            assert_eq!(
                ior(&mut c, d + i as u16, 1),
                u32::from(*b),
                "devcfg mac byte {i} must be the leg MAC"
            );
        }
        assert_eq!(
            ior(&mut c, d, 4) & 0xFFFF,
            u32::from(LEG_MAC[0]) | u32::from(LEG_MAC[1]) << 8
        );
        // status = 0 — LINK_DOWN is the honest register state.
        assert_eq!(ior(&mut c, d + 6, 2), 0);
        // Past the region end: defined zeros, straddle keeps lanes.
        assert_eq!(ior(&mut c, d + NET_CFG_LEN as u16, 4), 0);
        assert_eq!(ior(&mut c, d + 6, 4), 0);

        // Device-cfg writes are the defined no-op.
        c.io_write(IO_BASE + d, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(ior(&mut c, d, 1), u32::from(LEG_MAC[0]));
        assert_clean(&c);
    }

    // ═══ B. the negotiated feature set ═══

    /// Offered = TRANSPORT | MAC | STATUS exactly; a driver acking an
    /// unoffered bit (VIRTIO_NET_F_CSUM = bit 0) gets FEATURES_OK
    /// withheld (spec-rejection, no NEEDS_RESET) and may repair.
    #[test]
    fn feature_set_and_negotiation() {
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
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        // Ask for an unoffered bit (VIRTIO_NET_F_CSUM = bit 0).
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE as u16, 4, 1 << 0).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
        let e = wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap_err();
        assert_eq!(e, VirtioPciError::FeaturesRejected);
        assert_eq!(
            ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1) & u32::from(vpci::STATUS_FEATURES_OK),
            0
        );
        assert_clean(&c);

        // Repair with the exact offered mask → negotiation lands.
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_NET_F_MAC
                | VIRTIO_NET_F_STATUS) as u32,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        assert!(c.transport().features_ok());
        assert_eq!(
            c.transport().features_accepted() & VIRTIO_NET_F_MAC,
            VIRTIO_NET_F_MAC
        );
        assert_eq!(
            c.transport().features_accepted() & VIRTIO_NET_F_STATUS,
            VIRTIO_NET_F_STATUS
        );
    }

    // ═══ C. the transmit state machine ═══

    /// `{hdr(12)+tail, payload}` — the post-header frame streams to
    /// the backend, `used.len = 0` (nothing written guest-side), the
    /// used ring advances with the chain head.
    #[test]
    fn tx_chain_streams_post_header_frame() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        // hdr desc carries 12-byte header + 46-byte frame start.
        let mut tail = [0u8; 46];
        for (i, b) in tail.iter_mut().enumerate() {
            *b = (i * 3 + 0x11) as u8;
        }
        m.copy_in(HDR + u64::from(NET_HDR_LEN), &tail).unwrap();
        let mut payload = [0u8; 512];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i * 7 + 0x5A) as u8;
        }
        m.copy_in(DATA2, &payload).unwrap();
        post_tx(&mut m, G1, 0, 1, NET_HDR_LEN + 46, &[(DATA2, 512)]);

        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!(
            ch,
            vn::NetChain {
                head: 0,
                descs: 2,
                qid: Q_TX,
                bytes: 46 + 512,
                truncated: false,
            }
        );
        // The wire got tail ++ payload, in order, nothing else.
        let mut want = Vec::with_capacity(46 + 512);
        want.extend_from_slice(&tail);
        want.extend_from_slice(&payload);
        assert_eq!(*w.tx, want);
        // used ring: id=head, len=0, idx advanced.
        assert_eq!(used_first(&m, G1), (0, 0, 1));
        assert_clean(&c);
    }

    /// Frame split across three payload descriptors — desc-level
    /// splitting is the engine's job, the byte stream is identical.
    #[test]
    fn tx_multi_desc_frame() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let mut p = [0u8; 96];
        for (i, b) in p.iter_mut().enumerate() {
            *b = i as u8;
        }
        m.copy_in(DATA2, &p[..32]).unwrap();
        m.copy_in(DATA2 + 0x100, &p[32..64]).unwrap();
        m.copy_in(DATA2 + 0x200, &p[64..]).unwrap();
        post_tx(
            &mut m,
            G1,
            0,
            1,
            NET_HDR_LEN,
            &[(DATA2, 32), (DATA2 + 0x100, 32), (DATA2 + 0x200, 32)],
        );
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!((ch.descs, ch.bytes), (4, 96));
        assert_eq!(*w.tx, p.to_vec());
        assert_eq!(used_first(&m, G1), (0, 0, 1));
        assert_clean(&c);
    }

    /// A fully-indirect tx chain: the ring's one descriptor is the
    /// INDIRECT shell; the packet lives in the table — the same
    /// engine machinery the blk lane pins.
    #[test]
    fn tx_via_indirect_table() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_nethdr(&mut m, HDR, 0, 0);
        let mut payload = [0u8; 64];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i + 0x40) as u8;
        }
        m.copy_in(DATA2, &payload).unwrap();
        put_desc(&mut m, ITAB, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
        put_desc(&mut m, ITAB, 1, DATA2, 64, 0, 0);
        put_gdesc(&mut m, G1, 0, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        // descs = shell + 2 table entries; bytes = post-header only.
        assert_eq!((ch.descs, ch.bytes), (3, 64));
        assert_eq!(*w.tx, payload.to_vec());
        assert_clean(&c);
    }

    /// MSI-X armed → `Inject{addr,data}`; masked entry → `Masked`
    /// (the second completion lands the PBA disposition).
    #[test]
    fn tx_msix_delivery_decision() {
        let mut c = ndev();
        let mut m = ram();
        let mut w = SinkNet::new();
        program_bars(&mut c);
        // Without EVENT_IDX every completion lands an IRQ decision.
        negotiate_mask(
            &mut c,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        program_queue(&mut c, Q_TX, QMAX, 1, G1);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        // MSI-X enable + PCI_COMMAND.MEM.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        post_tx(&mut m, G1, 0, 1, NET_HDR_LEN, &[(DATA2, 32)]);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            })
        );

        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 1);
        post_tx(&mut m, G1, 1, 2, NET_HDR_LEN, &[(DATA2, 32)]);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_clean(&c);
    }

    // ═══ D. the receive state machine ═══

    /// `rx_len() == 0` → the service yields an idle step and posted
    /// buffers are HELD: no pop, no used entry, no violation — a NIC
    /// with link down never consumes a posted buffer.
    #[test]
    fn rx_buffers_held_while_wire_empty() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert_eq!(step.chain, None);
        assert_eq!(used_first(&m, G0).2, 0);
        assert_clean(&c);
        // Held, not burned: give the wire a packet — the same chain
        // fills.
        w.rx.extend_from_slice(&[0xAB; 60]);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.expect("the held buffer serves the packet");
        assert_eq!((ch.qid, ch.bytes, ch.truncated), (Q_RX, 60, false));
        assert_eq!(used_first(&m, G0), (0, NET_HDR_LEN + 60, 1));
        assert_clean(&c);
    }

    /// A pending packet fills the posted writable chain: the
    /// VERSION_1 header at the head (zeroed fields, `num_buffers =
    /// 1`), frame bytes after it, `used.len = 12 + filled`.
    #[test]
    fn rx_packet_fills_posted_buffer() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let mut pkt = [0u8; 200];
        for (i, b) in pkt.iter_mut().enumerate() {
            *b = (i * 5 + 0x33) as u8;
        }
        w.rx.extend_from_slice(&pkt);
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        // Pre-dirty the header span to prove it is rewritten, not left.
        m.copy_in(RXB, &[0xEE; 12]).unwrap();
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!((ch.descs, ch.bytes, ch.truncated), (1, 200, false));
        let mut got_hdr = [0xFFu8; 12];
        m.copy_out(RXB, &mut got_hdr).unwrap();
        assert_eq!(
            got_hdr[..10],
            [0; 10],
            "rx header fields must be the zeroed shape"
        );
        assert_eq!(
            &got_hdr[10..12],
            &[1u8, 0u8],
            "num_buffers must be written 1 (VERSION_1)"
        );
        let mut got = [0u8; 200];
        m.copy_out(RXB + u64::from(NET_HDR_LEN), &mut got).unwrap();
        assert_eq!(got, pkt);
        assert_eq!(used_first(&m, G0), (0, NET_HDR_LEN + 200, 1));
        assert!(w.rx.is_empty(), "the packet is consumed");
        assert_clean(&c);
    }

    /// Packet longer than the offered space → `filled < want` and
    /// `truncated` on the chain; `used.len` counts what landed.
    #[test]
    fn rx_oversize_packet_truncates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.rx.extend_from_slice(&[0x77; 600]);
        // Offered space: 512-byte buffer − 12-byte header = 500.
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            (ch.bytes, ch.truncated),
            (512 - u64::from(NET_HDR_LEN), true)
        );
        assert_eq!(used_first(&m, G0), (0, 512, 1));
        assert_eq!(
            w.rx_len(),
            600 - (512 - NET_HDR_LEN as usize),
            "the undelivered tail stays"
        );
        assert_clean(&c);
    }

    /// A pending packet with NO posted buffers → idle step, packet
    /// still pending, device clean — RX never fabricates a buffer.
    #[test]
    fn rx_without_buffers_idles() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.rx.extend_from_slice(&[0x55; 64]);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert_eq!(step.chain, None);
        assert_eq!(w.rx_len(), 64, "the packet is still pending");
        assert_eq!(used_first(&m, G0).2, 0);
        assert_clean(&c);
    }

    // ═══ E. routed violations — named error + NEEDS_RESET ═══

    /// A device-writable desc on the txq → `TxDescNotReadable`.
    #[test]
    fn tx_writable_desc_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_nethdr(&mut m, HDR, 0, 0);
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G1,
            1,
            DATA2,
            64,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G1, 2, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        expect_nr(&c, e, NetError::TxDescNotReadable { index: 1 });
        // No byte reached the wire and no completion landed.
        assert!(w.tx.is_empty());
        assert_eq!(used_first(&m, G1).2, 0);
    }

    /// First tx desc is writable → the direction gate rules it
    /// `TxDescNotReadable` (writable is checked before the len gate).
    #[test]
    fn tx_header_writable_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_nethdr(&mut m, HDR, 0, 0);
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        expect_nr(&c, e, NetError::TxDescNotReadable { index: 0 });
    }

    /// First tx desc shorter than the 12-byte header → `TxHeaderBad`.
    #[test]
    fn tx_header_short_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_nethdr(&mut m, HDR, 0, 0);
        put_gdesc(&mut m, G1, 0, HDR, 8, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            NetError::TxHeaderBad {
                index: 0,
                writable: false,
                len: 8,
            },
        );
    }

    /// Header `flags != 0` (e.g. NEEDS_CSUM) or `gso_type != NONE`
    /// (e.g. TSOV4) — offload bits without a negotiated feature are
    /// a routed violation, not a silent offload.
    #[test]
    fn tx_offload_bits_violate() {
        for (flags, gso) in [(1u8, 0u8), (0, 1)] {
            let (mut c, mut m, mut w) = armed_net();
            let mut sc = scratch();
            put_nethdr(&mut m, HDR, flags, gso);
            put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
            put_gdesc(&mut m, G1, 1, DATA2, 32, 0, 0);
            post_avail(&mut m, G1, 0, 0, 1);
            let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
            expect_nr(
                &c,
                e,
                NetError::TxFeatureNotNegotiated {
                    flags,
                    gso_type: gso,
                },
            );
            assert!(w.tx.is_empty());
        }
    }

    /// A device-readable desc on the rxq → `RxDescNotWritable`
    /// (receive buffers are device-writable only). The wire needs a
    /// packet for the service to run at all.
    #[test]
    fn rx_readable_desc_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.rx.extend_from_slice(&[0x66; 32]);
        put_gdesc(&mut m, G0, 0, RXB, 512, 0, 0); // not WRITE
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap_err();
        expect_nr(&c, e, NetError::RxDescNotWritable { index: 0 });
    }

    /// First rx desc shorter than the 12-byte header → `RxHeaderBad`.
    #[test]
    fn rx_header_short_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.rx.extend_from_slice(&[0x66; 32]);
        put_gdesc(
            &mut m,
            G0,
            0,
            RXB,
            8,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            1,
        );
        put_gdesc(&mut m, G0, 1, RXB + 0x100, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            NetError::RxHeaderBad {
                index: 0,
                writable: true,
                len: 8,
            },
        );
    }

    /// A service on a queue the driver never enabled → the
    /// transport's `NotifyUnconfiguredQueue` routed through
    /// `NetError::Transport`, still latched.
    #[test]
    fn unconfigured_queue_violates() {
        let mut c = ndev();
        let mut m = ram();
        let mut w = SinkNet::new();
        program_bars(&mut c);
        negotiate(&mut c);
        // Enable only the txq; rxq stays unconfigured.
        enable_queue(&mut c, Q_TX, QMAX, G1);
        let mut sc = scratch();
        let e = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap_err();
        match e {
            NetError::Transport(VirtioPciError::NotifyUnconfiguredQueue { qid }) => {
                assert_eq!(qid, Q_RX)
            }
            other => panic!("expected NotifyUnconfiguredQueue, got {other:?}"),
        }
        assert!(c.transport().needs_reset());
    }

    /// Malformed chain (NEXT dangling past the table) is the engine's
    /// own `Queue(..)` — passthrough, still latched (transport rule).
    #[test]
    fn malformed_chain_is_engine_error() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_gdesc(
            &mut m,
            G1,
            0,
            HDR,
            NET_HDR_LEN,
            vq::VIRTQ_DESC_F_NEXT,
            0xFFFF,
        );
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        match e {
            NetError::Transport(VirtioPciError::Queue(_)) => {}
            other => panic!("expected Queue error, got {other:?}"),
        }
        assert!(c.transport().needs_reset());
    }

    /// A descriptor overlapping the leg-injected mem gap is a routed
    /// violation — the chain fails `MemGap`, never serves stand-in
    /// bytes (the linux_leg KERNEL_GPA hole's guard, same as blk's).
    #[test]
    fn desc_overlapping_mem_gap_violates() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        c.set_mem_gap(DATA2, DATA2 + 0x1000);
        put_nethdr(&mut m, HDR, 0, 0);
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        expect_nr(&c, e, NetError::MemGap { index: 1 });
    }

    // ═══ F. backend failure = completion, not violation ═══

    /// `tx_write` returning `Err(())` still completes the chain —
    /// transmit has no status byte; the drop is the wire's own
    /// accounting, never a protocol violation.
    #[test]
    fn backend_error_completes_silently() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.fail = true;
        post_tx(&mut m, G1, 0, 1, NET_HDR_LEN, &[(DATA2, 64)]);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!((ch.descs, ch.bytes), (2, 64));
        assert_eq!(used_first(&m, G1), (0, 0, 1)); // the chain completed
        assert_clean(&c);
    }

    // ═══ G. reset recovery ═══

    /// NEEDS_RESET → status-0 write clears the device; re-negotiation
    /// lands and the queues serve again.
    #[test]
    fn reset_recovers_after_violation() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        // Force a violation (writable desc on the txq).
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        assert!(bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).is_err());
        assert!(c.transport().needs_reset());

        // The driver's recovery: status-0 reset, re-negotiation,
        // queue re-program + enable.
        wr_status(&mut c, 0).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0);
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);

        post_tx(&mut m, G1, 0, 1, NET_HDR_LEN, &[(DATA2, 32)]);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 32);
        assert_clean(&c);
    }

    // ═══ H. the leg's wiring + source anchors ═══

    /// The linux_leg wiring: second-slot decode, device-generic cfg
    /// helpers + wrappers, per-device BAR3/notify legs, the txq poll,
    /// the null-wire backend, and the w12 census line.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w12_present",
            "W12PciDev",
            "w12_cfg_write",
            "w12_cfg_read",
            "w12_service",
            "queue_engine(net::Q_TX)",
            "W12_NOTIFY_LEN",
            "W12_BAR3_PIN_OFF",
            "w12_notify_map",
            "net::VirtioNet::new",
            "W12Wire",
            "set_mem_gap",
            "w11_cfg_decode",
            "[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041",
            "[vmm_smoke] w12 virtio-net NOT presented",
            "[vmm_smoke] w12 notify page gmem",
            "[vmm_smoke] w12 bar3 npf gpa=",
            "[vmm_smoke] w12 done:",
            // The blk lane's pinned surfaces are shared, not copied.
            "fn w11_cfg_write",
            "fn w11_cfg_read",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The BAR3 splices stay lane-indexed in BOTH the write (shadow
        // + pin) and read (echo) legs — the corr suite's needles,
        // re-pinned here on the generalized helper.
        let flat_leg = flat(&leg);
        for fixed in [
            "letlane=offasusize+i-CFG_BAR3_LOasusize;",
            "sh[lane]=val.to_le_bytes()[i]",
            "eff[i]=pin[lane]",
            "bytes[i]=sh[lane]",
        ] {
            assert!(flat_leg.contains(fixed), "BAR3 splice drifted: {fixed}");
        }
        for gone in [
            "sh[i]=val.to_le_bytes()[i]",
            "eff[i]=pin[i]",
            "bytes[i]=sh[i]",
        ] {
            assert!(
                !flat_leg.contains(gone),
                "misindexed splice reappeared: {gone}"
            );
        }
        let module = read_anchor(MOD_RS);
        assert!(module.contains("pub mod net;"), "virtio/mod.rs missing net");
        let net = read_anchor(NET_RS);
        for needle in [
            "NET_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_NET",
            "VIRTIO_DEV_NET: u16 = 1",
            "NET_FEATURES",
            "Q_RX: u16 = 0",
            "Q_TX: u16 = 1",
            "NET_HDR_LEN",
            "VIRTIO_NET_F_MAC",
            "VIRTIO_NET_F_STATUS",
            "fn service_tx",
            "fn service_rx",
            "fn set_mem_gap",
            "NetBackend",
            "TxDescNotReadable",
            "RxDescNotWritable",
            "TxFeatureNotNegotiated",
            "backend.rx_len() == 0",
        ] {
            assert!(net.contains(needle), "net.rs missing {needle}");
        }
    }

    /// The ADR names the decision, the contract, the rejected
    /// alternatives, and every bound verbatim — mission item 2.
    #[test]
    fn adr_names_contract_and_bounds() {
        let doc = read_anchor(ADR);
        for needle in [
            "w12-virtio-net",
            "0x1041",
            "02:76:65:72:69:64",
            "LINK_DOWN",
            "W12Wire",
            "VIRTIO_NET_F_MAC",
            "VIRTIO_NET_F_STATUS",
            "virtio-mmio",
            "e1000e",
            "CONFIG_VIRTIO_NET=m",
            "dev 3 fn 0",
        ] {
            assert!(doc.contains(needle), "ADR missing {needle}");
        }
        let flat_doc = flat(&doc);
        for needle in [
            "0xFFFF_F000",
            "probe-lookalike",
            "rewritecanneverremap",
            "eagermapfailed",
            "nosecondvirtqueueimplementation",
            "neverfabricated",
        ] {
            assert!(flat_doc.contains(needle), "ADR bound unnamed: {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w12-virtio-net |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w12_virtio_net;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w12-virtio-net", "GATES"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w12_virtio_net::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
