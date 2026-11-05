//! Phase 31.3 (p31/3-console): host pins for the virtio-console device
//! model (`crate::vmm_virtio::console`, spec §5.3) — the P31-R8 suite
//! extension for the console surface, built on `r31_2::host` (the
//! device-model lane's reuse surface: `GuestMem` image, `Geom` queue
//! geometry, `put_desc`/`post_avail`/`put_msix_entry`).
//!
//! Coverage (plan row 31.3):
//!
//! - **console-cfg bounds** — the §5.3.4 image {cols, rows,
//!   max_nr_ports = 1, emerg_wr = 0} read field-by-field through the
//!   I/O BAR, reads past the 12-byte region return defined zeros, and
//!   device-cfg writes are the transport's defined no-op.
//! - **queue packet shapes** — RX: staged input filling a chain's
//!   writable descriptors in order, partially filling a descriptor
//!   when input runs out mid-chain, spanning chains across doorbells;
//!   TX: single/multi-descriptor drains in wire order, an indirect
//!   table chain, >TX_CHUNK payloads chunked to the sink, used-ring
//!   completions with len 0.
//! - **driver-negotiated feature set** — offered = `VERSION_1 |
//!   INDIRECT_DESC | EVENT_IDX | CONSOLE_F_SIZE` exactly; MULTIPORT
//!   and EMERG_WRITE are never offered (a driver requesting them gets
//!   spec-rejection — FEATURES_OK withheld, no NEEDS_RESET).
//! - **reset path** — NEEDS_RESET recovery by the status-0 write
//!   drains staged input with the session and the device
//!   re-negotiates and serves again.
//!
//! Hostile cases appended for this surface: TX descriptor carrying
//! `WRITE`, RX descriptor missing `WRITE` (incl. mid-chain — the
//! direction gate runs before any byte moves), hostile buffer GPAs on
//! either queue, doorbell GPAs out of the notify window or inside a
//! live page but past the queue's element, doorbell on an
//! unconfigured queue, and port-protocol garbage tolerated as the
//! opaque byte stream it is (no multiport ⇒ no control-queue parser
//! exists).
//!
//! Evidence class H — no guest instruction ran; the `console=hvc0`
//! guest leg is K-parked verbatim in `kernel/logs/r31-k/NOTES.md`.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_desc, put_gdesc, put_msix_entry, ram, Geom, G0, G1, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::vmm_virtio::console::{
        self as vc, ConsoleChain, ConsoleDeviceCfg, ConsoleError, ConsoleSink, ConsoleStep,
        VirtioConsole, CONSOLE_CFG_LEN, CONSOLE_NQ, CONSOLE_PCI_ID, Q_RX, Q_TX, RX_PENDING_CAP,
        TX_CHUNK, VIRTIO_CONSOLE_F_EMERG_WRITE, VIRTIO_CONSOLE_F_MULTIPORT, VIRTIO_CONSOLE_F_SIZE,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, TableKind, ValidatedDesc, VirtqError};

    /// Test console cols/rows.
    const COLS: u16 = 80;
    /// Rows.
    const ROWS: u16 = 24;
    /// Payload buffer GPA inside the RAM image.
    const BUF: u64 = 0x4_0000;
    /// A second payload buffer.
    const BUF2: u64 = 0x4_8000;
    /// Indirect-table GPA.
    const ITAB: u64 = 0x5_0000;

    fn scratch<const N: usize>() -> [Option<ValidatedDesc>; N] {
        [None; N]
    }

    /// A capture sink — every emitted chunk lands in `out`.
    struct Cap<'a> {
        out: &'a mut Vec<u8>,
    }
    impl<'a> ConsoleSink for Cap<'a> {
        fn emit(&mut self, bytes: &[u8]) {
            self.out.extend_from_slice(bytes);
        }
    }

    /// A console device + its leaked cfg image (the borrow must be
    /// 'static like the RAM image — pins never free).
    fn cdev() -> VirtioConsole<'static> {
        cdev_with(COLS, ROWS)
    }

    fn cdev_with(cols: u16, rows: u16) -> VirtioConsole<'static> {
        let cfg = Box::leak(Box::new(ConsoleDeviceCfg::new(cols, rows)));
        VirtioConsole::new(cfg, QMAX, RAM_LEN as u64)
    }

    /// Program BAR0 (I/O), BAR1 (notify), BAR3 (MSI-X), set IO|MEM — the
    /// `host::program_bars` shape on the console's forwarding surface.
    fn program_bars(c: &mut VirtioConsole<'static>) {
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

    /// `io_write` at a common-cfg register offset.
    fn iow(
        c: &mut VirtioConsole<'static>,
        reg: u16,
        size: u8,
        v: u32,
    ) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    /// `io_read` at a common-cfg or device-cfg register offset.
    fn ior(c: &mut VirtioConsole<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioConsole<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal §3.1.1 negotiation with the console mask: SIZE + INDIRECT +
    /// EVENT_IDX in the low window, VERSION_1 high.
    fn negotiate(c: &mut VirtioConsole<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_CONSOLE_F_SIZE)
                as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    /// `host::negotiate_mask` shape on the console wrapper.
    fn negotiate_mask(c: &mut VirtioConsole<'static>, lo: u32, hi: u32) {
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

    /// Program `qid`'s ring registers + MSI-X vector; does not enable.
    fn program_queue(c: &mut VirtioConsole<'static>, qid: u16, size: u16, msix: u16, g: Geom) {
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

    /// `program_queue` (vector `MSIX_VECTOR_NONE`) + `queue_enable = 1`.
    fn enable_queue(c: &mut VirtioConsole<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// A console device: BARs programmed, negotiated, RX (G0) + TX (G1)
    /// queues enabled — the console lane's `armed`.
    fn armed_console() -> (VirtioConsole<'static>, GuestMem<'static>) {
        let mut c = cdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        (c, m)
    }

    /// Doorbell `qid` through the console model.
    fn bell(
        c: &mut VirtioConsole<'static>,
        m: &mut GuestMem<'static>,
        qid: u16,
        sink: &mut impl ConsoleSink,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<ConsoleStep, ConsoleError> {
        let gpa = c.transport().queue_notify_gpa(qid);
        c.doorbell(m, gpa, sink, sc)
    }

    /// Assert a routed violation: exact error + NEEDS_RESET latched.
    fn expect_nr(c: &VirtioConsole<'static>, got: ConsoleError, want: ConsoleError) {
        assert_eq!(got, want);
        assert!(
            c.transport().needs_reset(),
            "violation must latch NEEDS_RESET"
        );
    }

    /// Assert clean state.
    fn assert_clean(c: &VirtioConsole<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    /// Status byte still reads back through the I/O BAR.
    fn assert_alive(c: &mut VirtioConsole<'static>) {
        let rd = ior(c, vpci::REG_DEVICE_STATUS as u16, 1) as u8;
        assert_eq!(rd, c.transport().device_status());
    }

    /// Status-0 reset write; device + staging fully cleared.
    fn reset(c: &mut VirtioConsole<'static>) {
        wr_status(c, 0).unwrap();
        assert_eq!(c.transport().device_status(), 0);
        assert!(!c.transport().features_ok());
        assert!(c.transport().queue_engine(Q_RX).is_none());
        assert!(c.transport().queue_engine(Q_TX).is_none());
        assert_eq!(c.rx_pending_len(), 0, "reset drains staged input");
    }

    // ═══ A. identity + the §5.3.4 device-cfg surface ═══

    /// PCI identity (0x1043, communication-controller class, subsys
    /// 0x0043), two queues, the device-cfg cap length 12, and every cfg
    /// field — cols/rows/max_nr_ports/emerg_wr — read through the I/O
    /// BAR, including reads at/past the region end returning zeros and
    /// writes landing as the defined no-op.
    #[test]
    fn identity_and_devcfg_bounds() {
        let mut c = cdev();
        program_bars(&mut c);

        // PCI identity.
        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(CONSOLE_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        // class 0x07 (communication), subclass 0x80, prog_if 0.
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 1, 1).unwrap(), 0x80);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0x07);
        // Non-transitional subsys id = 0x0040 + virtio id.
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vc::VIRTIO_DEV_CONSOLE)
        );
        // Two queues exactly — no control queues exist.
        assert_eq!(
            ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2),
            CONSOLE_NQ as u32
        );
        // The device-cfg capability advertises CONSOLE_CFG_LEN.
        assert_eq!(
            c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(),
            CONSOLE_CFG_LEN as u32
        );

        // The §5.3.4 fields through the I/O BAR at DEVCFG_OFF.
        let d = vpci::DEVCFG_OFF as u16;
        assert_eq!(ior(&mut c, d, 2), u32::from(COLS)); // cols
        assert_eq!(ior(&mut c, d + 2, 2), u32::from(ROWS)); // rows
        assert_eq!(ior(&mut c, d + 4, 4), 1); // max_nr_ports
        assert_eq!(ior(&mut c, d + 8, 4), 0); // emerg_wr (never offered)

        // Reads at/past the region end are defined zeros (the
        // transport's `device_cfg.get(d).unwrap_or(0)`), not faults.
        assert_eq!(ior(&mut c, d + CONSOLE_CFG_LEN as u16, 4), 0);
        // A read straddling the region edge keeps the real tail bytes
        // then zeros (emerg_wr is already 0 — use a sized cfg to see it).
        let mut c2 = cdev_with(0xFFFF, 0xFFFF);
        program_bars(&mut c2);
        // cols/rows = 0xFFFF: straddle read at cols+0 covers it.
        assert_eq!(ior(&mut c2, d, 4), 0xFFFF_FFFF);
        // Past-the-end straddle: bytes ≥ cfg end are zero.
        assert_eq!(ior(&mut c2, d + 10, 4) & 0xFFFF_0000, 0);

        // A port outside the I/O window is unroutable — named error,
        // device clean.
        let e = c.io_read(IO_BASE + 0x100, 1).unwrap_err();
        assert_eq!(
            e,
            VirtioPciError::IoPortOutOfRange {
                port: IO_BASE + 0x100
            }
        );
        assert_clean(&c);

        // Device-cfg writes are the defined no-op — fields unchanged.
        c.io_write(IO_BASE + d, 2, 0xFFFF).unwrap();
        c.io_write(IO_BASE + d + 8, 4, 0x4141_4141).unwrap();
        assert_eq!(ior(&mut c, d, 2), u32::from(COLS));
        assert_eq!(ior(&mut c, d + 8, 4), 0);
        assert_clean(&c);
    }

    // ═══ B. the negotiated feature set ═══

    /// Offered = TRANSPORT | SIZE exactly: MULTIPORT and EMERG_WRITE are
    /// never on the wire; a driver requesting either gets spec-rejection
    /// — FEATURES_OK withheld, device clean — and may repair the mask.
    #[test]
    fn feature_set_and_negotiation() {
        let c = cdev();
        let offered = c.transport().features_offered();
        assert_eq!(
            offered,
            vpci::VIRTIO_F_VERSION_1
                | vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_CONSOLE_F_SIZE
        );
        assert_eq!(offered & VIRTIO_CONSOLE_F_MULTIPORT, 0);
        assert_eq!(offered & VIRTIO_CONSOLE_F_EMERG_WRITE, 0);
        assert_eq!(offered & vpci::VIRTIO_F_RING_PACKED, 0);

        // Both windows read back through the I/O BAR.
        let mut c = cdev();
        program_bars(&mut c);
        iow(&mut c, vpci::REG_DEVICE_FEATURE_SELECT as u16, 4, 0).unwrap();
        let lo = ior(&mut c, vpci::REG_DEVICE_FEATURE as u16, 4);
        assert_eq!(
            lo,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_CONSOLE_F_SIZE)
                as u32
        );
        iow(&mut c, vpci::REG_DEVICE_FEATURE_SELECT as u16, 4, 1).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_FEATURE as u16, 4), 1);

        // MULTIPORT requested → FeaturesRejected, FEATURES_OK withheld,
        // no NEEDS_RESET (spec rejection, not a violation).
        let mut c = cdev();
        program_bars(&mut c);
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_CONSOLE_F_MULTIPORT) as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
        let e = wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap_err();
        assert_eq!(e, VirtioPciError::FeaturesRejected);
        assert_clean(&c);
        assert!(!c.transport().features_ok());
        // Repair the mask (drop MULTIPORT, add SIZE) → FOK accepts.
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_CONSOLE_F_SIZE) as u32,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        assert!(c.transport().features_ok());
        assert_eq!(
            c.transport().features_accepted(),
            vpci::VIRTIO_F_VERSION_1 | vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_CONSOLE_F_SIZE
        );

        // EMERG_WRITE alone is equally rejected; transport-only accepts.
        let mut c = cdev();
        program_bars(&mut c);
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            VIRTIO_CONSOLE_F_EMERG_WRITE as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
        let e = wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap_err();
        assert_eq!(e, VirtioPciError::FeaturesRejected);
        assert_clean(&c);
    }

    // ═══ C. TX — guest output drained to the sink ═══

    /// The happy path: a single-desc TX chain emits its bytes in order
    /// and completes with used len 0; a multi-descriptor chain and an
    /// indirect-table chain drain the same way; a >TX_CHUNK payload
    /// reaches the sink intact; an empty ring returns an idle step.
    #[test]
    fn tx_drain_packet_shapes() {
        // Single descriptor.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        m.copy_in(BUF, b"hello hvc0").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 10, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(
            step.chain,
            Some(ConsoleChain {
                head: 0,
                descs: 1,
                bytes: 10
            })
        );
        assert_eq!(out, b"hello hvc0");
        // The chain completed with used.len = 0 (TX writes nothing back).
        let (id, len) = c
            .transport()
            .queue_engine(Q_TX)
            .unwrap()
            .used_ring(&m, 0)
            .unwrap();
        assert_eq!((id, len), (0, 0));
        assert_eq!(
            c.transport().queue_engine(Q_TX).unwrap().used_published(),
            1
        );
        assert_clean(&c);

        // Multi-descriptor chain — wire order preserved.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        m.copy_in(BUF, b"aaa").unwrap();
        m.copy_in(BUF2, b"bbb").unwrap();
        m.copy_in(BUF2 + 0x100, b"ccc").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 3, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, BUF2, 3, vq::VIRTQ_DESC_F_NEXT, 2);
        put_gdesc(&mut m, G1, 2, BUF2 + 0x100, 3, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 9);
        assert_eq!(step.chain.unwrap().descs, 3);
        assert_eq!(out, b"aaabbbccc");

        // Indirect chain — the shell's flags don't gate direction; the
        // table entries drain.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        m.copy_in(BUF, b"indirect-body").unwrap();
        put_desc(&mut m, ITAB, 0, BUF, 13, 0, 0);
        put_gdesc(&mut m, G1, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(out, b"indirect-body");
        assert_eq!(step.chain.unwrap().descs, 2); // shell + 1 entry

        // Payload larger than TX_CHUNK streams whole.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        let payload: Vec<u8> = (0..(TX_CHUNK * 3 + 17) as u32)
            .map(|i| (i % 251) as u8)
            .collect();
        m.copy_in(BUF, &payload).unwrap();
        put_gdesc(&mut m, G1, 0, BUF, payload.len() as u32, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(out, payload);

        // Empty ring → idle step, not an error.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(
            step,
            ConsoleStep {
                qid: Q_TX,
                chain: None,
                irq: None
            }
        );
    }

    /// Port-protocol bytes are an opaque stream — non-UTF8, NULs, and
    /// escape sequences all drain verbatim; no parser exists to exploit.
    /// A zero-length descriptor emits nothing and still completes.
    #[test]
    fn tx_opaque_stream_and_zero_len() {
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        let blob: Vec<u8> = (0..=255u8).collect();
        m.copy_in(BUF, &blob).unwrap();
        m.copy_in(BUF2, b"\x1b[31m\x00\xff\xfe").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 256, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, BUF2, 8, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        let mut want = blob;
        want.extend_from_slice(b"\x1b[31m\x00\xff\xfe");
        assert_eq!(out, want);
        assert_clean(&c);

        // Zero-length descriptor mid-chain: legal, contributes nothing.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        m.copy_in(BUF, b"AB").unwrap();
        m.copy_in(BUF + 2, b"C").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 2, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G1, 1, BUF2, 0, vq::VIRTQ_DESC_F_NEXT, 2);
        put_gdesc(&mut m, G1, 2, BUF + 2, 1, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(out, b"ABC");
        assert_eq!(step.chain.unwrap().descs, 3);
        assert_clean(&c);
    }

    // ═══ D. TX hostilities — the port protocol pins the direction ═══

    /// A `WRITE` descriptor on the transmitq — direct or inside an
    /// indirect table — is `TxDescWritable` + NEEDS_RESET before any
    /// byte reaches the sink. Hostile buffer GPAs are the engine's
    /// `BufferOutOfRange` + NEEDS_RESET.
    #[test]
    fn tx_direction_hostilities() {
        // WRITE flag on TX.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        put_gdesc(&mut m, G1, 0, BUF, 0x10, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(&c, e, ConsoleError::TxDescWritable { index: 0 });
        assert_eq!(out.len(), 0, "no byte emitted before the gate");
        assert_alive(&mut c);
        reset(&mut c);

        // WRITE inside an indirect table — the shell is skipped, the
        // table entry is checked.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        put_desc(&mut m, ITAB, 0, BUF, 0x10, vq::VIRTQ_DESC_F_WRITE, 0);
        put_gdesc(&mut m, G1, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(&c, e, ConsoleError::TxDescWritable { index: 0 });
        assert_eq!(out.len(), 0);

        // Hostile buffer GPA on TX → Queue(BufferOutOfRange) + NR.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        put_gdesc(&mut m, G1, 0, RAM_LEN as u64, 0x10, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            ConsoleError::Transport(VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                table: TableKind::Direct,
                index: 0,
            })),
        );
        assert_eq!(out.len(), 0);
    }

    // ═══ E. RX — staged input fills posted writable buffers ═══

    /// The receiveq: staged input lands in the chain's writable
    /// descriptors in order (a short tail partially fills the last
    /// touched descriptor), completes with the byte count, drains the
    /// FIFO, and evaluates the interrupt. Input spanning chains drains
    /// across doorbells; an RX doorbell with nothing staged consumes
    /// nothing.
    #[test]
    fn rx_fill_packet_shapes() {
        // Simple fill — one descriptor, all input fits.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"guest-in").unwrap();
        put_gdesc(&mut m, G0, 0, BUF, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(
            step.chain,
            Some(ConsoleChain {
                head: 0,
                descs: 1,
                bytes: 8
            })
        );
        let mut got = [0u8; 8];
        m.copy_out(BUF, &mut got).unwrap();
        assert_eq!(&got, b"guest-in");
        let (id, len) = c
            .transport()
            .queue_engine(Q_RX)
            .unwrap()
            .used_ring(&m, 0)
            .unwrap();
        assert_eq!((id, len), (0, 8));
        assert_eq!(c.rx_pending_len(), 0);
        assert_clean(&c);

        // Chunk boundaries: input spills across two descriptors, the
        // second partially filled.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"0123456789").unwrap(); // 10 bytes
        put_gdesc(
            &mut m,
            G0,
            0,
            BUF,
            4,
            vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        put_gdesc(&mut m, G0, 1, BUF2, 16, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 10);
        let mut a = [0u8; 4];
        m.copy_out(BUF, &mut a).unwrap();
        let mut b = [0u8; 6];
        m.copy_out(BUF2, &mut b).unwrap();
        assert_eq!(&a, b"0123");
        assert_eq!(&b, b"456789");
        // used.len reports the total written across the chain.
        let (_, len) = c
            .transport()
            .queue_engine(Q_RX)
            .unwrap()
            .used_ring(&m, 0)
            .unwrap();
        assert_eq!(len, 10);

        // Input spanning chains: two posted buffers, input drained
        // across two service calls.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"ABCDEF").unwrap();
        put_gdesc(&mut m, G0, 0, BUF, 2, vq::VIRTQ_DESC_F_WRITE, 0);
        put_gdesc(&mut m, G0, 1, BUF2, 8, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        post_avail(&mut m, G0, 1, 1, 2);
        let mut sc = scratch::<8>();
        let s1 = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(s1.chain.unwrap().bytes, 2); // chain 1's capacity
        assert_eq!(c.rx_pending_len(), 4);
        let s2 = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(s2.chain.unwrap().bytes, 4);
        assert_eq!(c.rx_pending_len(), 0);
        let mut a = [0u8; 2];
        m.copy_out(BUF, &mut a).unwrap();
        let mut b = [0u8; 4];
        m.copy_out(BUF2, &mut b).unwrap();
        assert_eq!(&a, b"AB");
        assert_eq!(&b, b"CDEF");

        // Doorbell with nothing staged: no pop, cursors untouched.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        put_gdesc(&mut m, G0, 0, BUF, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let step = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(
            step,
            ConsoleStep {
                qid: Q_RX,
                chain: None,
                irq: None
            }
        );
        assert_eq!(c.transport().queue_engine(Q_RX).unwrap().last_avail(), 0);
        assert_eq!(
            c.transport().queue_engine(Q_RX).unwrap().used_published(),
            0
        );
        // Now stage input — the same posted buffer drains it.
        c.push_rx(b"x").unwrap();
        let step = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 1);
        assert_clean(&c);
    }

    /// RX hostilities: a read-only descriptor in a receiveq chain is
    /// `RxDescNotWritable` + NEEDS_RESET with zero bytes written; the
    /// staging FIFO refuses overflow with the staged/offered counts; a
    /// hostile buffer GPA is the engine's `BufferOutOfRange`.
    #[test]
    fn rx_direction_and_staging_hostilities() {
        // Non-writable desc on RX.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"input").unwrap();
        m.copy_in(BUF, &[0xAA; 16]).unwrap(); // sentinel: untouched RAM
        put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0); // no WRITE flag
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(&c, e, ConsoleError::RxDescNotWritable { index: 0 });
        let mut got = [0xAAu8; 8];
        m.copy_out(BUF, &mut got).unwrap();
        assert_eq!(&got, &[0xAA; 8], "no byte written before the gate");
        // Staged input survives the violation (the chain never ran).
        assert_eq!(c.rx_pending_len(), 5);

        // Mid-chain violation — the gate checks the whole chain first.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"0123456789").unwrap();
        m.copy_in(BUF, &[0xAA; 8]).unwrap(); // sentinel on desc 0
        put_gdesc(
            &mut m,
            G0,
            0,
            BUF,
            4,
            vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        put_gdesc(&mut m, G0, 1, BUF2, 8, 0, 0); // desc 1 not writable
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(&c, e, ConsoleError::RxDescNotWritable { index: 1 });
        let mut got = [0xAAu8; 4];
        m.copy_out(BUF, &mut got).unwrap();
        assert_eq!(&got, &[0xAA; 4], "desc 0 untouched — gate precedes fill");
        assert_eq!(c.rx_pending_len(), 10);

        // FIFO overflow: stage to the cap, then one more byte refuses
        // with the typed error and keeps what fit.
        let mut c = cdev();
        let full = vec![0x55u8; RX_PENDING_CAP];
        assert_eq!(c.push_rx(&full).unwrap(), RX_PENDING_CAP);
        assert_eq!(c.rx_pending_len(), RX_PENDING_CAP);
        let e = c.push_rx(b"!").unwrap_err();
        assert_eq!(
            e,
            ConsoleError::RxPendingFull {
                staged: 0,
                offered: 1
            }
        );
        // A partial offer stages what fits and reports the short count.
        let mut c2 = cdev();
        c2.push_rx(&vec![0x11; RX_PENDING_CAP - 4]).unwrap();
        let e = c2.push_rx(&[0x22; 8]).unwrap_err();
        assert_eq!(
            e,
            ConsoleError::RxPendingFull {
                staged: 4,
                offered: 8
            }
        );
        assert_eq!(c2.rx_pending_len(), RX_PENDING_CAP);

        // Hostile buffer GPA on RX → Queue(BufferOutOfRange) + NR.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        c.push_rx(b"in").unwrap();
        put_gdesc(
            &mut m,
            G0,
            0,
            RAM_LEN as u64,
            0x10,
            vq::VIRTQ_DESC_F_WRITE,
            0,
        );
        post_avail(&mut m, G0, 0, 0, 1);
        let mut sc = scratch::<8>();
        let e = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            ConsoleError::Transport(VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                table: TableKind::Direct,
                index: 0,
            })),
        );
    }

    // ═══ F. doorbell routing on the console's two queues ═══

    /// The notify window is exactly two pages: qid ≥ 2 and in-page
    /// offsets past the 4-byte element are `NotifyGpaOutOfRange`
    /// (unroutable — device clean); a doorbell on a never-enabled queue
    /// is `NotifyUnconfiguredQueue` + NEEDS_RESET.
    #[test]
    fn doorbell_routing_hostilities() {
        // GPA past the two-queue window → clean refusal.
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        let bad = c.transport().notify_bar_base() + 2 * u64::from(vpci::NOTIFY_MULTIPLIER);
        let e = c
            .doorbell(&mut m, bad, &mut Cap { out: &mut out }, &mut scratch::<8>())
            .unwrap_err();
        assert_eq!(
            e,
            ConsoleError::Transport(VirtioPciError::NotifyGpaOutOfRange { gpa: bad })
        );
        assert_clean(&c);

        // Inside q0's page but past its 4-byte element → out of range.
        let bad = c.transport().queue_notify_gpa(Q_RX) + 4;
        let e = c
            .doorbell(&mut m, bad, &mut Cap { out: &mut out }, &mut scratch::<8>())
            .unwrap_err();
        assert_eq!(
            e,
            ConsoleError::Transport(VirtioPciError::NotifyGpaOutOfRange { gpa: bad })
        );
        assert_clean(&c);

        // TX enabled, RX never configured → doorbell on Q_RX is the
        // routed violation.
        let mut c = cdev();
        let mut m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        let mut out = Vec::new();
        c.push_rx(b"data").unwrap();
        let e = bell(
            &mut c,
            &mut m,
            Q_RX,
            &mut Cap { out: &mut out },
            &mut scratch::<8>(),
        )
        .unwrap_err();
        expect_nr(
            &c,
            e,
            ConsoleError::Transport(VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX }),
        );
    }

    // ═══ G. the reset path ═══

    /// NEEDS_RESET recovery: the status-0 write is the sole recovery,
    /// it drains staged input with the session, and the device
    /// re-negotiates + serves both queues again — resettable by
    /// construction.
    #[test]
    fn reset_path_and_recovery() {
        let (mut c, mut m) = armed_console();
        let mut out = Vec::new();
        // Stage input, then drive a violation to NEEDS_RESET.
        c.push_rx(b"pending-input").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 0x10, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let mut sc = scratch::<8>();
        bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap_err();
        assert!(c.transport().needs_reset());
        // Non-reset writes are refused while the device-owned bit stands.
        let e = iow(&mut c, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap_err();
        assert_eq!(e, VirtioPciError::DeviceNeedsReset);
        // Reset.
        reset(&mut c);
        assert_alive(&mut c);
        // Re-negotiate + re-enable; both queues serve again.
        negotiate(&mut c);
        enable_queue(&mut c, Q_RX, QMAX, G0);
        enable_queue(&mut c, Q_TX, QMAX, G1);
        m.copy_in(BUF2, b"post-reset").unwrap();
        put_gdesc(&mut m, G1, 0, BUF2, 10, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 10);
        assert_eq!(out.len(), 10); // nothing reached the sink pre-reset
        c.push_rx(b"again").unwrap();
        put_gdesc(&mut m, G0, 0, BUF, 8, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, Q_RX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 5);
        assert_clean(&c);
    }

    // ═══ H. interrupt plumbing through the model ═══

    /// The completion path consults EVENT_IDX suppression before
    /// producing an `InjectDecision`: a `used_event` inside the window
    /// yields the MSI-X message; outside it the step reports
    /// `irq: None` and ISR is not raised.
    #[test]
    fn interrupt_decisions_through_the_model() {
        let mut c = cdev();
        let mut m = ram();
        program_bars(&mut c);
        c.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
        negotiate(&mut c);
        // TX queue with vector 1, RX with vector 2.
        program_queue(&mut c, Q_TX, QMAX, 1, G1);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        program_queue(&mut c, Q_RX, QMAX, 2, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        // MSI-X on; table entries 1 (TX) and 2 (RX) programmed.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_2000, 0x21, 0);
        put_msix_entry(&mut m, MSIX_BASE, 2, 0xFEE0_3000, 0x22, 0);
        let mut out = Vec::new();
        let mut sc = scratch::<8>();

        // used_event inside the window → the completion raises the
        // queue interrupt and the step carries the injection decision.
        // EVENT_IDX is negotiated; set avail-ring used_event = 0.
        let ue = c
            .transport()
            .queue_engine(Q_TX)
            .unwrap()
            .layout()
            .used_event_gpa();
        m.write_obj_unaligned::<u16>(ue, 0).unwrap();
        m.copy_in(BUF, b"irq").unwrap();
        put_gdesc(&mut m, G1, 0, BUF, 3, 0, 0);
        post_avail(&mut m, G1, 0, 0, 1);
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_2000,
                data: 0x21
            })
        );
        assert_eq!(c.transport().isr() & vpci::ISR_QUEUE, vpci::ISR_QUEUE);

        // used_event far outside the window → suppressed: irq None,
        // ISR untouched by this completion (clear it first).
        ior(&mut c, vpci::ISR_OFF as u16, 1); // ISR clears on read
        m.write_obj_unaligned::<u16>(ue, 0x8000).unwrap();
        m.copy_in(BUF + 3, b"irq").unwrap();
        put_gdesc(&mut m, G1, 1, BUF + 3, 3, 0, 0);
        post_avail(&mut m, G1, 1, 1, 2);
        let step = bell(&mut c, &mut m, Q_TX, &mut Cap { out: &mut out }, &mut sc).unwrap();
        assert_eq!(step.irq, None);
        assert_eq!(c.transport().isr() & vpci::ISR_QUEUE, 0);
        assert_eq!(out, b"irqirq");
        assert_clean(&c);
    }
}
