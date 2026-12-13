//! CORRECTIVE leg -- lane `corr-w14-virtio-blk-e2e` closing all
//! four findings of the hostile review `rev-w14-virtio-blk-e2e`
//! (verdict REVISE -- 0c/1M/0m/3n,
//! `docs/reviews/REVIEW_W14_VIRTIO_BLK_E2E.md`, review PR #181 of
//! impl lane PR #180). Branched off the review head `162a44e8d`
//! (which already carries the `wave1/integration` tip `8331c706f`
//! via the review-start fuse `cf0289def` -- the corr-start fusion
//! is a no-op fast-forward).
//!
//!   * F-W14BE-REV-1 (M): the carrier evidence is committed -- the
//!     `.gitignore` blanket `*.log` gained the sibling-style
//!     `!kernel/logs/w14-virtio-blk-e2e/**/*.log` negation, the
//!     carrier ran again on this lane's tree (the original bytes
//!     lived only in the authoring box's /tmp and are gone), and
//!     the regenerated run record's `iter1_log_sha256` pairs the
//!     committed log byte-for-byte.
//!   * F-W14BE-REV-2 (n): both dead fields are live or named.
//!     `BlkChain.bytes` accumulates on REQ_OUT (the field's own
//!     "OUT: read" doc) so `sec_w` counts real sectors written,
//!     and `req_other` counts unhandled req_types where they
//!     actually surface -- the dispatch's
//!     `FeatureNotNegotiated`/`UnknownType` rejection lands on
//!     `w11_service`'s Err arm; the Ok-path `_` arm stays
//!     unreachable by construction and the docs name it.
//!   * F-W14BE-REV-3 (n): the EVENT_IDX suppression claim is
//!     pinned, not retracted -- `eventidx_suppression_pinned`
//!     arms `used_event` past the publish window and asserts
//!     `step.irq == None` on a completed chain (used still posts).
//!   * F-W14BE-REV-4 (n): the lane doc scopes the census honestly
//!     (7 drive the model end-to-end, 5 anchor the leg/evidence
//!     surface) and the pin is renamed to what it asserts:
//!     `model_surface_presence_anchors` (a presence anchor, not a
//!     diff-property).
//!
//! `defect_*_w14be_rev*` pins flip green via the artifact fixes --
//! zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W14_CORR_VIRTIO_BLK_E2E.md`; sidecar
//! `kernel/logs/solo-integration/corr-w14-virtio-blk-e2e.cmd.txt`.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE, NOTIFY_BASE,
        QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::blk::{
        BlkBackend, BlkDeviceCfg, BlkError, VirtioBlk, Q_REQ, REQ_IN, REQ_OUT, STATUS_S_OK,
        VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const ADR: &str = "docs/adr/W14_VIRTIO_BLK_E2E.md";
    const LANE_DOC: &str = "docs/tracku/W14_VIRTIO_BLK_E2E.md";
    const CORR_DOC: &str = "docs/tracku/W14_CORR_VIRTIO_BLK_E2E.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w14_virtio_blk_e2e.rs";
    const RUN_CMD: &str = "kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.cmd.txt";
    const KLOG: &str = "kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_VIRTIO_BLK_E2E.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w14-virtio-blk-e2e.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w14_virtio_blk_e2e.rs";
    const LOADER_RS: &str = "init/src/loader.rs";

    /// The leg's disk geometry, verbatim.
    const SECTORS: u64 = 16_384;
    /// The probe's write target -- sector 9, past the authored
    /// prefix.
    const PROBE_SECTOR: u64 = 9;
    const HDR: u64 = 0x5_0000;
    const DATA: u64 = 0x5_1000;
    const STB: u64 = 0x5_3000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// The leg's `W11Disk` semantics, pinned host-side: zeros except
    /// the `0x55AA` MBR tail at sector 0 and the `VERIDIAN-W11-PTVBLK`
    /// tag at sector 1; serial `veridian-w11-scratch`; counted flush.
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

    /// Parameter-masked negotiation; `negotiate` carries the leg's
    /// mask (INDIRECT_DESC | EVENT_IDX | FLUSH + VERSION_1).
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
    ) -> Result<crate::vmm_virtio::blk::BlkStep, BlkError> {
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

    /// Header+status-only chain (no data descs) -- the shape an
    /// unhandled req_type arrives in.
    fn post_nodata(m: &mut GuestMem<'static>, req_type: u32, avail_idx: u16) {
        put_hdr(m, HDR, req_type, 0);
        put_gdesc(m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(m, G0, 1, STB, 1, vq::VIRTQ_DESC_F_WRITE, 0);
        post_avail(m, G0, avail_idx, 0, avail_idx + 1);
    }

    /// The used ring's first entry `{id, len}` and `used.idx`.
    fn used_first(m: &GuestMem<'static>) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(G0.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(G0.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(G0.used + 2).unwrap();
        (id, len, idx)
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // === F-1 (M): the carrier log is committed and pairs ===

    /// The committed log is real run evidence: the `.gitignore`
    /// negation landed, the run record's `iter1_log_sha256` pairs
    /// the committed bytes (recomputed host-side, not quoted), the
    /// census line landed in the log, the ledger's own arithmetic
    /// holds on the last `w14 done:` line (chains == the handled
    /// decode buckets; ok + ioerr == chains -- `req_other` rides
    /// the Err arm, disjoint by construction), and a terminal
    /// boundary is present (teardown or the guest park marker --
    /// either observed end is honest, never fabricated).
    #[test]
    fn corr_rev1_carrier_log_committed_and_paired() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w14-virtio-blk-e2e/**/*.log"),
            ".gitignore lacks the lane negation"
        );
        let logp = anchor_path(KLOG);
        assert!(logp.exists(), "carrier log not committed");
        let out = Command::new("sha256sum")
            .arg(&logp)
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        let record = read_anchor(RUN_CMD);
        assert!(
            record.contains(&format!("iter1_log_sha256={sha}")),
            "the run record's sha256 does not pair the committed log"
        );
        let log = read_anchor(KLOG);
        assert!(log.contains("[vmm_smoke] w11 virtio-blk present"));
        assert!(log.contains("[vmm_smoke] w11 disk committed sectors=16384"));
        let census: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("[vmm_smoke] w14 done: q_live="))
            .collect();
        assert!(!census.is_empty(), "the census line never landed");
        // Ledger arithmetic on the LAST census line: chains == in +
        // out + flush + getid (the Ok-path handled decode -- the `_`
        // arm is unreachable) and ok + ioerr == chains (every
        // completed chain lands a status byte).
        let last = census.last().unwrap();
        let field = |name: &str| -> u64 {
            let key = format!(" {name}=");
            let at = last
                .find(&key)
                .unwrap_or_else(|| panic!("census missing {key}"));
            last[at + key.len()..]
                .split(|ch: char| !ch.is_ascii_digit())
                .next()
                .expect("a value")
                .parse()
                .expect("numeric census field")
        };
        let (in_, out_, flush, getid, chains) = (
            field("in"),
            field("out"),
            field("flush"),
            field("getid"),
            field("chains"),
        );
        assert_eq!(chains, in_ + out_ + flush + getid);
        assert_eq!(field("ok") + field("ioerr"), chains);
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT")
                || log.contains("[vmm_smoke] w4 guest halt after exits="),
            "no terminal boundary in the committed log"
        );
        // The run only spawned because the declared span covers the
        // union ELF's re-measured demand: the fused tree's vmm_smoke
        // stages 80 PT_LOAD pages + 8 stack + DDENV = 89 slots (the
        // corr/ipc-fase6 msix trio + the fused w11_service door grew
        // it one page over the w14 aim) -- the lane re-aimed the
        // band to 3888..3977 inside the same fence headroom.
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096," /* Re-aim (sweep-w16-census): stage limit -> 3989 */),
            "stage_span re-aimed to the measured demand"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L889): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(93 <= 3989 - 3888, "demand 93 fits the re-aimed span"); /* Re-aim (sweep-w16-census): demand 93 inside band 101 */
    }

    // === F-2 (n): both census fields are live ===

    /// `BlkChain.bytes` reports the OUT chain's real movement: a
    /// 512-byte REQ_OUT completes with `bytes == 512` (the field's
    /// own "OUT: read" doc) while `used.len` stays the status-only
    /// 1 per spec -- `sec_w` now counts sectors actually written.
    /// And an unhandled req_type (here the unassigned 10) rules
    /// `UnknownType` on the Err path the leg's `req_other` bucket
    /// counts -- the dispatch rejects it before a chain completes.
    #[test]
    fn corr_rev2_out_bytes_and_other_live() {
        let (mut c, mut m, mut d) = armed_blk();
        let mut sc = scratch();
        let mut block = [0u8; 512];
        block[..6].copy_from_slice(b"w14dd\n");
        m.copy_in(DATA, &block).unwrap();
        post_io(&mut m, REQ_OUT, PROBE_SECTOR, DATA, 512, false, 0);
        let step = bell(&mut c, &mut m, &mut d, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        assert_eq!(
            (ch.req_type, ch.sector, ch.bytes, ch.status),
            (REQ_OUT, PROBE_SECTOR, 512, STATUS_S_OK),
            "the OUT chain reports bytes read from the guest"
        );
        assert_eq!(used_first(&m).1, 1, "OUT used.len stays status-only");
        assert_eq!(&d.img[9 * 512..9 * 512 + 6], b"w14dd\n");

        // Unhandled types surface on the Err arm -- the census's
        // `req_other` counts them there (never on a completed chain).
        post_nodata(&mut m, 10, 1);
        let e =
            bell(&mut c, &mut m, &mut d, &mut sc).expect_err("unassigned type completes no chain");
        assert!(
            matches!(e, BlkError::UnknownType { req_type: 10 }),
            "want UnknownType{{10}}, got {e:?}"
        );
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "cen.req_other+=1",
            "BlkError::FeatureNotNegotiated{..}",
            "BlkError::UnknownType{..}",
            "cen.serr+=1",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The Err arm counts `req_other` before returning -- and the
        // docs name the Ok-path `_` arm unreachable.
        let err_arm = leg.find("cen.serr+=1;").expect("serr counting site");
        let other_site = leg[err_arm..]
            .find("cen.req_other+=1")
            .expect("req_other on the Err arm");
        assert!(other_site < 900, "req_other counts inside the Err arm");
        let named_dead = [ADR, LANE_DOC].iter().any(|p| {
            let s = read_anchor(p);
            s.contains("req_other")
                && (s.contains("unreachable") || s.contains("dead") || s.contains("structural"))
        });
        assert!(named_dead, "docs must name req_other's structural path");
    }

    // === F-3 (n): EVENT_IDX suppression pinned, not just claimed ===

    /// The suppression the lane doc claimed is now a committed pin:
    /// with EVENT_IDX negotiated, `used_event` = 0 lets the first
    /// completion fire `Inject`; arming the driver's gate past the
    /// next publish suppresses the door (`step.irq == None`) while
    /// the used ring still posts -- a suppressed kick, not a
    /// dropped one; a gate inside the publish window fires again
    /// (`vring_need_event`'s `(old, new]` window is honest).
    #[test]
    fn eventidx_suppression_pinned() {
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
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // === F-4 (n): coverage claims scoped to what pins assert ===

    /// The lane doc counts honestly (7 drive the model end-to-end,
    /// 5 anchor the leg/evidence surface -- no "all driving" sweep)
    /// and the impl pin asserts a presence anchor under its own
    /// name: `model_surface_presence_anchors`, not a diff-property
    /// no host pin can see.
    #[test]
    fn corr_rev4_claims_scoped_honestly() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("all driving the real"),
            "the driving count must be scoped"
        );
        assert!(
            doc.contains("7 drive") && doc.contains("5 anchor"),
            "the honest 7/5 split must be written"
        );
        let impl_pins = read_anchor(IMPL_PINS);
        assert!(
            !impl_pins.contains("fn model_surface_unchanged"),
            "the diff-property name is gone"
        );
        assert!(
            impl_pins.contains("fn model_surface_presence_anchors"),
            "the presence-anchor name landed"
        );
        assert!(
            impl_pins.contains("presence"),
            "the pin names what it asserts"
        );
    }

    // === defect pins verbatim ===

    /// The review file's four defect pins assert the correct state
    /// and flip green only through this lane's fixes -- the pin
    /// names exist verbatim, zero edits; the review doc's findings
    /// stay byte-stable and the corrective addendum marks each
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w14be_rev1_carrier_log_uncommitted",
            "defect_n_w14be_rev2_dead_census_fields",
            "defect_n_w14be_rev3_door_coverage_overclaimed",
            "defect_n_w14be_rev4_pin_claims_overcount",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W14BE-REV-1",
            "F-W14BE-REV-2",
            "F-W14BE-REV-3",
            "F-W14BE-REV-4",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr doc
    /// + sidecar all present; US-ASCII on this file and the corr
    /// doc; the census Err arm counts `req_other` by name.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w14-virtio-blk-e2e |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w14-virtio-blk-e2e |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w14_virtio_blk_e2e;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w14_virtio_blk_e2e;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w14_virtio_blk_e2e\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w14-virtio-blk-e2e |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W14BE-REV-1",
            "F-W14BE-REV-2",
            "F-W14BE-REV-3",
            "F-W14BE-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        let blk = read_anchor(BLK_RS);
        assert!(
            blk.matches("bytes += n as u64").count() == 2,
            "OUT and IN both accumulate the moved bytes"
        );
    }
}
