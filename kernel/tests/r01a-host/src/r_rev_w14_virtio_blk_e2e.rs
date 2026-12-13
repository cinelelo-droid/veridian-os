//! Lane `rev-w14-virtio-blk-e2e`: the hostile independent review of
//! `w14-virtio-blk-e2e` (PR #180 -> `wave1/integration`; impl head
//! `4b6c694b5`, reviewed at the fused head `cf0289def` = impl +
//! wave tip `8331c706f`). Verdict: **REVISE** - 0 critical /
//! 1 major / 0 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW_W14_VIRTIO_BLK_E2E.md`.
//!
//! Green re-derivation pins cover the claims that held up: the spec
//! datapath end-to-end (notify decode -> chain walk -> direction
//! gates -> status byte -> FLUSH -> used post, plus
//! IOERR-is-a-completion), the door decisions INCLUDING the
//! EVENT_IDX suppression the lane doc claims but no committed pin
//! drives (this file drives it live), the leg wiring (one shared
//! census across both `w11_service` call sites, the staged feed's
//! arm gate, `queue_staged` as a thin `queue_input` wrapper, the
//! halt-arm census inside the rev pin's 400-byte latch window), the
//! probe script's legality + the zero-w14-bytes model surface, the
//! exit-debited interrupt mechanism behind the park attribution,
//! the run record's honest runner shape, and the review
//! bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w14be_rev1_carrier_log_uncommitted` - the carrier
//!   log was never committed (`.gitignore`'s blanket `*.log`
//!   applies; no `!kernel/logs/w14-virtio-blk-e2e/**` negation like
//!   every sibling carrier lane carries), so the lane's own
//!   `carrier_log_verbatim` panics on a clean checkout (11/12, not
//!   12/12) and every log-side claim - the pv_native_safe_halt
//!   dead-park, the initcall6 ordering, the all-zero census, the
//!   sha256 pairing - is asserted, not re-derivable. Correct state:
//!   the log committed AND the negation landed AND the record's
//!   `iter1_log_sha256` pairs the committed bytes.
//! - `defect_n_w14be_rev2_dead_census_fields` - `wsec` is pinned to
//!   0 forever (`BlkChain.bytes` is accumulated only in the REQ_IN
//!   arm despite its own "OUT: read" doc; `sec_w += c.bytes/512`
//!   adds 0 on every OUT chain), and `other` is unreachable (every
//!   unhandled req_type fails before completing - serr, never
//!   other). Correct state: the OUT chain reports bytes moved per
//!   the model's own doc (or the leg stops feeding `sec_w` from the
//!   dead field), AND `req_other` is dropped or named dead.
//! - `defect_n_w14be_rev3_door_coverage_overclaimed` - the lane doc
//!   table claims `completions_post_used_ring_and_door_decides`
//!   binds "EVENT_IDX suppresses the spec-conformant second kick",
//!   but the test negotiates EVENT_IDX out. Correct state: a
//!   committed pin arms `used_event` and asserts the suppressed
//!   `irq == None`, or the claims scope to armed/masked.
//! - `defect_n_w14be_rev4_pin_claims_overcount` - "12 tests, all
//!   driving the real VirtioBlk" (7 drive; 5 are source/evidence
//!   anchors) and `model_surface_unchanged` names a diff-property
//!   it cannot detect (presence of 13 needles only). Correct
//!   state: the count scoped honestly AND the pin renamed or
//!   deepened.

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
        BlkBackend, BlkDeviceCfg, VirtioBlk, GET_ID_LEN, Q_REQ, REQ_FLUSH, REQ_GET_ID, REQ_IN,
        REQ_OUT, STATUS_S_IOERR, STATUS_S_OK, VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const ADR: &str = "docs/adr/W14_VIRTIO_BLK_E2E.md";
    const LANE_DOC: &str = "docs/tracku/W14_VIRTIO_BLK_E2E.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w14_virtio_blk_e2e.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_corr_w14_virtio_blk_e2e.rs";
    const RUN_CMD: &str = "kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.cmd.txt";
    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const KLOG: &str = "kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w14-virtio-blk-e2e.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_VIRTIO_BLK_E2E.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs";

    /// The leg's disk geometry, verbatim.
    const SECTORS: u64 = 16_384;
    /// The probe's write target -- sector 9, past the authored
    /// prefix.
    const PROBE_SECTOR: u64 = 9;
    const HDR: u64 = 0x5_0000;
    const DATA: u64 = 0x5_1000;
    const STB: u64 = 0x5_3000;
    const IDBUF: u64 = 0x5_4000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// An independently written backend with the leg's claimed image
    /// semantics: 16,384 zeroed sectors, the `0x55AA` MBR tail at
    /// sector 0, the `VERIDIAN-W11-PTVBLK` tag at sector 1, serial
    /// `veridian-w11-scratch`, sector-windowed reads/writes, a
    /// counted flush.
    struct ProbeDisk {
        img: &'static mut [u8],
        flushed: u64,
    }

    impl ProbeDisk {
        fn new() -> Self {
            let img: &'static mut [u8] =
                Box::leak(vec![0u8; SECTORS as usize * 512].into_boxed_slice());
            img[510] = 0x55;
            img[511] = 0xAA;
            img[512..512 + 19].copy_from_slice(b"VERIDIAN-W11-PTVBLK");
            ProbeDisk { img, flushed: 0 }
        }
    }

    impl BlkBackend for ProbeDisk {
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

    fn bdev() -> VirtioBlk<'static> {
        let cfg = Box::leak(Box::new(BlkDeviceCfg::new(SECTORS)));
        VirtioBlk::new(cfg, QMAX, RAM_LEN as u64)
    }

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
            // Re-aim (orch4-triage): 30062b651 gates MSI-X delivery on BUS_MASTER.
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

    /// Parameter-masked negotiation: the leg's guest negotiates
    /// INDIRECT_DESC | EVENT_IDX | FLUSH + VERSION_1; the door
    /// tests vary the mask.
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

    fn negotiate(c: &mut VirtioBlk<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_BLK_F_FLUSH) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    /// Queue-register program order the guest's driver performs:
    /// the MSI-X vector rides in before QUEUE_ENABLE.
    fn enable_queue(c: &mut VirtioBlk<'static>, qid: u16, size: u16, g: Geom, vector: u16) {
        iow(c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid)).unwrap();
        iow(c, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, u32::from(vector)).unwrap();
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

    fn armed_blk() -> (VirtioBlk<'static>, GuestMem<'static>, ProbeDisk) {
        let mut c = bdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0, vpci::MSIX_VECTOR_NONE);
        (c, m, ProbeDisk::new())
    }

    /// Ring the requestq through the model's doorbell -- the same
    /// gpa the leg's notify-page NPF routes into `w11_service`.
    fn bell(
        c: &mut VirtioBlk<'static>,
        m: &mut GuestMem<'static>,
        d: &mut ProbeDisk,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<crate::vmm_virtio::blk::BlkStep, crate::vmm_virtio::blk::BlkError> {
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        c.doorbell(m, gpa, d, sc)
    }

    fn put_hdr(m: &mut GuestMem<'static>, gpa: u64, req_type: u32, sector: u64) {
        let mut h = [0u8; 16];
        h[0..4].copy_from_slice(&req_type.to_le_bytes());
        h[8..16].copy_from_slice(&sector.to_le_bytes());
        m.copy_in(gpa, &h).unwrap();
    }

    /// The canonical 3-desc chain `{hdr(R), data, status(W)}`;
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

    /// The used ring's `i`-th entry `{id, len}`.
    fn used_elem(m: &GuestMem<'static>, i: u64) -> (u32, u32) {
        let id = m.read_obj_unaligned::<u32>(G0.used + 4 + i * 8).unwrap();
        let len = m.read_obj_unaligned::<u32>(G0.used + 8 + i * 8).unwrap();
        (id, len)
    }

    fn assert_clean(c: &VirtioBlk<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // === A. the model really is the spec datapath ===

    /// The whole datapath re-driven as one pass: driver-set GPAs
    /// make the engine live; IN returns the authored image bytes
    /// with `S_OK` and a used post; an unwritten sector zero-fills;
    /// OUT writes real bytes, FLUSH latches the backend, and the
    /// readback returns them; GET_ID serves the serial padded to
    /// 100 bytes.
    #[test]
    fn spec_datapath_rederived() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();

        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            (ch.req_type, ch.sector, ch.bytes, ch.status),
            (REQ_IN, 0, 512, STATUS_S_OK)
        );
        assert_eq!(used_first(&m), (0, 513, 1));
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(&got[510..512], &[0x55, 0xAA]);
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(&got[..19], b"VERIDIAN-W11-PTVBLK");
        assert_eq!(used_first(&m).2, 2);

        post_io(&mut m, REQ_IN, 4_096, DATA, 512, true, 2);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let mut got = [0xEEu8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert!(got.iter().all(|&b| b == 0), "unwritten sector zero-fills");

        let mut block = [0u8; 512];
        block[..6].copy_from_slice(b"w14dd\n");
        m.copy_in(DATA, &block).unwrap();
        post_io(&mut m, REQ_OUT, PROBE_SECTOR, DATA, 512, false, 3);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            (ch.req_type, ch.sector, ch.status),
            (REQ_OUT, PROBE_SECTOR, STATUS_S_OK)
        );
        assert_eq!(used_elem(&m, 3), (0, 1), "OUT used.len = status only");

        put_hdr(&mut m, HDR, REQ_FLUSH, 0);
        put_gdesc(&mut m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(&mut m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(&mut m, G0, 4, 0, 5);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().req_type, REQ_FLUSH);
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), STATUS_S_OK);
        assert_eq!(d.flushed, 1, "FLUSH reached the backend");

        post_io(&mut m, REQ_IN, PROBE_SECTOR, DATA, 512, true, 5);
        bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let mut got = [0u8; 512];
        m.copy_out(DATA, &mut got).unwrap();
        assert_eq!(&got[..6], b"w14dd\n", "write-back readback");
        assert!(got[6..].iter().all(|&b| b == 0));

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
        post_avail(&mut m, G0, 6, 0, 7);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().req_type, REQ_GET_ID);
        let mut id = [0u8; GET_ID_LEN];
        m.copy_out(IDBUF, &mut id).unwrap();
        assert_eq!(&id[..20], b"veridian-w11-scratch");
        assert!(id[20..].iter().all(|&b| b == 0));
        assert_clean(&c);
    }

    /// The notify decode is the doorbell path the leg's NPF routes:
    /// `queue_notify_gpa(Q_REQ)` sits inside the leg's
    /// `(gpa & !0xFFF) == notify_bar_base()` predicate; an idle kick
    /// returns no chain; an armed MSI-X entry yields
    /// `Inject{addr,data}` (the `data` the leg hands to
    /// `vm_inject_interrupt`), a masked entry `Masked`.
    #[test]
    fn notify_decode_and_door_decisions_rederived() {
        let mut c = bdev();
        let mut m = ram();
        let mut d = ProbeDisk::new();
        program_bars(&mut c);
        negotiate_mask(
            &mut c,
            (vpci::VIRTIO_F_INDIRECT_DESC | VIRTIO_BLK_F_FLUSH) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        assert!(c.transport().queue_engine(Q_REQ).is_none());
        enable_queue(&mut c, Q_REQ, QMAX, G0, 1);
        assert!(c.transport().queue_engine(Q_REQ).is_some());
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        assert_eq!(
            gpa & !0xFFF,
            c.transport().notify_bar_base(),
            "the notify gpa sits on the page the leg's NPF arm matches"
        );
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x51, 0);
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        let mut sc = scratch();
        let idle = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert!(idle.chain.is_none(), "a kick with nothing posted idles");

        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x51
            })
        );

        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x51, 1);
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.irq, Some(InjectDecision::Masked));
        assert_eq!(used_first(&m).2, 2, "masked still posts used");
        assert_clean(&c);
    }

    /// A failing backend completes the chain `S_IOERR` -- a status
    /// byte and a used post, never a NEEDS_RESET latch; the next
    /// healthy chain still completes.
    #[test]
    fn ioerr_completion_not_reset_rederived() {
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
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        let step = c.doorbell(&mut m, gpa, &mut fail, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            ch.status, STATUS_S_IOERR,
            "backend failure is a status byte"
        );
        assert_eq!(used_first(&m).2, 1, "the IOERR completion posts used");
        assert_clean(&c);
        // Recovery: a healthy chain against the real disk completes.
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().status, STATUS_S_OK);
        assert_clean(&c);
    }

    /// The suppression the lane doc claims but never pins, driven
    /// live: with EVENT_IDX negotiated, `used_event` = 0 lets the
    /// first completion fire `Inject`; arming the driver's gate past
    /// the next publish suppresses the door (`step.irq == None`)
    /// while the used ring still posts -- a suppressed kick, not a
    /// dropped one; re-arming inside the publish window fires again
    /// (`vring_need_event`'s `(old, new]` window is honest).
    #[test]
    fn eventidx_suppression_live_rederived() {
        let mut c = bdev();
        let mut m = ram();
        let mut d = ProbeDisk::new();
        program_bars(&mut c);
        negotiate(&mut c); // EVENT_IDX negotiated
        enable_queue(&mut c, Q_REQ, QMAX, G0, 1);
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x51, 0);
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        // used_event sits at the avail ring's tail.
        let used_event_gpa = G0.avail + vq::avail_ring_bytes(QMAX) - 2;

        let mut sc = scratch();
        post_io(&mut m, REQ_IN, 0, DATA, 512, true, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x51
            }),
            "used_event=0 is inside (0,1] -- the first kick fires"
        );

        // Arm the gate past the next publish: (old,new] = (1,2]
        // excludes event=10 -> suppressed.
        m.write_obj_unaligned::<u16>(used_event_gpa, 10).unwrap();
        post_io(&mut m, REQ_IN, 1, DATA, 512, true, 1);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(step.irq, None, "the spec-conformant second kick suppresses");
        assert_eq!(used_first(&m).2, 2, "suppressed, not dropped");

        // A gate inside the publish window fires again.
        m.write_obj_unaligned::<u16>(used_event_gpa, 2).unwrap();
        post_io(&mut m, REQ_IN, 2, DATA, 512, true, 2);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x51
            }),
            "event=2 is crossed by the (1,3) publish -- the gate is a window"
        );
        assert_clean(&c);
    }

    // === B. the leg wiring ===

    /// One census ledger rides both `w11_service` call sites
    /// (doorbell arm + per-exit poll); `bell` counts the kick before
    /// the service call, `maps` counts only successful notify-page
    /// maps; the staged feed gates on the script bound + RDAI arm +
    /// RTE[4] unmasked and counts accepted wire bytes; the w13
    /// single-shot producer precedes it and stays exactly one
    /// `queue_input(` call site; the halt arm lands the census
    /// print inside the rev pin's 400-byte latch window and again at
    /// teardown.
    #[test]
    fn leg_wiring_feed_and_halt_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W14BlkCensus",
            "let mut w14_cen = W14BlkCensus::new()",
            "cen: &mut W14BlkCensus",
            "w14_cen.bell += 1;\n                            w17_blk.bell += 1;\n                            w11_service(" /* heal (w25-heal-mechanical, AMBIENT_RED L1244): bell+w11 adjacency -> bell+w17_blk.bell+w11 -- the w17 arm inserted between bell and w11_service */,
            "w14_cen.maps += 1;",
            /* Re-aim (w21-console-open): paced one-byte slices */
            "uart_rx.queue_staged(&W14_SCRIPT[w14_script_off..w14_script_off + 1])",
            "w14_script_off += n",
            "w14_cen.rxq += n as u64",
            "w14_script_off < W14_SCRIPT.len()",
            "uart_rx.rdai_armed()",
            "const W14_SCRIPT: &[u8]",
            "[vmm_smoke] w14 done: q_live=",
            "dev.transport().queue_engine(blk::Q_REQ)",
            "dev.transport().needs_reset()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The staged feed's arm gate is the same paced arm the w13
        // feed uses -- Re-aim (w21-console-open): IER.RDAI latched +
        // wire-idle pacing (empty rxq, RBR read), since the guest's
        // irq=0 polling port can never unmask RTE[4].
        let g = leg
            .find("w14_script_off < W14_SCRIPT.len()")
            .expect("feed arm");
        let gw = &leg[g..g + 700];
        assert!(
            gw.contains("rdai_armed()"),
            "the w14 arm gates on IER.RDAI like w13"
        );
        // Two `w11_service` call sites (doorbell arm + per-exit
        // poll) beyond the fn def, and both pass the shared ledger.
        assert_eq!(
            leg.matches("w11_service(").count(),
            4, /* Re-aim (sweep-w16-census): fn def + three service call sites at sweep tip */
            "fn def + exactly two service call sites"
        );
        assert_eq!(
            leg.matches("&mut w14_cen").count(),
            3, /* Re-aim (sweep-w16-census): w14_cen ledger passed at three sites post-msix */
            "both sites pass the shared ledger"
        );
        // The w13 staged producer precedes the w14 arm and the
        // rev pin's producer census is intact: exactly one
        // `queue_input(` call site in the leg. Re-aim
        // (w21-console-open): the w13 feed paces bytewise through
        // the staged cursor slice.
        let w13_arm = leg.find("queue_input(&W13_SCRIPT[").expect("w13 arm");
        assert!(w13_arm < g, "the w13 producer precedes the w14 arm");
        assert_eq!(leg.matches("queue_input(").count(), 1, "single producer");
        // The halt arm: the bare census print lands between the
        // latch and the `w9_halt_census` call -- the fix that closed
        // the rev failure (on the impl branch the call lands at
        // arm+291 B); the rev pin's 400-byte latch window still
        // resolves on the fused tree.
        let arm = leg.find("halt_dumped = true;").expect("halt latch");
        let w14_call = arm
            + leg[arm..]
                .find("w14_census_print(w11_present, &w11_blk, &w14_cen);")
                .expect("halt-arm census call");
        let w9_call = arm + leg[arm..].find("w9_halt_census(&gmap").expect("w9 call");
        assert!(
            arm < w14_call && w14_call < w9_call,
            "the census print sits between the latch and w9_halt_census"
        );
        let win = &leg[arm..arm + 400.min(leg.len() - arm)];
        assert!(
            win.contains("w9_halt_census"),
            "the 400B latch window still resolves"
        );
        // And the census prints again at teardown -- two call sites.
        assert_eq!(
            leg.matches("w14_census_print(w11_present, &w11_blk, &w14_cen)")
                .count(),
            2,
            "census prints at halt arm AND teardown"
        );
    }

    /// The probe script is real guest-side work (vda size, the MBR
    /// tail read, the padded dd write + fsync, readback, the
    /// `w14-done` marker), every line LF-terminated, printable ASCII,
    /// and under the feed window bound. The uart surface gained a
    /// thin `queue_staged` wrapper over `queue_input` -- and the
    /// model files carry zero w14 bytes.
    #[test]
    fn script_and_model_surface_rederived() {
        let leg = read_anchor(LEG_RS);
        let g = leg.find("const W14_SCRIPT").expect("W14_SCRIPT const");
        let w = &leg[g..g + 700];
        for needle in [
            "echo w14-probe",
            "cat /sys/block/vda/size",
            "dd if=/dev/vda bs=1 skip=510 count=2",
            "dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync",
            "dd if=/dev/vda bs=512 skip=9 count=1",
            "echo w14-done",
        ] {
            assert!(w.contains(needle), "W14_SCRIPT missing {needle}");
        }
        let start = leg[g..].find('"').unwrap() + 1;
        let end = leg[g + start..].find('"').unwrap();
        let lit = &leg[g + start..g + start + end];
        assert!(lit.ends_with("\\n"), "script ends on a line");
        for line in lit.split("\\n").filter(|l| !l.is_empty()) {
            assert!(
                line.len() <= uart16550::RXQ_CAP * 3,
                "line fits a feed window"
            );
            assert!(line.bytes().all(|b| (0x20..=0x7e).contains(&b)));
        }
        // The uart wrapper is thin: `queue_staged` delegates to
        // `queue_input` -- the same bounded accept.
        let uart = read_anchor(UART_RS);
        let s = uart.find("pub fn queue_staged").expect("queue_staged");
        assert!(
            uart[s..s + 200].contains("self.queue_input(bytes)"),
            "queue_staged wraps queue_input verbatim"
        );
        // Zero w14 bytes in the merged model surface.
        for f in [BLK_RS, PCI_RS, QUEUE_RS] {
            let src = read_anchor(f);
            assert_eq!(src.matches("w14").count(), 0, "{f} carries w14 bytes");
            assert_eq!(src.matches("W14").count(), 0, "{f} carries W14 bytes");
        }
        // And the surface's spec-critical shapes exist.
        let blk = read_anchor(BLK_RS);
        for needle in [
            "pub const REQ_IN",
            "pub const REQ_OUT",
            "pub const REQ_FLUSH",
            "pub const REQ_GET_ID",
            "pub trait BlkBackend",
            "fn doorbell",
            "fn service",
            "pub struct BlkChain",
        ] {
            assert!(blk.contains(needle), "blk.rs missing {needle}");
        }
    }

    /// The "exit-debited interrupt model" attribution is derivable
    /// from committed leg source: every serviced exit debits the PIT
    /// (`pit2.tick()`) and LAPIC (`lapic.tick()`), and the IRQ0
    /// feeder (`pit2.irq0_due()` -> `take_irq0()` ->
    /// `ioapic.assert_line(pit::PIT_IRQ0_PIN)`) runs on the same
    /// loop -- a guest parked in `pv_native_safe_halt` accrues exits
    /// without progress. The mechanism exists; the log-side claim
    /// rides on F-1.
    #[test]
    fn exit_debited_model_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pit2.tick();",
            "lapic.tick();",
            "pit2.irq0_due()",
            "pit2.take_irq0()",
            "ioapic.assert_line(pit::PIT_IRQ0_PIN)",
            "let lapic_page =",
        ] {
            assert!(
                leg.contains(needle),
                "exit-debited mechanism missing {needle}"
            );
        }
    }

    /// The run record is honest runner shape: same-second
    /// timestamps are the runner's post-run record block (both
    /// fields written after `run_one`), `marker_misses=0`,
    /// `exit_status=0`, `mode=linux-guest-carrier`, `smp=1`,
    /// `memory_mib=768`, `iter1_terminal_marker=observed`. The
    /// sha256 field EXISTS -- its pairing with a committed log is
    /// F-1's defect.
    #[test]
    fn run_record_honesty_rederived() {
        let record = read_anchor(RUN_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "mode=linux-guest-carrier",
            "smp=1",
            "memory_mib=768",
            "iter1_log_sha256=",
        ] {
            assert!(record.contains(needle), "record missing {needle}");
        }
        // Runner-shaped same-second timestamps: the script writes
        // both fields post-run, so equal values are honest.
        let start = record
            .lines()
            .find(|l| l.starts_with("timestamp_start="))
            .map(|l| l.trim_start_matches("timestamp_start="))
            .expect("start field");
        let end = record
            .lines()
            .find(|l| l.starts_with("timestamp_end="))
            .map(|l| l.trim_start_matches("timestamp_end="))
            .expect("end field");
        let runner = read_anchor(RUNNER);
        let si = runner
            .find("timestamp_start=")
            .expect("script writes start");
        let ei = runner.find("timestamp_end=").expect("script writes end");
        assert!(si < ei, "the runner emits start then end post-run");
        let _ = (start, end);
    }

    // === C. bookkeeping ===

    /// This lane's own anchors: the review doc names all four
    /// findings and is US-ASCII; TRACK-U's last row is this lane's
    /// (or a successor's via the hatch); lib.rs END carries `pub mod
    /// r_rev_w14_virtio_blk_e2e;` and the sorted MODS/ROWS admits;
    /// the sidecar exists; this file is US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W14BE-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w14-virtio-blk-e2e-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w14_virtio_blk_e2e;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w14_virtio_blk_e2e\""), "MODS admit");
        assert!(lib.contains("\"| w14-virtio-blk-e2e-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W14BE-REV-1 (M): the carrier evidence is not committed --
    /// `.gitignore`'s blanket `*.log` applies, no
    /// `!kernel/logs/w14-virtio-blk-e2e/**` negation landed (every
    /// sibling carrier lane carries one), and the lane's own
    /// `carrier_log_verbatim` panics on a clean checkout (11/12, not
    /// the claimed 12/12); the run record's `iter1_log_sha256`
    /// pairs with nothing and every log-side claim (the park, the
    /// census lines, the teardown boundary) is asserted rather than
    /// re-derivable. Correct state: the log committed AND the
    /// negation landed AND the recorded sha256 pairs the committed
    /// bytes.
    #[test]
    fn defect_m_w14be_rev1_carrier_log_uncommitted() {
        let logp = anchor_path(KLOG);
        let committed = logp.exists();
        let negated = read_anchor(GITIGNORE).contains("w14-virtio-blk-e2e");
        let paired = if committed {
            let out = Command::new("sha256sum")
                .arg(&logp)
                .output()
                .expect("sha256sum runs");
            let sha = String::from_utf8_lossy(&out.stdout);
            let sha = sha.split_whitespace().next().expect("a sha field");
            read_anchor(RUN_CMD).contains(&format!("iter1_log_sha256={sha}"))
        } else {
            false
        };
        assert!(
            committed && negated && paired,
            "F-W14BE-REV-1: commit the carrier log with the \
             .gitignore negation and pair the record's sha256 \
             (absent: carrier_log_verbatim panics, every carrier \
             claim unre-derivable)"
        );
    }

    /// F-W14BE-REV-2 (n): two census fields are structurally dead.
    /// (a) `wsec` -- `BlkChain.bytes` is accumulated only in the
    /// REQ_IN arm (`blk.rs`), so `cen.sec_w += u64::from(c.bytes)
    /// / 512` adds 0 on every OUT chain; sectors written are
    /// recorded nowhere (the field's own doc says "OUT: read").
    /// (b) `other` -- every unhandled req_type fails in the dispatch
    /// (FeatureNotNegotiated/UnknownType -> `serr`) before a chain
    /// completes, so the `_ => cen.req_other += 1` arm is
    /// unreachable. Correct state: an OUT chain reports its bytes
    /// moved (or the leg stops feeding `sec_w` from the dead field),
    /// AND `req_other` is dropped or named dead in the docs.
    #[test]
    fn defect_n_w14be_rev2_dead_census_fields() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        let mut block = [0u8; 512];
        block[..6].copy_from_slice(b"w14dd\n");
        m.copy_in(DATA, &block).unwrap();
        post_io(&mut m, REQ_OUT, PROBE_SECTOR, DATA, 512, false, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        // Correct state (a): the OUT chain reports bytes moved.
        let out_reports = step.chain.map(|ch| ch.bytes == 512).unwrap_or(false);
        let leg = read_anchor(LEG_RS);
        let wsec_off_dead_field = !leg.contains("cen.sec_w += u64::from(c.bytes)");
        // Correct state (b): `other` dropped or named dead.
        let other_gone = !leg.contains("cen.req_other");
        let named_dead = [ADR, LANE_DOC].iter().any(|p| {
            let s = read_anchor(p);
            s.contains("req_other")
                && (s.contains("unreachable") || s.contains("dead") || s.contains("structural"))
        });
        assert!(
            (out_reports || wsec_off_dead_field) && (other_gone || named_dead),
            "F-W14BE-REV-2: `wsec` must count real sectors (OUT \
             reports bytes moved or stops reading a dead field) and \
             `other` must be dropped or named unreachable"
        );
    }

    /// F-W14BE-REV-3 (n): "EVENT_IDX suppresses the spec-conformant
    /// second kick" is claimed coverage (lane doc pin table + ADR
    /// section 7) but no committed pin asserts it -- the door test
    /// negotiates EVENT_IDX out. Correct state: a committed pin
    /// arms `used_event` and asserts the suppressed `irq == None`,
    /// OR the lane doc table + ADR scope the claim to armed/masked.
    #[test]
    fn defect_n_w14be_rev3_door_coverage_overclaimed() {
        let mut pinned = read_anchor(IMPL_PINS).contains("used_event");
        let corr = anchor_path(CORR_PINS);
        if corr.exists() {
            pinned |= String::from_utf8_lossy(&std::fs::read(&corr).expect("corr pins read"))
                .contains("used_event");
        }
        let doc = read_anchor(LANE_DOC);
        let adr = read_anchor(ADR);
        let scoped = !doc.contains("EVENT_IDX suppresses")
            && !adr.contains("spec-conformant IRQ suppression applies");
        assert!(
            pinned || scoped,
            "F-W14BE-REV-3: pin the suppressed door decision \
             (used_event armed -> irq == None) or scope the coverage \
             claim to armed/masked"
        );
    }

    /// F-W14BE-REV-4 (n): pin-coverage claims overstate what the
    /// pins assert. (a) "12 tests, all driving the real VirtioBlk" --
    /// 7 drive the model; 5 are source/evidence anchors. (b)
    /// `model_surface_unchanged` names a diff-property but asserts
    /// only that 13 needles exist -- a model edit preserving them
    /// still passes. Correct state: the driving count scoped
    /// honestly AND the pin renamed to what it asserts (a presence
    /// anchor) or deepened to a distinguishing model invariant.
    #[test]
    fn defect_n_w14be_rev4_pin_claims_overcount() {
        let doc = read_anchor(LANE_DOC);
        let scoped = !doc.contains("all driving the real");
        let impl_pins = read_anchor(IMPL_PINS);
        let renamed = !impl_pins.contains("fn model_surface_unchanged");
        let deepened = [
            "complete_and_raise",
            "notify_decode",
            "needs_irq",
            "vring_need_event",
        ]
        .iter()
        .any(|n| impl_pins.contains(n));
        assert!(
            scoped && (renamed || deepened),
            "F-W14BE-REV-4: scope the driving count (7 drive, 5 \
             anchor) and rename/deepen the surface pin to what it \
             actually asserts"
        );
    }
}
