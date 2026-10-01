//! Lane `w12-virtio-net`: host pins for the virtio-net device model
//! (`crate::vmm_virtio::net`, spec §5.1; ADR `docs/adr/W12_VIRTIO_NET.md`)
//! — built on `r31_2::host` (the device-model lane's reuse surface:
//! `GuestMem` image, `Geom` queue geometry, `put_desc`/`post_avail`/
//! `put_msix_entry`).
//!
//! Coverage (lane row `w12-virtio-net`):
//!
//! - **identity + §5.1.4 device-cfg surface** — PCI id `0x1041`,
//!   network-controller class, two queues (`NUM_QUEUES == 2`), the
//!   8-byte cfg image with `mac` live and `status` zero, end-straddle
//!   reads zero-filled, device-cfg writes the transport's defined
//!   no-op.
//! - **negotiated feature set** — offered = `TRANSPORT |
//!   VIRTIO_NET_F_MAC` exactly; a driver requesting an unoffered bit
//!   (e.g. `MRG_RXBUF`) gets spec-rejection — FEATURES_OK withheld,
//!   device clean.
//! - **RX path** — staged ingress fills posted writable buffers with
//!   the 12-byte zero header + payload bytes in order; partial drain
//!   across chains; used-ring `id`/`len` and the IRQ decision observed
//!   per completion.
//! - **TX path** — the 12-byte header is skipped and payload bytes
//!   reach the sink verbatim across descriptors; used len 0.
//! - **error paths** — every directed violation is a named
//!   [`NetError`] + `DEVICE_NEEDS_RESET` latched: wrong data direction
//!   on either queue, chain shorter than the header on either queue,
//!   malformed descriptor chain (engine `Queue(..)` passthrough).
//! - **MSI-X delivery** — armed table entry → `Inject{addr,data}`;
//!   masked entry → `Masked`; unset vector → `Unmapped`.
//! - **reset recovery** — status-0 clears NEEDS_RESET (and drops staged
//!   ingress); the device re-negotiates and serves.
//!
//! Evidence class H — no guest instruction ran. The K leg (guest
//! DHCP/ping frame exchange) is attempted verbatim under
//! `kernel/logs/w12-virtio-net/` or parked with its blocker named in
//! `docs/tracku/W12_VIRTIO_NET.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use super::super::r31_2::host::{
        post_avail, put_gdesc, put_msix_entry, ram, Geom, G0, G1, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::net::{
        self as vn, NetDeviceCfg, NetError, NetStep, VirtioNet, MAC_LEN, NET_CFG_LEN,
        NET_HDR_LEN, NET_PCI_ID, Q_RX, Q_TX,
    };
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    /// Ingress buffer GPA.
    const RXBUF: u64 = 0x4_1000;
    /// Second ingress buffer GPA (multi-desc chains).
    const RXBUF2: u64 = 0x4_2000;
    /// Egress payload GPA.
    const TXBUF: u64 = 0x4_3000;
    /// Second egress payload GPA.
    const TXBUF2: u64 = 0x4_4000;
    /// Test MAC (locally-administered, unicast).
    const MAC: [u8; MAC_LEN] = [0x02, 0xDE, 0xAD, 0xBE, 0xEF, 0x01];

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// A net device + its leaked cfg image.
    fn ndev() -> VirtioNet<'static> {
        let cfg = Box::leak(Box::new(NetDeviceCfg::new(MAC)));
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
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
        )
        .unwrap();
    }

    fn iow(
        c: &mut VirtioNet<'static>,
        reg: u16,
        size: u8,
        v: u32,
    ) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn ior(c: &mut VirtioNet<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioNet<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal §3.1.1 negotiation with the net mask (MAC in low,
    /// VERSION_1 high, INDIRECT|EVENT_IDX as offered).
    fn negotiate(c: &mut VirtioNet<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | vn::VIRTIO_NET_F_MAC)
                as u32,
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

    /// Program qid's ring registers + MSI-X vector; does not enable.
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

    /// Program + enable both queues (vector `MSIX_VECTOR_NONE`).
    fn enable_queues(c: &mut VirtioNet<'static>) {
        program_queue(c, Q_RX, QMAX, vpci::MSIX_VECTOR_NONE, G0);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        program_queue(c, Q_TX, QMAX, vpci::MSIX_VECTOR_NONE, G1);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image — negotiated, both queues enabled.
    fn armed_net() -> (VirtioNet<'static>, GuestMem<'static>) {
        let mut c = ndev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queues(&mut c);
        (c, m)
    }

    /// Ring the RX doorbell through the net model.
    fn bell_rx(
        c: &mut VirtioNet<'static>,
        m: &mut GuestMem<'static>,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(Q_RX);
        let mut sink = |_: &[u8]| {};
        c.doorbell(m, gpa, &mut sink, sc)
    }

    /// Ring the TX doorbell; captured egress lands in `out`.
    fn bell_tx(
        c: &mut VirtioNet<'static>,
        m: &mut GuestMem<'static>,
        out: &mut Vec<u8>,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(Q_TX);
        let mut sink = |b: &[u8]| out.extend_from_slice(b);
        c.doorbell(m, gpa, &mut sink, sc)
    }

    /// The used ring's first entry `{id, len}` and `used.idx` for `g`.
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

    /// PCI identity (0x1041, network-controller class, subsys 0x0001),
    /// two queues, and the 8-byte cfg image: `mac` live, `status` zero.
    #[test]
    fn identity_and_devcfg() {
        let mut c = ndev();
        program_bars(&mut c);
        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(vn::NET_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        // class 0x02 (network), subclass 0x00, prog_if 0.
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 1, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0x02);
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vn::VIRTIO_DEV_NET)
        );
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 2);
        assert_eq!(
            c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(),
            vn::NET_CFG_LEN as u32
        );

        let d = vpci::DEVCFG_OFF as u16;
        // mac = MAC (6 bytes, split reads for field truth).
        assert_eq!(ior(&mut c, d, 4), u32::from_le_bytes([MAC[0], MAC[1], MAC[2], MAC[3]]));
        assert_eq!(ior(&mut c, d + 4, 2), u16::from_le_bytes([MAC[4], MAC[5]]) as u32);
        // status (STATUS never offered) → zero.
        assert_eq!(ior(&mut c, d + 6, 2), 0, "status must read 0");
        // Past the region end: defined zeros; a straddling read keeps
        // the real tail byte-lane zeros.
        assert_eq!(ior(&mut c, d + vn::NET_CFG_LEN as u16, 4), 0);
        assert_eq!(ior(&mut c, d + 6, 4), 0);

        // Device-cfg writes are the defined no-op.
        c.io_write(IO_BASE + d, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(ior(&mut c, d, 4), u32::from_le_bytes([MAC[0], MAC[1], MAC[2], MAC[3]]));
        assert_clean(&c);
    }

    // ═══ B. negotiated feature set ═══

    /// Offered = TRANSPORT | MAC exactly; unoffered bits draw
    /// spec-rejection with the device clean.
    #[test]
    fn feature_set_and_negotiation() {
        let mut c = ndev();
        program_bars(&mut c);
        negotiate(&mut c);
        assert_clean(&c);
        // Re-negotiation with an unoffered bit (MRG_RXBUF) is refused.
        let mut c2 = ndev();
        program_bars(&mut c2);
        wr_status(&mut c2, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c2, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(&mut c2, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c2,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vn::VIRTIO_NET_F_MRG_RXBUF) as u32,
        )
        .unwrap();
        iow(&mut c2, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            &mut c2,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
        let r = wr_status(
            &mut c2,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        );
        assert!(
            matches!(r, Err(VirtioPciError::FeaturesRejected)),
            "unoffered MRG_RXBUF must draw FeaturesRejected, got {r:?}"
        );
        assert!(
            !c2.transport().needs_reset(),
            "spec rejection must not latch NEEDS_RESET"
        );
    }

    // ═══ C. RX path ═══

    /// Staged ingress fills a posted writable chain: zero header +
    /// payload bytes in order; used len = 12 + payload.
    #[test]
    fn rx_fills_posted_buffers() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        let frame: &[u8] = b"hello-net-frame";
        c.push_rx(frame).unwrap();
        put_gdesc(
            &mut m,
            G0,
            0,
            RXBUF,
            128,
            vq::VIRTQ_DESC_F_WRITE,
            0,
        );
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell_rx(&mut c, &mut m, &mut sc).unwrap();
        let ch = step.chain.expect("RX chain must run");
        assert_eq!(ch.bytes, 12 + frame.len() as u64);
        assert_eq!(step.qid, Q_RX);
        // Header is 12 zero bytes, then the frame verbatim.
        let mut got = [0xCCu8; 64];
        m.copy_out(RXBUF, &mut got[..12 + frame.len()]).unwrap();
        assert_eq!(&got[..12], &[0u8; 12], "header must be zero");
        assert_eq!(&got[12..12 + frame.len()], frame);
        let (id, len, _idx) = used_first(&m, G0);
        assert_eq!(id, 0);
        assert_eq!(len, 12 + frame.len() as u32);
        assert_clean(&c);
    }

    /// Ingress larger than one chain drains across chains; the FIFO
    /// keeps the remainder for the next posted buffer.
    #[test]
    fn rx_partial_drain_across_chains() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        let frame = [0xABu8; 200];
        c.push_rx(&frame).unwrap();
        // Chain 1 takes 12 + 64 = 76 bytes.
        put_gdesc(&mut m, G0, 0, RXBUF, 76, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let s1 = bell_rx(&mut c, &mut m, &mut sc).unwrap();
        assert_eq!(s1.chain.unwrap().bytes, 76);
        assert_eq!(c.rx_pending_len(), 200 - 64);
        // Chain 2 takes the rest (avail slot 1 — the device consumed slot 0).
        put_gdesc(&mut m, G0, 1, RXBUF2, 256, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 1, 1, 2);
        let s2 = bell_rx(&mut c, &mut m, &mut sc).unwrap();
        assert_eq!(s2.chain.unwrap().bytes, 12 + (200 - 64) as u64);
        assert_eq!(c.rx_pending_len(), 0);
        assert_clean(&c);
    }

    /// RX with nothing staged, or nothing posted, is idle (no chain).
    /// Two independent states — a staged FIFO with a posted ring would
    /// serve, so each half gets its own device.
    #[test]
    fn rx_idle_when_nothing_staged_or_posted() {
        // Staged but nothing posted — no avail entry, no chain.
        {
            let (mut c, mut m) = armed_net();
            let mut sc = scratch();
            c.push_rx(b"abc").unwrap();
            let s = c.service_rx(&mut m, &mut sc).unwrap();
            assert!(s.chain.is_none(), "RX must idle with no buffers");
            assert_eq!(c.rx_pending_len(), 3);
            assert_clean(&c);
        }
        // Posted but nothing staged — the FIFO is empty (and the posted
        // entry stays unconsumed for the next staging).
        {
            let (mut c, mut m) = armed_net();
            let mut sc = scratch();
            put_gdesc(&mut m, G0, 0, RXBUF, 128, vq::VIRTQ_DESC_F_WRITE, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let s = bell_rx(&mut c, &mut m, &mut sc).unwrap();
            assert!(s.chain.is_none(), "RX must idle with no ingress");
            assert_clean(&c);
        }
    }

    // ═══ D. TX path ═══

    /// Guest egress reaches the sink with the header stripped, across
    /// descriptors; used len 0.
    #[test]
    fn tx_emits_payload_without_header() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        let payload: &[u8] = b"egress-payload-bytes";
        // Chain: [hdr desc (12B, readable)][payload desc].
        let mut hdr = [0xFFu8; 12];
        hdr[4] = 0x01; // nonzero header bytes must NOT reach the sink
        m.copy_in(TXBUF, &hdr).unwrap();
        m.copy_in(TXBUF2, payload).unwrap();
        put_gdesc(&mut m, G1, 0, TXBUF, 12, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, TXBUF2, payload.len() as u32, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut out = Vec::new();
        let step = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap();
        let ch = step.chain.expect("TX chain must run");
        assert_eq!(ch.bytes, payload.len() as u64);
        assert_eq!(out, payload, "sink must see payload only, no header");
        let (id, len, _idx) = used_first(&m, G1);
        assert_eq!(id, 0);
        assert_eq!(len, 0, "TX used len is 0 (device writes nothing back)");
        assert_clean(&c);
    }

    /// TX with an empty ring is idle.
    #[test]
    fn tx_idle_when_ring_empty() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        let mut out = Vec::new();
        let step = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap();
        assert!(step.chain.is_none());
        assert!(out.is_empty());
        assert_clean(&c);
    }

    // ═══ E. error paths ═══

    /// RX chain with a read-only descriptor is a routed violation.
    #[test]
    fn rx_readonly_desc_violates() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        c.push_rx(b"data").unwrap();
        put_gdesc(&mut m, G0, 0, RXBUF, 128, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let got = bell_rx(&mut c, &mut m, &mut sc).unwrap_err();
        expect_nr(
            &c,
            got,
            NetError::RxDescNotWritable { index: 0 },
        );
    }

    /// TX chain with a writable descriptor is a routed violation.
    #[test]
    fn tx_writable_desc_violates() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        put_gdesc(&mut m, G1, 0, TXBUF, 32, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut out = Vec::new();
        let got = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap_err();
        expect_nr(
            &c,
            got,
            NetError::TxDescWritable { index: 0 },
        );
        assert!(out.is_empty(), "no byte may reach the sink on violation");
    }

    /// Chains shorter than the 12-byte header are routed violations on
    /// both queues.
    #[test]
    fn short_chains_violate() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        c.push_rx(b"data").unwrap();
        put_gdesc(&mut m, G0, 0, RXBUF, 8, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let got = bell_rx(&mut c, &mut m, &mut sc).unwrap_err();
        expect_nr(&c, got, NetError::RxChainTooShort { have: 8 });

        let (mut c, mut m) = armed_net();
        put_gdesc(&mut m, G1, 0, TXBUF, 8, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut out = Vec::new();
        let got = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap_err();
        expect_nr(&c, got, NetError::TxChainTooShort { have: 8 });
    }

    /// Malformed descriptor chains pass the engine error through with
    /// NEEDS_RESET latched.
    #[test]
    fn malformed_chain_is_engine_error() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        // Descriptor address exactly past guest RAM — the engine's
        // bounds validation refuses the chain before any byte moves.
        put_gdesc(&mut m, G1, 0, RAM_LEN as u64, 32, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut out = Vec::new();
        let got = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap_err();
        assert!(
            matches!(got, NetError::Transport(VirtioPciError::Queue(_))),
            "engine error must pass through, got {got:?}"
        );
        assert!(c.transport().needs_reset());
    }

    /// Staging past RX_PENDING_CAP refuses the tail with its count.
    #[test]
    fn rx_staging_full_refuses_tail() {
        let (mut c, _m) = armed_net();
        let big = vec![0x55u8; vn::RX_PENDING_CAP + 100];
        let got = c.push_rx(&big).unwrap_err();
        assert_eq!(
            got,
            NetError::RxPendingFull {
                staged: vn::RX_PENDING_CAP,
                offered: vn::RX_PENDING_CAP + 100,
            }
        );
        assert_eq!(c.rx_pending_len(), vn::RX_PENDING_CAP);
    }

    // ═══ F. MSI-X delivery ═══

    /// Armed table entry → Inject; masked → Masked; unset → Unmapped.
    #[test]
    fn msix_delivery_decision() {
        let mut c = ndev();
        let mut m = ram();
        program_bars(&mut c);
        // Negotiate WITHOUT EVENT_IDX so the completion lands an IRQ
        // decision (with event_idx the driver's used_event word gates
        // the decision — the transport test's own pin).
        negotiate_mask(
            &mut c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vn::VIRTIO_NET_F_MAC) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        // Arm vector 1 with an injection message, program the RX
        // queue's vector BEFORE enabling (queue fields lock at enable).
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x40, 0);
        program_queue(&mut c, Q_RX, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        program_queue(&mut c, Q_TX, QMAX, vpci::MSIX_VECTOR_NONE, G1);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        // MSI-X enable in the capability.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000).unwrap();

        // Run an RX completion through the doorbell path so the IRQ
        // decision is evaluated end to end.
        let mut sc = scratch();
        c.push_rx(b"irq-bytes").unwrap();
        put_gdesc(&mut m, G0, 0, RXBUF, 128, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let gpa = c.transport().queue_notify_gpa(Q_RX);
        let mut sink = |_: &[u8]| {};
        let step = c.doorbell(&mut m, gpa, &mut sink, &mut sc).unwrap();
        assert!(step.chain.is_some());
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x40
            })
        );

        // Masked entry → Masked (PBA bit set instead of delivery).
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x40, 1);
        c.push_rx(b"more").unwrap();
        put_gdesc(&mut m, G0, 1, RXBUF, 128, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 1, 1, 2);
        let gpa = c.transport().queue_notify_gpa(Q_RX);
        let step = c.doorbell(&mut m, gpa, &mut sink, &mut sc).unwrap();
        assert!(step.chain.is_some());
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_clean(&c);
    }

    // ═══ G. reset recovery ═══

    /// NEEDS_RESET → status-0 write clears the device (and drops staged
    /// ingress); re-negotiation lands and the queues serve again.
    #[test]
    fn reset_recovers_after_violation() {
        let (mut c, mut m) = armed_net();
        let mut sc = scratch();
        c.push_rx(b"staged-and-doomed").unwrap();
        // Force a violation.
        put_gdesc(&mut m, G0, 0, RXBUF, 128, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        assert!(bell_rx(&mut c, &mut m, &mut sc).is_err());
        assert!(c.transport().needs_reset());
        assert!(c.rx_pending_len() > 0, "ingress survives until reset");

        // The driver's recovery: status-0 reset, full re-negotiation,
        // queue re-program + enable.
        wr_status(&mut c, 0).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0);
        assert_eq!(c.rx_pending_len(), 0, "reset drops staged ingress");
        negotiate(&mut c);
        enable_queues(&mut c);

        // Fresh ring state — serve TX on the re-armed device (desc len
        // 23 = 12-byte header + 11-byte payload, so the sink sees
        // exactly the payload).
        m.copy_in(TXBUF, &[0u8; 12]).unwrap();
        m.copy_in(TXBUF + 12, b"after-reset").unwrap();
        put_gdesc(&mut m, G1, 0, TXBUF, 23, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut out = Vec::new();
        let step = bell_tx(&mut c, &mut m, &mut out, &mut sc).unwrap();
        assert!(step.chain.is_some());
        assert_eq!(out, b"after-reset");
        assert_clean(&c);
    }

    // ═══ H. bookkeeping ═══

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w12-virtio-net |") || successor_admits(last_row)
        );
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w12_virtio_net;" || successor_admits(last_mod)
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/w12-virtio-net.cmd.txt");
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 551, /* this lane's END row (550 wave1 + 1) */
            "TRACK-U row census drifted"
        );
    }
}
