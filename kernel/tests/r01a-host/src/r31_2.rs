//! Phase 31.2 (p31/2-hostile): the P31-R8 hostile-input suite — the
//! gate every later device model (31.3 console, 31.4 vsock) must extend
//! in-step. It drives the real 31.1 machines
//! (`crate::vmm_virtio::{guestmem,queue,pci}`) at the surfaces the guest
//! actually owns: config-space / I/O-BAR writes, the notify-BAR doorbell
//! GPA, and every byte of queue state in guest RAM.
//!
//! Two failure classes are pinned and deliberately distinct:
//!
//! - **routed-and-illegal** — the access reached a live register or a
//!   live queue and broke a rule: a named `VirtioPciError` /
//!   `VirtqError`, the device latches `DEVICE_NEEDS_RESET` (status bit
//!   6), and the only recovery is a status-0 reset write.
//! - **unroutable / VMM-layer** — the access never reaches a device
//!   rule (I/O decode gated off, port outside the BAR window, doorbell
//!   GPA outside the notify window, MSI-X table reads failing inside
//!   the model's own BAR): a named error, the device stays clean —
//!   fatality is the exit-dispatcher's call, not the model's.
//!
//! Every violation test also pins the harness side of the contract:
//! `NEEDS_RESET` stays readable, a status-0 write recovers the device,
//! and re-negotiation + doorbell service work after it — the model is
//! resettable by construction, never wedged.
//!
//! `pub mod host` is the reuse surface the device-model lanes extend
//! against: a `GuestMem` test RAM image, a BAR-programmed + negotiated
//! device, queue geometry + enable, avail-ring posting, the doorbell
//! GPA. 31.3/31.4 append their surfaces using these, not
//! re-implemented plumbing.
//!
//! **pending-model** — surfaces that do not exist yet; they land in the
//! device-model step that introduces them (P31-R8), honestly absent
//! here:
//! - 31.3 console: device-cfg bounds (cols/rows), RX/TX packet shapes,
//!   emerg-write;
//! - 31.4 vsock: `buf_alloc = 0` flow control, packet `len` > queue
//!   buffer, out-of-order/duplicate RST/SHUTDOWN, SEQPACKET/dgram
//!   refusal (never offered);
//! - engine residuals unconstructible on host: `TotalBytesOverflow`
//!   needs > 4 GiB of guest RAM (the spec payload bound is per-chain
//!   u32-summed); `VirtqError::NotReady` is unreachable —
//!   `SplitQueue::new` takes an already-validated layout. Both stay
//!   covered by the closed enum + the Display-taxonomy pin.

#[cfg(test)]
pub mod host {
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, DoorbellOutcome, VirtioPciDevice, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};

    /// Default test RAM extent — 2 MiB so the >64 KiB indirect-table
    /// bound (`IndirectTooLong`, entries > 65536) is constructible.
    pub const RAM_LEN: usize = 0x20_0000;
    /// Default queue count.
    pub const NQ: usize = 2;
    /// Default per-queue max size.
    pub const QMAX: u16 = 8;
    /// I/O BAR base the suite programs.
    pub const IO_BASE: u16 = 0xC000;
    /// Notify BAR base — never mapped; decode space only (P31-R2).
    pub const NOTIFY_BASE: u64 = 0x8000_0000;
    /// MSI-X BAR base — inside the RAM image (RAM-backed, P31-R3).
    pub const MSIX_BASE: u64 = 0x6_0000;
    /// Device-cfg blob; arbitrary contents, length is what decodes.
    pub const DEVCFG: &[u8] = &[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02, 0x03, 0x04];
    /// In-RAM scratch buffer for descriptor `addr` targets.
    pub const BUF: u64 = 0x4_0000;
    /// Default indirect-table GPA.
    pub const ITAB: u64 = 0x5_0000;

    /// Queue ring geometry inside the RAM image.
    #[derive(Clone, Copy, Debug)]
    pub struct Geom {
        /// Descriptor-table base GPA (16 B-aligned).
        pub desc: u64,
        /// Available-ring base GPA (2 B-aligned).
        pub avail: u64,
        /// Used-ring base GPA (4 B-aligned).
        pub used: u64,
    }

    /// q0 ring geometry.
    pub const G0: Geom = Geom {
        desc: 0x1_0000,
        avail: 0x2_0000,
        used: 0x3_0000,
    };
    /// q1 ring geometry (disjoint from q0).
    pub const G1: Geom = Geom {
        desc: 0x1_1000,
        avail: 0x2_1000,
        used: 0x3_1000,
    };

    /// A leaked zeroed RAM image — pins never free, borrows stay simple.
    pub fn ram() -> GuestMem<'static> {
        ram_with(RAM_LEN)
    }

    /// A leaked zeroed RAM image of `len` bytes.
    pub fn ram_with(len: usize) -> GuestMem<'static> {
        GuestMem::new(Box::leak(vec![0u8; len].into_boxed_slice()))
    }

    /// A default two-queue device over [`RAM_LEN`].
    pub fn dev() -> VirtioPciDevice<'static, NQ> {
        dev_with(0, QMAX, RAM_LEN as u64)
    }

    /// A device with `NN` queues, `device_features` OR'd onto the
    /// transport bits, each queue's max `qmax`, over `ram_len` of RAM.
    pub fn dev_with<const NN: usize>(
        device_features: u64,
        qmax: u16,
        ram_len: u64,
    ) -> VirtioPciDevice<'static, NN> {
        VirtioPciDevice::new(0x1041, 0x0180_00, DEVCFG, device_features, qmax, ram_len)
    }

    /// Program BAR0 (I/O), BAR1 (notify, 64-bit, never mapped) and BAR3
    /// (MSI-X, RAM-backed), then set `PCI_COMMAND.IO|MEM`.
    pub fn program_bars<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>) {
        d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, NOTIFY_BASE as u32)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, (NOTIFY_BASE >> 32) as u32)
            .unwrap();
        d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32)
            .unwrap();
        d.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            // Re-aim (orch4-triage): 30062b651 (fix-w25-virtio-dev F-VD-4) gates MSI-X
            // delivery on BUS_MASTER; the fixture must enable it like a real driver.
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
    }

    /// `io_write` at a common-cfg register offset.
    pub fn iow<const NN: usize>(
        d: &mut VirtioPciDevice<'static, NN>,
        reg: u16,
        size: u8,
        v: u32,
    ) -> Result<(), VirtioPciError> {
        d.io_write(IO_BASE + reg, size, v)
    }

    /// `io_read` at a common-cfg register offset.
    pub fn ior<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>, reg: u16, size: u8) -> u32 {
        d.io_read(IO_BASE + reg, size).unwrap()
    }

    /// Write the `device_status` byte.
    pub fn wr_status<const NN: usize>(
        d: &mut VirtioPciDevice<'static, NN>,
        v: u8,
    ) -> Result<(), VirtioPciError> {
        iow(d, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    /// Full legal §3.1.1 negotiation: ACK → DRIVER → feature windows →
    /// FEATURES_OK → DRIVER_OK (separate writes, spec order).
    pub fn negotiate<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>) {
        negotiate_mask(
            d,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    /// Negotiation with an explicit driver feature mask `{lo,hi}` —
    /// device-model lanes pass their own per-device bits here.
    pub fn negotiate_mask<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>, lo: u32, hi: u32) {
        wr_status(d, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(d, vpci::REG_DRIVER_FEATURE as u16, 4, hi).unwrap();
        wr_status(
            d,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        wr_status(
            d,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        )
        .unwrap();
    }

    /// Program `qid`'s ring registers (select → size → three GPAs, 8 B
    /// fields as lo/hi dword writes). Does not touch `queue_enable`.
    pub fn program_queue<const NN: usize>(
        d: &mut VirtioPciDevice<'static, NN>,
        qid: u16,
        size: u16,
        g: Geom,
    ) {
        iow(d, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid)).unwrap();
        iow(d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(size)).unwrap();
        iow(d, vpci::REG_QUEUE_DESC as u16, 4, g.desc as u32).unwrap();
        iow(d, vpci::REG_QUEUE_DESC as u16 + 4, 4, (g.desc >> 32) as u32).unwrap();
        iow(d, vpci::REG_QUEUE_AVAIL as u16, 4, g.avail as u32).unwrap();
        iow(
            d,
            vpci::REG_QUEUE_AVAIL as u16 + 4,
            4,
            (g.avail >> 32) as u32,
        )
        .unwrap();
        iow(d, vpci::REG_QUEUE_USED as u16, 4, g.used as u32).unwrap();
        iow(d, vpci::REG_QUEUE_USED as u16 + 4, 4, (g.used >> 32) as u32).unwrap();
    }

    /// `program_queue` + `queue_enable = 1`; the enable write's error
    /// (layout validation / ordering) is the return value.
    pub fn enable_queue<const NN: usize>(
        d: &mut VirtioPciDevice<'static, NN>,
        qid: u16,
        size: u16,
        g: Geom,
    ) -> Result<(), VirtioPciError> {
        program_queue(d, qid, size, g);
        iow(d, vpci::REG_QUEUE_ENABLE as u16, 2, 1)
    }

    /// A device with BARs programmed, negotiated, q0 enabled at `G0` —
    /// plus its RAM image. The starting point for most hostile cases.
    pub fn armed() -> (VirtioPciDevice<'static, NQ>, GuestMem<'static>) {
        armed_mask(
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
    }

    /// `armed` with an explicit driver mask (e.g. INDIRECT withheld).
    pub fn armed_mask(lo: u32, hi: u32) -> (VirtioPciDevice<'static, NQ>, GuestMem<'static>) {
        let mut d = dev();
        let m = ram();
        program_bars(&mut d);
        negotiate_mask(&mut d, lo, hi);
        enable_queue(&mut d, 0, QMAX, G0).unwrap();
        (d, m)
    }

    /// Write a 16 B descriptor-table entry at `table + index*16`.
    pub fn put_desc(
        m: &mut GuestMem,
        table: u64,
        index: u16,
        addr: u64,
        len: u32,
        flags: u16,
        next: u16,
    ) {
        m.copy_in(
            table + u64::from(index) * vq::DESC_ENTRY_BYTES,
            &vq::encode_desc(addr, len, flags, next),
        )
        .unwrap();
    }

    /// Write descriptor `index` of geometry `g`'s direct table.
    pub fn put_gdesc(
        m: &mut GuestMem,
        g: Geom,
        index: u16,
        addr: u64,
        len: u32,
        flags: u16,
        next: u16,
    ) {
        put_desc(m, g.desc, index, addr, len, flags, next);
    }

    /// Driver-post a chain: `avail.ring[slot] = head`, `avail.idx = idx`.
    pub fn post_avail(m: &mut GuestMem, g: Geom, slot: u16, head: u16, idx: u16) {
        m.write_obj_unaligned::<u16>(g.avail + 4 + u64::from(slot) * 2, head)
            .unwrap();
        m.write_obj_unaligned::<u16>(g.avail + 2, idx).unwrap();
    }

    /// Doorbell GPA for `qid` — the `Npf` address the VMM hands the model.
    pub fn doorbell_gpa<const NN: usize>(d: &VirtioPciDevice<'static, NN>, qid: u16) -> u64 {
        d.queue_notify_gpa(qid)
    }

    /// Ring the doorbell for `qid` with caller scratch.
    pub fn doorbell<const NN: usize>(
        d: &mut VirtioPciDevice<'static, NN>,
        m: &GuestMem,
        qid: u16,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<DoorbellOutcome, VirtioPciError> {
        let gpa = doorbell_gpa(d, qid);
        d.service_doorbell(m, gpa, scratch)
    }

    /// Enable MSI-X (cap `msg_ctrl` bit 15); `func_masked` sets bit 14.
    pub fn msix_on<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>, func_masked: bool) {
        let v: u32 = if func_masked { 0xC000 } else { 0x8000 };
        d.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, v).unwrap();
    }

    /// Write MSI-X table entry `vector` = `{addr, data, ctrl}`.
    pub fn put_msix_entry(
        m: &mut GuestMem,
        base: u64,
        vector: u16,
        addr: u64,
        data: u32,
        ctrl: u32,
    ) {
        let g = base + u64::from(vector) * 16;
        m.write_obj_unaligned::<u32>(g, addr as u32).unwrap();
        m.write_obj_unaligned::<u32>(g + 4, (addr >> 32) as u32)
            .unwrap();
        m.write_obj_unaligned::<u32>(g + 8, data).unwrap();
        m.write_obj_unaligned::<u32>(g + 12, ctrl).unwrap();
    }

    /// Assert a routed violation: exact error + `NEEDS_RESET` latched.
    pub fn expect_nr<const NN: usize>(
        d: &VirtioPciDevice<'static, NN>,
        got: VirtioPciError,
        want: VirtioPciError,
    ) {
        assert_eq!(got, want);
        assert!(d.needs_reset(), "violation must latch NEEDS_RESET");
    }

    /// Assert the model is alive: the status byte still reads back
    /// through the I/O BAR exactly as `device_status()` reports.
    pub fn assert_alive<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>) {
        let rd = ior(d, vpci::REG_DEVICE_STATUS as u16, 1) as u8;
        assert_eq!(rd, d.device_status(), "status byte must stay readable");
    }

    /// Assert clean state: no `NEEDS_RESET` latched.
    pub fn assert_clean<const NN: usize>(d: &VirtioPciDevice<'static, NN>) {
        assert!(!d.needs_reset(), "device must stay clean");
    }

    /// Status-0 reset write; asserts the device clears everything.
    pub fn reset<const NN: usize>(d: &mut VirtioPciDevice<'static, NN>) {
        wr_status(d, 0).unwrap();
        assert_eq!(d.device_status(), 0);
        assert!(!d.features_ok());
        assert!(d.queue_engine(0).is_none(), "reset tears engines down");
    }
}

#[cfg(test)]
mod tests {
    use super::host::*;
    use crate::vmm_virtio::guestmem::MemError;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{
        self as vq, AvailChain, QueueArea, QueueFeatures, QueueLayout, SplitQueue, TableKind,
        ValidatedDesc, VirtqError,
    };

    fn scratch<const N: usize>() -> [Option<ValidatedDesc>; N] {
        [None; N]
    }

    // ═══ A. descriptor buffer bounds — via doorbell (the case list's
    // "addr/len outside guest RAM; len wrapping past RAM end") ═══

    /// Every off-RAM buffer reach is `Queue(BufferOutOfRange{Direct})`
    /// + NEEDS_RESET — including `addr + len` wrapping u64, `len`
    /// huge-but-not-wrapping, and a violation mid-chain. The device
    /// recovers by reset.
    #[test]
    fn desc_buffer_hostilities() {
        // (a) buffer base at the RAM end, nonzero len.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
            assert_alive(&mut d);
            reset(&mut d);
        }
        // (b) buffer straddling the RAM end.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64 - 8, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
        }
        // (c) addr + len wrapping u64 — the checked_add territory.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, u64::MAX - 7, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
        }
        // (d) u32::MAX len, no wrap, still past RAM.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, 0x1000, u32::MAX, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
        }
        // (e) the violation is mid-chain, not just at the head.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
            put_gdesc(
                &mut m,
                G0,
                1,
                RAM_LEN as u64,
                0x10,
                vq::VIRTQ_DESC_F_WRITE,
                0,
            );
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 1,
                }),
            );
        }
    }

    // ═══ B. chain shape — next/cycle/length/flags/scratch ═══

    /// `next` ≥ qsize, self-loops, multi-entry cycles, a full-table
    /// non-terminating chain, unknown flag bits, and a small caller
    /// scratch — each a named `Queue(..)` + NEEDS_RESET.
    #[test]
    fn desc_chain_shape_hostilities() {
        // next out of bounds.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, QMAX + 1);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::NextIndex {
                    table: TableKind::Direct,
                    index: 0,
                    next: QMAX + 1,
                }),
            );
        }
        // Self-loop: d0 → d0.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::ChainCycle {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
        }
        // Two-entry cycle: d0 → d1 → d0.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
            put_gdesc(&mut m, G0, 1, BUF + 0x10, 0x10, vq::VIRTQ_DESC_F_NEXT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::ChainCycle {
                    table: TableKind::Direct,
                    index: 0,
                }),
            );
        }
        // Full-table NEXT chain (0→…→7→0): the length bound fires at
        // qsize before the revisit — ChainTooLong, not ChainCycle.
        {
            let (mut d, mut m) = armed();
            for i in 0..QMAX {
                put_gdesc(
                    &mut m,
                    G0,
                    i,
                    BUF + u64::from(i) * 0x10,
                    0x10,
                    vq::VIRTQ_DESC_F_NEXT,
                    (i + 1) % QMAX,
                );
            }
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<16>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::ChainTooLong { size: QMAX }),
            );
        }
        // Unknown flag bit.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, 0x0008, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::DescFlags {
                    table: TableKind::Direct,
                    index: 0,
                    flags: 0x0008,
                }),
            );
        }
        // Caller scratch smaller than the chain — named, not a panic.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
            put_gdesc(&mut m, G0, 1, BUF + 0x10, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<1>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::ScratchTooSmall { need: 2, have: 1 }),
            );
        }
    }

    // ═══ C. available ring — idx jumps, ring entries, boundaries ═══

    /// `avail.idx` jumps past qsize (forward and rewind), a ring entry
    /// holding an out-of-bounds head — `Queue(..)` + NEEDS_RESET; the
    /// `adv == qsize` and quiet-ring boundaries stay legal.
    #[test]
    fn avail_ring_hostilities() {
        // Forward jump: idx = qsize + 1 from cursor 0.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, QMAX + 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::AvailIdxJump {
                    prev: 0,
                    cur: QMAX + 1,
                    size: QMAX,
                }),
            );
        }
        // Rewind: a valid pop first (cursor 1), then idx dropped to 0 —
        // the wrapping distance is huge, never a negative read.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            doorbell(&mut d, &m, 0, &mut sc).unwrap();
            m.write_obj_unaligned::<u16>(G0.avail + 2, 0).unwrap();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::AvailIdxJump {
                    prev: 1,
                    cur: 0,
                    size: QMAX,
                }),
            );
        }
        // Ring slot holding a head index ≥ qsize.
        {
            let (mut d, mut m) = armed();
            post_avail(&mut m, G0, 0, QMAX + 2, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::AvailRingIndex {
                    slot: 0,
                    index: QMAX + 2,
                    size: QMAX,
                }),
            );
        }
        // Boundary: idx advances by exactly qsize — legal (all slots
        // posted); the first head pops fine.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0);
            for s in 0..QMAX {
                m.write_obj_unaligned::<u16>(G0.avail + 4 + u64::from(s) * 2, 0)
                    .unwrap();
            }
            m.write_obj_unaligned::<u16>(G0.avail + 2, QMAX).unwrap();
            let mut sc = scratch::<8>();
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            assert_eq!(out.qid, 0);
            assert_eq!(out.chain.unwrap().head, 0);
            assert_clean(&d);
        }
        // Boundary: idx == last_avail (no new work) → Ok(None).
        {
            let (mut d, m) = armed();
            let mut sc = scratch::<8>();
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            assert_eq!(out.chain, None);
            assert_clean(&d);
        }
    }

    // ═══ D. indirect tables — one level, never nested ═══

    /// Every indirect-form violation is its named variant through the
    /// doorbell path: not-negotiated, NEXT|INDIRECT, len 0 / not a
    /// multiple of 16, misaligned base, off-RAM table, > 65536 entries,
    /// nested INDIRECT, and per-entry violations inside the table.
    #[test]
    fn indirect_hostilities() {
        // INDIRECT on a queue that never negotiated it.
        {
            let (mut d, mut m) = armed_mask(
                vpci::VIRTIO_F_EVENT_IDX as u32,
                (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
            );
            put_gdesc(&mut m, G0, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::IndirectNotNegotiated { index: 0 }),
            );
        }
        // Outer descriptor carrying INDIRECT | NEXT.
        {
            let (mut d, mut m) = armed();
            put_gdesc(
                &mut m,
                G0,
                0,
                ITAB,
                16,
                vq::VIRTQ_DESC_F_INDIRECT | vq::VIRTQ_DESC_F_NEXT,
                1,
            );
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::IndirectNextSet { index: 0 }),
            );
        }
        // len 0 / not a multiple of 16 / misaligned base / off-RAM table.
        for (addr, len, want) in [
            (ITAB, 0u32, VirtqError::IndirectLenZero { index: 0 }),
            (
                ITAB,
                24,
                VirtqError::IndirectLenNotMultiple { index: 0, len: 24 },
            ),
            (
                ITAB + 8,
                16,
                VirtqError::IndirectAddrMisaligned {
                    index: 0,
                    addr: ITAB + 8,
                },
            ),
            (
                RAM_LEN as u64,
                16,
                VirtqError::IndirectTableOutOfRange { index: 0 },
            ),
        ] {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, addr, len, vq::VIRTQ_DESC_F_INDIRECT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(&d, e, VirtioPciError::Queue(want));
        }
        // len claiming > 65536 entries (needs > 1 MiB of in-RAM table —
        // why the suite RAM is 2 MiB).
        {
            let (mut d, mut m) = armed();
            let entries = vq::MAX_INDIRECT_ENTRIES + 1;
            put_gdesc(
                &mut m,
                G0,
                0,
                0x1000,
                entries * vq::DESC_ENTRY_BYTES as u32,
                vq::VIRTQ_DESC_F_INDIRECT,
                0,
            );
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::IndirectTooLong { index: 0, entries }),
            );
        }
        // Nested indirect — the table's first entry is itself INDIRECT.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, BUF, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::NestedIndirect { index: 0 }),
            );
        }
        // Per-entry violations inside the table: unknown flags, next
        // past the entry count, cycle, off-RAM buffer.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, BUF, 0x10, 0x0040, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::DescFlags {
                    table: TableKind::Indirect,
                    index: 0,
                    flags: 0x0040,
                }),
            );
        }
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 7);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::NextIndex {
                    table: TableKind::Indirect,
                    index: 7,
                    next: 7,
                }),
            );
        }
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, BUF, 0x10, vq::VIRTQ_DESC_F_NEXT, 1);
            put_desc(&mut m, ITAB, 1, BUF + 0x10, 0x10, vq::VIRTQ_DESC_F_NEXT, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::ChainCycle {
                    table: TableKind::Indirect,
                    index: 0,
                }),
            );
        }
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 16, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::Queue(VirtqError::BufferOutOfRange {
                    table: TableKind::Indirect,
                    index: 0,
                }),
            );
        }
        // Sanity inside the hostile set: a well-formed indirect chain
        // still walks end to end.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
            put_desc(&mut m, ITAB, 0, BUF, 0x80, vq::VIRTQ_DESC_F_NEXT, 1);
            put_desc(&mut m, ITAB, 1, BUF + 0x80, 0x80, vq::VIRTQ_DESC_F_WRITE, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            let ch = out.chain.unwrap();
            assert_eq!(ch.len, 3, "outer + two indirect entries");
            assert_eq!(ch.total_bytes, 0x100);
            assert_clean(&d);
        }
    }

    // ═══ E. queue-enable surface — layout machine as hostile input ═══

    /// The ring GPAs / sizes the driver writes are hostile too: the
    /// "used ring at an unmapped GPA" case plus misalignment, overlap,
    /// u64 wrap, and the size/enable/select bounds — each named at the
    /// write that commits it (queue fields) or at `queue_enable`
    /// (layout validation).
    #[test]
    fn queue_enable_hostilities() {
        // used ring at an unmapped (out-of-RAM) GPA → enable fails with
        // QueueLayout(AreaOutOfRange{Used}).
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(
                &mut d,
                0,
                QMAX,
                Geom {
                    used: RAM_LEN as u64,
                    ..G0
                },
            );
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueLayout {
                    source: VirtqError::AreaOutOfRange {
                        area: QueueArea::Used,
                    },
                },
            );
        }
        // used ring base near u64::MAX — the range computation overflows.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(
                &mut d,
                0,
                QMAX,
                Geom {
                    used: u64::MAX - 15, // 4-aligned
                    ..G0
                },
            );
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueLayout {
                    source: VirtqError::AreaOverflow {
                        area: QueueArea::Used,
                    },
                },
            );
        }
        // Misaligned bases for all three areas + a desc/avail overlap.
        for (g, want) in [
            (
                Geom {
                    desc: G0.desc + 8,
                    ..G0
                },
                VirtqError::Misaligned {
                    area: QueueArea::Desc,
                    gpa: G0.desc + 8,
                    align: vq::DESC_ALIGN,
                },
            ),
            (
                Geom {
                    avail: G0.avail + 1,
                    ..G0
                },
                VirtqError::Misaligned {
                    area: QueueArea::Avail,
                    gpa: G0.avail + 1,
                    align: vq::AVAIL_ALIGN,
                },
            ),
            (
                Geom {
                    used: G0.used + 2,
                    ..G0
                },
                VirtqError::Misaligned {
                    area: QueueArea::Used,
                    gpa: G0.used + 2,
                    align: vq::USED_ALIGN,
                },
            ),
            (
                Geom {
                    avail: G0.desc + 0x10,
                    ..G0
                },
                VirtqError::AreaOverlap {
                    a: QueueArea::Desc,
                    b: QueueArea::Avail,
                },
            ),
        ] {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(&mut d, 0, QMAX, g);
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap_err();
            expect_nr(&d, e, VirtioPciError::QueueLayout { source: want });
        }
        // Non-power-of-two size ≤ max commits at the write, then fails
        // the layout pow2 check at enable.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(&mut d, 0, 6, G0);
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueLayout {
                    source: VirtqError::SizeInvalid { size: 6 },
                },
            );
        }
        // queue_size writes out of range fail at the write, not enable.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
            let e = iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, 0).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueSizeInvalid { size: 0, max: QMAX },
            );
            reset(&mut d);
            negotiate(&mut d);
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
            let e = iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX) * 2).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueSizeInvalid {
                    size: QMAX * 2,
                    max: QMAX,
                },
            );
        }
        // queue_select ≥ NQ.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            let e = iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, NQ as u32).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueSelectOutOfRange { sel: NQ as u16 },
            );
        }
        // queue_enable ≠ 1 on a dead queue is its own named variant; 0
        // is a defined no-op (it matches the enable register's read).
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(&mut d, 0, QMAX, G0);
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 2).unwrap_err();
            expect_nr(&d, e, VirtioPciError::QueueEnableBadValue { value: 2 });
            reset(&mut d);
            negotiate(&mut d);
            program_queue(&mut d, 0, QMAX, G0);
            iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 0).unwrap();
            assert_clean(&d);
            assert!(d.queue_engine(0).is_none());
        }
        // queue_enable before FEATURES_OK.
        {
            let mut d = dev();
            program_bars(&mut d);
            program_queue(&mut d, 0, QMAX, G0);
            let e = iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap_err();
            expect_nr(&d, e, VirtioPciError::QueueEnableTooEarly);
        }
    }

    // ═══ F. queue registers under a live engine ═══

    /// Changed-value writes on an enabled queue are spec violations
    /// (`QueueWriteWhileEnabled` + NEEDS_RESET); identical-value writes
    /// are observably no-ops; select switching to a dead queue is legal.
    /// A multi-field write's commits are field-ordered: an early field
    /// that committed stays committed when a later field fails.
    #[test]
    fn queue_regs_while_enabled() {
        // Each changed-value field write on the live queue.
        for (reg, size, v) in [
            (vpci::REG_QUEUE_SIZE as u16, 2u8, 4u32),
            (vpci::REG_QUEUE_DESC as u16, 4, G0.desc as u32 + 0x1000),
            (vpci::REG_QUEUE_AVAIL as u16, 4, G0.avail as u32 + 0x1000),
            (vpci::REG_QUEUE_USED as u16, 4, G0.used as u32 + 0x1000),
            (vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 1),
            (vpci::REG_QUEUE_ENABLE as u16, 2, 0),
        ] {
            let (mut d, _m) = armed();
            let e = iow(&mut d, reg, size, v).unwrap_err();
            expect_nr(&d, e, VirtioPciError::QueueWriteWhileEnabled { qsel: 0 });
        }
        // Identical-value writes are no-ops even while enabled.
        {
            let (mut d, _m) = armed();
            iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(QMAX)).unwrap();
            iow(&mut d, vpci::REG_QUEUE_DESC as u16, 4, G0.desc as u32).unwrap();
            iow(
                &mut d,
                vpci::REG_QUEUE_MSIX_VECTOR as u16,
                2,
                u32::from(vpci::MSIX_VECTOR_NONE),
            )
            .unwrap();
            iow(&mut d, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
            assert_clean(&d);
        }
        // Select switching to a dead queue mid-life is legal, and its
        // registers stay programmable; q0's stay locked.
        {
            let (mut d, _m) = armed();
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 1).unwrap();
            iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, 4).unwrap();
            assert_clean(&d);
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap();
            let e = iow(&mut d, vpci::REG_QUEUE_SIZE as u16, 2, 4).unwrap_err();
            expect_nr(&d, e, VirtioPciError::QueueWriteWhileEnabled { qsel: 0 });
        }
        // Combined write: queue_select + queue_size in one dword — the
        // select commits, the queue field applies to the NEW select; a
        // failing later field leaves the earlier commit in place
        // (ordered partial commit — the write is not atomic).
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 4, (4 << 16) | 1).unwrap();
            assert_eq!(ior(&mut d, vpci::REG_QUEUE_SIZE as u16, 2), 4);
            let e = iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 4, (0xFFFF << 16) | 1).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::QueueSizeInvalid {
                    size: 0xFFFF,
                    max: QMAX,
                },
            );
            assert_eq!(
                ior(&mut d, vpci::REG_QUEUE_SELECT as u16, 2),
                1,
                "select commit survives the later field's failure"
            );
        }
        // A write straddling COMMON_LEN is dropped wholesale — the
        // in-region bytes do not commit. (Legal size: size-8 is
        // BadAccessSize before the straddle check even runs.)
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            program_queue(&mut d, 0, QMAX, G0);
            // 4-byte write at 0x36 runs 0x36..0x3A — across the
            // COMMON_LEN=56 boundary into ISR + hole: dropped entirely.
            iow(&mut d, vpci::REG_QUEUE_USED as u16 + 6, 4, 0xDEAD_BEEF).unwrap();
            assert_eq!(
                ior(&mut d, vpci::REG_QUEUE_USED as u16 + 4, 4),
                0,
                "straddling write must not commit its in-region bytes"
            );
            assert_clean(&d);
        }
    }

    // ═══ G. negotiation + feature-lock surface (§3.1.1) ═══

    /// Ordering violations latch NEEDS_RESET; spec rejections (unknown
    /// bits, missing VERSION_1, out-of-window feature bits) withhold
    /// FEATURES_OK *without* NEEDS_RESET — a retry path stays open.
    #[test]
    fn negotiation_hostilities() {
        // FEATURES_OK before DRIVER → ordering violation.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            let e =
                wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_FEATURES_OK).unwrap_err();
            expect_nr(&d, e, VirtioPciError::StatusOrdering { from: 1, to: 9 });
        }
        // DRIVER + FEATURES_OK in a single write (a "double-ack"
        // pattern) → ordering violation: FOK needs DRIVER in the OLD
        // status.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            expect_nr(&d, e, VirtioPciError::StatusOrdering { from: 1, to: 11 });
        }
        // FEATURES_OK + DRIVER_OK in a single write after DRIVER →
        // ordering violation (DRIVER_OK needs FEATURES_OK in OLD
        // status). Observed + pinned: the FEATURES_OK latch commits
        // before the DRIVER_OK check fires — the device still lands in
        // NEEDS_RESET, so no usable skew (ledger-recorded asymmetry).
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE
                    | vpci::STATUS_DRIVER
                    | vpci::STATUS_FEATURES_OK
                    | vpci::STATUS_DRIVER_OK,
            )
            .unwrap_err();
            expect_nr(&d, e, VirtioPciError::StatusOrdering { from: 3, to: 15 });
            assert!(
                d.features_ok(),
                "FOK latch commits before the DOK ordering check — observed asymmetry"
            );
        }
        // DRIVER_OK before FEATURES_OK.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_DRIVER_OK,
            )
            .unwrap_err();
            expect_nr(&d, e, VirtioPciError::StatusOrdering { from: 3, to: 7 });
        }
        // Feature-window write before DRIVER → ordering violation.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            let e = iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap_err();
            expect_nr(&d, e, VirtioPciError::StatusOrdering { from: 1, to: 1 });
        }
        // Unknown feature bit at FEATURES_OK → spec rejection: the bit
        // is withheld, NO NEEDS_RESET, and a corrected retry accepts.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            // window0 = INDIRECT|EVENT_IDX|bit0 (bit0 never offered).
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(
                &mut d,
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32 | 1,
            )
            .unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
            assert!(!d.needs_reset(), "spec rejection is not a violation");
            assert!(!d.features_ok());
            // Retry with the offending bit dropped → accepts.
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(
                &mut d,
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            )
            .unwrap();
            wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap();
            assert!(d.features_ok());
        }
        // Missing VERSION_1 → spec rejection, still no NEEDS_RESET.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(
                &mut d,
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            )
            .unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
            assert!(!d.needs_reset());
        }
        // Nonzero feature bits above window 1 (select ≥ 2) count
        // against the subset check — and the `beyond` flag is sticky:
        // writing a zero window does not clear it; reset does.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 2).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(
                &mut d,
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            )
            .unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
            assert!(!d.needs_reset());
            // Zero-window write above select 1 is a no-op — beyond
            // stays latched; the same FEATURES_OK still rejects.
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 2).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0).unwrap();
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            assert_eq!(e, VirtioPciError::FeaturesRejected);
            // Reset clears it; a clean negotiation accepts.
            reset(&mut d);
            negotiate(&mut d);
            assert!(d.features_ok());
        }
        // Feature bits set after FEATURES_OK → FeaturesLocked +
        // NEEDS_RESET; the select register itself stays writable.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            let e = iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 0x1000).unwrap_err();
            expect_nr(&d, e, VirtioPciError::FeaturesLocked);
        }
    }

    // ═══ H. device_status surface — clears, device-owned gating ═══

    /// Status-bit clears without a reset write, non-reset writes under
    /// `NEEDS_RESET`/`FAILED`, the defined no-op rewrite patterns, and
    /// the reset escape hatch that proves the model stays alive.
    #[test]
    fn status_hostilities() {
        // Clear DRIVER without a reset write.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            let e = wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::StatusBitClear {
                    cleared: vpci::STATUS_DRIVER,
                },
            );
        }
        // Clear DRIVER_OK after full negotiation.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            let e = wr_status(
                &mut d,
                vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
            )
            .unwrap_err();
            expect_nr(
                &d,
                e,
                VirtioPciError::StatusBitClear {
                    cleared: vpci::STATUS_DRIVER_OK,
                },
            );
        }
        // Any non-reset write under NEEDS_RESET → DeviceNeedsReset,
        // including register writes that would have their own error —
        // the device-owned gate precedes field rules. Reset recovers,
        // and a full re-negotiation + doorbell runs on the same device.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            assert!(d.needs_reset());
            let e = iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, NQ as u32).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
            let e = wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
            reset(&mut d);
            negotiate(&mut d);
            enable_queue(&mut d, 0, QMAX, G0).unwrap();
            put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            assert_eq!(out.chain.unwrap().head, 0);
        }
        // FAILED gates identically to NEEDS_RESET; the reset write
        // clears it too.
        {
            let mut d = dev();
            program_bars(&mut d);
            negotiate(&mut d);
            d.set_failed();
            let e = wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
            let e = iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
            wr_status(&mut d, 0).unwrap();
            assert_eq!(d.device_status(), 0);
        }
        // Rewriting the same status value is a defined no-op — the
        // double-ack pattern, and FEATURES_OK / DRIVER_OK rewritten
        // identically after acceptance.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            // Same write again — not a violation.
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
            iow(
                &mut d,
                vpci::REG_DRIVER_FEATURE as u16,
                4,
                (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            )
            .unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
            iow(&mut d, vpci::REG_DRIVER_FEATURE as u16, 4, 1).unwrap();
            let fok = vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK;
            wr_status(&mut d, fok).unwrap();
            wr_status(&mut d, fok).unwrap();
            let dok = fok | vpci::STATUS_DRIVER_OK;
            wr_status(&mut d, dok).unwrap();
            wr_status(&mut d, dok).unwrap();
            assert_clean(&d);
            assert!(d.features_ok());
        }
        // A status-0 write mid-negotiation is always legal — reset is
        // the unconditional escape hatch.
        {
            let mut d = dev();
            program_bars(&mut d);
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE).unwrap();
            wr_status(&mut d, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
            wr_status(&mut d, 0).unwrap();
            assert_eq!(d.device_status(), 0);
            negotiate(&mut d);
            assert!(d.features_ok());
        }
    }

    // ═══ I. doorbell / notify region ═══

    /// Notify on a never-configured queue, out-of-window / in-page /
    /// decode-gated GPAs, the quiet-doorbell boundary, and the observed
    /// post-NEEDS_RESET dispatch semantics.
    #[test]
    fn notify_hostilities() {
        // Doorbell on a queue whose engine never existed — even with
        // negotiation done. Named error + NEEDS_RESET.
        {
            let mut d = dev();
            let m = ram();
            program_bars(&mut d);
            negotiate(&mut d); // no queue_enable ran
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 1, &mut sc).unwrap_err();
            expect_nr(&d, e, VirtioPciError::NotifyUnconfiguredQueue { qid: 1 });
        }
        // …and on a device where nothing ever ran — the same violation.
        {
            let mut d = dev();
            let m = ram();
            program_bars(&mut d);
            let mut sc = scratch::<8>();
            let e = doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            expect_nr(&d, e, VirtioPciError::NotifyUnconfiguredQueue { qid: 0 });
        }
        // Doorbell GPAs outside the notify window / past the queue's
        // 4-byte element are unroutable — named error, device CLEAN
        // (fatality is the Npf dispatcher's call, not the model's).
        {
            let (mut d, _m) = armed();
            for gpa in [
                NOTIFY_BASE - 0x1000,             // below the window
                NOTIFY_BASE + 4,                  // past the 4 B element
                NOTIFY_BASE + NQ as u64 * 0x1000, // past the last page
                NOTIFY_BASE + 0x1000 + 0xFFF,     // last byte of q1's page
            ] {
                assert_eq!(
                    d.notify_decode(gpa),
                    Err(VirtioPciError::NotifyGpaOutOfRange { gpa })
                );
            }
            assert_clean(&d);
        }
        // The in-element edge (offset 0..=3) decodes; a quiet queue
        // returns no chain.
        {
            let (mut d, m) = armed();
            for off in [0u64, 3] {
                assert_eq!(d.notify_decode(NOTIFY_BASE + off).unwrap(), 0);
            }
            let mut sc = scratch::<8>();
            let out = d.service_doorbell(&m, NOTIFY_BASE + 3, &mut sc).unwrap();
            assert_eq!(out.qid, 0);
            assert_eq!(out.chain, None);
            assert_clean(&d);
        }
        // MEM decode off / notify BAR unassigned → MemDecodeDisabled,
        // device clean (the write should never have been routed here).
        {
            let mut d = dev();
            d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
                .unwrap();
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM),
            )
            .unwrap();
            // BAR1 never assigned → decode refuses regardless of MEM bit.
            assert_eq!(
                d.notify_decode(NOTIFY_BASE),
                Err(VirtioPciError::MemDecodeDisabled)
            );
            assert_clean(&d);
            // BAR assigned but MEM decode off → same gating.
            let mut d2 = dev();
            program_bars(&mut d2);
            d2.cfg_write(vpci::CFG_COMMAND as u16, 2, u32::from(vpci::PCI_COMMAND_IO))
                .unwrap();
            assert_eq!(
                d2.notify_decode(NOTIFY_BASE),
                Err(VirtioPciError::MemDecodeDisabled)
            );
            assert_clean(&d2);
        }
        // Re-aim (sweep-ext-virtq): legacy-reset-latch -- F-VIRTQ-3
        // made NEEDS_RESET device-owned: `service_doorbell` refuses
        // every queue while the latch stands (the fault is the
        // device's, not the queue's), and only a status-zero reset --
        // clearing queues + latch -- re-arms service. The earlier
        // "sibling still pops" observation is inverted on purpose.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            negotiate(&mut d);
            enable_queue(&mut d, 0, QMAX, G0).unwrap();
            enable_queue(&mut d, 1, QMAX, G1).unwrap();
            // Poison q0.
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            assert!(d.needs_reset());
            // q1's doorbell is refused while the latch stands --
            // DeviceNeedsReset, decoded before the queue even pops.
            put_gdesc(&mut m, G1, 0, BUF, 0x10, 0, 0);
            post_avail(&mut m, G1, 0, 0, 1);
            let e = doorbell(&mut d, &m, 1, &mut sc).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
            // Status zero drops the latch and clears the queues; a
            // re-negotiated, re-enabled sibling services its chain.
            wr_status(&mut d, 0).unwrap();
            assert!(!d.needs_reset());
            negotiate(&mut d);
            enable_queue(&mut d, 1, QMAX, G1).unwrap();
            post_avail(&mut m, G1, 0, 0, 1);
            let out = doorbell(&mut d, &m, 1, &mut sc).unwrap();
            assert_eq!(out.qid, 1);
            assert_eq!(out.chain.unwrap().head, 0);
        }
    }

    // ═══ J. MSI-X — lazy decide over a RAM-backed table ═══

    /// The 0xFFFF / out-of-table / masked-at-injection / disabled /
    /// table-unmapped surface -- plus unassigned BAR suppression.
    /// Re-aim (ext-cfgspace, F-CFG-7): GPA 0 is not an assigned table.
    /// `msix_decide` errors never latch NEEDS_RESET: the
    /// table lives inside the model's own BAR, so a read failure there
    /// is a construction/mapping fault, not a queue violation.
    #[test]
    fn msix_hostilities() {
        // Vector 0xFFFF and beyond the table → Unmapped.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            msix_on(&mut d, false);
            assert_eq!(
                d.msix_decide(&mut m, vpci::MSIX_VECTOR_NONE),
                Ok(InjectDecision::Unmapped)
            );
            assert_eq!(
                d.msix_decide(&mut m, (NQ + 1) as u16),
                Ok(InjectDecision::Unmapped)
            );
            assert_clean(&d);
        }
        // MSI-X disabled / MEM decode off → Disabled regardless of the
        // table entry.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x40, 0);
            assert_eq!(d.msix_decide(&mut m, 1), Ok(InjectDecision::Disabled));
            msix_on(&mut d, false);
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_BUS_MASTER),
            )
            .unwrap();
            assert_eq!(d.msix_decide(&mut m, 1), Ok(InjectDecision::Disabled));
            assert_clean(&d);
        }
        // Masked at injection: per-vector mask → PBA bit; function mask
        // → PBA bit. The entry re-read is lazy — nothing cached.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            msix_on(&mut d, false);
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(
                    vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER,
                ),
            )
            .unwrap();
            put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x40, 1);
            assert_eq!(d.msix_decide(&mut m, 1), Ok(InjectDecision::Masked));
            assert_eq!(m.read_obj_unaligned::<u8>(MSIX_BASE + 0x800).unwrap(), 0x02);
            put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x40, 0);
            msix_on(&mut d, true);
            assert_eq!(d.msix_decide(&mut m, 1), Ok(InjectDecision::Masked));
            assert_eq!(m.read_obj_unaligned::<u8>(MSIX_BASE + 0x800).unwrap(), 0x02);
            assert_clean(&d);
        }
        // Table mapped past the RAM extent → MsixMem (a read failure in
        // the model's own BAR, not a queue violation — device stays
        // clean).
        {
            let mut d = dev();
            let mut m = ram();
            d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
                .unwrap();
            // BAR3's base is 4 KiB-masked — a near-end GPA would still
            // land in RAM; write the RAM end itself.
            d.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, RAM_LEN as u32)
                .unwrap();
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(
                    vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER,
                ),
            )
            .unwrap();
            msix_on(&mut d, false);
            let e = d.msix_decide(&mut m, 0).unwrap_err();
            assert!(matches!(
                e,
                VirtioPciError::MsixMem {
                    source: MemError::OutOfRange { .. }
                }
            ));
            assert_clean(&d);
        }
        // Re-aim (ext-cfgspace, F-CFG-7): an unassigned BAR3 disables
        // the table decision; it cannot reinterpret guest RAM0 as a
        // zero-address/vector entry. This is table admission only.
        {
            let mut d = dev();
            let mut m = ram();
            d.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
                .unwrap();
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(
                    vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER,
                ),
            )
            .unwrap();
            msix_on(&mut d, false);
            assert_eq!(d.msix_decide(&mut m, 0), Ok(InjectDecision::Disabled));
            assert_clean(&d);
        }
        // The queue-irq path end to end on a queue with its vector
        // never assigned (0xFFFF): ISR bit latches + Unmapped; an
        // out-of-range qid is a named error, no NEEDS_RESET.
        // Re-aim (sweep-ext-virtq): legacy-empty-IRQ -- a queue with
        // no published used entry is quiet under the per-completion
        // eval cursor, so a real completion lands before the raise.
        {
            let (mut d, mut m) = armed_mask(
                0, // no INDIRECT, no EVENT_IDX → needs_irq consults avail.flags
                (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
            );
            assert_eq!(d.raise_queue_irq(&mut m, 0).unwrap(), None);
            put_gdesc(&mut m, G0, 0, BUF, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let chain = doorbell(&mut d, &m, 0, &mut sc).unwrap().chain.unwrap();
            d.queue_engine_mut(0)
                .unwrap()
                .complete(&mut m, &chain, 0x10)
                .unwrap();
            let r = d.raise_queue_irq(&mut m, 0).unwrap();
            assert_eq!(r, Some(InjectDecision::Unmapped));
            assert_eq!(d.isr() & vpci::ISR_QUEUE, vpci::ISR_QUEUE);
            let e = d.raise_queue_irq(&mut m, NQ as u16).unwrap_err();
            assert_eq!(e, VirtioPciError::QueueSelectOutOfRange { sel: NQ as u16 });
            assert_clean(&d);
        }
    }

    // ═══ K. decode gating — the unroutable class ═══

    /// Accesses the VMM should never route here: I/O decode off, ports
    /// outside the BAR, illegal sizes, out-of-image config offsets —
    /// named errors, device clean throughout. PCI config writes are not
    /// status-gated (COMMAND/BARs stay writable under NEEDS_RESET).
    #[test]
    fn io_cfg_decode_hostilities() {
        // Decode gated off.
        {
            let mut d = dev();
            assert_eq!(d.io_read(IO_BASE, 4), Err(VirtioPciError::IoDecodeDisabled));
            assert_eq!(
                d.io_write(IO_BASE, 4, 0),
                Err(VirtioPciError::IoDecodeDisabled)
            );
            assert_clean(&d);
        }
        // Ports outside the window; illegal access sizes.
        {
            let mut d = dev();
            program_bars(&mut d);
            assert_eq!(
                d.io_read(IO_BASE + 0x100, 4),
                Err(VirtioPciError::IoPortOutOfRange {
                    port: IO_BASE + 0x100
                })
            );
            assert_eq!(
                d.io_read(IO_BASE - 1, 4),
                Err(VirtioPciError::IoPortOutOfRange { port: IO_BASE - 1 })
            );
            assert_eq!(
                d.io_read(IO_BASE, 3),
                Err(VirtioPciError::BadAccessSize { size: 3 })
            );
            assert_eq!(
                d.io_write(IO_BASE, 8, 0),
                Err(VirtioPciError::BadAccessSize { size: 8 })
            );
            assert_clean(&d);
        }
        // Config offsets past / straddling the 256 B image.
        {
            let mut d = dev();
            assert_eq!(
                d.cfg_read(0x100, 4),
                Err(VirtioPciError::CfgOffsetOutOfRange { offset: 0x100 })
            );
            assert_eq!(
                d.cfg_read(0xFE, 4),
                Err(VirtioPciError::CfgOffsetOutOfRange { offset: 0xFE })
            );
            assert_eq!(
                d.cfg_write(0x100, 4, 0),
                Err(VirtioPciError::CfgOffsetOutOfRange { offset: 0x100 })
            );
            assert_eq!(
                d.cfg_read(0x10, 3),
                Err(VirtioPciError::BadAccessSize { size: 3 })
            );
            assert_clean(&d);
        }
        // Reads stay live under NEEDS_RESET (the device must be
        // diagnosable); PCI config writes are not status-gated — but
        // the I/O BAR write path is.
        {
            let (mut d, mut m) = armed();
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            assert!(d.needs_reset());
            assert_alive(&mut d);
            // PCI_COMMAND is still writable (config space has no
            // virtio-status gate).
            d.cfg_write(vpci::CFG_COMMAND as u16, 2, u32::from(vpci::PCI_COMMAND_IO))
                .unwrap();
            assert!(!d.mem_decode_enabled());
            // …but the I/O BAR write path is gated → DeviceNeedsReset.
            let e = iow(&mut d, vpci::REG_QUEUE_SELECT as u16, 2, 0).unwrap_err();
            assert_eq!(e, VirtioPciError::DeviceNeedsReset);
        }
    }

    // ═══ L. engine-residual paths the doorbell cannot reach ═══

    /// `HeadIndex` (the ring bound masks it on the doorbell path),
    /// `desc_entry`'s own bound, and a mismatched GuestMem (engine laid
    /// out for more RAM than it is driven against — a VMM-construction
    /// bug, still typed, never a panic).
    #[test]
    fn engine_residual_paths() {
        let layout =
            QueueLayout::compute(QMAX, G0.desc, G0.avail, G0.used, RAM_LEN as u64).unwrap();
        let q = SplitQueue::new(
            layout,
            QueueFeatures {
                indirect: true,
                event_idx: true,
            },
        );
        let mut m = ram();
        // Head ≥ qsize on a direct walk.
        assert_eq!(
            q.walk_chain(&m, QMAX, &mut scratch::<8>()),
            Err(VirtqError::HeadIndex {
                index: QMAX,
                size: QMAX
            })
        );
        // desc_entry's own bound (defense in depth under the walk's).
        assert_eq!(
            q.desc_entry(&m, QMAX),
            Err(VirtqError::NextIndex {
                table: TableKind::Direct,
                index: QMAX,
                next: QMAX
            })
        );
        // Engine over a too-small GuestMem — every accessor reports
        // Mem{.., OutOfRange}, still a typed error.
        let small = ram_with(0x1_0000);
        let mut q2 = SplitQueue::new(layout, QueueFeatures::default());
        assert_eq!(
            q2.pop_avail(&small, &mut scratch::<8>()),
            Err(VirtqError::Mem {
                area: QueueArea::Avail,
                source: MemError::OutOfRange {
                    gpa: G0.avail + 2,
                    len: 2,
                    ram_len: 0x1_0000
                }
            })
        );
        // A valid chain posted into the big image still walks — the
        // mismatched memory is the only fault, not the chain.
        put_gdesc(&mut m, G0, 0, BUF, 0x10, 0, 0);
        let mut out = scratch::<8>();
        let (count, total) = q.walk_chain(&m, 0, &mut out).unwrap();
        assert_eq!((count, total), (1, 0x10));
    }

    // ═══ M. the error taxonomy stays closed + named ═══

    /// Every error the suite can raise is a named variant whose Display
    /// carries the name, not the input — guest addresses/values are
    /// redacted from the message (EN-03 in the log direction).
    #[test]
    fn error_taxonomy_closed_and_named() {
        use crate::vmm_virtio::queue::VirtqError::*;
        let cases: [(VirtqError, &str); 8] = [
            (SizeInvalid { size: 0 }, "queue size invalid"),
            (
                HeadIndex { index: 0, size: 0 },
                "chain head index out of bounds",
            ),
            (
                ChainCycle {
                    table: TableKind::Direct,
                    index: 0,
                },
                "descriptor chain cycle",
            ),
            (
                BufferOutOfRange {
                    table: TableKind::Direct,
                    index: 0,
                },
                "descriptor buffer out of guest RAM",
            ),
            (NestedIndirect { index: 0 }, "nested indirect descriptor"),
            (
                AvailIdxJump {
                    prev: 0,
                    cur: 0,
                    size: 0,
                },
                "avail idx jump exceeds queue size",
            ),
            (
                ScratchTooSmall { need: 0, have: 0 },
                "chain scratch too small",
            ),
            (TotalBytesOverflow, "chain total payload overflow"),
        ];
        for (e, s) in cases {
            assert_eq!(format!("{e}"), s);
        }
        use crate::vmm_virtio::pci::VirtioPciError::*;
        let pcases: [(VirtioPciError, &str); 8] = [
            (IoDecodeDisabled, "io decode disabled"),
            (MemDecodeDisabled, "memory decode disabled"),
            (
                QueueSelectOutOfRange { sel: 0 },
                "queue_select out of range",
            ),
            (
                StatusOrdering { from: 0, to: 0 },
                "status ordering violation",
            ),
            (FeaturesRejected, "FEATURES_OK rejected"),
            (FeaturesLocked, "feature write after FEATURES_OK"),
            (DeviceNeedsReset, "device needs reset"),
            (Queue(VirtqError::NotReady), "queue error"),
        ];
        for (e, s) in pcases {
            assert_eq!(format!("{e}"), s);
        }
        assert_eq!(
            format!(
                "{}",
                MemError::OutOfRange {
                    gpa: 0,
                    len: 0,
                    ram_len: 0
                }
            ),
            "guest range out of RAM"
        );
        // Display never leaks the parameters — a redaction check.
        let msg = format!(
            "{}",
            VirtioPciError::NotifyGpaOutOfRange { gpa: 0xDEAD_BEEF }
        );
        assert!(!msg.contains("deadbeef") && !msg.contains("DEADBEEF"));
    }

    // ═══ N. boundary / happy-path anchors ═══

    /// The suite is not purely negative: the legal path end to end —
    /// negotiate, enable, post, doorbell, complete, interrupt — plus a
    /// max-size queue, a zero-length descriptor at the RAM edge, and
    /// reset→re-serve recovery on a two-queue device.
    #[test]
    fn boundary_and_recovery() {
        // Full legal path: post → doorbell → complete → fired IRQ.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            d.cfg_write(
                vpci::CFG_COMMAND as u16,
                2,
                u32::from(
                    vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER,
                ),
            )
            .unwrap();
            negotiate(&mut d);
            // The queue's MSI-X vector must be written before enable.
            iow(&mut d, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, 0).unwrap();
            enable_queue(&mut d, 0, QMAX, G0).unwrap();
            msix_on(&mut d, false);
            put_msix_entry(&mut m, MSIX_BASE, 0, 0xFEE0_1000, 0x11, 0);
            put_gdesc(&mut m, G0, 0, BUF, 0x40, vq::VIRTQ_DESC_F_WRITE, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            let chain = out.chain.unwrap();
            assert_eq!(
                chain,
                AvailChain {
                    head: 0,
                    len: 1,
                    total_bytes: 0x40
                }
            );
            let idx = d
                .queue_engine_mut(0)
                .unwrap()
                .complete(&mut m, &chain, 0x10)
                .unwrap();
            assert_eq!(idx, 1);
            // EVENT_IDX negotiated: used_event inside the window fires.
            m.write_obj_unaligned::<u16>(G0.avail + 4 + u64::from(QMAX) * 2, 0)
                .unwrap();
            let r = d.raise_queue_irq(&mut m, 0).unwrap();
            assert_eq!(
                r,
                Some(InjectDecision::Inject {
                    addr: 0xFEE0_1000,
                    data: 0x11
                })
            );
            assert_eq!(d.isr() & vpci::ISR_QUEUE, vpci::ISR_QUEUE);
            assert_clean(&d);
        }
        // Max-size queue (32768) enables, posts, pops — the full u16
        // domain is legal queue geometry.
        {
            let mut d = dev_with::<1>(0, vq::MAX_QSIZE, RAM_LEN as u64);
            let mut m = ram();
            program_bars(&mut d);
            negotiate(&mut d);
            let g = Geom {
                desc: 0x1_0000,
                avail: 0x9_0000,
                used: 0xB_0000,
            };
            enable_queue(&mut d, 0, vq::MAX_QSIZE, g).unwrap();
            put_gdesc(&mut m, g, 0, BUF, 0x10, 0, 0);
            post_avail(&mut m, g, 0, 0, 1);
            let mut sc = scratch::<8>();
            let out = doorbell(&mut d, &m, 0, &mut sc).unwrap();
            assert_eq!(out.chain.unwrap().head, 0);
            assert_clean(&d);
        }
        // Zero-length descriptors are legal at RAM end and mid-RAM.
        {
            let mut m = ram();
            let layout =
                QueueLayout::compute(QMAX, G0.desc, G0.avail, G0.used, RAM_LEN as u64).unwrap();
            let q = SplitQueue::new(layout, QueueFeatures::default());
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0, 0, 0);
            let mut sc = scratch::<8>();
            let (count, total) = q.walk_chain(&m, 0, &mut sc).unwrap();
            assert_eq!((count, total), (1, 0));
        }
        // Two queues live independently: q0 poisoned → NR; reset →
        // both re-enable and serve.
        {
            let mut d = dev();
            let mut m = ram();
            program_bars(&mut d);
            negotiate(&mut d);
            enable_queue(&mut d, 0, QMAX, G0).unwrap();
            enable_queue(&mut d, 1, QMAX, G1).unwrap();
            put_gdesc(&mut m, G0, 0, RAM_LEN as u64, 0x10, 0, 0);
            post_avail(&mut m, G0, 0, 0, 1);
            let mut sc = scratch::<8>();
            doorbell(&mut d, &m, 0, &mut sc).unwrap_err();
            assert!(d.needs_reset());
            reset(&mut d);
            negotiate(&mut d);
            enable_queue(&mut d, 0, QMAX, G0).unwrap();
            enable_queue(&mut d, 1, QMAX, G1).unwrap();
            for (qid, g) in [(0u16, G0), (1, G1)] {
                put_gdesc(&mut m, g, 0, BUF + u64::from(qid) * 0x100, 0x10, 0, 0);
                post_avail(&mut m, g, 0, 0, 1);
                let out = doorbell(&mut d, &m, qid, &mut sc).unwrap();
                assert_eq!(out.qid, qid);
                assert_eq!(out.chain.unwrap().head, 0);
            }
            assert_clean(&d);
        }
    }
}
