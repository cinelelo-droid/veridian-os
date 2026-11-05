//! Phase 31.1 (p31/1-transport): host pins for the virtio-pci transport
//! + split-virtqueue engine in `vmm_smoke/src/virtio/*` — `GuestMem`*/
//! bounds checking, `QueueLayout`/`SplitQueue` chain walking and
//! suppression machinery, and the `VirtioPciDevice` config-space /
//! negotiation / doorbell / MSI-X core. Everything here is H-class;
//! guest-side execution is K-parked (PLAN-PHASE31 evidence class).

#[cfg(test)]
mod tests {
    use crate::vmm_virtio::guestmem::{GuestMem, MemError};
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciDevice, VirtioPciError};
    use crate::vmm_virtio::queue::{
        self as vq, AvailChain, QueueArea, QueueFeatures, QueueLayout, SplitQueue, TableKind,
        ValidatedDesc, VirtqError,
    };

    /// Test RAM extent (64 KiB).
    const RAM_LEN: usize = 0x1_0000;
    /// Two queues everywhere below unless said otherwise.
    const NQ: usize = 2;
    /// Per-queue max size.
    const QMAX: u16 = 8;
    /// I/O BAR base the pins program.
    const IO_BASE: u16 = 0xC000;
    /// Notify BAR base the pins program (never mapped — decode space only).
    const NOTIFY_BASE: u64 = 0x8000_0000;
    /// MSI-X BAR base — inside the test RAM image (RAM-backed, P31-R3).
    const MSIX_BASE: u64 = 0x8000;
    /// Device-cfg bytes (8 B, contents arbitrary — length is what's pinned).
    const DEVCFG: &[u8] = &[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02, 0x03, 0x04];

    // ── queue geometry inside the test RAM ──────────────────────────
    const DESC: u64 = 0x1000;
    const AVAIL: u64 = 0x2000;
    const USED: u64 = 0x3000;

    fn mem() -> GuestMem<'static> {
        // Leaked test image — pins never free, keeps borrows simple.
        GuestMem::new(Box::leak(vec![0u8; RAM_LEN].into_boxed_slice()))
    }

    fn dev() -> VirtioPciDevice<'static, NQ> {
        VirtioPciDevice::new(0x1041, 0x0180_00, DEVCFG, 0, QMAX, RAM_LEN as u64)
    }

    /// Program the I/O BAR + PCI_COMMAND.IO — the precondition every
    /// I/O-space access in these pins needs.
    fn enable_io(d: &mut VirtioPciDevice<'static, NQ>) {
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
            .unwrap();
        d.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
        )
        .unwrap();
    }

    /// Program BAR1 (64-bit notify) at [`NOTIFY_BASE`].
    fn enable_notify_bar(d: &mut VirtioPciDevice<'static, NQ>) {
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, NOTIFY_BASE as u32)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, (NOTIFY_BASE >> 32) as u32)
            .unwrap();
    }

    /// Program BAR3 (MSI-X, RAM-backed) at [`MSIX_BASE`].
    fn enable_msix_bar(d: &mut VirtioPciDevice<'static, NQ>) {
        d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32)
            .unwrap();
    }

    /// `io_write` at a common-cfg register offset.
    fn iow(
        d: &mut VirtioPciDevice<'static, NQ>,
        reg: u16,
        size: u8,
        v: u32,
    ) -> Result<(), VirtioPciError> {
        d.io_write(IO_BASE + reg, size, v)
    }

    fn ior(d: &mut VirtioPciDevice<'static, NQ>, reg: u16, size: u8) -> u32 {
        d.io_read(IO_BASE + reg, size).unwrap()
    }

    fn set_status(d: &mut VirtioPciDevice<'static, NQ>, v: u8) -> Result<(), VirtioPciError> {
        iow(d, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Program the q0 ring at the canonical geometry, then enable it.
    /// Requires FEATURES_OK accepted first.
    fn enable_queue0(d: &mut VirtioPciDevice<'static, NQ>) {
        iow(d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
        iow(d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX)).unwrap();
        iow(d, vpci::REG_QUEUE_DESC as u16, 4, DESC as u32).unwrap();
        iow(d, vpci::REG_QUEUE_DESC as u16 + 4, 4, 0).unwrap();
        iow(d, vpci::REG_QUEUE_AVAIL as u16, 4, AVAIL as u32).unwrap();
        iow(d, vpci::REG_QUEUE_AVAIL as u16 + 4, 4, 0).unwrap();
        iow(d, vpci::REG_QUEUE_USED as u16, 4, USED as u32).unwrap();
        iow(d, vpci::REG_QUEUE_USED as u16 + 4, 4, 0).unwrap();
        iow(d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// The full legal §3.1.1 handshake — ack, driver, features
    /// (INDIRECT|EVENT_IDX|VERSION_1), FEATURES_OK, DRIVER_OK.
    fn negotiate(d: &mut VirtioPciDevice<'static, NQ>) {
        set_status(d, vpci::STATUS_ACKNOWLEDGE).unwrap();
        set_status(d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            d,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
        )
        .unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap(); // VERSION_1
        set_status(
            d,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        set_status(
            d,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        )
        .unwrap();
    }

    /// Write a descriptor-table entry at `desc + index*16`.
    fn put_desc(m: &mut GuestMem, index: u16, addr: u64, len: u32, flags: u16, next: u16) {
        m.copy_in(
            DESC + u64::from(index) * 16,
            &vq::encode_desc(addr, len, flags, next),
        )
        .unwrap();
    }

    fn put_desc_at(
        m: &mut GuestMem,
        table: u64,
        index: u16,
        addr: u64,
        len: u32,
        flags: u16,
        next: u16,
    ) {
        m.copy_in(
            table + u64::from(index) * 16,
            &vq::encode_desc(addr, len, flags, next),
        )
        .unwrap();
    }

    /// A queue engine at the canonical geometry with both features on.
    fn engine(features: QueueFeatures) -> SplitQueue {
        let layout = QueueLayout::compute(QMAX, DESC, AVAIL, USED, RAM_LEN as u64).unwrap();
        SplitQueue::new(layout, features)
    }

    const FEAT_ALL: QueueFeatures = QueueFeatures {
        indirect: true,
        event_idx: true,
    };
    const FEAT_NONE: QueueFeatures = QueueFeatures {
        indirect: false,
        event_idx: false,
    };

    fn scratch<const N: usize>() -> [Option<ValidatedDesc>; N] {
        [None; N]
    }

    // ═══════════════════════ GuestMem ═══════════════════════════════

    /// Bounds + endianness + the round trip, exercised at the edges of
    /// the RAM extent.
    #[test]
    fn guestmem_typed_access_bounds_and_endian() {
        let mut m = mem();
        assert_eq!(m.len(), RAM_LEN as u64);
        assert!(!m.is_empty());

        // Aligned typed writes/reads are little-endian.
        m.write_obj::<u32>(0x10, 0xAABB_CCDD).unwrap();
        assert_eq!(m.read_obj::<u32>(0x10).unwrap(), 0xAABB_CCDD);
        assert_eq!(m.read_obj::<u8>(0x10).unwrap(), 0xDD);
        assert_eq!(m.read_obj::<u8>(0x13).unwrap(), 0xAA);
        m.write_obj::<u64>(0x18, 0x1122_3344_5566_7788).unwrap();
        assert_eq!(m.read_obj::<u16>(0x1E).unwrap(), 0x1122);

        // copy_in / copy_out round trip at the very end of RAM.
        let tail = RAM_LEN as u64 - 8;
        let data = [1u8, 2, 3, 4, 5, 6, 7, 8];
        m.copy_in(tail, &data).unwrap();
        let mut back = [0u8; 8];
        m.copy_out(tail, &mut back).unwrap();
        assert_eq!(back, data);

        // len==0 at exactly the end is legal; len==0 mid-RAM is legal.
        assert!(m.check(RAM_LEN as u64, 0).is_ok());
        assert!(m.check(0x10, 0).is_ok());
        // gpa + len == ram_len is the last legal window.
        assert!(m.check(tail, 8).is_ok());
    }

    /// Off-RAM reaches surface as typed `MemError` — never a panic.
    #[test]
    fn guestmem_off_ram_is_typed_error() {
        let mut m = mem();

        // Past the end.
        assert_eq!(
            m.read_obj::<u32>(RAM_LEN as u64),
            Err(MemError::OutOfRange {
                gpa: RAM_LEN as u64,
                len: 4,
                ram_len: RAM_LEN as u64
            })
        );
        // Straddling the end.
        assert_eq!(
            m.copy_out(RAM_LEN as u64 - 2, &mut [0u8; 4]),
            Err(MemError::OutOfRange {
                gpa: RAM_LEN as u64 - 2,
                len: 4,
                ram_len: RAM_LEN as u64
            })
        );
        // gpa + len wrapping u64 — RangeOverflow, not a panic.
        assert_eq!(
            m.read_obj_unaligned::<u64>(u64::MAX - 3),
            Err(MemError::RangeOverflow {
                gpa: u64::MAX - 3,
                len: 8
            })
        );
        // Misaligned typed access.
        assert_eq!(
            m.read_obj::<u32>(0x11),
            Err(MemError::Misaligned {
                gpa: 0x11,
                align: 4
            })
        );
        // …but the unaligned form is fine.
        assert!(m.read_obj_unaligned::<u32>(0x11).is_ok());
        // Failed copy_in writes nothing — check precedes the store.
        m.copy_in(0x20, &[0xAB; 8]).unwrap();
        let before: Vec<u8> = {
            let mut v = vec![0u8; 8];
            m.copy_out(0x20, &mut v).unwrap();
            v
        };
        assert!(m.copy_in(RAM_LEN as u64 - 4, &[0xFF; 8]).is_err());
        let mut tail = [0u8; 4];
        m.copy_out(RAM_LEN as u64 - 4, &mut tail).unwrap();
        assert_eq!(tail, [0; 4], "failed copy_in must not write");
        let mut again = [0u8; 8];
        m.copy_out(0x20, &mut again).unwrap();
        assert_eq!(again.as_slice(), before.as_slice());
    }

    /// Zero-length image: every access is out of range.
    #[test]
    fn guestmem_empty_ram() {
        let m = GuestMem::new(&mut []);
        assert!(m.is_empty());
        assert_eq!(m.len(), 0);
        assert_eq!(
            m.read_obj::<u8>(0),
            Err(MemError::OutOfRange {
                gpa: 0,
                len: 1,
                ram_len: 0
            })
        );
    }

    // ═══════════════════════ QueueLayout ════════════════════════════

    /// Valid geometry commits; the size/alignment/overlap/in-RAM set all
    /// fail with named variants.
    #[test]
    fn queue_layout_validation_set() {
        QueueLayout::compute(QMAX, DESC, AVAIL, USED, RAM_LEN as u64).unwrap();

        assert_eq!(
            QueueLayout::compute(0, DESC, AVAIL, USED, RAM_LEN as u64),
            Err(VirtqError::SizeInvalid { size: 0 })
        );
        assert_eq!(
            QueueLayout::compute(3, DESC, AVAIL, USED, RAM_LEN as u64),
            Err(VirtqError::SizeInvalid { size: 3 })
        );
        // Non-power-of-two beyond MAX_QSIZE's domain (0xC000 > 32768 is
        // not a power of two — the u16 domain tops out at MAX_QSIZE).
        assert_eq!(
            QueueLayout::compute(0xC000, DESC, AVAIL, USED, RAM_LEN as u64),
            Err(VirtqError::SizeInvalid { size: 0xC000 })
        );
        assert_eq!(
            QueueLayout::compute(QMAX, DESC + 1, AVAIL, USED, RAM_LEN as u64),
            Err(VirtqError::Misaligned {
                area: QueueArea::Desc,
                gpa: DESC + 1,
                align: vq::DESC_ALIGN
            })
        );
        assert_eq!(
            QueueLayout::compute(QMAX, DESC, AVAIL + 1, USED, RAM_LEN as u64),
            Err(VirtqError::Misaligned {
                area: QueueArea::Avail,
                gpa: AVAIL + 1,
                align: vq::AVAIL_ALIGN
            })
        );
        assert_eq!(
            QueueLayout::compute(QMAX, DESC, AVAIL, USED + 2, RAM_LEN as u64),
            Err(VirtqError::Misaligned {
                area: QueueArea::Used,
                gpa: USED + 2,
                align: vq::USED_ALIGN
            })
        );
        // desc table overlapping the avail ring.
        assert_eq!(
            QueueLayout::compute(QMAX, DESC, DESC + 32, USED, RAM_LEN as u64),
            Err(VirtqError::AreaOverlap {
                a: QueueArea::Desc,
                b: QueueArea::Avail
            })
        );
        // avail past the end of RAM.
        assert_eq!(
            QueueLayout::compute(QMAX, DESC, RAM_LEN as u64 - 8, USED, RAM_LEN as u64),
            Err(VirtqError::AreaOutOfRange {
                area: QueueArea::Avail
            })
        );
        // desc base near u64::MAX — overflow, not wrap.
        assert_eq!(
            QueueLayout::compute(QMAX, u64::MAX - 15, AVAIL, USED, RAM_LEN as u64),
            Err(VirtqError::AreaOverflow {
                area: QueueArea::Desc
            })
        );
    }

    // ═══════════════════ chain walking (P31-R4) ═════════════════════

    /// A well-formed two-descriptor chain validates end to end and the
    /// scratch carries both descriptors in order.
    #[test]
    fn walk_chain_well_formed() {
        let mut m = mem();
        // d0: device-readable 0x5000..0x5100, NEXT → d1
        put_desc(&mut m, 0, 0x5000, 0x100, vq::VIRTQ_DESC_F_NEXT, 1);
        // d1: device-writable 0x6000..0x6040, terminal
        put_desc(&mut m, 1, 0x6000, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);

        let q = engine(FEAT_ALL);
        let mut out = scratch::<8>();
        let (count, total) = q.walk_chain(&m, 0, &mut out).unwrap();
        assert_eq!(count, 2);
        assert_eq!(total, 0x140);
        let d0 = out[0].unwrap();
        assert_eq!(d0.addr, 0x5000);
        assert_eq!(d0.len, 0x100);
        assert!(!d0.writable);
        assert_eq!(d0.index, 0);
        assert_eq!(d0.table, TableKind::Direct);
        let d1 = out[1].unwrap();
        assert!(d1.writable);
        assert_eq!(d1.index, 1);
    }

    /// Boundary: a chain of exactly `qsize` descriptors is legal.
    #[test]
    fn walk_chain_boundary_exactly_qsize() {
        let mut m = mem();
        for i in 0..QMAX {
            let last = i == QMAX - 1;
            put_desc(
                &mut m,
                i,
                0x5000 + u64::from(i) * 0x10,
                0x10,
                if last { 0 } else { vq::VIRTQ_DESC_F_NEXT },
                i + 1,
            );
        }
        let q = engine(FEAT_ALL);
        let mut out = scratch::<8>();
        let (count, total) = q.walk_chain(&m, 0, &mut out).unwrap();
        assert_eq!(count, usize::from(QMAX));
        assert_eq!(total, u64::from(QMAX) * 0x10);
    }

    /// The hostile-descriptor set — each violation is its named error.
    #[test]
    fn walk_chain_violations_named() {
        let mut m = mem();

        // Head index ≥ qsize.
        let q = engine(FEAT_ALL);
        assert_eq!(
            q.walk_chain(&m, QMAX, &mut scratch::<8>()),
            Err(VirtqError::HeadIndex {
                index: QMAX,
                size: QMAX
            })
        );

        // NEXT → index ≥ qsize.
        put_desc(&mut m, 0, 0x5000, 0x10, vq::VIRTQ_DESC_F_NEXT, QMAX + 4);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<8>()),
            Err(VirtqError::NextIndex {
                table: TableKind::Direct,
                index: 0,
                next: QMAX + 4
            })
        );

        // Cycle: d0 → d1 → d0.
        put_desc(&mut m, 0, 0x5000, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
        put_desc(&mut m, 1, 0x5010, 0x10, vq::VIRTQ_DESC_F_NEXT, 0);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<8>()),
            Err(VirtqError::ChainCycle {
                table: TableKind::Direct,
                index: 0
            })
        );

        // Unknown flag bit.
        put_desc(&mut m, 0, 0x5000, 0x10, 0x0020, 0);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<8>()),
            Err(VirtqError::DescFlags {
                table: TableKind::Direct,
                index: 0,
                flags: 0x0020
            })
        );

        // Buffer past the end of RAM.
        put_desc(&mut m, 0, RAM_LEN as u64 - 4, 0x10, 0, 0);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<8>()),
            Err(VirtqError::BufferOutOfRange {
                table: TableKind::Direct,
                index: 0
            })
        );
        // Buffer addr+len wrapping u64.
        put_desc(&mut m, 0, u64::MAX - 3, 0x10, 0, 0);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<8>()),
            Err(VirtqError::BufferOutOfRange {
                table: TableKind::Direct,
                index: 0
            })
        );

        // Scratch too small — named, not a panic.
        put_desc(&mut m, 0, 0x5000, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
        put_desc(&mut m, 1, 0x5010, 0x10, 0, 0);
        assert_eq!(
            q.walk_chain(&m, 0, &mut scratch::<1>()),
            Err(VirtqError::ScratchTooSmall { need: 2, have: 1 })
        );
    }

    /// Non-terminating full-table chain: every entry has NEXT — the
    /// cycle detector fires before the length bound (revisit), or the
    /// length bound fires first; either is a named failure. With all
    /// NEXT to the next index, the cycle is what surfaces at index 0.
    #[test]
    fn walk_chain_full_table_next_still_terminates() {
        let mut m = mem();
        for i in 0..QMAX {
            put_desc(
                &mut m,
                i,
                0x5000 + u64::from(i) * 0x10,
                0x10,
                vq::VIRTQ_DESC_F_NEXT,
                (i + 1) % QMAX,
            );
        }
        let q = engine(FEAT_ALL);
        let r = q.walk_chain(&m, 0, &mut scratch::<16>());
        assert!(matches!(
            r,
            Err(VirtqError::ChainCycle { .. }) | Err(VirtqError::ChainTooLong { .. })
        ));
    }

    /// Indirect chain: outer descriptor → two-entry table. Nested
    /// indirect and the indirect-form violations are all named.
    #[test]
    fn walk_chain_indirect() {
        const ITAB: u64 = 0x4000;
        let mut m = mem();
        // Outer INDIRECT descriptor at direct index 2 (write flag on the
        // outer desc is meaningless; leave clear).
        put_desc(&mut m, 2, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
        put_desc_at(&mut m, ITAB, 0, 0x5000, 0x80, vq::VIRTQ_DESC_F_NEXT, 1);
        put_desc_at(&mut m, ITAB, 1, 0x5100, 0x80, vq::VIRTQ_DESC_F_WRITE, 0);

        let q = engine(FEAT_ALL);
        let mut out = scratch::<8>();
        let (count, total) = q.walk_chain(&m, 2, &mut out).unwrap();
        assert_eq!(count, 3, "outer + two indirect entries");
        assert_eq!(total, 0x100);
        assert_eq!(out[0].unwrap().table, TableKind::Direct);
        assert_eq!(out[1].unwrap().table, TableKind::Indirect);
        assert!(out[2].unwrap().writable);

        // Indirect not negotiated → named refusal.
        let q_no_ind = engine(FEAT_NONE);
        assert_eq!(
            q_no_ind.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectNotNegotiated { index: 2 })
        );

        // INDIRECT|NEXT on the outer descriptor is forbidden.
        put_desc(
            &mut m,
            2,
            ITAB,
            32,
            vq::VIRTQ_DESC_F_INDIRECT | vq::VIRTQ_DESC_F_NEXT,
            0,
        );
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectNextSet { index: 2 })
        );

        // len not a multiple of 16.
        put_desc(&mut m, 2, ITAB, 24, vq::VIRTQ_DESC_F_INDIRECT, 0);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectLenNotMultiple { index: 2, len: 24 })
        );
        // len zero.
        put_desc(&mut m, 2, ITAB, 0, vq::VIRTQ_DESC_F_INDIRECT, 0);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectLenZero { index: 2 })
        );
        // addr misaligned.
        put_desc(&mut m, 2, ITAB + 8, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectAddrMisaligned {
                index: 2,
                addr: ITAB + 8
            })
        );
        // table off-RAM.
        put_desc(&mut m, 2, RAM_LEN as u64, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::IndirectTableOutOfRange { index: 2 })
        );

        // Nested indirect inside the table — refused.
        put_desc(&mut m, 2, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        put_desc_at(&mut m, ITAB, 0, 0x5000, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::NestedIndirect { index: 0 })
        );

        // Indirect-table next ≥ entry count.
        put_desc_at(&mut m, ITAB, 0, 0x5000, 0x10, vq::VIRTQ_DESC_F_NEXT, 7);
        assert_eq!(
            q.walk_chain(&m, 2, &mut scratch::<8>()),
            Err(VirtqError::NextIndex {
                table: TableKind::Indirect,
                index: 7,
                next: 7
            })
        );
    }

    // ═══════════════ avail/used + suppression ═══════════════════════

    /// Post → pop → complete round trip through guest RAM, plus the
    /// hostile avail-ring cases.
    #[test]
    fn queue_pop_and_complete_round_trip() {
        let mut m = mem();
        put_desc(&mut m, 3, 0x5000, 0x80, 0, 0);

        let mut q = engine(FEAT_NONE);
        // Driver publishes head 3 at ring[0], idx = 1.
        m.write_obj_unaligned::<u16>(AVAIL + 4, 3).unwrap(); // ring[0]
        m.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap(); // idx

        let mut out = scratch::<8>();
        let chain = q.pop_avail(&m, &mut out).unwrap().unwrap();
        assert_eq!(
            chain,
            AvailChain {
                head: 3,
                len: 1,
                total_bytes: 0x80
            }
        );
        assert_eq!(q.last_avail(), 1);
        // No new work — second pop is None.
        assert_eq!(q.pop_avail(&m, &mut out).unwrap(), None);

        // Complete: used.ring[0] = {3, 0x10}, used.idx = 1.
        let idx = q.complete(&mut m, &chain, 0x10).unwrap();
        assert_eq!(idx, 1);
        let (id, len) = q.used_ring(&m, 0).unwrap();
        assert_eq!(id, 3);
        assert_eq!(len, 0x10);
        assert_eq!(q.used_idx(&m).unwrap(), 1);

        // Hostile: avail.idx jumps past qsize.
        let mut q2 = engine(FEAT_NONE);
        m.write_obj_unaligned::<u16>(AVAIL + 2, QMAX + 1).unwrap();
        assert_eq!(
            q2.pop_avail(&m, &mut out),
            Err(VirtqError::AvailIdxJump {
                prev: 0,
                cur: QMAX + 1,
                size: QMAX
            })
        );
        // Hostile: ring entry ≥ qsize.
        let mut q3 = engine(FEAT_NONE);
        m.write_obj_unaligned::<u16>(AVAIL + 4, QMAX + 2).unwrap();
        m.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();
        assert_eq!(
            q3.pop_avail(&m, &mut out),
            Err(VirtqError::AvailRingIndex {
                slot: 0,
                index: QMAX + 2,
                size: QMAX
            })
        );
    }

    /// Wrap-aware `vring_need_event` truth table at the u16 boundary.
    /// The spec formula `(new - event - 1) < (new - old)` fires iff
    /// `event` lies in `[old, new)` in u16 ring order.
    #[test]
    fn event_idx_vring_need_event_wrap() {
        // Event inside the window fires.
        assert!(vq::vring_need_event(4, 6, 3));
        // Equal to `old` fires (lower edge inclusive).
        assert!(vq::vring_need_event(3, 6, 3));
        // Equal to `new` does NOT fire (upper edge exclusive — the index
        // is notified when the cursor crosses it, not when it arrives).
        assert!(!vq::vring_need_event(6, 6, 3));
        // Event below the window does not.
        assert!(!vq::vring_need_event(2, 6, 3));
        // Event beyond the window does not.
        assert!(!vq::vring_need_event(7, 6, 3));
        // Wrapped window still works.
        assert!(vq::vring_need_event(0xFFFE, 1, 0xFFFD));
        assert!(vq::vring_need_event(0, 1, 0xFFFD));
        // Just past the wrapped window — not inside.
        assert!(!vq::vring_need_event(1, 1, 0xFFFD));
    }

    /// Engine suppression: `used_event` window check when EVENT_IDX is
    /// negotiated; `avail.flags` NO_INTERRUPT otherwise.
    #[test]
    fn queue_irq_suppression() {
        let mut m = mem();

        // EVENT_IDX on: used_event inside (old, new] fires.
        let mut q = engine(FEAT_ALL);
        put_desc(&mut m, 0, 0x5000, 0x10, 0, 0);
        m.write_obj_unaligned::<u16>(AVAIL + 4, 0).unwrap();
        m.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();
        let mut out = scratch::<8>();
        let chain = q.pop_avail(&m, &mut out).unwrap().unwrap();
        // used_event at tail of avail ring.
        m.write_obj_unaligned::<u16>(AVAIL + 4 + u64::from(QMAX) * 2, 0)
            .unwrap();
        q.complete(&mut m, &chain, 0x10).unwrap();
        // new=1, old=0, event=0 → (0..=1) contains 0 → fire.
        assert!(q.needs_irq(&m).unwrap());
        q.note_irq_eval();
        // Same window again: old=1, event=0 → outside → suppressed.
        assert!(!q.needs_irq(&m).unwrap());
        // Publish again: new=2, old=1 — event=1 is inside (1..=2].
        q.complete(&mut m, &chain, 0x10).unwrap();
        m.write_obj_unaligned::<u16>(AVAIL + 4 + u64::from(QMAX) * 2, 1)
            .unwrap();
        assert!(q.needs_irq(&m).unwrap());

        // EVENT_IDX off: avail.flags NO_INTERRUPT suppresses.
        // Re-aim (sweep-ext-virtq): the per-completion eval cursor
        // keeps a queue with no published used entry quiet even when
        // avail.flags permits interrupts (legacy-empty-IRQ) -- a real
        // completion must land before flags gate anything.
        let mut q2 = engine(FEAT_NONE);
        m.write_obj_unaligned::<u16>(AVAIL, 0).unwrap();
        assert!(!q2.needs_irq(&m).unwrap());
        let chain2 = q2.pop_avail(&m, &mut out).unwrap().unwrap();
        q2.complete(&mut m, &chain2, 0x10).unwrap();
        assert!(q2.needs_irq(&m).unwrap());
        m.write_obj_unaligned::<u16>(AVAIL, vq::VIRTQ_AVAIL_F_NO_INTERRUPT)
            .unwrap();
        assert!(!q2.needs_irq(&m).unwrap());
    }

    // ═══════════════════ pci: config image + caps ═══════════════════

    /// Header fields + the capability chain, walked end to end: each
    /// cap's cfg_type/bar/offset/length is coherent with the P31-R2
    /// placement ruling.
    #[test]
    fn pci_header_and_capability_layout() {
        let d = dev();
        let rd = |off: u16, size: u8| d.cfg_read(off, size).unwrap();

        assert_eq!(
            rd(vpci::CFG_VENDOR as u16, 2) as u16,
            vpci::PCI_VENDOR_VIRTIO
        );
        assert_eq!(rd(vpci::CFG_DEVICE_ID as u16, 2) as u16, 0x1041);
        assert_eq!(
            rd(vpci::CFG_STATUS as u16, 2) as u16 & vpci::PCI_STATUS_CAP_LIST,
            vpci::PCI_STATUS_CAP_LIST
        );
        assert_eq!(rd(vpci::CFG_REVISION as u16, 1) as u8, 1);
        // class 0x01 (mass storage) subclass 0x80 prog_if 0x00.
        assert_eq!(rd(vpci::CFG_CLASS as u16, 1) as u8, 0x00);
        assert_eq!(rd(vpci::CFG_CLASS as u16 + 1, 1) as u8, 0x80);
        assert_eq!(rd(vpci::CFG_CLASS as u16 + 2, 1) as u8, 0x01);
        assert_eq!(rd(vpci::CFG_IRQ_PIN as u16, 1) as u8, 0, "no INTx");
        // Subsystem id = device id - 0x1000 (non-transitional).
        assert_eq!(rd(vpci::CFG_SUBSYS_ID as u16, 2) as u16, 0x0041);

        // Capability walk from CAP_PTR.
        assert_eq!(
            rd(vpci::CFG_CAP_PTR as u16, 1) as u8,
            vpci::CAP_MSIX_OFF as u8
        );

        // MSI-X cap @ 0x40: {id=0x11, next=0x50, ctrl, table, pba}.
        assert_eq!(rd(vpci::CAP_MSIX_OFF as u16, 1) as u8, vpci::PCI_CAP_MSIX);
        assert_eq!(
            rd(vpci::CAP_MSIX_OFF as u16 + 1, 1) as u8,
            vpci::CAP_COMMON_OFF as u8
        );
        let ctrl = rd(vpci::CAP_MSIX_OFF as u16 + 2, 2) as u16;
        assert_eq!(ctrl & 0x07FF, (NQ as u16 + 1) - 1, "table size NQ+1");
        let table = rd(vpci::CAP_MSIX_OFF as u16 + 4, 4);
        assert_eq!(table & 0x7, vpci::MSIX_BAR as u32, "table BIR");
        assert_eq!(table & !0x7, 0, "table offset");
        let pba = rd(vpci::CAP_MSIX_OFF as u16 + 8, 4);
        assert_eq!(pba & 0x7, vpci::MSIX_BAR as u32, "pba BIR");
        assert_eq!(pba & !0x7, vpci::MSIX_PBA_OFF, "pba offset");

        // common-cfg @ 0x50 → BAR0, off 0x00, len 56.
        let cap = |o: u16| rd(vpci::CAP_COMMON_OFF as u16 + o, 1) as u8;
        assert_eq!(cap(0), vpci::PCI_CAP_VNDR);
        assert_eq!(cap(1), vpci::CAP_NOTIFY_OFF as u8);
        assert_eq!(cap(2), 16);
        assert_eq!(cap(3), vpci::VIRTIO_PCI_CAP_COMMON_CFG);
        assert_eq!(cap(4), vpci::IO_BAR as u8);
        assert_eq!(rd(vpci::CAP_COMMON_OFF as u16 + 8, 4), vpci::COMMON_OFF);
        assert_eq!(rd(vpci::CAP_COMMON_OFF as u16 + 12, 4), vpci::COMMON_LEN);

        // notify @ 0x60 → BAR1, off 0, len = whole doorbell region
        // (NQ * multiplier, pow2), cap_len 20, mult 0x1000. Pre-w20
        // this was the single-element size (4): linux's
        // vp_modern_map_vq_notify rejects queue_notify_off *
        // multiplier + 2 > cap.length, so a 4 B length wedged every
        // queue > 0 (-ENOMEM → probe FAILED) while queue 0 passed —
        // the w19 probe-wedge's surviving half.
        let capn = |o: u16| rd(vpci::CAP_NOTIFY_OFF as u16 + o, 1) as u8;
        assert_eq!(capn(0), vpci::PCI_CAP_VNDR);
        assert_eq!(capn(1), vpci::CAP_ISR_OFF as u8);
        assert_eq!(capn(2), 20, "virtio_pci_notify_cap is 20 B");
        assert_eq!(capn(3), vpci::VIRTIO_PCI_CAP_NOTIFY_CFG);
        assert_eq!(capn(4), vpci::NOTIFY_BAR as u8);
        assert_eq!(rd(vpci::CAP_NOTIFY_OFF as u16 + 8, 4), 0);
        assert_eq!(
            rd(vpci::CAP_NOTIFY_OFF as u16 + 12, 4),
            (NQ as u32 * vpci::NOTIFY_MULTIPLIER).next_power_of_two(),
            "notify cap length = whole doorbell region"
        );
        assert_eq!(
            rd(vpci::CAP_NOTIFY_OFF as u16 + 16, 4),
            vpci::NOTIFY_MULTIPLIER,
            "notify_off_multiplier — one page per queue"
        );

        // isr @ 0x74 → BAR0, off 0x38, len 1.
        let capi = |o: u16| rd(vpci::CAP_ISR_OFF as u16 + o, 1) as u8;
        assert_eq!(capi(0), vpci::PCI_CAP_VNDR);
        assert_eq!(capi(1), vpci::CAP_DEVICE_OFF as u8);
        assert_eq!(capi(3), vpci::VIRTIO_PCI_CAP_ISR_CFG);
        assert_eq!(capi(4), vpci::IO_BAR as u8);
        assert_eq!(rd(vpci::CAP_ISR_OFF as u16 + 8, 4), vpci::ISR_OFF);
        assert_eq!(rd(vpci::CAP_ISR_OFF as u16 + 12, 4), vpci::ISR_LEN);

        // device @ 0x84 → BAR0, off 0x40, len = device_cfg.len(); last cap.
        let capd = |o: u16| rd(vpci::CAP_DEVICE_OFF as u16 + o, 1) as u8;
        assert_eq!(capd(0), vpci::PCI_CAP_VNDR);
        assert_eq!(capd(1), 0, "capability list terminator");
        assert_eq!(capd(3), vpci::VIRTIO_PCI_CAP_DEVICE_CFG);
        assert_eq!(capd(4), vpci::IO_BAR as u8);
        assert_eq!(rd(vpci::CAP_DEVICE_OFF as u16 + 8, 4), vpci::DEVCFG_OFF);
        assert_eq!(rd(vpci::CAP_DEVICE_OFF as u16 + 12, 4), DEVCFG.len() as u32);
    }

    /// BAR size-probe and base-decode semantics on all three bars.
    #[test]
    fn pci_bar_probe_and_decode() {
        let mut d = dev();

        // BAR0 (I/O, 256 B): all-ones → probe mask | type bit 0.
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(),
            !(vpci::IO_BAR_BYTES - 1) | 0x01
        );
        // Base write clears the probe, keeps the I/O type bit.
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, 0xC000).unwrap();
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16, 4).unwrap(), 0xC001);
        assert_eq!(d.io_bar_base(), 0xC000);

        // BAR1 (memory, 64-bit, NQ pages → next_pow2): low dword mask,
        // high dword all-ones; type bits 0b100 (64-bit).
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, 0xFFFF_FFFF)
            .unwrap();
        let notify_size = (NQ as u64 * 0x1000).next_power_of_two() as u32;
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 4, 4).unwrap(),
            !(notify_size - 1) | 0x04
        );
        // High dword of the 64-bit BAR probes to all-ones.
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, 0xFFFF_FFFF)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 8, 4).unwrap(),
            0xFFFF_FFFF
        );
        enable_notify_bar(&mut d);
        assert_eq!(d.notify_bar_base(), NOTIFY_BASE);

        // BAR3 (memory, 32-bit, 4 KiB).
        d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, 0xFFFF_FFFF)
            .unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_BAR0 as u16 + 12, 4).unwrap(),
            !(vpci::MSIX_BAR_BYTES - 1)
        );
        enable_msix_bar(&mut d);
        assert_eq!(d.msix_bar_base(), MSIX_BASE);
        assert_eq!(d.msix_table_gpa(), MSIX_BASE);
        assert_eq!(d.msix_pba_gpa(), MSIX_BASE + 0x800);

        // BAR2 consumed by the 64-bit BAR1: unimplemented slots (4, 5)
        // stay read-as-zero and writes drop.
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16 + 20, 4).unwrap(), 0);
        d.cfg_write(vpci::CFG_BAR0 as u16 + 20, 4, 0xDEAD_BEEF)
            .unwrap();
        assert_eq!(d.cfg_read(vpci::CFG_BAR0 as u16 + 20, 4).unwrap(), 0);
    }

    /// Out-of-image config accesses and bad sizes are typed errors.
    #[test]
    fn pci_cfg_access_bounds() {
        let mut d = dev();
        assert_eq!(
            d.cfg_read(0x100, 4),
            Err(VirtioPciError::CfgOffsetOutOfRange { offset: 0x100 })
        );
        assert_eq!(
            d.cfg_read(0xFD, 4),
            Err(VirtioPciError::CfgOffsetOutOfRange { offset: 0xFD })
        );
        assert_eq!(
            d.cfg_read(0x10, 3),
            Err(VirtioPciError::BadAccessSize { size: 3 })
        );
        assert_eq!(
            d.cfg_write(0x10, 3, 0),
            Err(VirtioPciError::BadAccessSize { size: 3 })
        );
        // Read-only fields drop writes: vendor id unchanged.
        d.cfg_write(vpci::CFG_VENDOR as u16, 2, 0x1234).unwrap();
        assert_eq!(
            d.cfg_read(vpci::CFG_VENDOR as u16, 2).unwrap() as u16,
            vpci::PCI_VENDOR_VIRTIO
        );
        // PCI_COMMAND writes honor the writable mask (IO|MEM|BME|INTX_DIS).
        d.cfg_write(vpci::CFG_COMMAND as u16, 2, 0xFFFF).unwrap();
        assert_eq!(d.command() & 0xFFFF, vpci::PCI_COMMAND_WRITABLE);
    }

    /// I/O accesses decode only when COMMAND.IO + BAR0 are set; bad
    /// sizes and out-of-window ports are typed errors.
    #[test]
    fn pci_io_decode_gating() {
        let mut d = dev();
        // Decode off → IoDecodeDisabled.
        assert_eq!(d.io_read(IO_BASE, 4), Err(VirtioPciError::IoDecodeDisabled));
        enable_io(&mut d);
        // Wrong port (outside the 256 B window).
        assert_eq!(
            d.io_read(IO_BASE + 0x100, 4),
            Err(VirtioPciError::IoPortOutOfRange {
                port: IO_BASE + 0x100
            })
        );
        // Bad size.
        assert_eq!(
            d.io_read(IO_BASE, 8),
            Err(VirtioPciError::BadAccessSize { size: 8 })
        );
    }

    // ═══════════════ negotiation state machine (§3.1.1) ═════════════

    /// The legal path: ACK → DRIVER → feature windows → FEATURES_OK →
    /// DRIVER_OK; the offered mask carries the transport bits and the
    /// driver mask is locked after FEATURES_OK.
    #[test]
    fn negotiation_legal_path() {
        let mut d = dev();
        enable_io(&mut d);

        // Offered bits are readable through the device_feature window.
        assert_eq!(ior(&mut d, vpci::REG_DEVICE_FEATURE as u16, 4), {
            (vpci::TRANSPORT_FEATURES & 0xFFFF_FFFF) as u32
        });
        iow(&mut d, vpci::REG_DEVICE_FEATURE_SELECT as u16, 4, 1).unwrap();
        assert_eq!(
            ior(&mut d, vpci::REG_DEVICE_FEATURE as u16, 4),
            (vpci::TRANSPORT_FEATURES >> 32) as u32
        );
        // RING_PACKED is never offered.
        assert_eq!(d.features_offered() & vpci::VIRTIO_F_RING_PACKED, 0);

        negotiate(&mut d);
        assert!(d.features_ok());
        assert_eq!(
            d.features_accepted(),
            vpci::VIRTIO_F_VERSION_1 | vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX
        );
        assert_eq!(
            d.device_status() & vpci::STATUS_DRIVER_WRITABLE,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK
        );
    }

    /// FEATURES_OK with a bit the device never offered → spec rejection:
    /// error, FEATURES_OK withheld, no NEEDS_RESET.
    #[test]
    fn negotiation_rejects_unknown_features() {
        let mut d = dev();
        enable_io(&mut d);
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        // Offer a bit the transport never offers (RING_PACKED, bit 34 →
        // window 1 bit 2) plus VERSION_1.
        iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0).unwrap();
        iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1 | 0x4).unwrap();
        assert_eq!(
            set_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK
            ),
            Err(VirtioPciError::FeaturesRejected)
        );
        // FEATURES_OK withheld; the other bits still committed.
        assert_eq!(
            d.device_status() & vpci::STATUS_FEATURES_OK,
            0,
            "FEATURES_OK must not latch on rejection"
        );
        assert!(!d.needs_reset(), "spec rejection is not a violation");
        assert!(!d.features_ok());

        // Missing VERSION_1 is also a rejection.
        iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0).unwrap();
        assert_eq!(
            set_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK
            ),
            Err(VirtioPciError::FeaturesRejected)
        );
    }

    /// Ordering violations and clears set NEEDS_RESET; post-lock feature
    /// writes are locked; reset clears everything.
    #[test]
    fn negotiation_ordering_and_reset() {
        let mut d = dev();
        enable_io(&mut d);

        // FEATURES_OK before DRIVER → StatusOrdering + NEEDS_RESET.
        assert_eq!(
            set_status(&mut d, vpci::STATUS_FEATURES_OK),
            Err(VirtioPciError::StatusOrdering { from: 0, to: 8 })
        );
        assert!(d.needs_reset());

        // Non-reset writes while NEEDS_RESET → DeviceNeedsReset.
        assert_eq!(
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0),
            Err(VirtioPciError::DeviceNeedsReset)
        );
        // Status-0 write is the recovery — clears NR and all state.
        set_status(&mut d, 0).unwrap();
        assert!(!d.needs_reset());
        assert_eq!(d.device_status(), 0);

        // DRIVER_OK before FEATURES_OK → ordering violation.
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        assert_eq!(
            set_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_DRIVER_OK
            ),
            Err(VirtioPciError::StatusOrdering { from: 3, to: 7 })
        );
        assert!(d.needs_reset());
        set_status(&mut d, 0).unwrap();

        // Status-bit clear without reset → StatusBitClear + NEEDS_RESET.
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
        set_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        assert_eq!(
            set_status(&mut d, vpci::STATUS_ACKNOWLEDGE),
            Err(VirtioPciError::StatusBitClear {
                cleared: vpci::STATUS_DRIVER
            })
        );
        assert!(d.needs_reset());
        set_status(&mut d, 0).unwrap();

        // Driver_feature write after FEATURES_OK → FeaturesLocked + NR.
        negotiate(&mut d);
        iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        assert_eq!(
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0x1000),
            Err(VirtioPciError::FeaturesLocked)
        );
        assert!(d.needs_reset());
    }

    // ═══════════════ queue registers + enable path ══════════════════

    /// queue_enable before FEATURES_OK; out-of-range select; live-queue
    /// writes; layout validation at enable — all named + NEEDS_RESET.
    #[test]
    fn pci_queue_enable_rules() {
        let mut d = dev();
        enable_io(&mut d);

        // Enable before FEATURES_OK.
        assert_eq!(
            iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1),
            Err(VirtioPciError::QueueEnableTooEarly)
        );
        assert!(d.needs_reset());
        set_status(&mut d, 0).unwrap();

        // Select out of range.
        assert_eq!(
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, NQ as u32),
            Err(VirtioPciError::QueueSelectOutOfRange { sel: NQ as u16 })
        );
        set_status(&mut d, 0).unwrap();

        // queue_size above max.
        iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
        assert_eq!(
            iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX) * 2),
            Err(VirtioPciError::QueueSizeInvalid {
                size: QMAX * 2,
                max: QMAX
            })
        );
        set_status(&mut d, 0).unwrap();

        // negotiate, then program a queue whose used ring is misaligned →
        // the layout error surfaces as QueueLayout(Misaligned) + NR.
        negotiate(&mut d);
        iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX)).unwrap();
        iow(&mut d, vpci::REG_QUEUE_DESC as u16, 4, DESC as u32).unwrap();
        iow(&mut d, vpci::REG_QUEUE_AVAIL as u16, 4, AVAIL as u32).unwrap();
        iow(&mut d, vpci::REG_QUEUE_USED as u16, 4, (USED + 2) as u32).unwrap();
        assert_eq!(
            iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1),
            Err(VirtioPciError::QueueLayout {
                source: VirtqError::Misaligned {
                    area: QueueArea::Used,
                    gpa: USED + 2,
                    align: vq::USED_ALIGN
                }
            })
        );
        assert!(d.needs_reset());
    }

    // ═══════════════ doorbell dispatch (P31-R2) ═════════════════════

    /// notify-page → queue decode: one page per queue, the 4-byte
    /// element bound, window edges, MEM-decode gating.
    #[test]
    fn notify_gpa_to_queue_mapping() {
        let mut d = dev();
        enable_io(&mut d);
        enable_notify_bar(&mut d);

        // queue_notify_off renders the queue index (multiplier strides).
        for q in 0..NQ as u16 {
            assert_eq!(d.queue_notify_off(q), q);
            assert_eq!(d.queue_notify_gpa(q), NOTIFY_BASE + u64::from(q) * 0x1000);
        }

        // Every queue's page decodes to that queue; in-element bytes ≤ 4.
        for q in 0..NQ as u64 {
            for off in [0u64, 3] {
                assert_eq!(
                    d.notify_decode(NOTIFY_BASE + q * 0x1000 + off).unwrap(),
                    q as u16
                );
            }
        }
        // Past the 4-byte element inside the page → out of range.
        assert_eq!(
            d.notify_decode(NOTIFY_BASE + 4),
            Err(VirtioPciError::NotifyGpaOutOfRange {
                gpa: NOTIFY_BASE + 4
            })
        );
        // Below the window.
        assert_eq!(
            d.notify_decode(NOTIFY_BASE - 0x1000),
            Err(VirtioPciError::NotifyGpaOutOfRange {
                gpa: NOTIFY_BASE - 0x1000
            })
        );
        // Past the last queue's page.
        assert_eq!(
            d.notify_decode(NOTIFY_BASE + NQ as u64 * 0x1000),
            Err(VirtioPciError::NotifyGpaOutOfRange {
                gpa: NOTIFY_BASE + NQ as u64 * 0x1000
            })
        );

        // MEM decode off → gating error, not a decode.
        d.cfg_write(vpci::CFG_COMMAND as u16, 2, u32::from(vpci::PCI_COMMAND_IO))
            .unwrap();
        assert_eq!(
            d.notify_decode(NOTIFY_BASE),
            Err(VirtioPciError::MemDecodeDisabled)
        );
    }

    /// Full doorbell service: a queue enabled, a chain posted, the Npf
    /// GPA → queue → validated chain — and the unconfigured-queue and
    /// malformed-chain cases each drive NEEDS_RESET.
    #[test]
    fn doorbell_service_end_to_end() {
        let mut d = dev();
        let mut m = mem();
        enable_io(&mut d);
        enable_notify_bar(&mut d);
        negotiate(&mut d);
        enable_queue0(&mut d);
        assert!(d.queue_engine(0).is_some());
        assert!(d.queue_engine(1).is_none(), "q1 never enabled");

        // Post chain head 0 in q0's avail ring.
        put_desc(&mut m, 0, 0x5000, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
        m.write_obj_unaligned::<u16>(AVAIL + 4, 0).unwrap();
        m.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();

        let mut sc = scratch::<8>();
        let out = d
            .service_doorbell(&m, d.queue_notify_gpa(0), &mut sc)
            .unwrap();
        assert_eq!(out.qid, 0);
        let chain = out.chain.unwrap();
        assert_eq!(chain.head, 0);
        assert_eq!(chain.len, 1);
        assert_eq!(chain.total_bytes, 0x40);
        assert!(!d.needs_reset());

        // Doorbell on the unconfigured queue → error + NEEDS_RESET.
        let mut d2 = dev();
        enable_io(&mut d2);
        enable_notify_bar(&mut d2);
        negotiate(&mut d2); // features ok but no queues enabled
        assert_eq!(
            d2.service_doorbell(&m, d2.queue_notify_gpa(1), &mut sc),
            Err(VirtioPciError::NotifyUnconfiguredQueue { qid: 1 })
        );
        assert!(d2.needs_reset());

        // A malformed chain on a doorbell → Queue(..) + NEEDS_RESET.
        let mut d3 = dev();
        let mut m3 = mem();
        enable_io(&mut d3);
        enable_notify_bar(&mut d3);
        negotiate(&mut d3);
        enable_queue0(&mut d3);
        put_desc(&mut m3, 0, RAM_LEN as u64 + 0x100, 0x10, 0, 0); // off-RAM buffer
        m3.write_obj_unaligned::<u16>(AVAIL + 4, 0).unwrap();
        m3.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();
        let e = d3
            .service_doorbell(&m3, d3.queue_notify_gpa(0), &mut sc)
            .unwrap_err();
        assert!(matches!(e, VirtioPciError::Queue(_)));
        assert!(d3.needs_reset());
    }

    // ═══════════════ MSI-X (P31-R3) + ISR ═══════════════════════════

    /// MSI-X lazy re-read: table entry from guest RAM, mask → PBA bit,
    /// enable/function-mask gating, unmapped vectors.
    #[test]
    fn msix_decision_paths() {
        let mut d = dev();
        let mut m = mem();
        enable_io(&mut d);
        enable_msix_bar(&mut d);

        // Vector 1 table entry: addr 0xFEE0_0000, data 0x40, unmasked.
        m.write_obj_unaligned::<u32>(MSIX_BASE + 16, 0xFEE0_0000)
            .unwrap();
        m.write_obj_unaligned::<u32>(MSIX_BASE + 20, 0).unwrap();
        m.write_obj_unaligned::<u32>(MSIX_BASE + 24, 0x40).unwrap();
        m.write_obj_unaligned::<u32>(MSIX_BASE + 28, 0).unwrap();

        // MSI-X disabled → Disabled regardless of the entry.
        assert_eq!(d.msix_decide(&mut m, 1), Ok(vpci::InjectDecision::Disabled));

        d.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
        // Enable MSI-X (cap msg_ctrl bit 15, high byte 0x80).
        d.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        assert!(d.msix_enabled());
        assert_eq!(
            d.msix_decide(&mut m, 1),
            Ok(vpci::InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x40
            })
        );

        // Per-vector mask → Masked and the PBA bit is set.
        m.write_obj_unaligned::<u32>(MSIX_BASE + 28, 1).unwrap();
        assert_eq!(d.msix_decide(&mut m, 1), Ok(vpci::InjectDecision::Masked));
        assert_eq!(m.read_obj_unaligned::<u8>(MSIX_BASE + 0x800).unwrap(), 0x02);

        // Function mask → Masked even with a clear entry mask.
        m.write_obj_unaligned::<u32>(MSIX_BASE + 28, 0).unwrap();
        d.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0xC000)
            .unwrap();
        assert_eq!(d.msix_decide(&mut m, 1), Ok(vpci::InjectDecision::Masked));
        d.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();

        // Unmapped and out-of-table vectors.
        assert_eq!(
            d.msix_decide(&mut m, vpci::MSIX_VECTOR_NONE),
            Ok(vpci::InjectDecision::Unmapped)
        );
        assert_eq!(
            d.msix_decide(&mut m, (NQ + 1) as u16),
            Ok(vpci::InjectDecision::Unmapped)
        );

        // MEM decode off → Disabled (the BAR cannot be reached).
        d.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
        assert_eq!(d.msix_decide(&mut m, 1), Ok(vpci::InjectDecision::Disabled));
    }

    /// ISR semantics: a suppressed queue surfaces no ISR and no MSI-X
    /// message; a fired completion sets bit 0 (clear-on-read) plus the
    /// table-derived Inject; config IRQs use the config vector + bit 1.
    #[test]
    fn isr_and_queue_irq_paths() {
        let mut d2 = dev();
        let mut m2 = mem();
        enable_io(&mut d2);
        enable_notify_bar(&mut d2);
        enable_msix_bar(&mut d2);
        negotiate(&mut d2);
        // Queue vector 0 (written before enable, per spec).
        iow(&mut d2, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 0).unwrap();
        enable_queue0(&mut d2);
        // Config vector 2; MSI-X enabled.
        iow(&mut d2, vpci::REG_MSIX_CONFIG as u16, 2, 2).unwrap();
        d2.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        // Table entries: v0 → addr A, data 0x11; v2 → addr B, data 0x22.
        m2.write_obj_unaligned::<u32>(MSIX_BASE + 0, 0xFEE0_1000)
            .unwrap();
        m2.write_obj_unaligned::<u32>(MSIX_BASE + 8, 0x11).unwrap();
        m2.write_obj_unaligned::<u32>(MSIX_BASE + 32, 0xFEE0_2000)
            .unwrap();
        m2.write_obj_unaligned::<u32>(MSIX_BASE + 40, 0x22).unwrap();

        // A real completion so used_published advances: post head 0,
        // doorbell, complete — used_published = 1, eval baseline 0.
        put_desc(&mut m2, 0, 0x5000, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
        m2.write_obj_unaligned::<u16>(AVAIL + 4, 0).unwrap();
        m2.write_obj_unaligned::<u16>(AVAIL + 2, 1).unwrap();
        let mut sc = scratch::<8>();
        let chain = d2
            .service_doorbell(&m2, d2.queue_notify_gpa(0), &mut sc)
            .unwrap()
            .chain
            .unwrap();
        d2.queue_engine_mut(0)
            .unwrap()
            .complete(&mut m2, &chain, 0x10)
            .unwrap();

        // EVENT_IDX negotiated → used_event gates the interrupt. Event
        // outside (0, 1] → suppressed: no ISR, Ok(None).
        m2.write_obj_unaligned::<u16>(AVAIL + 4 + u64::from(QMAX) * 2, 0xFFFF)
            .unwrap();
        let r = d2.raise_queue_irq(&mut m2, 0).unwrap();
        assert_eq!(r, None, "suppressed IRQ surfaces nothing");
        assert_eq!(d2.isr(), 0);

        // Event inside the window → ISR bit + Inject decision.
        // Re-aim (sweep-ext-virtq): the suppressed eval above consumed
        // the first completion's edge (note_irq_eval runs even on a
        // suppressed raise -- the replay the fix closed), so a fresh
        // completion plus an event inside its (1, 2] window is what
        // fires now.
        d2.queue_engine_mut(0)
            .unwrap()
            .complete(&mut m2, &chain, 0x10)
            .unwrap();
        m2.write_obj_unaligned::<u16>(AVAIL + 4 + u64::from(QMAX) * 2, 1)
            .unwrap();
        d2.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
        let r = d2.raise_queue_irq(&mut m2, 0).unwrap();
        assert_eq!(
            r,
            Some(vpci::InjectDecision::Inject {
                addr: 0xFEE0_1000,
                data: 0x11
            })
        );
        assert_eq!(d2.isr() & vpci::ISR_QUEUE, vpci::ISR_QUEUE);

        // ISR read at the I/O BAR returns the byte then clears.
        let isr = ior(&mut d2, vpci::ISR_OFF as u16, 1) as u8;
        assert_eq!(isr & vpci::ISR_QUEUE, vpci::ISR_QUEUE);
        assert_eq!(ior(&mut d2, vpci::ISR_OFF as u16, 1) as u8, 0);

        // Config IRQ uses the config vector and ISR bit 1.
        let r = d2.raise_config_irq(&mut m2).unwrap();
        assert_eq!(
            r,
            vpci::InjectDecision::Inject {
                addr: 0xFEE0_2000,
                data: 0x22
            }
        );
        assert_eq!(d2.isr() & vpci::ISR_CONFIG, vpci::ISR_CONFIG);
    }

    /// Device-cfg region reads through the I/O BAR.
    #[test]
    fn device_cfg_region_reads() {
        let mut d = dev();
        enable_io(&mut d);
        for (i, b) in DEVCFG.iter().enumerate() {
            assert_eq!(ior(&mut d, vpci::DEVCFG_OFF as u16 + i as u16, 1) as u8, *b);
        }
        // Past the device-cfg tail is the defined zero hole.
        assert_eq!(
            ior(&mut d, vpci::DEVCFG_OFF as u16 + DEVCFG.len() as u16 + 8, 1),
            0
        );
        // Device-cfg is read-only to the driver.
        iow(&mut d, vpci::DEVCFG_OFF as u16, 1, 0xAA).unwrap();
        assert_eq!(ior(&mut d, vpci::DEVCFG_OFF as u16, 1) as u8, DEVCFG[0]);
    }
}
