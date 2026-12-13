//! Lane `w13-virtio-rng`: host pins for the virtio-rng device model
//! (`crate::vmm_virtio::rng`, spec 5.5; ADR `docs/adr/W13_VIRTIO_RNG.md`)
//! -- built on `r31_2::host` (the device-model lane's reuse surface:
//! `GuestMem` image, `Geom` queue geometry, `put_desc`/`post_avail`/
//! `put_msix_entry`), same construction as `r_w11_virtio_blk` and
//! `r_w12_virtio_net`.
//!
//! Coverage (lane row `w13-virtio-rng`):
//!
//! - **identity + the empty devcfg surface** -- PCI id `0x1044`,
//!   unclassified class `0xFF`, one queue (`NUM_QUEUES == 1`), and
//!   the 5.5.1 contract verbatim: no device cfg (cap length 0, every
//!   devcfg read the defined zeros) and no device feature bits
//!   (offered = TRANSPORT exactly).
//! - **requestq fill/drain** -- posted device-writable chains fill
//!   from the backend, `used.len` = bytes written guest-side;
//!   multi-desc chains and indirect tables route through the shared
//!   engine; queue-empty idles; a backend short fill completes with
//!   what the source delivered, the rest pending.
//! - **error paths** -- every directed violation is a named
//!   [`RngError`] + `DEVICE_NEEDS_RESET` latched: device-readable
//!   requestq desc (`DescNotWritable`), `MemGap` overlap, engine
//!   `Queue(..)` passthrough, unconfigured-queue doorbell.
//! - **MSI-X delivery** -- armed entry -> `Inject{addr,data}`;
//!   masked -> `Masked`.
//! - **reset recovery** -- status-0 clears NEEDS_RESET; the device
//!   re-negotiates and serves.
//!
//! Evidence class H -- no guest instruction ran. The K leg (guest
//! `virtio_rng` probe line) is attempted verbatim under
//! `kernel/logs/w13-virtio-rng/` or parked with its blocker named in
//! `docs/tracku/W13_VIRTIO_RNG.md`.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_desc, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::rng::{
        self as vr, RngBackend, RngDeviceCfg, RngError, VirtioRng, Q_REQ, RNG_PCI_ID,
    };

    const RNG_RS: &str = "vmm_smoke/src/virtio/rng.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/virtio/mod.rs";
    const ADR: &str = "docs/adr/W13_VIRTIO_RNG.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W13_VIRTIO_RNG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-virtio-rng.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Buffer GPAs for posted chains.
    const BUF0: u64 = 0x4_0000;
    const BUF1: u64 = 0x4_2000;
    const BUF2: u64 = 0x4_4000;
    /// Indirect-table GPA.
    const ITAB: u64 = 0x5_0000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Fixed-pattern source: every `fill` writes `byte` over the
    /// whole span (a leg-side PRNG's shape: always delivers in
    /// full). `fills` counts calls so a pin can prove the fill ran.
    struct PatternRng {
        byte: u8,
        fills: usize,
    }

    impl RngBackend for PatternRng {
        fn fill(&mut self, dst: &mut [u8]) -> usize {
            for b in dst.iter_mut() {
                *b = self.byte;
            }
            self.fills += 1;
            dst.len()
        }
    }

    /// Bounded scripted stream -- `left` drains into `dst`; when it
    /// empties the source returns a short/zero fill (the drained-
    /// source case: a completion, never a violation).
    struct StreamRng {
        left: &'static mut Vec<u8>,
    }

    impl StreamRng {
        fn new() -> Self {
            StreamRng {
                left: Box::leak(Box::new(Vec::new())),
            }
        }
    }

    impl RngBackend for StreamRng {
        fn fill(&mut self, dst: &mut [u8]) -> usize {
            let n = dst.len().min(self.left.len());
            dst[..n].copy_from_slice(&self.left[..n]);
            self.left.drain(..n);
            n
        }
    }

    /// A rng device + its leaked cfg image (the empty 5.5.1 image).
    fn rdev() -> VirtioRng<'static> {
        let cfg = Box::leak(Box::new(RngDeviceCfg::new()));
        VirtioRng::new(cfg, QMAX, RAM_LEN as u64)
    }

    /// Program BAR0 (I/O), BAR1 (notify), BAR3 (MSI-X), set IO|MEM.
    fn program_bars(c: &mut VirtioRng<'static>) {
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

    fn iow(c: &mut VirtioRng<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn ior(c: &mut VirtioRng<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioRng<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal 3.1.1 negotiation -- the transport set only (rng defines
    /// no device feature bits: INDIRECT|EVENT_IDX in low, VERSION_1
    /// high), the same mask the leg's driver installs.
    fn negotiate(c: &mut VirtioRng<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    fn negotiate_mask(c: &mut VirtioRng<'static>, lo: u32, hi: u32) {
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
    fn program_queue(c: &mut VirtioRng<'static>, qid: u16, size: u16, msix: u16, g: Geom) {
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
    fn enable_queue(c: &mut VirtioRng<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image + pattern backend -- negotiated, the
    /// requestq enabled on G0.
    fn armed_rng() -> (VirtioRng<'static>, GuestMem<'static>, PatternRng) {
        let mut c = rdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        (
            c,
            m,
            PatternRng {
                byte: 0xA5,
                fills: 0,
            },
        )
    }

    /// Ring the requestq doorbell through the model's `doorbell`
    /// dispatch (notify-decode -> service).
    fn bell(
        c: &mut VirtioRng<'static>,
        m: &mut GuestMem<'static>,
        b: &mut impl RngBackend,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<vr::RngStep, RngError> {
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        c.doorbell(m, gpa, b, sc)
    }

    /// Post one avail chain at ring slot `slot` covering the listed
    /// `(gpa, len)` device-writable descs, head desc 0.
    fn post_req(m: &mut GuestMem<'static>, g: Geom, slot: u16, idx: u16, bufs: &[(u64, u32)]) {
        for (i, &(addr, len)) in bufs.iter().enumerate() {
            let d = i as u16;
            let last = i + 1 == bufs.len();
            put_gdesc(
                m,
                g,
                d,
                addr,
                len,
                if last {
                    vq::VIRTQ_DESC_F_WRITE
                } else {
                    vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE
                },
                d + 1,
            );
        }
        post_avail(m, g, slot, 0, idx);
    }

    /// The used ring's `n`th entry `{id, len}` and `used.idx` on `g`.
    fn used_at(m: &GuestMem<'static>, g: Geom, n: u64) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(g.used + 4 + n * 8).unwrap();
        let len = m.read_obj_unaligned::<u32>(g.used + 8 + n * 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(g.used + 2).unwrap();
        (id, len, idx)
    }

    /// The used ring's first entry `{id, len}` and `used.idx` on `g`.
    fn used_first(m: &GuestMem<'static>, g: Geom) -> (u32, u32, u16) {
        used_at(m, g, 0)
    }

    /// Assert a routed violation: exact error + NEEDS_RESET latched.
    fn expect_nr(c: &VirtioRng<'static>, got: RngError, want: RngError) {
        assert_eq!(got, want);
        assert!(
            c.transport().needs_reset(),
            "violation must latch NEEDS_RESET"
        );
    }

    fn assert_clean(c: &VirtioRng<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // --- A. identity + the empty devcfg surface ---

    /// PCI identity (0x1044, class 0xFF unclassified, subsys 0x0044),
    /// one queue, and the 5.5.1 empty cfg image: the DEVICE_CFG cap
    /// reports length 0 and every devcfg read returns the defined
    /// zeros; devcfg writes are the transport's defined no-op.
    #[test]
    fn identity_and_devcfg() {
        let mut c = rdev();
        program_bars(&mut c);

        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(RNG_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        // class 0xFF (unclassified), subclass 0x00, prog_if 0.
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 1, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0xFF);
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vr::VIRTIO_DEV_RNG)
        );
        // The one requestq -- nothing else.
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 1);
        // 5.5.1: no device cfg -- cap length 0, reads all zero.
        assert_eq!(c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(), 0);
        let d = vpci::DEVCFG_OFF as u16;
        assert_eq!(ior(&mut c, d, 4), 0);
        assert_eq!(ior(&mut c, d + 0x10, 4), 0);
        // Device-cfg writes are the defined no-op.
        c.io_write(IO_BASE + d, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(ior(&mut c, d, 4), 0);
        assert_clean(&c);
    }

    // --- B. the negotiated feature set ---

    /// Offered = TRANSPORT exactly (5.5.1 defines no device feature
    /// bits); a driver acking an unoffered bit (bit 0) gets
    /// FEATURES_OK withheld (spec-rejection, no NEEDS_RESET) and may
    /// repair.
    #[test]
    fn feature_set_and_negotiation() {
        let mut c = rdev();
        let offered = c.transport().features_offered();
        assert_eq!(
            offered,
            vpci::VIRTIO_F_VERSION_1 | vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX
        );

        program_bars(&mut c);
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        // Ask for an unoffered bit (5.5.1: no device bits exist).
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

        // Repair with the exact offered mask -> negotiation lands.
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        assert!(c.transport().features_ok());
        assert_eq!(
            c.transport().features_accepted() & vpci::VIRTIO_F_VERSION_1,
            vpci::VIRTIO_F_VERSION_1
        );
    }

    // --- C. the requestq fill/drain state machine ---

    /// One writable desc: the span fills byte-for-byte from the
    /// backend, `used.len` = the desc length, the used ring advances
    /// with the chain head.
    #[test]
    fn requestq_fill_writes_guest_span() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 128)]);

        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!(
            ch,
            vr::RngChain {
                head: 0,
                descs: 1,
                qid: Q_REQ,
                bytes: 128,
            }
        );
        // The guest span holds the backend's bytes, nothing else.
        let mut got = [0u8; 128];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got, [0xA5; 128]);
        assert_eq!(b.fills, 1);
        // used ring: id=head, len=filled, idx advanced.
        assert_eq!(used_first(&m, G0), (0, 128, 1));
        assert_clean(&c);
    }

    /// A multi-descriptor chain: every desc's span fills, `used.len`
    /// sums the chain; desc-level splitting is the engine's job.
    #[test]
    fn multi_desc_chain_fills_all() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 64), (BUF1, 32), (BUF2, 96)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!((ch.descs, ch.bytes), (3, 192));
        for (gpa, len) in [(BUF0, 64usize), (BUF1, 32), (BUF2, 96)] {
            let mut got = vec![0u8; len];
            m.copy_out(gpa, &mut got).unwrap();
            assert_eq!(got, vec![0xA5; len]);
        }
        assert_eq!(used_first(&m, G0), (0, 192, 1));
        assert_clean(&c);
    }

    /// A fully-indirect chain: the ring's one descriptor is the
    /// INDIRECT shell; the buffers live in the table -- the same
    /// engine machinery the blk/net lanes pin.
    #[test]
    fn fill_via_indirect_table() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        // Every table desc on the requestq is device-writable.
        put_desc(
            &mut m,
            ITAB,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        put_desc(&mut m, ITAB, 1, BUF1, 32, vq::VIRTQ_DESC_F_WRITE, 0);
        put_gdesc(&mut m, G0, 0, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        // descs = shell + 2 table entries; bytes = the two buffers.
        assert_eq!((ch.descs, ch.bytes), (3, 96));
        assert_eq!(used_first(&m, G0), (0, 96, 1));
        assert_clean(&c);
    }

    /// Queue-empty: a doorbell with nothing posted yields an idle
    /// step -- no chain, no used entry, no violation (posted-or-not,
    /// an empty avail ring is legal).
    #[test]
    fn queue_empty_idles() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(step.chain, None);
        assert_eq!(step.irq, None);
        assert_eq!(used_first(&m, G0).2, 0);
        assert_eq!(b.fills, 0);
        assert_clean(&c);
    }

    /// A drained source is an execution outcome, not a violation:
    /// the chain completes with `used.len` = what landed, and the
    /// unserved rest of the offered span stays guest-visible-untouched
    /// (the driver reads `used.len`, never the padding).
    #[test]
    fn short_fill_completes_partial() {
        let (mut c, mut m, _b) = armed_rng();
        let mut sc = scratch();
        let mut src = StreamRng::new();
        src.left.extend_from_slice(&[0x5C; 40]);
        post_req(&mut m, G0, 0, 1, &[(BUF0, 128)]);
        // Pre-dirty the tail to prove the unfilled span is untouched.
        m.copy_in(BUF0 + 40, &[0x77; 88]).unwrap();
        let step = bell(&mut c, &mut m, &mut src, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(ch.bytes, 40);
        assert_eq!(used_first(&m, G0), (0, 40, 1));
        let mut got = [0u8; 128];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got[..40], [0x5C; 40]);
        assert_eq!(got[40..], [0x77; 88]);
        assert_clean(&c);
        // The next chain on an empty source completes with 0.
        post_req(&mut m, G0, 1, 2, &[(BUF1, 64)]);
        let step = bell(&mut c, &mut m, &mut src, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 0);
        // Chain B reuses desc index 0 (chains share the desc arena);
        // its zero-byte completion lands at used ring slot 1.
        assert_eq!(used_at(&m, G0, 1), (0, 0, 2));
        assert_clean(&c);
    }

    // --- D. routed violations -- named error + NEEDS_RESET ---

    /// A device-readable desc on the requestq is unfillable ->
    /// `DescNotWritable` (5.5.6: requestq buffers are device-writable
    /// only). The whole chain is checked before a byte moves, so no
    /// partial fill lands.
    #[test]
    fn readable_desc_violates() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, BUF0, 64, 0, 0); // not WRITE
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        expect_nr(&c, e, RngError::DescNotWritable { index: 0 });
        assert_eq!(used_first(&m, G0).2, 0);
        assert_eq!(b.fills, 0);
    }

    /// The direction gate checks every desc, not just the head.
    #[test]
    fn readable_tail_desc_violates() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        put_gdesc(
            &mut m,
            G0,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            1,
        );
        put_gdesc(&mut m, G0, 1, BUF1, 32, 0, 0); // tail not WRITE
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        expect_nr(&c, e, RngError::DescNotWritable { index: 1 });
        // The violation fired before the fill: BUF0 untouched.
        let mut got = [0u8; 4];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got, [0; 4]);
        assert_eq!(b.fills, 0);
    }

    /// A doorbell on a queue the driver never enabled -> the
    /// transport's `NotifyUnconfiguredQueue` routed through
    /// `RngError::Transport`, still latched.
    #[test]
    fn unconfigured_queue_violates() {
        let mut c = rdev();
        let mut m = ram();
        let mut b = PatternRng {
            byte: 0x11,
            fills: 0,
        };
        program_bars(&mut c);
        negotiate(&mut c);
        // The requestq is never enabled; the doorbell still lands.
        let mut sc = scratch();
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        match e {
            RngError::Transport(VirtioPciError::NotifyUnconfiguredQueue { qid }) => {
                assert_eq!(qid, Q_REQ)
            }
            other => panic!("expected NotifyUnconfiguredQueue, got {other:?}"),
        }
        assert!(c.transport().needs_reset());
    }

    /// Malformed chain (NEXT dangling past the table) is the engine's
    /// own `Queue(..)` -- passthrough, still latched (transport rule).
    /// Malformed chains are counted (the error is named), never a
    /// crash path.
    #[test]
    fn malformed_chain_is_engine_error() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        put_gdesc(
            &mut m,
            G0,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            0xFFFF,
        );
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        match e {
            RngError::Transport(VirtioPciError::Queue(_)) => {}
            other => panic!("expected Queue error, got {other:?}"),
        }
        assert!(c.transport().needs_reset());
    }

    /// A descriptor overlapping the leg-injected mem gap is a routed
    /// violation -- the chain fails `MemGap`, never writes through a
    /// scratch stand-in (the linux_leg KERNEL_GPA hole's guard, same
    /// as blk/net).
    #[test]
    fn desc_overlapping_mem_gap_violates() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        c.set_mem_gap(BUF1, BUF1 + 0x1000);
        put_gdesc(
            &mut m,
            G0,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            1,
        );
        put_gdesc(&mut m, G0, 1, BUF1, 32, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        expect_nr(&c, e, RngError::MemGap { index: 1 });
    }

    // --- E. MSI-X delivery ---

    /// MSI-X armed -> `Inject{addr,data}` on the completion; masked
    /// entry -> `Masked` (the second fill lands the PBA disposition).
    #[test]
    fn msix_delivery_decision() {
        let mut c = rdev();
        let mut m = ram();
        let mut b = PatternRng {
            byte: 0x3C,
            fills: 0,
        };
        program_bars(&mut c);
        // Without EVENT_IDX every completion lands an IRQ decision.
        negotiate_mask(
            &mut c,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        program_queue(&mut c, Q_REQ, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        // MSI-X enable + PCI_COMMAND.MEM.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 32)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            })
        );

        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 1);
        post_req(&mut m, G0, 1, 2, &[(BUF1, 32)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_clean(&c);
    }

    // --- F. reset recovery ---

    /// NEEDS_RESET -> status-0 write clears the device; re-negotiation
    /// lands and the requestq serves again.
    #[test]
    fn reset_recovers_after_violation() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        // Force a violation (readable desc on the requestq).
        put_gdesc(&mut m, G0, 0, BUF0, 64, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        assert!(bell(&mut c, &mut m, &mut b, &mut sc).is_err());
        assert!(c.transport().needs_reset());

        // The driver's recovery: status-0 reset, re-negotiation,
        // queue re-program + enable.
        wr_status(&mut c, 0).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);

        post_req(&mut m, G0, 0, 1, &[(BUF0, 32)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 32);
        assert_clean(&c);
    }

    // --- G. the leg's wiring + source anchors ---

    /// The linux_leg wiring: third-slot decode (00:04.0), the
    /// device-generic cfg helpers' `Rng` arm, the BAR3/notify legs
    /// (blk-style single-page notify), the requestq poll, the named
    /// deterministic entropy backend, and the w13 census line.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w13_present",
            "W12PciDev::Rng",
            "w13_service",
            "queue_engine(rng::Q_REQ)",
            "W13_BAR3_PIN_OFF",
            "W13_PCI_DEVNO",
            "w13_notify_gpa",
            "rng::VirtioRng::new",
            "W13Entropy",
            "W13_RNG_SEED",
            "set_mem_gap",
            "[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "[vmm_smoke] w13 virtio-rng NOT presented",
            "[vmm_smoke] w13 notify page gmem",
            "[vmm_smoke] w13 bar3 npf gpa=",
            "[vmm_smoke] w13 done: rng_present=",
            // The shared legs rng rides are pinned surfaces, not copies.
            "fn w12_cfg_write",
            "fn w12_cfg_read",
            "fn w11_cfg_decode",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let module = read_anchor(MOD_RS);
        assert!(module.contains("pub mod rng;"), "virtio/mod.rs missing rng");
        let rng = read_anchor(RNG_RS);
        for needle in [
            "RNG_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_RNG",
            "VIRTIO_DEV_RNG: u16 = 4",
            "RNG_FEATURES: u64 = 0",
            "RNG_CFG_LEN: usize = 0",
            "Q_REQ: u16 = 0",
            "fn service",
            "fn doorbell",
            "fn set_mem_gap",
            "RngBackend",
            "DescNotWritable",
            "fn fill",
        ] {
            assert!(rng.contains(needle), "rng.rs missing {needle}");
        }
    }

    /// The ADR names the decision, the contract, the rejected
    /// alternatives, and every bound verbatim -- mission item 2.
    #[test]
    fn adr_names_contract_and_bounds() {
        let doc = read_anchor(ADR);
        for needle in [
            "w13-virtio-rng",
            "0x1044",
            "0x1005",
            "W13Entropy",
            "W13_RNG_SEED",
            "xorshift64*",
            "NON-CRYPTOGRAPHIC",
            "dev 4 fn 0",
            "virtio-mmio",
            "CONFIG_HW_RANDOM_VIRTIO",
        ] {
            assert!(doc.contains(needle), "ADR missing {needle}");
        }
        let flat_doc = flat(&doc);
        for needle in [
            "nosecondvirtqueueimplementation",
            "neverfabricated",
            "eagermapfailed",
            "NON-CRYPTOGRAPHIC",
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
        assert!(last_row.starts_with("| w13-virtio-rng |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w13_virtio_rng;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w13-virtio-rng", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (w13-virtio-rng): +1 lane END row at tip */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w13_virtio_rng::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
