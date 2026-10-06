//! CORRECTIVE leg — lane `corr-w12-virtio-net` closing all four
//! findings of the hostile review `rev-w12-virtio-net`
//! (verdict REVISE — 0c/1M/2m/1n,
//! `docs/reviews/REVIEW_W12_VIRTIO_NET.md`, review of impl lane
//! PR #139 @`2680561f7` at the fused head `af6097509`).
//! Branched off the review head `046cdd673`.
//!
//!   * F-W12VN-REV-1 (m): the BAR3 commit max-updates the shared
//!     `w11_win_len` — `(*win_len).max(pin_gpa + 0x1000)` — so a
//!     net-then-blk commit order can no longer shrink the flat
//!     window below net's pinned MSI-X page (every net
//!     `msix_table_entry`/`set_pba_bit` was failing `MsixMem`,
//!     interrupts dead while chains still completed).
//!   * F-W12VN-REV-2 (M): `NET_HDR_LEN` is 12 — the
//!     `virtio_net_hdr_v1` (`num_buffers`, spec §5.1.6.2), not the
//!     legacy 10. `VIRTIO_F_VERSION_1` is transport-mandatory on
//!     this device (`FeaturesRejected` without it), so the 10-byte
//!     header was two bytes of corruption each direction in the
//!     only reachable negotiation mode. TX skips all 12 header
//!     bytes (the driver's `num_buffers` no longer streams to the
//!     wire as payload); RX writes the full 12-byte header with
//!     `num_buffers = 1` (every packet lands in one buffer —
//!     MRG_RXBUF is never offered) and reports
//!     `used.len = 12 + filled`; first-desc bounds are `< 12` on
//!     both queues.
//!   * F-W12VN-REV-3 (m): the rxq doorbell page routes the model —
//!     `w12_service_rx` loops `service_rx` with IRQ decisions
//!     through the inject door, the same shape as the txq arm's
//!     `w12_service`. The unconfigured-rxq routed check and a real
//!     backend's fill path are reachable from the hardware arm;
//!     under `W12Wire` the service idles and posted buffers stay
//!     held.
//!   * F-W12VN-REV-4 (n): the TRACK-U `| w12-virtio-net |` row now
//!     reads 24 tests and its stale 10-byte claims are re-aimed.
//!
//! `defect_*_w12vn_rev*` pins flip green via the artifact fixes —
//! zero edits to the review file's defect tests or the review doc.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, ram, Geom, G0, G1, IO_BASE, MSIX_BASE, NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::net::{
        NetBackend, NetDeviceCfg, NetError, NetStep, VirtioNet, LEG_MAC, NET_HDR_LEN, Q_RX, Q_TX,
        VIRTIO_NET_F_MAC, VIRTIO_NET_F_STATUS,
    };
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W12_VIRTIO_NET.md";
    const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w12_virtio_net.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W12_VIRTIO_NET.md";
    const LANE_DOC: &str = "docs/tracku/W12_VIRTIO_NET_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w12-virtio-net.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    const HDR: u64 = 0x4_0000;
    const DATA2: u64 = 0x4_2000;
    const RXB: u64 = 0x4_4000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Scripted wire, same shape as the lane/rev pin harness's
    /// `SinkNet` — the leg's `W12Wire` is the all-null instance.
    struct SinkNet {
        tx: &'static mut Vec<u8>,
        rx: &'static mut Vec<u8>,
    }

    impl SinkNet {
        fn new() -> Self {
            SinkNet {
                tx: Box::leak(Box::new(Vec::new())),
                rx: Box::leak(Box::new(Vec::new())),
            }
        }
    }

    impl NetBackend for SinkNet {
        fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()> {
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

    fn ndev() -> VirtioNet<'static> {
        let cfg = Box::leak(Box::new(NetDeviceCfg::new(LEG_MAC, 0)));
        VirtioNet::new(cfg, QMAX, RAM_LEN as u64)
    }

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

    fn iow(c: &mut VirtioNet<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn wr_status(c: &mut VirtioNet<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal §3.1.1 negotiation with the net mask — the same feature
    /// set the leg installs (INDIRECT|EVENT_IDX|MAC|STATUS +
    /// VERSION_1 — the transport's mandatory bit).
    fn negotiate(c: &mut VirtioNet<'static>) {
        wr_status(c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_NET_F_MAC
                | VIRTIO_NET_F_STATUS) as u32,
        )
        .unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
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

    fn enable_queue(c: &mut VirtioNet<'static>, qid: u16, size: u16, g: Geom) {
        iow(c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid)).unwrap();
        iow(
            c,
            vpci::REG_QUEUE_MSIX_VECTOR as u16,
            2,
            u32::from(vpci::MSIX_VECTOR_NONE),
        )
        .unwrap();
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
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image + scripted wire — negotiated, both
    /// queues enabled (rxq on G0, txq on G1).
    fn armed_net() -> (VirtioNet<'static>, GuestMem<'static>, SinkNet) {
        let mut c = ndev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        (c, m, SinkNet::new())
    }

    fn bell(
        c: &mut VirtioNet<'static>,
        m: &mut GuestMem<'static>,
        w: &mut SinkNet,
        qid: u16,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, w, sc)
    }

    /// Write an `n`-byte header image (flags/gso at bytes 0/1,
    /// `num_buffers = 1` at bytes 10-11 when n >= 12 — the VERSION_1
    /// shape a negotiated driver emits).
    fn put_nethdr_n(m: &mut GuestMem<'static>, gpa: u64, flags: u8, gso_type: u8, n: usize) {
        let mut h = vec![0u8; n];
        h[0] = flags;
        h[1] = gso_type;
        if n >= 12 {
            h[10] = 1;
        }
        m.copy_in(gpa, &h).unwrap();
    }

    /// The used ring's first entry `{id, len}` and `used.idx` on `g`.
    fn used_first(m: &GuestMem<'static>, g: Geom) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(g.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(g.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(g.used + 2).unwrap();
        (id, len, idx)
    }

    // ---- F-W12VN-REV-1 closure -------------------------------------

    /// The BAR3 commit is a max-update on the shared `w11_win_len`:
    /// the unconditional `pin_gpa + 0x1000` assign is gone, so a
    /// net-then-blk commit order can no longer shrink the window
    /// below net's pinned MSI-X page.
    #[test]
    fn corr_rev1_win_len_max_updates() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            !leg.contains("*win_len=pin_gpa+0x1000"),
            "win_len still regresses: the shared length must take max"
        );
        assert!(
            leg.contains("*win_len=(*win_len).max(pin_gpa+0x1000)"),
            "the max-update arm is absent"
        );
    }

    // ---- F-W12VN-REV-2 closure -------------------------------------

    /// TX: a 12-byte VERSION_1 header leads the chain and the wire
    /// receives the payload only — `num_buffers` is header, not
    /// frame (the const propagates to the skip).
    #[test]
    fn corr_rev2_tx_header_is_12() {
        assert_eq!(NET_HDR_LEN, 12, "the header is virtio_net_hdr_v1");
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let mut payload = [0u8; 96];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i * 3 + 0x40) as u8;
        }
        m.copy_in(DATA2, &payload).unwrap();
        // 12-byte VERSION_1 header: flags/gso zero, num_buffers=1.
        put_nethdr_n(&mut m, HDR, 0, 0, 12);
        put_gdesc(&mut m, G1, 0, HDR, 12, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 96, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        step.chain.expect("legal VERSION_1 chain must serve");
        assert_eq!(
            w.tx.len(),
            payload.len(),
            "num_buffers bytes leaked onto the wire (header still 10)"
        );
        assert_eq!(*w.tx, payload.to_vec());
    }

    /// RX: the device writes the full 12-byte VERSION_1 header —
    /// zeroed fields plus `num_buffers = 1` (MRG_RXBUF never
    /// offered) — and reports `used.len = 12 + filled`.
    #[test]
    fn corr_rev2_rx_header_is_12() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let mut pkt = [0u8; 200];
        for (i, b) in pkt.iter_mut().enumerate() {
            *b = (i * 5 + 0x33) as u8;
        }
        w.rx.extend_from_slice(&pkt);
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        m.copy_in(RXB, &[0xEE; 12]).unwrap();
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        step.chain.expect("pending packet must fill");
        let mut hdr = [0xFFu8; 12];
        m.copy_out(RXB, &mut hdr).unwrap();
        assert_eq!(hdr[..10], [0; 10], "rx header fields must be zeroed");
        assert_eq!(
            &hdr[10..12],
            &[1u8, 0u8],
            "num_buffers must be written 1 (VERSION_1)"
        );
        let mut got = [0u8; 200];
        m.copy_out(RXB + 12, &mut got).unwrap();
        assert_eq!(got, pkt, "rx payload must start after 12-byte header");
        assert_eq!(used_first(&m, G0), (0, 12 + 200, 1));
    }

    /// Bounds: a first descriptor shorter than the 12-byte VERSION_1
    /// header — e.g. the legacy 10 — rules `TxHeaderBad` on the txq
    /// and `RxHeaderBad` on the rxq, both latching NEEDS_RESET.
    #[test]
    fn corr_rev2_short_first_desc_rules() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_nethdr_n(&mut m, HDR, 0, 0, 10);
        put_gdesc(&mut m, G1, 0, HDR, 10, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        assert_eq!(
            e,
            NetError::TxHeaderBad {
                index: 0,
                writable: false,
                len: 10,
            },
            "a sub-12 first desc must rule TxHeaderBad"
        );
        assert!(c.transport().needs_reset());
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        // The bounds check sits behind a pending packet — an empty
        // wire idles before the chain pops.
        w.rx.extend_from_slice(&[0x5A; 60]);
        put_gdesc(&mut m, G0, 0, RXB, 10, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap_err();
        assert_eq!(
            e,
            NetError::RxHeaderBad {
                index: 0,
                writable: true,
                len: 10,
            },
            "a sub-12 first desc must rule RxHeaderBad"
        );
        assert!(c.transport().needs_reset());
    }

    // ---- F-W12VN-REV-3 closure -------------------------------------

    /// The rxq doorbell page routes the model: `w12_service_rx` is a
    /// real leg helper looping `service_rx`, and the `page == nb2`
    /// arm calls it — the kick's model call is no longer leg-dead.
    #[test]
    fn corr_rev3_rxq_doorbell_routes_service_rx() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains("fnw12_service_rx("),
            "w12_service_rx helper absent"
        );
        assert!(
            leg.contains(".service_rx("),
            "the model's service_rx never runs from the leg"
        );
        // The rxq page is the `else` of the txq arm inside the
        // two-page notify window. Re-aim (sweep-ext-virtq): the arm
        // now dispatches on the decoded `notify_qid` -- the rxq arm
        // is the `else` of `notify_qid == Q_TX`, not a `page ==`
        // source literal.
        assert!(
            leg.contains("ifnotify_qid==crate::virtio::net::Q_TX{")
                && leg.contains("w12_service_rx(&mutw12_net"),
            "the rxq doorbell arm lost its route"
        );
    }

    /// The routed path is live end-to-end in the model the leg now
    /// calls: `doorbell` on the rxq page's GPA runs `service_rx` —
    /// a pending packet fills the posted buffer; an unconfigured
    /// rxq still rules `NotifyUnconfiguredQueue` + NEEDS_RESET.
    #[test]
    fn corr_rev3_rxq_doorbell_service_is_live() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        w.rx.extend_from_slice(&[0x5A; 60]);
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        let ch = step.chain.expect("the rxq doorbell must serve");
        assert_eq!((ch.qid, ch.bytes, ch.truncated), (Q_RX, 60, false));
        assert_eq!(used_first(&m, G0), (0, 12 + 60, 1));

        let mut c = ndev();
        let mut m = ram();
        let mut w = SinkNet::new();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        let mut sc = scratch();
        let e = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap_err();
        assert!(
            matches!(
                e,
                NetError::Transport(VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX })
            ),
            "unconfigured rxq not routed: {e:?}"
        );
        assert!(c.transport().needs_reset());
    }

    // ---- F-W12VN-REV-4 closure -------------------------------------

    /// The TRACK-U `| w12-virtio-net |` row counts the pin file's
    /// real census (24 tests), and its stale 10-byte header claims
    /// are re-aimed to the VERSION_1 shape.
    #[test]
    fn corr_rev4_tracku_census_honest() {
        let ledger = read_anchor(TRACKU);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w12-virtio-net |"))
            .expect("lane row");
        assert!(
            !row.contains("19 tests"),
            "TRACK-U still claims 19 tests (the file has 24)"
        );
        assert!(row.contains("24 tests"), "the 24-test census is absent");
        assert!(
            !row.contains("10-byte") && !row.contains("10+filled"),
            "the row still claims the legacy header shape"
        );
    }

    // ---- defect-green re-derivation --------------------------------

    /// Zero edits to the review file's defect tests: all six
    /// `defect_*_w12vn_rev*` pins sit verbatim at this head and now
    /// hold by the artifact fixes; the review doc carries the four
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_m_w12vn_rev1_win_len_must_not_regress",
            "defect_M_w12vn_rev2_tx_header_is_12",
            "defect_M_w12vn_rev2_rx_header_is_12",
            "defect_M_w12vn_rev2_short_first_desc_rules",
            "defect_m_w12vn_rev3_rxq_doorbell_must_service",
            "defect_n_w12vn_rev4_tracku_test_count",
        ] {
            assert!(rev.contains(needle), "the review file drifted: {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W12VN-REV-1",
            "F-W12VN-REV-2",
            "F-W12VN-REV-3",
            "F-W12VN-REV-4",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
    }

    // ---- bookkeeping ------------------------------------------------

    /// TRACK-U `| w12-virtio-net-corr |` END row + lib.rs END decl +
    /// lane doc + sidecar all present; the ADR's stale 10-byte
    /// premise and "RX doorbell is a no-op" bound are gone.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKU);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w12-virtio-net-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w12_virtio_net;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w12_virtio_net;"),
            "corr decl absent"
        );
        assert!(anchor_path(LANE_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let adr = flat(&read_anchor(ADR));
        assert!(
            !adr.contains("legacy10-byte"),
            "ADR still asserts the legacy header under VERSION_1"
        );
        assert!(
            !adr.contains("RXdoorbellisano-op"),
            "ADR still claims the doorbell no-op bound"
        );
    }
}
