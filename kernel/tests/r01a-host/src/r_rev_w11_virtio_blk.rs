//! Lane `rev-w11-virtio-blk`: the hostile independent review of
//! `w11-virtio-blk` (PR #129 -> `wave1/integration`, merged base
//! `4a50e8145`, lane head `115e72ec4`) — every claim re-derived from
//! the merged head, nothing trusted from the PR text. Verdict:
//! **REVISE** — 0 critical / 0 major / 4 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW_W11_VIRTIO_BLK.md`.
//!
//! Green re-derivation pins cover the claims that held up: merge +
//! wire/ABI surface, the real §5.2.6.4 state machine riding the
//! shared queue engine (no forked virtqueue), the CF8/CFC PCI wiring
//! at 00:02.0 id 0x1042, the flat-window cptr/index-0 math
//! re-derived from `cap/space.rs` + the leg glue, the K-leg log
//! verbatim needles, and bookkeeping END placement.
//!
//! The REVISE findings carry expected-red `defect_*` pins — each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w11vb_rev1_zero_len_status_desc_must_rule` — a
//!   len-0 writable status desc must rule `StatusBad` +
//!   NEEDS_RESET; today the status byte lands at `tail.addr - 1`,
//!   outside every offered descriptor.
//! - `defect_m_w11vb_rev2_type_table_boundaries` — spec-assigned
//!   behind-feature types GET_LIFETIME=9 and zoned 19/20/21 must
//!   rule `FeatureNotNegotiated`; unassigned 10/12 must rule
//!   `UnknownType`. The merged table swaps the boundaries.
//! - `defect_m_w11vb_rev3_bar3_splice_lane_index` — the BAR3
//!   shadow/pin/read splices must index the BAR3-dword byte lane
//!   (`cfg_off + i - CFG_BAR3_LO`), not the value-image index `i`.
//! - `defect_m_w11vb_rev4_mods_rows_self_admit` — the lane's pin mod
//!   and ledger row must be self-admitted into lib.rs's
//!   `successor_admits` MODS/ROWS tables (the convention at
//!   lib.rs:10632-10634 that keeps predecessor END pins green).
//! - `defect_n_w11vb_rev5_bar3_bounds_unnamed` — the ADR must name
//!   the probe-lookalike/rewrite BAR3 bounds, or the code must not
//!   carry them.
//! - `defect_n_w11vb_rev6_adr_names_legdisk` — the ADR must name the
//!   real `W11Disk` type and the silent-drop irq disposition, not
//!   `LegDisk`/"log bounded".

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, ram, Geom, G0, IO_BASE, MSIX_BASE, NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::blk::{
        BlkBackend, BlkDeviceCfg, BlkError, BlkStep, VirtioBlk, Q_REQ, REQ_IN, VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const ADR: &str = "docs/adr/W11_VIRTIO_BLK.md";
    const TRACKU_DOC: &str = "docs/tracku/W11_VIRTIO_BLK.md";
    const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w11_virtio_blk.rs";
    const KLOG: &str = "kernel/logs/w11-virtio-blk/carrier-release.host-smp1-m512.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/w11-virtio-blk.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W11_VIRTIO_BLK.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Device capacity under test: 64 sectors (32 KiB) — same shape
    /// as the lane pins so behavior re-derives identically.
    const CAPACITY: u64 = 64;
    const HDR: u64 = 0x4_0000;
    const STB: u64 = 0x4_3000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// In-RAM array disk: sector s starts with its index byte so a
    /// read-back proves a real backend round-trip.
    struct ArrayDisk {
        img: &'static mut [u8],
    }

    impl ArrayDisk {
        fn new(sectors: usize) -> Self {
            let img: &'static mut [u8] = Box::leak(vec![0u8; sectors * 512].into_boxed_slice());
            for (s, chunk) in img.chunks_mut(512).enumerate() {
                chunk[0] = s as u8;
            }
            ArrayDisk { img }
        }
    }

    impl BlkBackend for ArrayDisk {
        fn capacity(&self) -> u64 {
            (self.img.len() / 512) as u64
        }
        fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()> {
            let off = (sector * 512) as usize;
            dst.copy_from_slice(&self.img[off..off + dst.len()]);
            Ok(())
        }
        fn write(&mut self, sector: u64, src: &[u8]) -> Result<(), ()> {
            let off = (sector * 512) as usize;
            self.img[off..off + src.len()].copy_from_slice(src);
            Ok(())
        }
        fn flush(&mut self) -> Result<(), ()> {
            Ok(())
        }
        fn serial(&self) -> &[u8] {
            b"r-rev-w11-disk"
        }
    }

    fn bdev() -> VirtioBlk<'static> {
        let cfg = Box::leak(Box::new(BlkDeviceCfg::new(CAPACITY)));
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
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
        )
        .unwrap();
    }

    fn iow(c: &mut VirtioBlk<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn wr_status(c: &mut VirtioBlk<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// The lane's own negotiated mask (INDIRECT|EVENT_IDX|FLUSH low,
    /// VERSION_1 high) — re-derived so the defect legs run on the same
    /// feature set the leg installs.
    fn negotiate(c: &mut VirtioBlk<'static>) {
        wr_status(c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX | VIRTIO_BLK_F_FLUSH) as u32,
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

    fn armed_blk() -> (VirtioBlk<'static>, GuestMem<'static>, ArrayDisk) {
        let mut c = bdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        (c, m, ArrayDisk::new(CAPACITY as usize))
    }

    /// Write the 16-byte request header `{type, ioprio=0, sector}`.
    fn put_hdr(m: &mut GuestMem<'static>, gpa: u64, req_type: u32, sector: u64) {
        let mut h = [0u8; 16];
        h[0..4].copy_from_slice(&req_type.to_le_bytes());
        h[8..16].copy_from_slice(&sector.to_le_bytes());
        m.copy_in(gpa, &h).unwrap();
    }

    /// A bare `[hdr(read,16), status(write,len)]` chain at ring slot 0.
    fn post_hdr_status_chain(m: &mut GuestMem<'static>, req_type: u32, status_len: u32) {
        put_gdesc(m, G0, 0, HDR, 16, vq::VIRTQ_DESC_F_NEXT, 1);
        put_gdesc(m, G0, 1, STB, status_len, vq::VIRTQ_DESC_F_WRITE, 0);
        put_hdr(m, HDR, req_type, 0);
        post_avail(m, G0, 0, 0, 1);
    }

    // ═══ merge + surface re-derivation ═══

    /// Wire/ABI: the lane is harness-side — the kernel surface the
    /// window claim rides (`cptr_has_remaining_bits`, the index-0
    /// cptr-sharing rule) is present in the merged kernel source.
    /// `git diff base..lane` showed zero `kernel/src`/`shared/` bytes
    /// moved; the load-bearing kernel behavior is pinned instead.
    #[test]
    fn merge_surface_and_kernel_rule() {
        let space = flat(&read_anchor(SPACE_RS));
        assert!(
            space.contains("cptr_has_remaining_bits"),
            "the index-0 cptr-sharing rule the window claim rides on is absent"
        );
        // The lane pin file, review doc, ADR and tracku doc are all
        // real anchors at the merged head.
        assert!(anchor_path(LANE_PIN).exists(), "lane pin file absent");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(ADR).exists(), "ADR absent");
        assert!(anchor_path(TRACKU_DOC).exists(), "tracku doc absent");
        // No committed merge markers anywhere in the lane's files.
        for rel in [BLK_RS, LEG_RS, ADR, TRACKU_DOC, LANE_PIN] {
            let src = read_anchor(rel);
            for m in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(!src.contains(m), "{rel} carries a merge marker {m}");
            }
        }
    }

    // ═══ device model + leg wiring ═══

    /// The model is the real §5.2.6.4 machine and rides the shared
    /// queue engine — no second virtqueue implementation in blk.rs;
    /// the engine's own bounds (cycle/bounds/indirect guards) are
    /// present in queue.rs; sector overflow is a saturating check;
    /// every routed violation latches `set_needs_reset`.
    #[test]
    fn model_rides_shared_engine() {
        let blk = flat(&read_anchor(BLK_RS));
        assert!(
            blk.contains("#![forbid(unsafe_code)]"),
            "blk.rs dropped forbid(unsafe_code)"
        );
        // PCI id 0x1042 is a computed const: 0x1040 + VIRTIO_DEV_BLK(2).
        assert!(
            blk.contains("BLK_PCI_ID:u16=0x1040+VIRTIO_DEV_BLK")
                && blk.contains("VIRTIO_DEV_BLK:u16=2"),
            "PCI id drifted from 0x1042"
        );
        // Real dispatch: IN/OUT/FLUSH/GET_ID arms + routed errors.
        for n in [
            "REQ_IN",
            "REQ_OUT",
            "REQ_FLUSH",
            "REQ_GET_ID",
            "FeatureNotNegotiated",
            "UnknownType",
            "StatusBad",
            "HeaderBad",
            "DataDirection",
            "SectorOutOfCapacity",
            "FlushWithData",
            "set_needs_reset",
            "checked_add(sectors)",
            "%512",
        ] {
            assert!(blk.contains(n), "blk.rs missing {n}");
        }
        // Rides the engine: uses its verbs, defines none of them.
        for verb in [
            "pop_avail",
            "complete(",
            "raise_queue_irq",
            "notify_decode",
            "queue_engine",
        ] {
            assert!(
                blk.contains(verb),
                "blk.rs not riding the engine verb {verb}"
            );
        }
        for banned in [
            "fnwalk_chain",
            "fnwalk_indirect",
            "fnpop_avail",
            "fnmark_visited",
        ] {
            assert!(!blk.contains(banned), "blk.rs forks the engine: {banned}");
        }
        // The engine guards exist where they are used.
        let q = flat(&read_anchor("vmm_smoke/src/virtio/queue.rs"));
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

    /// The CF8/CFC mechanism-1 bridge decodes bus0/dev2/fn0 and the
    /// BAR0 I/O window forwards to the model — the enumeration claim
    /// is code, not just the log line.
    #[test]
    fn pci_bridge_wiring() {
        let leg = flat(&read_anchor(LEG_RS));
        for n in [
            "W11_PCI_DEVNO:u64=2",
            "PCI_CONFIG_ADDR_PORT",
            "PCI_CONFIG_DATA_PORT",
            "w11_cfg_decode",
            "w11_cfg_read",
            "w11_cfg_write",
            "w11_bar3_span",
            "w11_service",
            "queue_engine(blk::Q_REQ)",
            "vm_inject_interrupt",
            "w11_present",
            "bus_in_default",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // CF8 latch lives on the I/O dispatch path.
        assert!(leg.contains("w11_cf8="), "CF8 latch write missing");
    }

    // ═══ the flat-window claim, re-derived ═══

    /// Index-0 nested caps share the containing CNode's cptr; the leg
    /// covers that single unresolvable page with scratch, keeps the
    /// index-0 hole in `GpaMap::read` (short-stop at the containing
    /// rec's start), and fails overlapping descs via `set_mem_gap`.
    /// Payload members map through `window_slot + ((first_slot+j)<<12)`,
    /// and every mint-time root-slot map still lands before the move.
    #[test]
    fn flat_window_index0_claim() {
        let leg = flat(&read_anchor(LEG_RS));
        // Hole detection + cover.
        assert!(
            leg.contains("member.first_slot+j==0"),
            "index-0 member detection gone"
        );
        assert!(leg.contains("w11_hole_gpa=gpa"), "hole GPA capture gone");
        assert!(leg.contains("set_mem_gap"), "mem_gap arm gone");
        // Member maps skip the index-0 cap and use the shifted slot.
        assert!(
            leg.contains("info.window_slot+((member.first_slot+j)<<12)"),
            "payload member map math changed"
        );
        // Mint-time root-slot maps (zero-fill + authored frames).
        assert!(
            leg.contains("vspace_map_frame(con::CONSUMER_WORK_SLOT"),
            "zero-fill mint map moved"
        );
        assert!(
            leg.contains("vspace_map_frame(slot,W11_GVA_BASE+"),
            "authored mint map moved"
        );
        // The hole page is scratch-covered for the window.
        assert!(
            leg.contains("W11_GVA_BASE+w11_hole_gpa"),
            "hole scratch cover gone"
        );
        // GpaMap::read: window path gated on win_len, hole short-stop.
        assert!(leg.contains("self.win_len!=0"), "window fallback arm gone");
        assert!(
            leg.contains("wrapping_sub(self.hole_gpa)<4096"),
            "hole short-stop gone"
        );
    }

    // ═══ evidence verbatim ═══

    /// The K-leg needles the lane cites are live-true at this head:
    /// flat-window commit, disk commit, PCI present line, and the
    /// w9-identical park (same Calibrating line, same census rip).
    #[test]
    fn kleg_evidence_verbatim() {
        let log = read_anchor(KLOG);
        for n in [
            "w11 flat window gva=0x100000000000 len=0x3400000",
            "w11 disk committed sectors=16384",
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "Calibrating delay loop",
            "w9 timer park census rip=0xffffffff810023ef",
        ] {
            assert!(log.contains(n), "K-log needle missing: {n}");
        }
        // No service/IO/bar3 error lines — consistent with the guest
        // parking before PCI enumeration (the w10-parked probe claim).
        for bad in [
            "w11 svc err",
            "io_write err",
            "io_read err",
            "bar3 map failed",
            "notify map fail",
        ] {
            assert!(!log.contains(bad), "unexpected error line: {bad}");
        }
        // Honest bound named verbatim: the guest virtio_blk/vda probe
        // is parked on w10's LAPIC tick.
        let tracku = read_anchor(TRACKU_DOC);
        assert!(
            tracku.contains("virtio_blk"),
            "tracku drops the parked probe line"
        );
        assert!(tracku.contains("LAPIC"), "tracku drops the w10 blocker");
        // Backing-image provenance: a generated scratch disk, sized
        // by W11_DISK_SECTORS = 16_384 (8 MiB), tagged in the ADR.
        let adr = read_anchor(ADR);
        assert!(
            flat(&adr).contains("W11_DISK_SECTORS"),
            "disk sizing not documented"
        );
        assert!(
            flat(&adr).contains("Provenance:generated"),
            "disk provenance not documented"
        );
        let leg_flat = flat(&read_anchor(LEG_RS));
        assert!(
            leg_flat.contains("W11_DISK_SECTORS:u64=16_384"),
            "8 MiB disk sizing drifted"
        );
    }

    /// The lane's 25-pin behavioral claim re-derived at this head: an
    /// armed device completes a real IN request — backend provenance
    /// bytes land in the data desc and `S_OK` lands in the status
    /// desc through the same service path the leg calls.
    #[test]
    fn lane_behavior_rederived_in() {
        const DATA: u64 = 0x4_1000;
        let (mut c, mut m, mut dsk) = armed_blk();
        let mut sc = scratch();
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
        put_hdr(&mut m, HDR, REQ_IN, 3);
        post_avail(&mut m, G0, 0, 0, 1);
        let step: BlkStep = c
            .service(&mut m, &mut dsk, &mut sc)
            .expect("IN must complete");
        let _ = step;
        // Sector-3 provenance byte at the head of the data buffer.
        assert_eq!(
            m.read_obj_unaligned::<u8>(DATA).unwrap(),
            3u8,
            "IN data not from backend"
        );
        // Status byte S_OK at the tail desc.
        assert_eq!(
            m.read_obj_unaligned::<u8>(STB).unwrap(),
            0u8,
            "status byte not S_OK"
        );
        // Device stays clean — no routed violation on a legal chain.
        assert!(
            !c.transport().needs_reset(),
            "legal chain latched NEEDS_RESET"
        );
    }

    // ═══ bookkeeping: END placement + admit-table duty ═══

    /// The review's own END placement is self-pinned (the same rule
    /// every lane is held to), and both the lane's and the review's
    /// lib.rs/TRACK-U entries exist.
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
            last_mod == "pub mod r_rev_w11_virtio_blk;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKU);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| w11-virtio-blk-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        // The lane's own entries exist (END-checked by the lane's own
        // pins; presence re-pinned here).
        assert!(lib.contains("pub mod r_w11_virtio_blk;"), "lane decl gone");
        assert!(ledger.contains("| w11-virtio-blk |"), "lane row gone");
        // Self-admission duty for the REVIEW lane's own names.
        assert!(
            lib.contains("\"r_rev_w11_virtio_blk\""),
            "MODS missing review admit"
        );
        assert!(
            lib.contains("\"| w11-virtio-blk-rev |\""),
            "ROWS missing review admit"
        );
        // Sidecar + review doc exist.
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar absent");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
    }

    // ═══ defect pins — expected-red until a corr lane lands ═══

    /// F-W11VB-REV-1: a writable status desc with `len == 0` cannot
    /// carry the status byte — the correct state is a routed
    /// `StatusBad` violation + NEEDS_RESET and **no** guest-RAM write
    /// outside the offered descs. Merged code checks writability only
    /// (blk.rs:438) and writes at `tail.addr + tail.len - 1` (:591) —
    /// one byte before the desc.
    #[test]
    fn defect_m_w11vb_rev1_zero_len_status_desc_must_rule() {
        let (mut c, mut m, mut dsk) = armed_blk();
        let mut sc = scratch();
        post_hdr_status_chain(&mut m, REQ_IN, 0);
        let got = c.service(&mut m, &mut dsk, &mut sc);
        let e = got.expect_err("len-0 status desc completed a request — stray write at addr-1");
        assert!(
            matches!(e, BlkError::StatusBad { index: 1, .. }),
            "want StatusBad on the len-0 tail, got {e:?}"
        );
        assert!(
            c.transport().needs_reset(),
            "violation must latch NEEDS_RESET"
        );
        // The byte before the desc must be untouched.
        assert_eq!(
            m.read_obj_unaligned::<u8>(STB - 1).unwrap(),
            0u8,
            "status byte written outside the offered desc"
        );
    }

    /// F-W11VB-REV-2: the gated-type table boundary. Spec-assigned
    /// behind-unoffered-feature types — GET_LIFETIME=9 and the rest of
    /// the zoned family (ZONE_FINISH=19, ZONE_RESET=20,
    /// ZONE_RESET_ALL=21; the comment's "15..=18" truncates it) —
    /// must rule `FeatureNotNegotiated`; truly unassigned values
    /// (10, 12) must rule `UnknownType`. Merged code routes 9 and
    /// 19..=21 to UnknownType and unassigned 10 to
    /// FeatureNotNegotiated — contradicting the arm comment, the
    /// error doc, and ADR §5.
    #[test]
    fn defect_m_w11vb_rev2_type_table_boundaries() {
        for req_type in [9u32, 19, 20, 21] {
            let (mut c, mut m, mut dsk) = armed_blk();
            let mut sc = scratch();
            post_hdr_status_chain(&mut m, req_type, 1);
            let got = c.service(&mut m, &mut dsk, &mut sc);
            let e = got.expect_err("assigned-behind-feature type must rule");
            assert!(
                matches!(e, BlkError::FeatureNotNegotiated { .. }),
                "type {req_type}: want FeatureNotNegotiated, got {e:?}"
            );
            assert!(
                c.transport().needs_reset(),
                "type {req_type}: NEEDS_RESET not latched"
            );
        }
        for req_type in [10u32, 12] {
            let (mut c, mut m, mut dsk) = armed_blk();
            let mut sc = scratch();
            post_hdr_status_chain(&mut m, req_type, 1);
            let got = c.service(&mut m, &mut dsk, &mut sc);
            let e = got.expect_err("unassigned type must rule");
            assert!(
                matches!(e, BlkError::UnknownType { .. }),
                "type {req_type}: want UnknownType, got {e:?}"
            );
            assert!(
                c.transport().needs_reset(),
                "type {req_type}: NEEDS_RESET not latched"
            );
        }
    }

    /// F-W11VB-REV-3: the BAR3 shadow/pin/read splices must use the
    /// BAR3-dword byte lane, not the value-image index. The three
    /// misindexed splices (`sh[i] = val…[i]`, `eff[i] = pin[i]`,
    /// `bytes[i] = sh[i]`) must be gone from linux_leg.rs — the
    /// correct code offsets the lane by `off - CFG_BAR3_LO`.
    #[test]
    fn defect_m_w11vb_rev3_bar3_splice_lane_index() {
        let leg = flat(&read_anchor(LEG_RS));
        for splice in [
            "sh[i]=val.to_le_bytes()[i]",
            "eff[i]=pin[i]",
            "bytes[i]=sh[i]",
        ] {
            assert!(
                !leg.contains(splice),
                "BAR3 splice still indexes the value-image lane: {splice}"
            );
        }
    }

    /// F-W11VB-REV-4: the lane never self-admitted its names into the
    /// `successor_admits` MODS/ROWS tables — the convention at
    /// lib.rs:10632-10634 ("every pub mod … every `| lane |` ledger
    /// row label is a legal successor") that keeps predecessor END
    /// pins green. Both entries must exist.
    #[test]
    fn defect_m_w11vb_rev4_mods_rows_self_admit() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w11_virtio_blk\""),
            "lane never admitted its pin mod into successor_admits MODS"
        );
        assert!(
            lib.contains("\"| w11-virtio-blk |\""),
            "lane never admitted its ledger row into successor_admits ROWS"
        );
    }

    /// F-W11VB-REV-5: the BAR3 probe-lookalike bound (a real
    /// `0xFFFFFxxx` base write is classified a size-probe, never
    /// commits, and wedges the interrupt leg) must either be named in
    /// the ADR or not exist in the code.
    #[test]
    fn defect_n_w11vb_rev5_bar3_bounds_unnamed() {
        let adr = flat(&read_anchor(ADR));
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            adr.contains("FFFF_F000") || !leg.contains("0xFFFF_F000"),
            "probe-lookalike bound present in code but unnamed in the ADR"
        );
    }

    /// F-W11VB-REV-6: the ADR must name the real leg backend type
    /// `W11Disk` (not `LegDisk`) and the silent-drop irq disposition
    /// (not "log bounded" — no such log exists at linux_leg.rs:830).
    #[test]
    fn defect_n_w11vb_rev6_adr_names_legdisk() {
        let adr = flat(&read_anchor(ADR));
        assert!(
            adr.contains("W11Disk"),
            "ADR still names a type that does not exist"
        );
        assert!(
            !adr.contains("LegDisk"),
            "ADR still names a type that does not exist"
        );
        assert!(
            !adr.contains("logbounded"),
            "ADR still claims a bounded log that is not in the code"
        );
    }
}
