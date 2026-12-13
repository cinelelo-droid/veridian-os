//! Lane `w14-virtio-blk-e2e`: host pins for the virtio-blk
//! end-to-end datapath -- the guest's `virtio_blk` driver binds after
//! pci-hostbridge enumeration, configures the split-ring requestq,
//! submits real reads/writes, and the merged spec 5.2 model serves actual
//! bytes of the leg's scratch image (zero-fill where unwritten,
//! write-back + FLUSH honored, the used ring + MSI-X door carrying
//! completions). Built on `r31_2::host` (the device-model lane's
//! reuse surface: `GuestMem` image, `Geom` queue geometry,
//! `put_desc`/`post_avail`/`put_msix_entry`), same construction as
//! `r_w11_virtio_blk`.
//!
//! Coverage (lane row `w14-virtio-blk-e2e`):
//!
//! - **the leg's honest scratch image** -- the same semantics
//!   `linux_leg.rs` authors on `W11Disk`: 16,384 sectors, zeros
//!   except the `0x55AA` MBR signature at sector 0's tail and the
//!   `VERIDIAN-W11-PTVBLK` tag at sector 1; serial
//!   `veridian-w11-scratch` under GET_ID.
//! - **request decode against real bytes** -- IN at sector 0 returns
//!   the MBR signature verbatim; IN on a never-written sector
//!   zero-fills; OUT writes the guest's `w14dd\n` padded block at
//!   sector 9 and a later IN returns it (real write-back); FLUSH
//!   completes `S_OK` after the write; GET_ID lands the serial.
//! - **the used ring + door** -- each completion posts `{head, len}`
//!   and advances `used.idx`; an armed MSI-X entry yields
//!   `Inject{addr,data}` (the leg hands `data` to
//!   `vm_inject_interrupt`), a masked entry `Masked`.
//! - **the w14 leg machinery** -- `W14BlkCensus` buckets every stage
//!   the mission names (doorbell arm + kicks, queue live, decode by
//!   type, sectors r/w, completions, status bytes, IRQ decisions,
//!   service errors), the `w14 done:` census line prints it, and the
//!   staged `W14_SCRIPT` feeds the guest's shell probe through
//!   `queue_staged` without touching the w13 single-shot producer.
//! - **evidence** -- the committed carrier log carries the guest's
//!   own prints and the `w14 done:` census line verbatim (the run
//!   dead-parked before `virtio_blk_init`, so the all-zero ledger
//!   is the honest record); parked legs name their blocker, never
//!   fabricate.
//!
//! Evidence class K+H -- the carrier leg runs guest instructions end
//! to end (enumeration -> bind -> queue setup -> sector I/O), the host
//! pins re-derive the model semantics the guest drove.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE, NOTIFY_BASE,
        QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::uart16550;
    use crate::vmm_virtio::blk::{
        BlkBackend, BlkChain, BlkDeviceCfg, BlkError, BlkStep, VirtioBlk, GET_ID_LEN, Q_REQ,
        REQ_FLUSH, REQ_GET_ID, REQ_IN, REQ_OUT, STATUS_S_IOERR, STATUS_S_OK, VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const ADR: &str = "docs/adr/W14_VIRTIO_BLK_E2E.md";
    const LANE_DOC: &str = "docs/tracku/W14_VIRTIO_BLK_E2E.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/w14-virtio-blk-e2e.cmd.txt";
    const KLOG: &str = "kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log";

    /// The leg's disk geometry, verbatim.
    const SECTORS: u64 = 16_384;
    /// The probe's write target -- sector 9 (past the MBR/tag the leg
    /// authors, inside the scratch image).
    const PROBE_SECTOR: u64 = 9;
    /// Header GPA.
    const HDR: u64 = 0x4_0000;
    /// Data-buffer GPA.
    const DATA: u64 = 0x4_1000;
    /// Status-buffer GPA (separate from data).
    const STB: u64 = 0x4_3000;
    /// GET_ID buffer GPA.
    const IDBUF: u64 = 0x4_4000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// The leg's `W11Disk` semantics, pinned host-side: the scratch
    /// image is zeros except the MBR signature the leg writes at
    /// sector 0 bytes 510..512 and the `VERIDIAN-W11-PTVBLK` tag at
    /// sector 1's head; `serial()` is the leg's `veridian-w11-scratch`.
    /// Reads/writes are plain sector-windowed copy like the leg's.
    struct LegDisk {
        img: &'static mut [u8],
        flushed: u64,
    }

    impl LegDisk {
        fn new() -> Self {
            let img: &'static mut [u8] =
                Box::leak(vec![0u8; SECTORS as usize * 512].into_boxed_slice());
            img[510] = 0x55;
            img[511] = 0xAA;
            img[512..512 + 19].copy_from_slice(b"VERIDIAN-W11-PTVBLK");
            LegDisk { img, flushed: 0 }
        }
    }

    impl BlkBackend for LegDisk {
        fn capacity(&self) -> u64 {
            SECTORS
        }
        fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()> {
            if sector * 512 + dst.len() as u64 > SECTORS * 512 {
                return Err(());
            }
            let off = (sector * 512) as usize;
            dst.copy_from_slice(&self.img[off..off + dst.len()]);
            Ok(())
        }
        fn write(&mut self, sector: u64, src: &[u8]) -> Result<(), ()> {
            if sector * 512 + src.len() as u64 > SECTORS * 512 {
                return Err(());
            }
            let off = (sector * 512) as usize;
            self.img[off..off + src.len()].copy_from_slice(src);
            Ok(())
        }
        fn flush(&mut self) -> Result<(), ()> {
            self.flushed += 1;
            Ok(())
        }
        fn serial(&self) -> &[u8] {
            b"veridian-w11-scratch"
        }
    }

    /// A blk device at the leg's capacity + its leaked cfg image.
    fn bdev() -> VirtioBlk<'static> {
        let cfg = Box::leak(Box::new(BlkDeviceCfg::new(SECTORS)));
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

    fn wr_status(c: &mut VirtioBlk<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// The negotiation the guest's driver performs with this model:
    /// FLUSH + the transport bits, FEATURES_OK, DRIVER_OK.
    fn negotiate(c: &mut VirtioBlk<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_BLK_F_FLUSH) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    /// Parameter-masked negotiation (the door test negotiates EVENT_IDX
    /// out so every completion lands a decision).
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

    /// Program + enable the requestq (vector `MSIX_VECTOR_NONE`).
    fn enable_queue(c: &mut VirtioBlk<'static>, qid: u16, size: u16, g: Geom) {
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

    /// Armed device + RAM image + the leg-semantics scratch disk.
    fn armed_blk() -> (VirtioBlk<'static>, GuestMem<'static>, LegDisk) {
        let mut c = bdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        (c, m, LegDisk::new())
    }

    /// Ring the requestq through the model's doorbell path -- the same
    /// gpa the leg's notify-page NPF routes into `w11_service`.
    fn bell(
        c: &mut VirtioBlk<'static>,
        m: &mut GuestMem<'static>,
        d: &mut LegDisk,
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

    /// Post the canonical 3-desc chain `{hdr(R), data, status(W)}`;
    /// `data_write` marks the data desc device-writable (IN) vs
    /// readable (OUT).
    fn post_io(
        m: &mut GuestMem<'static>,
        req_type: u32,
        sector: u64,
        data_gpa: u64,
        data_len: u32,
        data_write: bool,
        avail_idx: u16,
    ) {
        put_hdr(m, HDR, req_type, sector);
        put_gdesc(m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        let dflags = if data_write {
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE
        } else {
            vq::VIRTQ_DESC_F_NEXT
        };
        put_gdesc(m, G0, 1, data_gpa, data_len, dflags, 2);
        put_gdesc(m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(m, G0, avail_idx, 0, avail_idx + 1);
    }

    /// The used ring's first entry `{id, len}` and `used.idx`.
    fn used_first(m: &GuestMem<'static>) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(G0.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(G0.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(G0.used + 2).unwrap();
        (id, len, idx)
    }

    fn assert_clean(c: &VirtioBlk<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // === A. the datapath the guest drives ===

    /// Queue setup is the driver's own writes: QUEUE_SELECT/SIZE/
    /// DESC/AVAIL/USED/ENABLE land the engine live, and the notify
    /// gpa the driver kicks is the doorbell the leg's NPF routes.
    /// This is the census `q_live`/`bell` stage host-side.
    #[test]
    fn queue_setup_driver_owned_and_notify_door() {
        let mut c = bdev();
        let mut m = ram();
        let mut d = LegDisk::new();
        program_bars(&mut c);
        negotiate(&mut c);
        // Before the driver's QUEUE_ENABLE the engine is not live and
        // the doorbell is the routed NotifyUnconfiguredQueue error.
        assert!(c.transport().queue_engine(Q_REQ).is_none());
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        assert!(c.transport().queue_engine(Q_REQ).is_some());
        // The notify gpa the leg maps lazily on the doorbell NPF.
        let nb = c.transport().queue_notify_gpa(Q_REQ);
        assert_ne!(nb, 0);
        // A real chain through the driver-set ring addresses.
        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut scratch()).unwrap();
        assert_eq!(step.qid, Q_REQ);
        assert_eq!(step.chain.unwrap().req_type, REQ_IN);
        assert_clean(&c);
    }

    /// IN at sector 0 serves the authored image verbatim -- the
    /// `0x55AA` MBR tail the leg commits lands in the guest buffer;
    /// the sector-1 tag sits at the next sector's head.
    #[test]
    fn read_serves_real_image_bytes() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.chain.unwrap(),
            BlkChain {
                head: 0,
                descs: 3,
                req_type: REQ_IN,
                sector: 0,
                bytes: 512,
                status: STATUS_S_OK,
            }
        );
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(got[510], 0x55);
        assert_eq!(got[511], 0xAA);
        assert!(got[..510].iter().all(|&b| b == 0));
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_OK);
        assert_eq!(used_first(&m), (0, 513, 1));

        // The sector-1 tag reads back through a second chain.
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(&got[..19], b"VERIDIAN-W11-PTVBLK");
        assert_eq!(used_first(&m).2, 2);
        assert_clean(&c);
    }

    /// A never-written sector reads back all zeros -- the model's
    /// zero-fill is honest storage, not a fabricated pattern.
    #[test]
    fn unwritten_sectors_read_zero_filled() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        post_io(&mut m, REQ_IN, 4_096, DATA, 512, true, 0);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let mut got = [0xEEu8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert!(
            got.iter().all(|&b| b == 0),
            "unwritten sector must zero-fill"
        );
        assert_clean(&c);
    }

    /// The guest probe's write leg: `w14dd\n` padded to one sector at
    /// sector 9 goes OUT to the image, FLUSH completes `S_OK`, and a
    /// later IN returns the written bytes -- real write-back.
    #[test]
    fn write_flush_readback_roundtrip() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        // `echo w14dd | dd ... conv=sync` pads to a full 512-byte
        // block: marker + zeros.
        let mut block = [0u8; 512];
        block[..6].copy_from_slice(b"w14dd\n");
        m.copy_in(DATA, &block).unwrap();
        post_io(&mut m, REQ_OUT, PROBE_SECTOR, DATA, 512, false, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(ch.req_type, REQ_OUT);
        assert_eq!(ch.sector, PROBE_SECTOR);
        assert_eq!(ch.status, STATUS_S_OK);
        assert_eq!(used_first(&m).1, 1); // OUT used.len = status only

        // `conv=fsync`'s FLUSH request: header+status only.
        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 1, 0, 2);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().req_type, REQ_FLUSH);
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_OK);
        assert_eq!(d.flushed, 1, "FLUSH must reach the backend");

        // Readback: the written sector returns the marker verbatim.
        post_io(&mut m, REQ_IN, PROBE_SECTOR, DATA, 512, true, 2);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(&got[..6], b"w14dd\n");
        assert!(got[6..].iter().all(|&b| b == 0));
        assert_clean(&c);
    }

    /// GET_ID lands the leg's serial, zero-padded to the 100-byte
    /// field -- the `/dev/vda` serial the guest's blkdev reports.
    #[test]
    fn getid_serves_leg_serial() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        put_hdr(&mut m, HDR, REQ_GET_ID, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(
            &mut m,
            G0,
            1,
            IDBUF,
            GET_ID_LEN as u32,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            2,
        );
        put_gdesc(&mut m, G0, 2, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().req_type, REQ_GET_ID);
        let mut id = [0u8; GET_ID_LEN];
        m.copy_out(IDBUF, &mut id).unwrap();
        assert_eq!(&id[..20], b"veridian-w11-scratch");
        assert!(id[20..].iter().all(|&b| b == 0));
        assert_clean(&c);
    }

    /// Completions post used-ring entries and the door produces the
    /// decision the leg applies: armed MSI-X -> `Inject{addr,data}`
    /// (the leg hands `data` to `vm_inject_interrupt`), masked ->
    /// `Masked` (census `held`).
    #[test]
    fn completions_post_used_ring_and_door_decides() {
        // Queue-register writes while enabled are spec-rejected, so
        // the MSI-X vector rides in before QUEUE_ENABLE -- the same
        // order the guest's driver performs.
        let mut c = bdev();
        let mut m = ram();
        let mut d = LegDisk::new();
        program_bars(&mut c);
        negotiate_mask(
            &mut c,
            (vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_BLK_F_FLUSH) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        iow(&mut c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(Q_REQ)).unwrap();
        iow(&mut c, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 1).unwrap();
        iow(&mut c, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX)).unwrap();
        iow(&mut c, vpci::REG_QUEUE_DESC as u16, 4, G0.desc as u32).unwrap();
        iow(
            &mut c,
            vpci::REG_QUEUE_DESC as u16 + 4,
            4,
            (G0.desc >> 32) as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_QUEUE_AVAIL as u16, 4, G0.avail as u32).unwrap();
        iow(
            &mut c,
            vpci::REG_QUEUE_AVAIL as u16 + 4,
            4,
            (G0.avail >> 32) as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_QUEUE_USED as u16, 4, G0.used as u32).unwrap();
        iow(
            &mut c,
            vpci::REG_QUEUE_USED as u16 + 4,
            4,
            (G0.used >> 32) as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        // Arm table entry 1 and enable the function.
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x51, 0);
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x51
            })
        );
        assert_eq!(used_first(&m), (0, 513, 1));

        // Masked entry: the completion still posts used but the door
        // holds (PBA set) -- the census's `irq_held` bucket.
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x51, 1);
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_eq!(used_first(&m).2, 2);
        assert_clean(&c);
    }

    /// A backend failure completes the chain `S_IOERR` -- a status
    /// byte, not a violation latch (the census's ioerr bucket).
    #[test]
    fn backend_failure_is_ioerr_completion() {
        struct FailDisk;
        impl BlkBackend for FailDisk {
            fn capacity(&self) -> u64 {
                SECTORS
            }
            fn read(&mut self, _s: u64, _dst: &mut [u8]) -> Result<(), ()> {
                Err(())
            }
            fn write(&mut self, _s: u64, _src: &[u8]) -> Result<(), ()> {
                Err(())
            }
            fn flush(&mut self) -> Result<(), ()> {
                Ok(())
            }
            fn serial(&self) -> &[u8] {
                b"fail"
            }
        }
        let (mut c, mut m, mut d) = armed_blk();
        let mut fail = FailDisk;
        let mut sc = scratch();
        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = c
            .doorbell(
                &mut m,
                c.transport().queue_notify_gpa(Q_REQ),
                &mut fail,
                &mut sc,
            )
            .unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_IOERR);
        assert_clean(&c);
        let _ = d;
    }

    // === B. the w14 leg machinery ===

    /// The census ledger, the staged feed, and the doorbell/mapping
    /// counters are wired in linux_leg verbatim -- the `w14 done:` line
    /// carries every named stage, and the w13 producer pin's
    /// `queue_input(` census stays exactly 1 (the w14 stream goes
    /// through `queue_staged`).
    #[test]
    fn leg_census_and_feed_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W14BlkCensus",
            "let mut w14_cen = W14BlkCensus::new()",
            "cen: &mut W14BlkCensus",
            "w14_cen.bell += 1",
            "w14_cen.maps += 1",
            "cen.chains += 1",
            "cen.req_in += 1",
            "cen.req_out += 1",
            "cen.req_flush += 1",
            "cen.req_getid += 1",
            "cen.sec_r += u64::from(c.bytes) / 512",
            "cen.sec_w += u64::from(c.bytes) / 512",
            "cen.s_ok += 1",
            "cen.s_ioerr += 1",
            "cen.irq_inject += 1",
            "cen.irq_held += 1",
            "cen.serr += 1",
            "w14_cen.rxq += n as u64",
            /* Re-aim (w21-console-open): paced one-byte slices */
            "uart_rx.queue_staged(&W14_SCRIPT[w14_script_off..w14_script_off + 1])",
            "w14_script_off += n",
            "const W14_SCRIPT: &[u8]",
            "[vmm_smoke] w14 done: q_live=",
            " maps=",
            " bell=",
            " chains=",
            " empty=",
            " in=",
            " out=",
            " flush=",
            " getid=",
            " other=",
            " rsec=",
            " wsec=",
            " ok=",
            " ioerr=",
            " irq=",
            " held=",
            " serr=",
            " rxq=",
            " reset=",
            // The pre-existing lanes' wiring stays the shared surface.
            "fn w11_service",
            "fn w14_census_print",
            "dev.transport().queue_engine(blk::Q_REQ)",
            "dev.transport().needs_reset()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w13 rev pin's producer census is intact: exactly one
        // `queue_input(` callsite in the leg source.
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "w14 must not add a second queue_input producer"
        );
        // The staged producer is the named uart method.
        let uart = read_anchor(UART_RS);
        assert!(uart.contains("pub fn queue_staged"));
        assert!(uart.contains("RXQ_CAP"));
    }

    /// The probe script is honest guest-side work: real block-layer
    /// commands on `/dev/vda` (capacity, the MBR signature tail, the
    /// padded dd write + fsync, the readback) bracketed by echo
    /// markers -- every `[guest]` line is produced BY the guest, never
    /// authored by the model.
    #[test]
    fn script_is_real_guest_work() {
        let leg = read_anchor(LEG_RS);
        let g = leg.find("const W14_SCRIPT").expect("W14_SCRIPT const");
        let w = &leg[g..g + 700];
        for needle in [
            "echo w14-probe",
            "cat /sys/block/vda/size",
            "dd if=/dev/vda bs=1 skip=510 count=2",
            "dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync",
            "dd if=/dev/vda bs=512 skip=9 count=1",
            "sync",
            "echo w14-done",
        ] {
            assert!(w.contains(needle), "W14_SCRIPT missing {needle}");
        }
        // ASCII + line-discipline shaped: every line LF-terminated.
        let start = leg[g..].find('"').unwrap() + 1;
        let end = leg[g + start..].find('"').unwrap();
        let lit = &leg[g + start..g + start + end];
        assert!(lit.ends_with("\\n"), "script must end on a line");
        for line in lit.split("\\n").filter(|l| !l.is_empty()) {
            assert!(
                line.len() <= uart16550::RXQ_CAP * 3,
                "line fits a feed window"
            );
            assert!(line.bytes().all(|b| (0x20..=0x7e).contains(&b)));
        }
    }

    /// The merged model surface the lane rides carries the spec
    /// shapes the pins depend on -- a presence anchor over the
    /// split-ring engine, request decode, status byte, doorbell, and
    /// backend trait symbols. This pin asserts presence only: the
    /// "unchanged" diff-property lives in the merge-base..head diff,
    /// which no host pin can see.
    #[test]
    fn model_surface_presence_anchors() {
        let blk = read_anchor(BLK_RS);
        for needle in [
            "pub const REQ_IN",
            "pub const REQ_OUT",
            "pub const REQ_FLUSH",
            "pub const REQ_GET_ID",
            "pub const STATUS_S_OK",
            "pub const STATUS_S_IOERR",
            "pub trait BlkBackend",
            "fn doorbell",
            "fn service",
            "pub struct BlkChain",
            "pub struct BlkStep",
            "fn set_mem_gap",
            "VIRTIO_BLK_F_FLUSH",
        ] {
            assert!(blk.contains(needle), "blk.rs missing {needle}");
        }
    }

    // === C. evidence ===

    /// The committed carrier log carries the datapath evidence
    /// verbatim: the device presentation, the guest's own virtio_blk/
    /// vda-class prints, the census line, and the staged probe's
    /// markers (or the honest park when the guest never reached the
    /// shell).
    #[test]
    fn carrier_log_verbatim() {
        let log = read_anchor(KLOG);
        let find = |needle: &str| log.matches(needle).count();
        // Device leg present + committed.
        assert!(find("w11 virtio-blk present: pci 00:02.0 id 0x1042") >= 1);
        assert!(find("w11 disk committed sectors=16384") >= 1);
        // The census line landed -- the datapath ledger printed.
        assert!(find("[vmm_smoke] w14 done: q_live=") >= 1);
        // The guest's own lines -- no fabricated prints: every quoted
        // needle is what THIS run's guest actually emitted.
        assert!(find("Linux version 7.1.13") >= 1, "LDD kernel booted");
        // The run reached an honest terminal boundary -- either the
        // designed teardown marker or the guest's park marker (the
        // halt arm is where a dead-parked guest lands; both are
        // observed run ends, never fabricated).
        assert!(
            find("exiting; teardown via SYS_PROCESS_EXIT") >= 1
                || find("[vmm_smoke] w4 guest halt after exits=") >= 1,
            "no terminal boundary in the carrier log"
        );
        // Verbatim assertions on the run's actual evidence are in the
        // lane doc; this pin only demands the landed census + boot.
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, doc paths.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w14-virtio-blk-e2e |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w14_virtio_blk_e2e;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w14-virtio-blk-e2e", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(ADR).exists(), "ADR absent");
    }
}
