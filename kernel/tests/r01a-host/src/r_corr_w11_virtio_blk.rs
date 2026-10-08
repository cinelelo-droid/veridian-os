//! CORRECTIVE leg — lane `corr-w11-virtio-blk` closing all six
//! findings of the hostile review `feat/rev-w11-virtio-blk`
//! (verdict REVISE — 0c/0M/4m/2n,
//! `docs/reviews/REVIEW_W11_VIRTIO_BLK.md`, review PR #133 against
//! impl head `115e72ec4` / impl PR #129). Branched off the review
//! head, which already carried `origin/wave1/integration`
//! @`4a50e8145` — the integration merge was a no-op.
//!
//!   * F-W11VB-REV-1 (m): a len-0 writable status desc now rules
//!     `StatusBad` + `DEVICE_NEEDS_RESET` — `tail.len == 0` joins
//!     the writability gate (blk.rs), so the status byte can no
//!     longer land at `tail.addr - 1` outside every offered desc.
//!   * F-W11VB-REV-2 (m): the gated-type table implements the
//!     spec's real boundaries — `9 | 11 | 13..=21` route
//!     `FeatureNotNegotiated` (GET_LIFETIME=9, DISCARD=11,
//!     WRITE_ZEROES=13, SECURE_ERASE=14, zoned family 15..=21);
//!     unassigned 10/12/>=22 route `UnknownType`.
//!   * F-W11VB-REV-3 (m): the BAR3 shadow/pin/read splices index
//!     the BAR3-dword byte lane `off + i - CFG_BAR3_LO` instead of
//!     the value-image index `i` — correct for every cfg access
//!     shape (`off != CFG_BAR3_LO`, sub-dword, straddle).
//!   * F-W11VB-REV-4 (m): `"r_w11_virtio_blk"` and
//!     `"| w11-virtio-blk |"` self-admitted into the
//!     `successor_admits` MODS/ROWS tables (the lib.rs convention
//!     the lane skipped); the corr lane's own names admitted in
//!     the same pass.
//!   * F-W11VB-REV-5 (n): the ADR names the BAR3 probe-lookalike
//!     (`0xFFFF_F000` real-base write wedging the interrupt leg),
//!     rewrite-never-remaps, and dead `eager map failed` NPF arm
//!     bounds verbatim.
//!   * F-W11VB-REV-6 (n): the ADR names `W11Disk` (not `LegDisk`)
//!     and the silent-drop irq disposition (not "log bounded").
//!
//! `defect_*_w11vb_rev*` pins flip green via the artifact fixes —
//! zero edits to the review file's defect tests.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, ram, Geom, G0, IO_BASE, MSIX_BASE, NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::blk::{
        BlkBackend, BlkDeviceCfg, BlkError, VirtioBlk, Q_REQ, REQ_IN, VIRTIO_BLK_F_FLUSH,
    };
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W11_VIRTIO_BLK.md";
    const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w11_virtio_blk.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W11_VIRTIO_BLK.md";
    const LANE_DOC: &str = "docs/tracku/W11_VIRTIO_BLK_CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w11-virtio-blk.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    const CAPACITY: u64 = 64;
    const HDR: u64 = 0x4_0000;
    const STB: u64 = 0x4_3000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// In-RAM array disk — same shape as the lane/rev pin harness so
    /// the defect legs re-derive identically.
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
            b"r-corr-w11-disk"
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

    /// The lane's negotiated mask (INDIRECT|EVENT_IDX|FLUSH low,
    /// VERSION_1 high) — the same feature set the leg installs.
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

    // ---- F-W11VB-REV-1 closure -------------------------------------

    /// The len-0 writable status desc now rules `StatusBad` +
    /// NEEDS_RESET, and the byte before the desc is untouched — the
    /// stray `tail.addr - 1` write is unreachable.
    #[test]
    fn corr_rev1_len0_status_desc_rules() {
        let (mut c, mut m, mut dsk) = armed_blk();
        let mut sc = scratch();
        post_hdr_status_chain(&mut m, REQ_IN, 0);
        let e = c
            .service(&mut m, &mut dsk, &mut sc)
            .expect_err("len-0 status desc must not complete");
        assert!(
            matches!(e, BlkError::StatusBad { index: 1, .. }),
            "want StatusBad on the len-0 tail, got {e:?}"
        );
        assert!(c.transport().needs_reset(), "NEEDS_RESET not latched");
        assert_eq!(
            m.read_obj_unaligned::<u8>(STB - 1).unwrap(),
            0u8,
            "status byte written outside the offered desc"
        );
        // The source gate itself: len is ruled, not just writability.
        let blk = flat(&read_anchor(BLK_RS));
        assert!(
            blk.contains("if!tail.writable||tail.len==0{"),
            "the len-0 status arm is absent"
        );
    }

    /// A legal len-1 status desc still completes — the fix rules the
    /// degenerate shape, not the normal one.
    #[test]
    fn corr_rev1_legal_status_desc_still_completes() {
        let (mut c, mut m, mut dsk) = armed_blk();
        let mut sc = scratch();
        post_hdr_status_chain(&mut m, REQ_IN, 1);
        let step = c
            .service(&mut m, &mut dsk, &mut sc)
            .expect("a legal chain must complete");
        assert!(step.chain.is_some(), "the chain was not consumed");
        assert_eq!(m.read_obj_unaligned::<u8>(STB).unwrap(), 0u8);
        assert!(
            !c.transport().needs_reset(),
            "legal chain latched NEEDS_RESET"
        );
    }

    // ---- F-W11VB-REV-2 closure -------------------------------------

    /// The table now implements the spec boundaries end-to-end:
    /// spec-assigned behind-unoffered-feature types
    /// (GET_LIFETIME=9 + zoned 19/20/21 — plus the already-gated
    /// 11/13/14/15..=18) rule `FeatureNotNegotiated`; unassigned
    /// values (10, 12) rule `UnknownType`. Both latch NEEDS_RESET.
    #[test]
    fn corr_rev2_type_table_boundaries() {
        for req_type in [9u32, 19, 20, 21] {
            let (mut c, mut m, mut dsk) = armed_blk();
            let mut sc = scratch();
            post_hdr_status_chain(&mut m, req_type, 1);
            let e = c
                .service(&mut m, &mut dsk, &mut sc)
                .expect_err("assigned-behind-feature type must rule");
            assert!(
                matches!(e, BlkError::FeatureNotNegotiated { .. }),
                "type {req_type}: want FeatureNotNegotiated, got {e:?}"
            );
            assert!(c.transport().needs_reset(), "type {req_type}: no latch");
        }
        for req_type in [10u32, 12] {
            let (mut c, mut m, mut dsk) = armed_blk();
            let mut sc = scratch();
            post_hdr_status_chain(&mut m, req_type, 1);
            let e = c
                .service(&mut m, &mut dsk, &mut sc)
                .expect_err("unassigned type must rule");
            assert!(
                matches!(e, BlkError::UnknownType { .. }),
                "type {req_type}: want UnknownType, got {e:?}"
            );
            assert!(c.transport().needs_reset(), "type {req_type}: no latch");
        }
        // The gated arm is the spec's real set.
        let blk = flat(&read_anchor(BLK_RS));
        assert!(
            blk.contains("9|11|13..=21=>"),
            "the gated-type arm boundaries are wrong"
        );
    }

    // ---- F-W11VB-REV-3 closure -------------------------------------

    /// Every BAR3 splice indexes the BAR3-dword byte lane
    /// (`off + i - CFG_BAR3_LO`), not the value-image index: the
    /// three misindexed forms are gone and the lane-offset form is
    /// present in both the write (shadow + forwarded pin) and read
    /// (echo) legs.
    #[test]
    fn corr_rev3_bar3_splice_lanes() {
        let leg = flat(&read_anchor(LEG_RS));
        for gone in [
            "sh[i]=val.to_le_bytes()[i]",
            "eff[i]=pin[i]",
            "bytes[i]=sh[i]",
        ] {
            assert!(
                !leg.contains(gone),
                "BAR3 splice still indexes the value-image lane: {gone}"
            );
        }
        for fixed in [
            "letlane=offasusize+i-CFG_BAR3_LOasusize;",
            "sh[lane]=val.to_le_bytes()[i]",
            "eff[i]=pin[lane]",
            "bytes[i]=sh[lane]",
        ] {
            assert!(
                leg.contains(fixed),
                "BAR3 lane-indexed splice absent: {fixed}"
            );
        }
    }

    // ---- F-W11VB-REV-4 closure -------------------------------------

    /// The lane's own names are admitted into the shared tables, and
    /// the corr lane self-admits in the same pass (the convention
    /// that keeps predecessor END pins green).
    #[test]
    fn corr_rev4_self_admits_present() {
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w11_virtio_blk\"",
            "\"| w11-virtio-blk |\"",
            "\"r_corr_w11_virtio_blk\"",
            "\"| w11-virtio-blk-corr |\"",
        ] {
            assert!(
                lib.contains(needle),
                "successor_admits missing {needle} — self-admit convention"
            );
        }
    }

    // ---- F-W11VB-REV-5 closure -------------------------------------

    /// The ADR names all three BAR3 bounds verbatim: the
    /// probe-lookalike (`0xFFFF_F000`), rewrite-never-remaps, and
    /// the dead `eager map failed` NPF arm. The code arms stay —
    /// stated, not removed.
    #[test]
    fn corr_rev5_bar3_bounds_named() {
        let adr = flat(&read_anchor(ADR));
        for needle in [
            "0xFFFF_F000",
            "probe-lookalike",
            "rewritecanneverremap",
            "eagermapfailed",
        ] {
            assert!(adr.contains(needle), "ADR bound unnamed: {needle}");
        }
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains("0xFFFF_F000") && leg.contains("eagermapfailed"),
            "the code arms the ADR now names are gone"
        );
    }

    // ---- F-W11VB-REV-6 closure -------------------------------------

    /// The ADR names the real backend type `W11Disk` and the
    /// silent-drop irq disposition — `LegDisk` and "log bounded" are
    /// gone.
    #[test]
    fn corr_rev6_adr_names_fixed() {
        let adr = flat(&read_anchor(ADR));
        assert!(adr.contains("W11Disk"), "ADR does not name W11Disk");
        assert!(!adr.contains("LegDisk"), "ADR still names LegDisk");
        assert!(
            !adr.contains("logbounded"),
            "ADR still claims a bounded log that does not exist"
        );
    }

    // ---- defect-green re-derivation --------------------------------

    /// Zero edits to the review file's defect tests: all six
    /// `defect_*_w11vb_rev*` pins sit verbatim at this head and now
    /// hold by the artifact fixes.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_m_w11vb_rev1_zero_len_status_desc_must_rule",
            "defect_m_w11vb_rev2_type_table_boundaries",
            "defect_m_w11vb_rev3_bar3_splice_lane_index",
            "defect_m_w11vb_rev4_mods_rows_self_admit",
            "defect_n_w11vb_rev5_bar3_bounds_unnamed",
            "defect_n_w11vb_rev6_adr_names_legdisk",
        ] {
            assert!(rev.contains(needle), "the review file drifted: {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W11VB-REV-1",
            "F-W11VB-REV-2",
            "F-W11VB-REV-3",
            "F-W11VB-REV-4",
            "F-W11VB-REV-5",
            "F-W11VB-REV-6",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
    }

    // ---- bookkeeping ------------------------------------------------

    /// TRACK-U `| w11-virtio-blk-corr |` END row + lib.rs END decl +
    /// lane doc + sidecar all present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKU);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w11-virtio-blk-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w11_virtio_blk;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w11_virtio_blk;"),
            "corr decl absent"
        );
        assert!(anchor_path(LANE_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
    }
}
