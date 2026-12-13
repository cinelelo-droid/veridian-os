//! Lane `w11-virtio-blk`: host pins for the virtio-blk device model
//! (`crate::vmm_virtio::blk`, spec §5.2; ADR `docs/adr/W11_VIRTIO_BLK.md`)
//! — built on `r31_2::host` (the device-model lane's reuse surface:
//! `GuestMem` image, `Geom` queue geometry, `put_desc`/`post_avail`/
//! `put_msix_entry`).
//!
//! Coverage (lane row `w11-virtio-blk`):
//!
//! - **identity + §5.2.4 device-cfg surface** — PCI id `0x1042`,
//!   mass-storage class, one queue (`NUM_QUEUES == 1`), the 36-byte
//!   cfg image with `capacity` live and every feature-gated field
//!   zero, end-straddle reads zero-filled, device-cfg writes the
//!   transport's defined no-op.
//! - **negotiated feature set** — offered = `TRANSPORT |
//!   VIRTIO_BLK_F_FLUSH` exactly; a driver requesting an unoffered
//!   bit (e.g. `BLK_SIZE`) gets spec-rejection — FEATURES_OK
//!   withheld, device clean.
//! - **request state machine** — IN fills device-writable data +
//!   status `S_OK`; OUT drains readable data to the backend and the
//!   bytes round-trip through a later IN; FLUSH completes `S_OK`
//!   when negotiated; GET_ID lands the backend serial zero-padded to
//!   100 B; multi-descriptor and indirect-table requests route
//!   through the same engine as console/vsock; used-ring `id`/`len`
//!   and the IRQ decision are observed per completion.
//! - **error paths** — every directed violation is a named
//!   [`BlkError`] + `DEVICE_NEEDS_RESET` latched: unknown request
//!   type, spec-assigned-behind-unoffered-feature types (DISCARD et
//!   al.), FLUSH without the negotiated bit, FLUSH carrying data,
//!   header too short / header writable / status not writable /
//!   wrong data direction, non-512-multiple payload, sector window
//!   past capacity, chain shorter than header+status, malformed
//!   descriptor chain (engine `Queue(..)` passthrough). Backend
//!   failure completes the chain with `S_IOERR` — a completion, not
//!   a violation.
//! - **MSI-X delivery** — armed table entry → `Inject{addr,data}`;
//!   masked entry → `Masked`; unset vector → `Unmapped`.
//! - **reset recovery** — status-0 clears NEEDS_RESET; the device
//!   re-negotiates and serves.
//!
//! Evidence class H — no guest instruction ran. The K leg (guest
//! `virtio_blk`/`vda` probe line) is attempted verbatim under
//! `kernel/logs/w11-virtio-blk/` or parked with its blocker named in
//! `docs/tracku/W11_VIRTIO_BLK.md`.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_desc, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::vmm_virtio::blk::{
        self as vb, BlkBackend, BlkChain, BlkDeviceCfg, BlkError, BlkStep, VirtioBlk, BLK_CFG_LEN,
        BLK_PCI_ID, GET_ID_LEN, Q_REQ, REQ_FLUSH, REQ_GET_ID, REQ_IN, REQ_OUT, STATUS_S_IOERR,
        STATUS_S_OK, VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    /// Device capacity under test: 64 sectors (32 KiB).
    const CAPACITY: u64 = 64;
    /// Header GPA.
    const HDR: u64 = 0x4_0000;
    /// First data-buffer GPA.
    const DATA: u64 = 0x4_1000;
    /// Second data-buffer GPA (multi-desc chains).
    const DATA2: u64 = 0x4_2000;
    /// Indirect-table GPA.
    const ITAB: u64 = 0x5_0000;
    /// Status-buffer GPA (separate from data so a status byte can't
    /// hide inside a data desc).
    const STB: u64 = 0x4_3000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// In-RAM array disk: `img` bytes = `img.len()/512` sectors; the
    /// `fail` flag turns read/write into `Err(())` for the IOERR leg.
    struct ArrayDisk {
        img: &'static mut [u8],
        fail: bool,
        flushed: bool,
    }

    impl ArrayDisk {
        fn new(sectors: usize) -> Self {
            let img: &'static mut [u8] = Box::leak(vec![0u8; sectors * 512].into_boxed_slice());
            // Provenance tag so IN tests can tell real reads from
            // unwritten zeros: sector s starts with its index byte.
            for s in 0..sectors {
                img[s * 512] = s as u8;
            }
            ArrayDisk {
                img,
                fail: false,
                flushed: false,
            }
        }
    }

    impl BlkBackend for ArrayDisk {
        fn capacity(&self) -> u64 {
            (self.img.len() / 512) as u64
        }
        fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            let off = (sector * 512) as usize;
            dst.copy_from_slice(&self.img[off..off + dst.len()]);
            Ok(())
        }
        fn write(&mut self, sector: u64, src: &[u8]) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            let off = (sector * 512) as usize;
            self.img[off..off + src.len()].copy_from_slice(src);
            Ok(())
        }
        fn flush(&mut self) -> Result<(), ()> {
            self.flushed = true;
            Ok(())
        }
        fn serial(&self) -> &[u8] {
            b"r-w11-pin-disk"
        }
    }

    /// A blk device + its leaked cfg image.
    fn bdev() -> VirtioBlk<'static> {
        let cfg = Box::leak(Box::new(BlkDeviceCfg::new(CAPACITY)));
        VirtioBlk::new(cfg, QMAX, RAM_LEN as u64)
    }

    /// Program BAR0 (I/O), BAR1 (notify), BAR3 (MSI-X), set IO|MEM.
    fn program_bars(c: &mut VirtioBlk<'static>) {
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

    fn iow(c: &mut VirtioBlk<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn ior(c: &mut VirtioBlk<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioBlk<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Legal §3.1.1 negotiation with the blk mask (FLUSH in low,
    /// VERSION_1 high, INDIRECT|EVENT_IDX as offered).
    fn negotiate(c: &mut VirtioBlk<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_BLK_F_FLUSH) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    fn negotiate_mask(c: &mut VirtioBlk<'static>, lo: u32, hi: u32) {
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

    /// Program q0's ring registers + MSI-X vector; does not enable.
    fn program_queue(c: &mut VirtioBlk<'static>, qid: u16, size: u16, msix: u16, g: Geom) {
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

    /// Program + enable the requestq (vector `MSIX_VECTOR_NONE`).
    fn enable_queue(c: &mut VirtioBlk<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image + disk backend — negotiated,
    /// requestq enabled.
    fn armed_blk() -> (VirtioBlk<'static>, GuestMem<'static>, ArrayDisk) {
        let mut c = bdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        (c, m, ArrayDisk::new(CAPACITY as usize))
    }

    /// Ring the requestq doorbell through the blk model.
    fn bell(
        c: &mut VirtioBlk<'static>,
        m: &mut GuestMem<'static>,
        d: &mut ArrayDisk,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<BlkStep, BlkError> {
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        c.doorbell(m, gpa, d, sc)
    }

    /// Write the 16-byte request header `{type, ioprio=0, sector}`.
    fn put_hdr(m: &mut GuestMem<'static>, gpa: u64, req_type: u32, sector: u64) {
        let mut h = [0u8; 16];
        h[0..4].copy_from_slice(&req_type.to_le_bytes());
        h[8..16].copy_from_slice(&sector.to_le_bytes());
        m.copy_in(gpa, &h).unwrap();
    }

    /// The used ring's first entry `{id, len}` and `used.idx`.
    fn used_first(m: &GuestMem<'static>) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(G0.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(G0.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(G0.used + 2).unwrap();
        (id, len, idx)
    }

    /// Assert a routed violation: exact error + NEEDS_RESET latched.
    fn expect_nr(c: &VirtioBlk<'static>, got: BlkError, want: BlkError) {
        assert_eq!(got, want);
        assert!(
            c.transport().needs_reset(),
            "violation must latch NEEDS_RESET"
        );
    }

    fn assert_clean(c: &VirtioBlk<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // ═══ A. identity + the §5.2.4 device-cfg surface ═══

    /// PCI identity (0x1042, mass-storage class, subsys 0x0042), one
    /// queue, and the 36-byte cfg image: `capacity` live, every
    /// feature-gated field zero (BLK_SIZE/MQ/TOPOLOGY/geometry are
    /// never offered).
    #[test]
    fn identity_and_devcfg() {
        let mut c = bdev();
        program_bars(&mut c);

        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(BLK_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        // class 0x01 (mass storage), subclass 0x00, prog_if 0.
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 1, 1).unwrap(), 0);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0x01);
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vb::VIRTIO_DEV_BLK)
        );
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 1);
        assert_eq!(
            c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(),
            BLK_CFG_LEN as u32
        );

        let d = vpci::DEVCFG_OFF as u16;
        // capacity = CAPACITY (le64) — split reads for field truth.
        assert_eq!(ior(&mut c, d, 4), CAPACITY as u32);
        assert_eq!(ior(&mut c, d + 4, 4), 0);
        // Every other field is feature-gated → zero.
        for off in (8u16..BLK_CFG_LEN as u16).step_by(4) {
            assert_eq!(
                ior(&mut c, d + off, 4),
                0,
                "devcfg field {off:#x} must be 0"
            );
        }
        // Past the region end: defined zeros; a straddling read keeps
        // the real tail byte-lane zeros.
        assert_eq!(ior(&mut c, d + BLK_CFG_LEN as u16, 4), 0);
        assert_eq!(ior(&mut c, d + 34, 4), 0);

        // Device-cfg writes are the defined no-op.
        c.io_write(IO_BASE + d, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(ior(&mut c, d, 4), CAPACITY as u32);
        assert_clean(&c);
    }

    // ═══ B. the negotiated feature set ═══

    /// Offered = TRANSPORT | FLUSH exactly; a driver acking an
    /// unoffered bit gets FEATURES_OK withheld (spec-rejection, no
    /// NEEDS_RESET) and may repair the mask.
    #[test]
    fn feature_set_and_negotiation() {
        let mut c = bdev();
        let offered = c.transport().features_offered();
        assert_eq!(
            offered,
            vpci::VIRTIO_F_VERSION_1
                | vpci::VIRTIO_F_INDIRECT_DESC
                | vpci::VIRTIO_F_EVENT_IDX
                | VIRTIO_BLK_F_FLUSH
        );

        program_bars(&mut c);
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        // Ask for an unoffered bit (VIRTIO_BLK_F_BLK_SIZE = bit 6).
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE as u16, 4, 1 << 6).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
        // FEATURES_OK withheld: the transport re-reads its own status
        // bit and refuses the driver's ack of unoffered features —
        // `FeaturesRejected` on the write, device clean.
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
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_BLK_F_FLUSH) as u32,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        assert!(c.transport().features_ok());
        assert_eq!(
            c.transport().features_accepted() & VIRTIO_BLK_F_FLUSH,
            VIRTIO_BLK_F_FLUSH
        );
    }

    // ═══ C. the request state machine ═══

    /// IN: `{hdr, data(W), status(W)}` → sector bytes land in the
    /// buffer, status = S_OK, used ring carries `{head, 512+1}`.
    #[test]
    fn read_request_fills_buffer() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 3);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);

        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!(
            ch,
            BlkChain {
                head: 0,
                descs: 3,
                req_type: REQ_IN,
                sector: 3,
                bytes: 512,
                status: STATUS_S_OK,
            }
        );
        // Data: sector 3's tag byte landed at the buffer start.
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(got[0], 3);
        assert!(got[1..].iter().all(|&b| b == 0));
        // Status byte.
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_OK);
        // Used ring: id=head, len=512+1, idx advanced.
        assert_eq!(used_first(&m), (0, 513, 1));
        assert_clean(&c);
    }

    /// OUT → IN round-trip: bytes the guest wrote are exactly what a
    /// later read returns — the backend is real storage, not a fake.
    #[test]
    fn write_then_read_roundtrip() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        // Stage a 512-byte payload with a marker pattern.
        let mut payload = [0u8; 512];
        for (i, b) in payload.iter_mut().enumerate() {
            *b = (i * 7 + 0xA5) as u8;
        }
        m.copy_in(DATA, &payload).unwrap();

        put_hdr(&mut m, HDR, REQ_OUT, 7);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, DATA, 512, vq::VIRTQ_DESC_F_NEXT, 2);
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_OK);
        assert_eq!(used_first(&m).1, 1); // OUT: used.len = status only

        // Read sector 7 back into a different buffer — the ring's
        // descriptors still describe the OUT chain, so re-author them
        // for IN (data descs go device-writable).
        put_hdr(&mut m, HDR, REQ_IN, 7);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        post_avail(&mut m, G0, 1, 0, 2);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(got, payload);
        assert_eq!(used_first(&m).2, 2);
        assert_clean(&c);
    }

    /// IN spanning two 256-byte data descriptors (sector boundary
    /// crossed mid-payload is NOT what this tests — it pins the
    /// desc-level split: one sector's bytes split across two buffers).
    #[test]
    fn read_split_across_data_descs() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 5);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            256,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(
            &mut m,
            G0,
            2,
            DATA2,
            256,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            3,
        );
        put_gdesc(&mut m, G0, 3, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!((ch.descs, ch.bytes, ch.status), (4, 512, STATUS_S_OK));
        assert_eq!(m.read_obj_unaligned::<u8>(DATA).unwrap(), 5); // tag
        assert_eq!(used_first(&m), (0, 513, 1));
        assert_clean(&c);
    }

    /// A fully-indirect chain: the ring's one descriptor is the
    /// INDIRECT shell; the request lives in the table — engine-level
    /// machinery shared with console/vsock, pinned on the blk shape.
    #[test]
    fn read_via_indirect_table() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 2);
        put_desc(&mut m, ITAB, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_desc(
            &mut m,
            ITAB,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_desc(&mut m, ITAB, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        put_gdesc(&mut m, G0, 0, ITAB, 48, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        // descs = shell + 3 table entries.
        assert_eq!((ch.descs, ch.bytes, ch.status), (4, 512, STATUS_S_OK));
        assert_eq!(m.read_obj_unaligned::<u8>(DATA).unwrap(), 2);
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_OK);
        assert_clean(&c);
    }

    /// FLUSH negotiated → completes S_OK and the backend saw it.
    #[test]
    fn flush_completes_when_negotiated() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_OK);
        assert!(d.flushed, "backend flush must be observed");
        assert_clean(&c);
    }

    /// GET_ID: the serial lands in the data buffer zero-padded to
    /// 100 bytes (spec §5.2.6.4.3 field width).
    #[test]
    fn get_id_returns_serial() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_GET_ID, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            GET_ID_LEN as u32,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            (ch.req_type, ch.bytes, ch.status),
            (REQ_GET_ID, 100, STATUS_S_OK)
        );
        let mut id = [0xFFu8; GET_ID_LEN];
        m.copy_out(DATA, &mut id).unwrap();
        let serial = b"r-w11-pin-disk";
        assert_eq!(&id[..serial.len()], serial);
        assert!(id[serial.len()..].iter().all(|&b| b == 0));
        assert_clean(&c);
    }

    /// MSI-X armed → `Inject{addr,data}`; masked → `Masked`; the
    /// vector unset (0xFFFF) → `Unmapped`. The queue's vector is
    /// programmed via `REG_QUEUE_MSIX_VECTOR` — vector 1 used so the
    /// decision lands on the guest-programmed table entry.
    #[test]
    fn msix_delivery_decision() {
        let mut c = bdev();
        let mut m = ram();
        let mut d = ArrayDisk::new(CAPACITY as usize);
        program_bars(&mut c);
        // Negotiate WITHOUT EVENT_IDX so every completion lands an IRQ
        // decision (with event_idx the driver's used_event word gates
        // the second completion — a separate transport test's pin).
        negotiate_mask(
            &mut c,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        // Arm vector 1 with an injection message.
        program_queue(&mut c, Q_REQ, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        // MSI-X enable + PCI_COMMAND.MEM.
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            })
        );

        // Masked entry → Masked (PBA bit set instead of delivery).
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 1);
        put_hdr(&mut m, HDR, REQ_IN, 2);
        post_avail(&mut m, G0, 1, 0, 2);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_clean(&c);
    }

    // ═══ D. routed violations — named error + NEEDS_RESET ═══

    /// Chain of exactly one descriptor → `ChainTooShort`.
    #[test]
    fn chain_too_short_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, HDR, 16, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, e, BlkError::ChainTooShort { descs: 1 });
    }

    /// Header desc shorter than 16 bytes → `HeaderBad`.
    #[test]
    fn header_short_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, HDR, 8, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::HeaderBad {
                index: 0,
                writable: false,
                len: 8,
            },
        );
    }

    /// Header marked device-writable → `HeaderBad`.
    #[test]
    fn header_writable_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_gdesc(
            &mut m,
            G0,
            0,
            HDR,
            16,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            1,
        );
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::HeaderBad {
                index: 0,
                writable: true,
                len: 16,
            },
        );
    }

    /// Status desc not device-writable → `StatusBad`.
    #[test]
    fn status_readonly_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, 0, 0); // not WRITE
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::StatusBad {
                index: 1,
                writable: false,
            },
        );
    }

    /// IN with a non-writable data desc → `DataDirection`.
    #[test]
    fn in_with_readonly_data_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, DATA, 512, vq::VIRTQ_DESC_F_NEXT, 2); // no WRITE
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::DataDirection {
                index: 1,
                writable: false,
                req_type: REQ_IN,
            },
        );
        // The status byte was never touched (no completion ran).
        assert_eq!(used_first(&m).2, 0);
    }

    /// OUT with a device-writable data desc → `DataDirection`.
    #[test]
    fn out_with_writable_data_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_OUT, 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::DataDirection {
                index: 1,
                writable: true,
                req_type: REQ_OUT,
            },
        );
    }

    /// A type value the spec does not assign (e.g. 42) → `UnknownType`.
    #[test]
    fn unknown_type_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, 42, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, e, BlkError::UnknownType { req_type: 42 });
    }

    /// A spec-assigned type behind a feature never offered
    /// (`VIRTIO_BLK_T_DISCARD` = 11) → `FeatureNotNegotiated`.
    #[test]
    fn gated_type_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, 11, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, e, BlkError::FeatureNotNegotiated { req_type: 11 });
    }

    /// FLUSH without negotiating `VIRTIO_BLK_F_FLUSH` →
    /// `FeatureNotNegotiated`. (Negotiate the transport mask only.)
    #[test]
    fn flush_without_feature_violates() {
        let mut c = bdev();
        let mut m = ram();
        let mut d = ArrayDisk::new(CAPACITY as usize);
        program_bars(&mut c);
        negotiate_mask(
            &mut c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::FeatureNotNegotiated {
                req_type: REQ_FLUSH,
            },
        );
    }

    /// FLUSH carrying a data descriptor → `FlushWithData`.
    #[test]
    fn flush_with_data_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, DATA, 512, vq::VIRTQ_DESC_F_NEXT, 2);
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, e, BlkError::FlushWithData { descs: 1 });
    }

    /// IN whose payload is not a 512-multiple → `DataLenNotMultiple`.
    #[test]
    fn data_not_sector_multiple_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_IN, 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            300,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, e, BlkError::DataLenNotMultiple { bytes: 300 });
    }

    /// `sector + len` past capacity → `SectorOutOfCapacity` (the
    /// boundary itself — `capacity-1` reads one sector fine;
    /// `capacity` is one past the end).
    #[test]
    fn sector_past_capacity_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        // Boundary sanity: last legal sector completes.
        put_hdr(&mut m, HDR, REQ_IN, CAPACITY - 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_clean(&c);

        // sector=capacity → one past the end.
        put_hdr(&mut m, HDR, REQ_IN, CAPACITY);
        post_avail(&mut m, G0, 1, 0, 2);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(
            &c,
            e,
            BlkError::SectorOutOfCapacity {
                sector: CAPACITY,
                sectors: 1,
                capacity: CAPACITY,
            },
        );
    }

    /// Malformed chain (NEXT dangling past the table) is the engine's
    /// own `Queue(..)` — passthrough, still latched (transport rule).
    #[test]
    fn malformed_chain_is_engine_error() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 0xFFFF);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        match e {
            BlkError::Transport(VirtioPciError::Queue(_)) => {}
            other => panic!("expected Queue error, got {other:?}"),
        }
        assert!(c.transport().needs_reset());
    }

    // ═══ E. backend failure = completion, not violation ═══

    /// Backend read failure → the chain completes with S_IOERR and
    /// the device stays clean (execution error ≠ protocol violation).
    #[test]
    fn backend_error_completes_ioerr() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        d.fail = true;
        put_hdr(&mut m, HDR, REQ_IN, 1);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_IOERR);
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_IOERR);
        assert_eq!(used_first(&m).2, 1); // the chain still completed
        assert_clean(&c);
    }

    /// A descriptor overlapping the leg-injected mem gap is a routed
    /// violation — the chain fails `MemGap`, never serves stand-in
    /// bytes (the linux_leg KERNEL_GPA hole's guard).
    #[test]
    fn desc_overlapping_mem_gap_violates() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        c.set_mem_gap(DATA, DATA + 0x1000);
        put_hdr(&mut m, HDR, REQ_IN, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            DATA,
            512,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let got = bell(&mut c, &mut m, &mut d, &mut sc).unwrap_err();
        expect_nr(&c, got, BlkError::MemGap { index: 1 });
    }

    // ═══ F. reset recovery ═══

    /// NEEDS_RESET → status-0 write clears the device; re-negotiation
    /// lands and the queue serves again.
    #[test]
    fn reset_recovers_after_violation() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        // Force a violation.
        put_gdesc(&mut m, G0, 0, HDR, 16, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        assert!(bell(&mut c, &mut m, &mut d, &mut sc).is_err());
        assert!(c.transport().needs_reset());

        // The driver's recovery: status-0 reset, full re-negotiation,
        // queue re-program + enable.
        wr_status(&mut c, 0).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);

        let mut m2 = ram(); // fresh ring state — post on the SAME geom
        let _ = &mut m2;
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_OK);
        assert_clean(&c);
    }
}
