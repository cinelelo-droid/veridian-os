//! Lane `rev-w12-virtio-net`: the hostile independent review of
//! `w12-virtio-net` (PR #139 -> `wave1/integration`; lane head
//! `2680561f7`, wave tip `149f2e06b`, reviewed at the fused head
//! `af6097509` - PR #139 was open with a merge conflict, so the
//! review ran on the union it would land as). Verdict: **REVISE** -
//! 0 critical / 1 major / 2 minor / 1 note.
//! Review doc `docs/reviews/REVIEW_W12_VIRTIO_NET.md`.
//!
//! Green re-derivation pins cover the claims that held up: merge +
//! wire/ABI surface, the real S5.1.6 packet machine riding the
//! shared queue engine (no second virtqueue impl), the CF8/CFC
//! two-function PCI wiring at 00:03.0 id 0x1041, held-rx-buffers +
//! mem_gap + the routed-violation surface re-derived behaviorally,
//! the K-leg log verbatim needles, and bookkeeping END placement.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w12vn_rev1_win_len_must_not_regress` - the BAR3
//!   commit assigns `*win_len = pin_gpa + 0x1000` unconditionally;
//!   with both devices sharing `w11_win_len`, a net-then-blk commit
//!   order shrinks the flat window below net's pinned MSI-X page
//!   (linux_leg.rs:1019 + call sites :2323/:2341). Correct state:
//!   a non-regressing (max) update.
//! - `defect_M_w12vn_rev2_tx_header_is_12` / `_rx_header_is_12` /
//!   `_short_first_desc_rules` - `NET_HDR_LEN = 10` is spec-wrong:
//!   `VIRTIO_F_VERSION_1` is transport-mandatory (FeaturesRejected
//!   without it), and under VERSION_1 the `virtio_net_hdr` carries
//!   `num_buffers` - 12 bytes (spec S5.1.6.2). Today TX streams the
//!   two `num_buffers` bytes to the wire as payload and RX writes a
//!   10-byte header with `used.len = 10 + filled` - two bytes of
//!   corruption each direction in the only reachable negotiation
//!   mode. net.rs:80 (const), :418/:514 (bounds), :445/:540 (skip),
//!   :528/:559 (rx write + used.len).
//! - `defect_m_w12vn_rev3_rxq_doorbell_must_service` - the notify-NPF
//!   handler maps the rxq doorbell page and `continue`s without any
//!   model call (`doorbell`/`service_rx` have zero leg call sites);
//!   only `page == nb2 + 0x1000` drains txq (linux_leg.rs:2726-2780).
//!   The unconfigured-rxq routed check and any non-null backend's
//!   fill path are leg-dead.
//! - `defect_n_w12vn_rev4_tracku_test_count` - the TRACK-U row claims
//!   "19 tests"; the pin file carries 24.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, ram, Geom, G0, G1, IO_BASE, MSIX_BASE, NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::net::{
        NetBackend, NetDeviceCfg, NetError, VirtioNet, LEG_MAC, NET_CFG_LEN, NET_HDR_LEN,
        NET_PCI_ID, Q_RX, Q_TX, VIRTIO_NET_F_MAC, VIRTIO_NET_F_STATUS,
    };
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const ADR: &str = "docs/adr/W12_VIRTIO_NET.md";
    const TRACKU_DOC: &str = "docs/tracku/W12_VIRTIO_NET.md";
    const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w12_virtio_net.rs";
    const KLOG: &str = "kernel/logs/w12-virtio-net/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w12-virtio-net.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W12_VIRTIO_NET.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    const HDR: u64 = 0x4_0000;
    const DATA2: u64 = 0x4_2000;
    const RXB: u64 = 0x4_4000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Scripted wire, same shape as the lane pins' `SinkNet` - the
    /// leg's `W12Wire` is the all-null instance.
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

    /// Legal S3.1.1 negotiation with the net mask - the same feature
    /// set the leg installs (INDIRECT|EVENT_IDX|MAC|STATUS +
    /// VERSION_1 - the transport's mandatory bit).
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

    /// Armed device + RAM image + scripted wire - negotiated, both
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
    ) -> Result<crate::vmm_virtio::net::NetStep, NetError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, w, sc)
    }

    /// Write an `n`-byte header image (flags/gso at bytes 0/1,
    /// `num_buffers = 1` at bytes 10-11 when n >= 12 - the VERSION_1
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

    // === merge + surface ===

    /// Lane anchors exist at the fused head; no committed merge
    /// markers anywhere in the lane's files; the kernel surface is
    /// untouched by construction (vmm_smoke/init are test-domain -
    /// the live abi-freeze proof is in the sidecar).
    #[test]
    fn merge_surface_and_kernel_rule() {
        // Marker check is scoped to the lane's own files - the ledger
        // and lib.rs legitimately quote marker strings (audit lanes'
        // findings text names them).
        for rel in [NET_RS, LEG_RS, ADR, TRACKU_DOC, LANE_PIN] {
            let src = read_anchor(rel);
            for m in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(!src.contains(m), "{rel} carries a merge marker {m}");
            }
        }
        assert!(anchor_path(LANE_PIN).exists(), "lane pin file absent");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(ADR).exists(), "ADR absent");
        assert!(anchor_path(TRACKU_DOC).exists(), "tracku doc absent");
        assert!(anchor_path(KLOG).exists(), "carrier log absent");
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar absent");
    }

    // === device model + leg wiring ===

    /// The model is the real S5.1.6 packet machine riding the shared
    /// queue engine - no second virtqueue implementation in net.rs;
    /// the engine's own guards are present in queue.rs; every routed
    /// violation latches `set_needs_reset`.
    #[test]
    fn model_rides_shared_engine() {
        let net = flat(&read_anchor(NET_RS));
        assert!(
            net.contains("#![forbid(unsafe_code)]"),
            "net.rs dropped forbid(unsafe_code)"
        );
        // PCI id 0x1041 is a computed const: 0x1040 + VIRTIO_DEV_NET(1).
        assert!(
            net.contains("NET_PCI_ID:u16=0x1040+VIRTIO_DEV_NET")
                && net.contains("VIRTIO_DEV_NET:u16=1"),
            "PCI id drifted from 0x1041"
        );
        for n in [
            "NET_NQ:usize=2",
            "NET_CFG_LEN:usize=8",
            "VIRTIO_NET_F_MAC",
            "VIRTIO_NET_F_STATUS",
            "TxDescNotReadable",
            "TxHeaderBad",
            "TxFeatureNotNegotiated",
            "RxDescNotWritable",
            "RxHeaderBad",
            "MemGap",
            "set_needs_reset",
            "packet_descs",
            "check_gap",
            "complete_and_raise",
        ] {
            assert!(net.contains(n), "net.rs missing {n}");
        }
        // Rides the engine: uses its verbs, defines none of them.
        for verb in ["pop_avail", "complete(", "raise_queue_irq", "queue_engine"] {
            assert!(net.contains(verb), "net.rs not riding engine verb {verb}");
        }
        for banned in [
            "fnwalk_chain",
            "fnwalk_indirect",
            "fnpop_avail",
            "fnmark_visited",
        ] {
            assert!(!net.contains(banned), "net.rs forks the engine: {banned}");
        }
        let q = flat(&read_anchor(QUEUE_RS));
        for n in [
            "ChainCycle",
            "ChainTooLong",
            "BufferOutOfRange",
            "IndirectNotNegotiated",
            "NextIndex",
        ] {
            assert!(q.contains(n), "queue.rs guard {n} gone");
        }
    }

    /// The CF8/CFC bridge decodes bus0/dev3/fn0 to the net slot and
    /// the BAR0 I/O window forwards to the model on both paths -
    /// enumeration in code, not just the log line.
    #[test]
    fn pci_bridge_wiring() {
        let leg = flat(&read_anchor(LEG_RS));
        for n in [
            "W12_PCI_DEVNO",
            "PCI_CONFIG_ADDR_PORT",
            "PCI_CONFIG_DATA_PORT",
            "w11_cfg_decode",
            "w12_cfg_read",
            "w12_cfg_write",
            "W12PciDev",
            "w12_service",
            "queue_engine(net::Q_TX)",
            "vm_inject_interrupt",
            "w12_present",
            "w12_notify_map",
            "W12_NOTIFY_LEN",
            "W12_BAR3_PIN_OFF",
            "bus_in_default",
            "set_mem_gap",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // Decode routes dev 2 -> slot 0, dev 3 -> slot 1.
        assert!(
            leg.contains("PciFunc::VirtioNet,off)=>(1,off)"), /* Re-aim (sweep-w16-census): net arm is a PciFunc route arm in the fused decode */
            "net dev-to-slot decode drifted"
        );
        // The present line is emitted in code.
        assert!(
            leg.contains("w12virtio-netpresent:pci00:03.0id0x1041"),
            "present line drifted"
        );
        // The w12 census exists.
        assert!(
            leg.contains("w12done:pit_edges="), /* Re-aim (merge-sweep-w12): w12 census line renamed at fused tip */
            "w12 census line gone"
        );
    }

    /// The lane's behavioral claim re-derived at this head through
    /// the same service path the leg calls: an armed device serves a
    /// real TX chain - backend receives the frame, the used ring
    /// advances, `used.len = 0`; and the held-buffer contract:
    /// posted RX buffers survive an empty wire.
    #[test]
    fn lane_behavior_rederived() {
        // TX: 12-byte-capable first desc + payload - at this head the
        // model consumes NET_HDR_LEN(10) header bytes; pin the chain
        // mechanics (completion, ring advance), not the length.
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        let mut payload = [0u8; 64];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i * 7 + 0x21) as u8;
        }
        m.copy_in(DATA2, &payload).unwrap();
        put_nethdr_n(&mut m, HDR, 0, 0, NET_HDR_LEN as usize);
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!(ch.qid, Q_TX);
        assert_eq!(ch.bytes, 64);
        assert_eq!(used_first(&m, G1), (0, 0, 1));
        assert!(!c.transport().needs_reset(), "legal chain latched reset");

        // RX held while the wire is empty: posted buffer survives.
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, RXB, 512, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert_eq!(step.chain, None, "empty wire consumed a buffer");
        assert_eq!(used_first(&m, G0).2, 0, "used ring advanced on idle");
        // The same buffer then serves a real packet.
        w.rx.extend_from_slice(&[0xAB; 60]);
        let step = bell(&mut c, &mut m, &mut w, Q_RX, &mut sc).unwrap();
        assert!(step.chain.is_some(), "the held buffer never filled");
        assert!(!c.transport().needs_reset());

        // The unconfigured-rxq routed check exists in the model.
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

    /// A descriptor overlapping the leg-injected mem gap fails
    /// `NetError::MemGap` - re-derived at this head.
    #[test]
    fn mem_gap_cover_rederived() {
        let (mut c, mut m, mut w) = armed_net();
        let mut sc = scratch();
        c.set_mem_gap(DATA2, DATA2 + 0x1000);
        put_nethdr_n(&mut m, HDR, 0, 0, NET_HDR_LEN as usize);
        put_gdesc(&mut m, G1, 0, HDR, NET_HDR_LEN, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, DATA2, 64, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut w, Q_TX, &mut sc).unwrap_err();
        assert_eq!(e, NetError::MemGap { index: 1 });
        assert!(c.transport().needs_reset());
    }

    // === evidence verbatim ===

    /// The K-leg needles the lane cites are live-true at this head:
    /// the present line, the w9-identical park, zero w12 error lines
    /// (consistent with the parked probe), and the parked bind named
    /// honestly in the tracku doc.
    #[test]
    fn kleg_evidence_verbatim() {
        let log = read_anchor(KLOG);
        for n in [
            "w12 virtio-net present: pci 00:03.0 id 0x1041",
            "Calibrating delay loop",
        ] {
            assert!(log.contains(n), "K-log needle missing: {n}");
        }
        for bad in [
            "w12 svc err",
            "w12 notify map failed",
            "w12 bar3 map failed",
            "w12 bar3 npf",
            "virtio_net",
            "eth0",
        ] {
            assert!(!log.contains(bad), "unexpected line in K-log: {bad}");
        }
        let tracku = read_anchor(TRACKU_DOC);
        for n in ["virtio_net", "CONFIG_VIRTIO_NET=m", "initramfs"] {
            assert!(
                tracku.contains(n),
                "tracku drops the parked-probe blocker: {n}"
            );
        }
        let sidecar = read_anchor(SIDECAR);
        for n in ["BASE:", "feat/w12-virtio-net", "GATES"] {
            assert!(sidecar.contains(n), "lane sidecar missing {n}");
        }
    }

    /// Own END placement + self-admit duty, same rule every lane is
    /// held to (the predecessor END pins stay green via
    /// `successor_admits`).
    #[test]
    fn own_end_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_w12_virtio_net;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKU);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| w12-virtio-net-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        assert!(lib.contains("pub mod r_w12_virtio_net;"), "lane decl gone");
        assert!(ledger.contains("| w12-virtio-net |"), "lane row gone");
        assert!(
            lib.contains("\"r_rev_w12_virtio_net\""),
            "MODS missing review admit"
        );
        assert!(
            lib.contains("\"| w12-virtio-net-rev |\""),
            "ROWS missing review admit"
        );
    }

    // === defect pins - expected-red until a corr lane lands ===

    /// F-W12VN-REV-1: the BAR3 commit must not regress the shared
    /// flat-window length. `*win_len = pin_gpa + 0x1000`
    /// (linux_leg.rs:1019) is an unconditional assign on a variable
    /// both devices write - a net-then-blk commit order shrinks the
    /// window below net's pinned page and every subsequent
    /// `msix_table_entry` on it fails `MsixMem`. Correct state: the
    /// length may only grow (`max`).
    #[test]
    fn defect_m_w12vn_rev1_win_len_must_not_regress() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            !leg.contains("*win_len=pin_gpa+0x1000"),
            "win_len still regresses: the shared length must take max"
        );
    }

    /// F-W12VN-REV-2 (TX): under `VIRTIO_F_VERSION_1` - mandatory on
    /// this transport - the header is 12 bytes (`num_buffers` at
    /// bytes 10-11). A conformant TX chain's wire bytes start at
    /// desc0 + 12; today `skip = 10` streams the driver's
    /// `num_buffers` as payload.
    #[test]
    fn defect_M_w12vn_rev2_tx_header_is_12() {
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
        // The wire must see the payload only - num_buffers is header,
        // not frame.
        assert_eq!(
            w.tx.len(),
            payload.len(),
            "num_buffers bytes leaked onto the wire (header still 10)"
        );
        assert_eq!(*w.tx, payload.to_vec());
    }

    /// F-W12VN-REV-2 (RX): the device writes the 12-byte VERSION_1
    /// header (`num_buffers = 1` - MRG_RXBUF never offered, each
    /// packet uses one buffer) and reports `used.len = 12 + filled`.
    #[test]
    fn defect_M_w12vn_rev2_rx_header_is_12() {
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
        // The whole modern header lands: 10 zeroed fields + 1 buffer.
        let mut hdr = [0xFFu8; 12];
        m.copy_out(RXB, &mut hdr).unwrap();
        assert_eq!(hdr[..10], [0; 10], "rx header fields must be zeroed");
        assert_eq!(
            &hdr[10..12],
            &[1u8, 0u8],
            "num_buffers must be written 1 (VERSION_1)"
        );
        // Payload begins at +12 and used.len counts all of it.
        let mut got = [0u8; 200];
        m.copy_out(RXB + 12, &mut got).unwrap();
        assert_eq!(got, pkt, "rx payload must start after 12-byte header");
        assert_eq!(used_first(&m, G0), (0, 12 + 200, 1));
    }

    /// F-W12VN-REV-2 (bounds): a first descriptor shorter than the
    /// 12-byte VERSION_1 header - e.g. the legacy 10 - must rule
    /// `TxHeaderBad`/`RxHeaderBad`, not be accepted.
    #[test]
    fn defect_M_w12vn_rev2_short_first_desc_rules() {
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
    }

    /// F-W12VN-REV-3: the rxq doorbell page is gmem-mapped on NPF but
    /// no model call runs - `doorbell`/`service_rx` have zero call
    /// sites in linux_leg.rs (only the txq page drains via
    /// `w12_service`, linux_leg.rs:2770). Correct state: the rxq
    /// page's fault routes the model's doorbell/service like txq's.
    #[test]
    fn defect_m_w12vn_rev3_rxq_doorbell_must_service() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains(".doorbell(") || leg.contains(".service_rx("),
            "the model's doorbell/service_rx never runs from the leg"
        );
    }

    /// F-W12VN-REV-4: the TRACK-U row claims "19 tests"; the pin
    /// file carries 24 - the ledger text must not miscount.
    #[test]
    fn defect_n_w12vn_rev4_tracku_test_count() {
        let ledger = read_anchor(TRACKU);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w12-virtio-net |"))
            .expect("lane row");
        assert!(
            !row.contains("19 tests"),
            "TRACK-U still claims 19 tests (the file has 24)"
        );
    }
}
