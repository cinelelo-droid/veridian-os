#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{compiler_fence, Ordering};
use libveridian::ddenv::{
    DDENV_CLASS_GENERIC, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_SLOT_NONE, DDENV_VERSION, Ddenv,
};
use libveridian::syscalls::{
    dma_domain_create, print, thread_arg0, virtio_dma_map, virtio_get_status, virtio_notify,
    virtio_read_isr, virtio_set_status, virtio_setup_queue, yield_now,
};
#[cfg(not(feature = "storage-d1"))]
use libveridian::syscalls::virtio_roundtrip_result;
use libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT;
use libveridian::{CLAIM_ACCESS_EXCLUSIVE, DEVICE_NS_PCI_BDF};
use veridian_shared::g3_contract as g3;

/// VirtIO Split Descriptor (spec §2.6.5).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SplitDesc {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

pub const VRING_DESC_F_NEXT: u16 = 1;
pub const VRING_DESC_F_WRITE: u16 = 2;

/// Fixed-layout DMA window matching `shared::g3_contract` byte-for-byte.
/// Placed by `agent.ld` at `.g3_dma` == G3_DMA_VADDR_BASE (NOLOAD, zeroed).
#[repr(C, align(4096))]
struct DmaWindow {
    descs: [SplitDesc; 8], // OFF_DESC .. OFF_DESC+128
    _pad_a: [u8; (g3::OFF_AVAIL - g3::OFF_DESC) as usize - 128],
    avail_flags: u16,
    avail_idx: u16,
    avail_ring: [u16; 8],
    used_event: u16,
    // avail section = flags(2)+idx(2)+ring(16)+used_event(2) = 22 bytes.
    _pad_b: [u8; (g3::OFF_USED - g3::OFF_AVAIL - 22) as usize],
    used_flags: u16,
    used_idx: u16,
    used_ring: [UsedElem; 8],
    _pad_c: [u8; (g3::OFF_REQ_HDR - g3::OFF_USED - 68) as usize],
    req_type: u32,
    reserved: u32,
    sector: u64,
    _pad_d: [u8; (g3::OFF_DATA - g3::OFF_REQ_HDR - 16) as usize],
    data: [u8; g3::DATA_LEN_MAX as usize],
    status: [u8; 1],
}

#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
struct UsedElem {
    id: u32,
    len: u32,
}

const fn window_size_ok() -> bool {
    core::mem::size_of::<DmaWindow>() <= g3::G3_DMA_WINDOW_LEN as usize
}
const _: () = assert!(window_size_ok());

// The window layout IS the wire contract with the device: every field must
// land exactly on its contract offset, or the device and the driver disagree
// about where the rings live.
const _: () = assert!(core::mem::offset_of!(DmaWindow, avail_flags) as u64 == g3::OFF_AVAIL);
const _: () = assert!(core::mem::offset_of!(DmaWindow, avail_idx) as u64 == g3::OFF_AVAIL + 2);
const _: () = assert!(core::mem::offset_of!(DmaWindow, avail_ring) as u64 == g3::OFF_AVAIL + 4);
const _: () = assert!(core::mem::offset_of!(DmaWindow, used_flags) as u64 == g3::OFF_USED);
const _: () = assert!(core::mem::offset_of!(DmaWindow, used_idx) as u64 == g3::OFF_USED + 2);
const _: () = assert!(core::mem::offset_of!(DmaWindow, used_ring) as u64 == g3::OFF_USED + 4);
const _: () = assert!(core::mem::offset_of!(DmaWindow, req_type) as u64 == g3::OFF_REQ_HDR);
const _: () = assert!(core::mem::offset_of!(DmaWindow, sector) as u64 == g3::OFF_REQ_HDR + 8);
const _: () = assert!(core::mem::offset_of!(DmaWindow, data) as u64 == g3::OFF_DATA);
const _: () = assert!(core::mem::offset_of!(DmaWindow, status) as u64 == g3::OFF_STATUS);

#[used]
#[unsafe(link_section = ".g3_dma")]
static mut WINDOW: DmaWindow = DmaWindow {
    descs: [SplitDesc {
        addr: 0,
        len: 0,
        flags: 0,
        next: 0,
    }; 8],
    _pad_a: [0; (g3::OFF_AVAIL - g3::OFF_DESC) as usize - 128],
    avail_flags: 0,
    avail_idx: 0,
    avail_ring: [0; 8],
    used_event: 0,
    _pad_b: [0; (g3::OFF_USED - g3::OFF_AVAIL - 22) as usize],
    used_flags: 0,
    used_idx: 0,
    used_ring: [UsedElem { id: 0, len: 0 }; 8],
    _pad_c: [0; (g3::OFF_REQ_HDR - g3::OFF_USED - 68) as usize],
    req_type: 0,
    reserved: 0,
    sector: 0,
    _pad_d: [0; (g3::OFF_DATA - g3::OFF_REQ_HDR - 16) as usize],
    data: [0; g3::DATA_LEN_MAX as usize],
    status: [0xFF],
};

fn fail_and_park(msg: &str) -> ! {
    print(msg);
    loop {
        yield_now();
    }
}

fn print_u64(mut n: u64) {
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
}

fn print_hex(mut n: u64) {
    print("0x");
    if n == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 16];
    let mut i = 16usize;
    let hex = b"0123456789abcdef";
    while n > 0 {
        i -= 1;
        buf[i] = hex[(n & 0xf) as usize];
        n >>= 4;
    }
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
}

fn drv_ptr() -> *mut u8 {
    // The section is placed at the contract base by agent.ld; assert at runtime.
    let p = core::ptr::addr_of_mut!(WINDOW).cast::<u8>();
    if p as u64 != g3::G3_DMA_VADDR_BASE {
        return core::ptr::null_mut();
    }
    p
}

#[derive(Clone, Copy)]
enum DriverError {
    DmaMap,
    UnexpectedIova,
    SetStatus,
    StatusRejected,
    SetupQueue,
    Notify,
    PollTimeout,
    BadUsedGeometry,
    BlockStatus,
    /// ADR-0009: a streaming request outside `1..=g3::D3_MAX_SECTORS`
    /// sectors, or a buffer whose length disagrees with the count.
    InvalidRange,
}

/// Single-threaded queue-0 driver. The raw window pointer is never promoted to
/// a Rust reference because the device concurrently reads and writes it.
struct VirtioBlkDriver {
    cap_cptr: u64,
    window: *mut u8,
    dma_iova: u64,
    avail_idx: u16,
    used_idx: u16,
    /// Completed streaming reads (the D3 evidence counts the transport's
    /// device requests per operation).
    read_ops: u64,
}

impl VirtioBlkDriver {
    fn new(cap_cptr: u64, window: *mut u8) -> Result<Self, DriverError> {
        // Status chain: ACKNOWLEDGE | DRIVER | DRIVER_OK. The kernel syscall
        // mirrors device features and adds FEATURES_OK before DRIVER_OK.
        virtio_set_status(cap_cptr, 1).map_err(|_| DriverError::SetStatus)?;
        if virtio_get_status(cap_cptr).map_err(|_| DriverError::StatusRejected)? & 1 != 1 {
            return Err(DriverError::StatusRejected);
        }
        virtio_set_status(cap_cptr, 3).map_err(|_| DriverError::SetStatus)?;
        if virtio_get_status(cap_cptr).map_err(|_| DriverError::StatusRejected)? & 3 != 3 {
            return Err(DriverError::StatusRejected);
        }
        virtio_set_status(cap_cptr, 7).map_err(|_| DriverError::SetStatus)?;
        if virtio_get_status(cap_cptr).map_err(|_| DriverError::StatusRejected)? & 0x0f != 0x0f {
            return Err(DriverError::StatusRejected);
        }

        // Map the whole DMA window through the broker-authorized domain once.
        let dma_iova = virtio_dma_map(
            cap_cptr,
            g3::G3_DMA_VADDR_BASE,
            g3::G3_DMA_WINDOW_LEN,
            3,
        )
        .map_err(|_| DriverError::DmaMap)?;
        if dma_iova != g3::G3_DMA_VADDR_BASE {
            return Err(DriverError::UnexpectedIova);
        }

        let driver = Self {
            cap_cptr,
            window,
            dma_iova,
            avail_idx: 0,
            used_idx: 0,
            read_ops: 0,
        };
        unsafe {
            // Descriptor chain: header(dev-reads) -> data(dev-writes) -> status.
            driver.write(
                g3::OFF_DESC,
                SplitDesc {
                    addr: dma_iova + g3::OFF_REQ_HDR,
                    len: 16,
                    flags: VRING_DESC_F_NEXT,
                    next: g3::DESC_DATA_IDX,
                },
            );
            driver.write(
                g3::OFF_DESC + core::mem::size_of::<SplitDesc>() as u64,
                SplitDesc {
                    addr: dma_iova + g3::OFF_DATA,
                    len: g3::DATA_LEN as u32,
                    flags: VRING_DESC_F_NEXT | VRING_DESC_F_WRITE,
                    next: g3::DESC_STATUS_IDX,
                },
            );
            driver.write(
                g3::OFF_DESC + 2 * core::mem::size_of::<SplitDesc>() as u64,
                SplitDesc {
                    addr: dma_iova + g3::OFF_STATUS,
                    len: 1,
                    flags: VRING_DESC_F_WRITE,
                    next: 0,
                },
            );
            driver.write::<u16>(g3::OFF_AVAIL, 0);
            driver.write::<u16>(g3::OFF_AVAIL + 2, 0);
            for slot in 0..g3::G3_QUEUE_SIZE as u64 {
                driver.write::<u16>(g3::OFF_AVAIL + 4 + slot * 2, 0);
            }
            driver.write::<u16>(g3::OFF_USED, 0);
            driver.write::<u16>(g3::OFF_USED + 2, 0);
            for slot in 0..g3::G3_QUEUE_SIZE as u64 {
                driver.write::<UsedElem>(g3::OFF_USED + 4 + slot * 8, UsedElem { id: 0, len: 0 });
            }
        }

        // Program queue 0 in hardware exactly once.
        virtio_setup_queue(
            cap_cptr,
            0,
            g3::G3_QUEUE_SIZE,
            dma_iova + g3::OFF_DESC,
            dma_iova + g3::OFF_AVAIL,
            dma_iova + g3::OFF_USED,
        )
        .map_err(|_| DriverError::SetupQueue)?;
        Ok(driver)
    }

    #[inline(always)]
    unsafe fn write<T>(&self, offset: u64, value: T) {
        unsafe { core::ptr::write_volatile(self.window.add(offset as usize).cast::<T>(), value) };
    }

    #[inline(always)]
    unsafe fn read<T: Copy>(&self, offset: u64) -> T {
        unsafe { core::ptr::read_volatile(self.window.add(offset as usize).cast::<T>()) }
    }

    /// ADR-0009 §1/§3: a streaming request must cover 1..=D3_MAX_SECTORS
    /// sectors with a buffer of exactly `count * 512` bytes — fail-closed.
    fn check_range(count: u64, buf_len: usize) -> Result<(), DriverError> {
        if count == 0
            || count > g3::D3_MAX_SECTORS
            || buf_len != count as usize * g3::DATA_LEN as usize
        {
            return Err(DriverError::InvalidRange);
        }
        Ok(())
    }

    /// Submit one real virtio-blk READ covering `count` sectors (one request;
    /// the data descriptor's length carries the byte count, per spec §2.4).
    fn read_sectors(&mut self, sector: u64, count: u64, output: &mut [u8]) -> Result<(), DriverError> {
        Self::check_range(count, output.len())?;
        let data_desc = g3::OFF_DESC + core::mem::size_of::<SplitDesc>() as u64;
        unsafe {
            // Request header: type=0 READ, reserved=0, followed by the sector.
            self.write::<u32>(g3::OFF_REQ_HDR, g3::VIRTIO_BLK_T_IN);
            self.write::<u32>(g3::OFF_REQ_HDR + 4, 0);
            self.write::<u64>(g3::OFF_REQ_HDR + 8, sector);
            self.write::<u8>(g3::OFF_STATUS, 0xff);
            // Per-request data length: count * 512 (device-written).
            let mut desc = self.read::<SplitDesc>(data_desc);
            desc.len = (count * g3::DATA_LEN) as u32;
            self.write(data_desc, desc);

            // Publish the chain at a monotonically increasing avail index.
            let avail_slot = u64::from(self.avail_idx % g3::G3_QUEUE_SIZE);
            self.write::<u16>(g3::OFF_AVAIL + 4 + avail_slot * 2, g3::CHAIN_HEAD);
            compiler_fence(Ordering::Release);
            self.avail_idx = self.avail_idx.wrapping_add(1);
            self.write::<u16>(g3::OFF_AVAIL + 2, self.avail_idx);
        }

        virtio_notify(self.cap_cptr, 0).map_err(|_| DriverError::Notify)?;

        // Bounded completion polling: ISR reads plus volatile memory observation.
        let expected_used = self.used_idx.wrapping_add(1);
        let mut spins = 0u64;
        while unsafe { self.read::<u16>(g3::OFF_USED + 2) } != expected_used
            && spins < 10_000_000
        {
            spins += 1;
            if spins & 0x3ff == 0 {
                let _ = virtio_read_isr(self.cap_cptr);
            }
            core::hint::spin_loop();
        }
        if unsafe { self.read::<u16>(g3::OFF_USED + 2) } != expected_used {
            return Err(DriverError::PollTimeout);
        }
        compiler_fence(Ordering::Acquire);

        unsafe {
            let used_slot = u64::from(self.used_idx % g3::G3_QUEUE_SIZE);
            let elem = self.read::<UsedElem>(g3::OFF_USED + 4 + used_slot * 8);
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || elem.len != (count * g3::DATA_LEN + g3::STATUS_LEN) as u32
            {
                return Err(DriverError::BadUsedGeometry);
            }
            if self.read::<u8>(g3::OFF_STATUS) != g3::VIRTIO_BLK_S_OK {
                return Err(DriverError::BlockStatus);
            }
            for (index, byte) in output.iter_mut().enumerate() {
                *byte = self.read::<u8>(g3::OFF_DATA + index as u64);
            }
        }
        self.used_idx = expected_used;
        // The completion is observed — restore the data descriptor to the
        // single-sector READ (device-writable) shape, the chain's resting state.
        unsafe { self.restore_data_desc_write(data_desc) };
        self.read_ops += 1;
        Ok(())
    }

    /// Single-sector read (the G3-CANON roundtrip and the D1 superblock path).
    fn read_sector(&mut self, sector: u64, output: &mut [u8; 512]) -> Result<(), DriverError> {
        self.read_sectors(sector, 1, output)
    }

    /// ADR-0008 (PLAN-PHASE9 9.4): submit one real virtio-blk WRITE. The
    /// data descriptor's F_WRITE bit is cleared for the request (the
    /// device READS the payload) and restored after completion, so the
    /// shared three-descriptor chain serves both directions. The payload
    /// is copied into the DMA window before submission; per-request device
    /// status is verified. Used-element geometry on a WRITE is
    /// device-model-specific (the spec counts device-written bytes: status
    /// only = 1; QEMU reports the full 513) — exactly one of the two is
    /// accepted, anything else rejects.
    /// ADR-0009 §3: submit one real virtio-blk WRITE covering `count` whole
    /// sectors (`input.len() == count * 512`). The data descriptor's
    /// F_WRITE bit is cleared for the request (the device READS the
    /// payload) with its length set to the range's byte count, and both are
    /// restored after completion, so the shared three-descriptor chain
    /// serves both directions and every range size. The payload is copied
    /// into the DMA window before submission; per-request device status is
    /// verified. Used-element geometry on a WRITE is device-model-specific
    /// (the spec counts device-written bytes: status only = 1; QEMU reports
    /// the full `count * 512 + 1`) — exactly one of the two is accepted.
    fn write_sectors(&mut self, sector: u64, input: &[u8]) -> Result<(), DriverError> {
        Self::check_range(
            input.len() as u64 / g3::DATA_LEN,
            input.len(),
        )?;
        let data_desc = g3::OFF_DESC + core::mem::size_of::<SplitDesc>() as u64;
        unsafe {
            let mut desc = self.read::<SplitDesc>(data_desc);
            desc.flags = VRING_DESC_F_NEXT; // no F_WRITE: device reads
            desc.len = input.len() as u32;
            self.write(data_desc, desc);

            // Request header: type=1 WRITE, reserved=0, followed by the sector.
            self.write::<u32>(g3::OFF_REQ_HDR, g3::VIRTIO_BLK_T_OUT);
            self.write::<u32>(g3::OFF_REQ_HDR + 4, 0);
            self.write::<u64>(g3::OFF_REQ_HDR + 8, sector);
            self.write::<u8>(g3::OFF_STATUS, 0xff);
            for (index, byte) in input.iter().enumerate() {
                self.write::<u8>(g3::OFF_DATA + index as u64, *byte);
            }

            let avail_slot = u64::from(self.avail_idx % g3::G3_QUEUE_SIZE);
            self.write::<u16>(g3::OFF_AVAIL + 4 + avail_slot * 2, g3::CHAIN_HEAD);
            compiler_fence(Ordering::Release);
            self.avail_idx = self.avail_idx.wrapping_add(1);
            self.write::<u16>(g3::OFF_AVAIL + 2, self.avail_idx);
        }

        virtio_notify(self.cap_cptr, 0).map_err(|_| DriverError::Notify)?;

        let expected_used = self.used_idx.wrapping_add(1);
        let mut spins = 0u64;
        while unsafe { self.read::<u16>(g3::OFF_USED + 2) } != expected_used
            && spins < 10_000_000
        {
            spins += 1;
            if spins & 0x3ff == 0 {
                let _ = virtio_read_isr(self.cap_cptr);
            }
            core::hint::spin_loop();
        }
        if unsafe { self.read::<u16>(g3::OFF_USED + 2) } != expected_used {
            return Err(DriverError::PollTimeout);
        }
        compiler_fence(Ordering::Acquire);
        // The completion is observed — the device is done with the chain;
        // restore the data descriptor to the READ (device-writable) shape,
        // the chain's resting state.
        unsafe { self.restore_data_desc_write(data_desc) };

        unsafe {
            let used_slot = u64::from(self.used_idx % g3::G3_QUEUE_SIZE);
            let elem = self.read::<UsedElem>(g3::OFF_USED + 4 + used_slot * 8);
            let payload = input.len() as u32;
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || (elem.len != g3::STATUS_LEN as u32
                    && elem.len != (payload + g3::STATUS_LEN as u32))
            {
                return Err(DriverError::BadUsedGeometry);
            }
            if self.read::<u8>(g3::OFF_STATUS) != g3::VIRTIO_BLK_S_OK {
                return Err(DriverError::BlockStatus);
            }
        }
        self.used_idx = expected_used;
        Ok(())
    }

    /// Restore the data descriptor to device-writable (the READ shape) —
    /// the chain's resting state.
    unsafe fn restore_data_desc_write(&self, data_desc: u64) {
        unsafe {
            self.write(
                data_desc,
                SplitDesc {
                    addr: self.dma_iova + g3::OFF_DATA,
                    len: g3::DATA_LEN as u32,
                    flags: VRING_DESC_F_NEXT | VRING_DESC_F_WRITE,
                    next: g3::DESC_STATUS_IDX,
                },
            );
        }
    }

    fn observed_used_idx(&self) -> u16 {
        unsafe { self.read::<u16>(g3::OFF_USED + 2) }
    }

    fn snapshot_data(&self, output: &mut [u8; 512]) {
        for (index, byte) in output.iter_mut().enumerate() {
            *byte = unsafe { self.read::<u8>(g3::OFF_DATA + index as u64) };
        }
    }
}

#[cfg(not(feature = "storage-d1"))]
fn default_driver_error(error: DriverError) -> ! {
    match error {
        DriverError::DmaMap => fail_and_park("[PHASE4] virtio_dma_map FAILED\n"),
        DriverError::UnexpectedIova => {
            fail_and_park("[PHASE4] virtio_dma_map FAILED reason=unexpected-iova\n")
        }
        DriverError::SetStatus | DriverError::StatusRejected => {
            fail_and_park("[PHASE4] virtio_set_status FAILED\n")
        }
        DriverError::SetupQueue => fail_and_park("[PHASE4] virtio_setup_queue FAILED\n"),
        DriverError::Notify => fail_and_park("[PHASE4] virtio_notify FAILED\n"),
        DriverError::PollTimeout | DriverError::BadUsedGeometry | DriverError::BlockStatus => {
            fail_and_park("[PHASE4] ring-3 roundtrip local verification FAILED\n")
        }
        DriverError::InvalidRange => {
            fail_and_park("[PHASE4] streaming range rejected\n")
        }
    }
}

#[cfg(feature = "storage-d1")]
fn d1_fail(error: DriverError) -> ! {
    match error {
        DriverError::DmaMap => fail_and_park("[D1] FAIL reason=dma-map\n"),
        DriverError::UnexpectedIova => fail_and_park("[D1] FAIL reason=unexpected-iova\n"),
        DriverError::SetStatus | DriverError::StatusRejected => {
            fail_and_park("[D1] FAIL reason=status-negotiation\n")
        }
        DriverError::SetupQueue => fail_and_park("[D1] FAIL reason=queue-setup\n"),
        DriverError::Notify => fail_and_park("[D1] FAIL reason=queue-notify\n"),
        DriverError::PollTimeout => fail_and_park("[D1] FAIL reason=completion-timeout\n"),
        DriverError::BadUsedGeometry => fail_and_park("[D1] FAIL reason=used-geometry\n"),
        DriverError::BlockStatus => fail_and_park("[D1] FAIL reason=block-status\n"),
        DriverError::InvalidRange => fail_and_park("[D3] FAIL reason=invalid-stream-range\n"),
    }
}

#[cfg(not(feature = "storage-d1"))]
fn run(mut driver: VirtioBlkDriver, _domain_arm: bool) -> ! {
    let mut data = [0u8; 512];
    let read_result = driver.read_sector(g3::G3_SECTOR, &mut data);
    let used_idx = driver.observed_used_idx();
    if read_result.is_err() {
        // Preserve the G3 failure verdict path, including the device-written
        // data hash and observed used index, before parking locally.
        compiler_fence(Ordering::Acquire);
        driver.snapshot_data(&mut data);
    }

    // Local verification retains the PHASE4-G3 first-16, hash, status, and
    // used-ring geometry checks. read_sector accepts used index 1/id 0/len 513.
    let mut ok = read_result.is_ok() && used_idx == 1;
    for i in 0..16 {
        ok &= data[i] == g3::EXPECTED_SECTOR_FIRST_16[i];
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    // Do not unmap here: the broker-mediated revoke path owns unmap + IOTLB
    // flush and must complete it before making revocation observable. The
    // capability remains live until the kernel accepts/rejects this result.
    if !ok {
        let r = virtio_roundtrip_result(
            driver.cap_cptr,
            g3::G3_VERDICT_FAIL,
            used_idx as u64,
            hash,
        );
        let _ = r;
        fail_and_park("[PHASE4] ring-3 roundtrip local verification FAILED\n");
    }
    match virtio_roundtrip_result(
        driver.cap_cptr,
        g3::G3_VERDICT_OK,
        used_idx as u64,
        hash,
    ) {
        Ok(()) => {}
        Err(_) => {
            // Kernel-side cross-check refused to bless the result; no PASS
            // text may be printed here or anywhere else in this process.
            fail_and_park("[PHASE4] ring-3 driver done reason=kernel-rejected-verdict\n");
        }
    }

    loop {
        yield_now();
    }
}

#[cfg(feature = "storage-d1")]
fn run(mut driver: VirtioBlkDriver, domain_arm: bool) -> ! {
    use veridian_vfs_proto::{
        BlockVfsTransport, BufferRef, FileMode, OpenFlags, PathRef, ProcessId, VfsClient,
        VfsError,
    };

    let mut superblock = [0u8; 512];
    if let Err(error) = driver.read_sector(0, &mut superblock) {
        d1_fail(error);
    }
    print("[D1] blk status ok\n");
    if superblock[0..8] != *b"VRD1FS\0\0" {
        fail_and_park("[D1] FAIL reason=bad-superblock-magic\n");
    }
    print("[D1] superblock magic VRD1FS\n");

    // ADR-0009 §7 (D3a evidence): locate `multisector.bin` by name in the
    // fixed directory (ADR-0006 layout: entries of 80 bytes from offset 16 —
    // name[64], lba_start u64, byte_len u64; the deterministic image places
    // the 1.5-sector file there).
    let entry_count = u32::from_le_bytes(superblock[8..12].try_into().unwrap()) as usize;
    let mut multi_lba = 0u64;
    let mut multi_len = 0u64;
    // 27.4: the claim-arm write leg stores through `blk` into the
    // designated writable entry — capture its LBA from the same scan.
    let mut scratch_lba = 0u64;
    for index in 0..entry_count {
        let base = 16 + index * 80;
        let name = &superblock[base..base + 64];
        let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(64);
        if &name[..name_len] == b"multisector.bin" {
            multi_lba = u64::from_le_bytes(superblock[base + 64..base + 72].try_into().unwrap());
            multi_len = u64::from_le_bytes(superblock[base + 72..base + 80].try_into().unwrap());
        }
        if &name[..name_len] == b"scratch.bin" {
            scratch_lba = u64::from_le_bytes(superblock[base + 64..base + 72].try_into().unwrap());
        }
    }
    if multi_lba == 0 || multi_len != 768 {
        fail_and_park("[D3] FAIL reason=multisector-entry-unexpected\n");
    }

    // ADR-0009 §2 (PLAN-PHASE10 10.5): both accessors are sector-RANGE
    // closures over the single driver instance — the reader submits one
    // type-0 READ per range, the writer one type-1 WRITE through the same
    // T6-validated R|W window.
    let driver = core::cell::RefCell::new(driver);
    let transport = match BlockVfsTransport::new(
        |lba, count, buf| {
            driver
                .borrow_mut()
                .read_sectors(lba, count, buf)
                .map_err(|_| VfsError::IoError)
        },
        |lba, data| {
            driver
                .borrow_mut()
                .write_sectors(lba, data)
                .map_err(|_| VfsError::IoError)
        },
    ) {
        Ok(transport) => transport,
        Err(_) => fail_and_park("[D1] FAIL reason=vfs-mount\n"),
    };
    print("[D1] VFS mount ok\n");

    let mut client = VfsClient::new(ProcessId::new(1), transport);
    let path = b"hello.txt";
    let fd = match client.open(
        PathRef::new(path.as_ptr() as u64, path.len() as u32),
        OpenFlags::READ,
        FileMode::empty(),
    ) {
        Ok(fd) => fd,
        Err(_) => fail_and_park("[D1] FAIL reason=vfs-open\n"),
    };
    let mut content = [0u8; 128];
    let bytes_read = match client.read(
        fd,
        BufferRef::new(content.as_mut_ptr() as u64, content.len() as u32),
    ) {
        Ok(bytes) => bytes as usize,
        Err(_) => fail_and_park("[D1] FAIL reason=vfs-read\n"),
    };
    if client.close(fd).is_err() {
        fail_and_park("[D1] FAIL reason=vfs-close\n");
    }
    let actual = &content[..bytes_read];
    if actual != b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n" {
        fail_and_park("[D1] FAIL reason=unexpected-file-content\n");
    }
    print(
        "[D1] VFS read \"hello.txt\" = VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n",
    );

    // ── ADR-0008 (PLAN-PHASE9 9.4): bounded write-in-place on the masked
    // entry, then read the same bytes back through the READ path.
    const PATTERN: &[u8; 44] = b"VERIDIAN-D2-WRITE-PATTERN-0 0123456789ABCDEF";
    let scratch_path = b"scratch.bin";
    let write_fd = match client.open(
        PathRef::new(scratch_path.as_ptr() as u64, scratch_path.len() as u32),
        OpenFlags::WRITE,
        FileMode::empty(),
    ) {
        Ok(fd) => fd,
        Err(_) => fail_and_park("[D2] FAIL reason=vfs-open-write\n"),
    };
    let written = match client.write(
        write_fd,
        BufferRef::new(PATTERN.as_ptr() as u64, PATTERN.len() as u32),
    ) {
        Ok(bytes) => bytes,
        Err(_) => fail_and_park("[D2] FAIL reason=vfs-write\n"),
    };
    if written != PATTERN.len() as u32 {
        fail_and_park("[D2] FAIL reason=short-write\n");
    }
    if client.close(write_fd).is_err() {
        fail_and_park("[D2] FAIL reason=vfs-close-write\n");
    }
    print("[D2] write submitted bytes=44\n");

    let read_fd = match client.open(
        PathRef::new(scratch_path.as_ptr() as u64, scratch_path.len() as u32),
        OpenFlags::READ,
        FileMode::empty(),
    ) {
        Ok(fd) => fd,
        Err(_) => fail_and_park("[D2] FAIL reason=vfs-open-readback\n"),
    };
    let mut echo = [0u8; 44];
    let read_back = match client.read(
        read_fd,
        BufferRef::new(echo.as_mut_ptr() as u64, echo.len() as u32),
    ) {
        Ok(bytes) => bytes as usize,
        Err(_) => fail_and_park("[D2] FAIL reason=vfs-readback\n"),
    };
    let _ = client.close(read_fd);

    if read_back != PATTERN.len() {
        fail_and_park("[D2] FAIL reason=short-readback\n");
    }
    if echo[..] != PATTERN[..] {
        let first = echo
            .iter()
            .zip(PATTERN.iter())
            .position(|(a, b)| a != b)
            .unwrap_or(echo.len());
        print("[D2] FAIL reason=byte-mismatch at=0x");
        let mut nibbles = [0u8; 4];
        for (index, nibble) in nibbles.iter_mut().enumerate() {
            *nibble = b"0123456789abcdef"[((first >> (12 - 4 * index)) & 0xF) as usize];
        }
        print(core::str::from_utf8(&nibbles[..]).unwrap_or("????"));
        print("\n");
        fail_and_park("");
    }
    print("[D2] write+readback: PASS bytes equal\n");

    // ── ADR-0009 (PLAN-PHASE10 10.5): multi-sector streaming — the 768-byte
    // (1.5-sector) file reads through the transport as ONE device request;
    // the per-sector path provides the byte truth.
    let pre_ops = driver.borrow().read_ops;
    let multi_path = b"multisector.bin";
    let multi_fd = match client.open(
        PathRef::new(multi_path.as_ptr() as u64, multi_path.len() as u32),
        OpenFlags::READ,
        FileMode::empty(),
    ) {
        Ok(fd) => fd,
        Err(_) => fail_and_park("[D3] FAIL reason=vfs-open-multisector\n"),
    };
    let mut streamed = [0u8; 768];
    let streamed_len = match client.read(
        multi_fd,
        BufferRef::new(streamed.as_mut_ptr() as u64, streamed.len() as u32),
    ) {
        Ok(bytes) => bytes as usize,
        Err(_) => fail_and_park("[D3] FAIL reason=vfs-read-multisector\n"),
    };
    if client.close(multi_fd).is_err() {
        fail_and_park("[D3] FAIL reason=vfs-close-multisector\n");
    }
    let stream_ops = driver.borrow().read_ops - pre_ops;

    let mut truth_a = [0u8; 512];
    let mut truth_b = [0u8; 512];
    if let Err(error) = driver.borrow_mut().read_sector(multi_lba, &mut truth_a) {
        d1_fail(error);
    }
    if let Err(error) = driver.borrow_mut().read_sector(multi_lba + 1, &mut truth_b) {
        d1_fail(error);
    }

    if streamed_len == 768
        && streamed[..512] == truth_a
        && streamed[512..] == truth_b[..256]
        && stream_ops == 1
    {
        print("[D3] multisector stream: PASS bytes=768 ops=1\n");
    } else {
        print("[D3] multisector stream: FAIL len!=768-or-bytes-or-ops\n");
        fail_and_park("");
    }

    // ── ADR-0009 §4 (PLAN-PHASE10 10.6): the D3b server split — the driver
    // becomes the `blk` provider (a server thread on the self endpoint)
    // and the evidence client reads through the separate `vfs` server.
    unsafe {
        let truth = &mut *(&raw mut d3b::CLIENT_TRUTH);
        truth.copy_from_slice(&streamed);
    }
    d3b::start_provider_and_client(driver, domain_arm, scratch_lba)
}

// ── Phase 26.3 — driver-domain DDENV consumption ─────────────────────
//
// Two spawn doors can start this ELF. Under the 26.2 `DRIVER_DOMAINS`
// spec, `spawn_driver_domain` claims the DMAR-joined PCI endpoint record
// for 00:03.0 into this CNode (window at cptr 64: `Authority(DEVICE_DMA)`
// then the working `VirtioDevice` handle) and delivers `DDENV_MAP_VADDR`
// through BOTH doors — the initial-RDI entry register (24.8c) and
// `SYS_THREAD_ARG0`. The legacy `spawn_virtio_driver`/`SYS_VIRTIO_BIND`
// dispatch instead mints the broker handle at
// `CHILD_CSPACE_VIRTIO_DEVICE_SLOT` and leaves initial RDI = 0.
//
// The cap source is picked by the doors: RDI = 0 (or a DDENV block that
// does not resolve our entry) keeps the legacy slot — spec-less
// profiles must keep the driver working. When both doors agree on
// `DDENV_MAP_VADDR` the DDENV entry's `handle_slot`/`dma_authority_slot`
// are the only cap source. Doors disagreeing on the contract address is
// a spawn-contract breach — loud, never silently degraded.

/// Raw `rdi` as delivered at thread entry — the R0.8 §3
/// entry-register channel (`SYS_TCB_CONFIGURE` R9 → `CpuContext.rdi`).
/// Written by the `_start` prologue below as its first instruction,
/// before any Rust code can clobber the register; read once by
/// `rust_entry`.
static mut ENTRY_RDI: u64 = 0;

core::arch::global_asm!(
    // ELF entry per agent.ld (`ENTRY(_start)`). Nothing precedes the
    // store — the captured value is the register image the kernel
    // seeded, not an ABI-inferred argument.
    ".global _start",
    "_start:",
    "mov qword ptr [rip + {slot}], rdi",
    "jmp {entry}",
    slot = sym ENTRY_RDI,
    entry = sym rust_entry,
);

/// The claim identity this domain resolves inside its DDENV block —
/// `DRIVER_DOMAINS`' declared request for `virtio_blk_driver.elf`
/// (26.2): the DMAR-joined PCI endpoint record for 00:03.0, record id
/// packed `bus<<16|dev<<11|fn<<8`, tag `DMAR_ENDPOINT_TYPE_TAG`.
const CLAIM_NS: u8 = DEVICE_NS_PCI_BDF as u8;
const CLAIM_RECORD_ID: u64 = 0x1800;
const CLAIM_CLASS_TAG: u16 = 0x30;

/// The DDENV device entry this driver runs on: every corroborated
/// field the `SYS_VIRTIO_*` sequence consumes.
struct ClaimedDevice {
    /// Child-root slot of the claim-minted `VirtioDevice` handle.
    handle_slot: u64,
    /// Child-root slot of the `Authority(DEVICE_DMA)` cap —
    /// `DDENV_SLOT_NONE` when the record declares no DMA scope.
    dma_authority_slot: u64,
    /// Claim generation the installed caps were minted under.
    generation: u32,
}

/// Corroborate the DDENV block read through the entry-RDI address:
/// header, then resolve our own device entry — the (namespace,
/// record_id, class, class_tag, access) tuple init's spec claimed —
/// and return the slots the claim actually installed. `None` means the
/// block is not ours: the caller falls back to the legacy slot.
fn corroborate_ddenv(ddenv_addr: u64) -> Option<ClaimedDevice> {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    if ddenv.magic != DDENV_MAGIC || ddenv.version != DDENV_VERSION {
        return None;
    }
    let count = (ddenv.device_count as usize).min(ddenv.devices.len());
    let dev = ddenv.devices[..count].iter().find(|d| {
        d.namespace == CLAIM_NS
            && d.device_id == CLAIM_RECORD_ID
            && d.class == DDENV_CLASS_GENERIC
            && d.class_tag == CLAIM_CLASS_TAG
            && d.access == CLAIM_ACCESS_EXCLUSIVE as u8
    })?;
    if dev.handle_slot == DDENV_SLOT_NONE {
        return None;
    }
    Some(ClaimedDevice {
        handle_slot: u64::from(dev.handle_slot),
        dma_authority_slot: u64::from(dev.dma_authority_slot),
        generation: dev.claim_generation,
    })
}

/// DQ-26-4 evidence leg: exercise the claim-delivered
/// `Authority(DEVICE_DMA)` through `SYS_DMA_DOMAIN_CREATE` — the only
/// verb reachable under TCG. `SYS_DMA_ATTACH` stays §5.1-IR-gated
/// (25.13b made the gate read the live unit state; the emulated
/// intel-iommu cannot enable IR), so attach is never attempted — the
/// `VBLK_ATTACH_GATED` marker records the boundary instead.
fn dma_evidence_leg(dev: &ClaimedDevice) {
    if dev.dma_authority_slot == u64::from(DDENV_SLOT_NONE) {
        print("[VBLK] VBLK_DMA_NO_SCOPE\n");
        return;
    }
    // The created DmaDomain lands at the first slot past the claim
    // window (the handle is the window's last install).
    let dest_slot = dev.handle_slot + 1;
    match dma_domain_create(dev.dma_authority_slot, 0, dest_slot) {
        Ok(id) => {
            print("[VBLK] VBLK_DMA_DOMAIN_CREATED id=");
            print_u64(id);
            print(" slot=");
            print_u64(dest_slot);
            print("\n");
        }
        Err(err) => {
            print("[VBLK] VBLK_DMA_DOMAIN_CREATE_FAILED err=");
            print_hex(err);
            print("\n");
        }
    }
    print("[VBLK] VBLK_ATTACH_GATED attach=never gate=s5.1-ir\n");
}

extern "C" fn rust_entry() -> ! {
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    print("[VBLK] boot arg0=");
    print_hex(arg0);
    print(" rdi=");
    print_hex(entry_rdi);
    print("\n");

    let (cap_cptr, domain_arm) = if entry_rdi == 0 {
        // Every non-domain spawn keeps R9 = 0 (24.8c) — the legacy
        // broker path provisioned this ELF.
        print("[VBLK] VBLK_LEGACY_MODE reason=no-rdi\n");
        (CHILD_CSPACE_VIRTIO_DEVICE_SLOT, false)
    } else if entry_rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        // Both delivery doors must agree on the contract address
        // exactly; divergence is a spawn-contract breach, not a
        // fallback case.
        print("[VBLK] VBLK_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        fail_and_park("[VBLK] FAIL reason=rdi-door-divergence\n");
    } else {
        print("[VBLK] VBLK_RDI_MATCH rdi=arg0=");
        print_hex(entry_rdi);
        print("\n");
        // DDENV reads through the rdi-delivered address — the
        // entry-register channel is the contract surface under
        // evidence; arg0 is the read-back door the MATCH marker
        // checked.
        match corroborate_ddenv(entry_rdi) {
            Some(dev) => {
                print("[VBLK] VBLK_DDENV_CORROBORATED gen=");
                print_u64(u64::from(dev.generation));
                print(" handle=");
                print_u64(dev.handle_slot);
                print(" dma_auth=");
                print_u64(dev.dma_authority_slot);
                print("\n");
                dma_evidence_leg(&dev);
                (dev.handle_slot, true)
            }
            None => {
                // Doors agreed but the block did not resolve our entry —
                // the spec's claim never installed. Under MATCH this is a
                // spawn-contract breach: a spec'd domain has no slot 320,
                // so the legacy path would run dead while marked.
                print("[VBLK] VBLK_DDENV_FAIL reason=unresolved\n");
                fail_and_park("[VBLK] FAIL reason=ddenv-unresolved\n");
            }
        }
    };

    let window = drv_ptr();
    if window.is_null() {
        #[cfg(not(feature = "storage-d1"))]
        fail_and_park("[PHASE4] ring-3 driver FAIL reason=dma-window-linker-mismatch\n");
        #[cfg(feature = "storage-d1")]
        fail_and_park("[D1] FAIL reason=dma-window-linker-mismatch\n");
    }

    // Probe: device must already be broker-provisioned; a silent exit keeps
    // non-G3 profiles marker-free even if the ELF were ever staged.
    if virtio_get_status(cap_cptr).is_err() {
        #[cfg(feature = "storage-d1")]
        fail_and_park("[D1] FAIL reason=device-not-provisioned\n");
        #[cfg(not(feature = "storage-d1"))]
        loop {
            yield_now();
        }
    }
    #[cfg(not(feature = "storage-d1"))]
    print("[PHASE4] ring-3 driver active\n");
    #[cfg(feature = "storage-d1")]
    print("[D1] driver alive\n");

    let driver = match VirtioBlkDriver::new(cap_cptr, window) {
        Ok(driver) => driver,
        Err(error) => {
            #[cfg(not(feature = "storage-d1"))]
            default_driver_error(error);
            #[cfg(feature = "storage-d1")]
            d1_fail(error);
        }
    };
    #[cfg(feature = "storage-d1")]
    print("[D1] queue ready\n");
    run(driver, domain_arm)
}

/// ADR-0009 §4 + the 10.6 addendum (PLAN-PHASE10 10.6): the D3b server
/// split. The driver's provider thread serves `blk` on the self endpoint
/// (SEND+RECV chunk protocol, one device request per range); the main
/// thread registers `blk`, spawns the provider, then acts as the evidence
/// client: it looks `vfs` up and reads `multisector.bin` THROUGH the
/// separate vfs_server, verifying byte equality against its own device
/// read. The two roles are separate threads and use separate receive
/// endpoints (the loader provisions both).
#[cfg(feature = "storage-d1")]
mod d3b {
    use super::*;
    use libveridian::ipc::{OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
    use libveridian::syscalls::{ipc_call, ipc_send, print, tcb_configure, tcb_create, tcb_start, yield_now};
    use libveridian::types::{
        CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        MessageRegisters, RecvOutput,
    };
    use veridian_shared::d3_contract as d3;
    use veridian_shared::slot_layout::{
        DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
        DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
    };

    /// The D3a streamed bytes — the D3b client verifies its server-read
    /// against this device-level truth.
    pub static mut CLIENT_TRUTH: [u8; 768] = [0; 768];
    /// Handed to the provider thread before it starts; the main thread
    /// never touches the driver again.
    static mut PROVIDER_DRIVER: Option<VirtioBlkDriver> = None;
    /// The provider's staging buffer (the whole range moves over the
    /// device in ONE request, then the IPC carries it in chunks).
    static mut PROVIDER_STAGE: [u8; 2048] = [0; 2048];
    /// The requester's receive endpoint (deposited by the HELLO cap
    /// transfer) — the provider SENDs chunks/DONE/ERR here.
    static mut REQUESTER_EP: u64 = 0;
    /// 27.4 (P27-R4): a request that arrives before any HELLO has no
    /// requester to answer — the provider names it on serial and owes
    /// the wire `D3_OP_ERR` to the first deposited requester.
    static mut PENDING_ERR: bool = false;

    /// 27.4 (P27-R5 consumer): the four-cap service set the spawn door
    /// minted. The legacy `spawn_virtio_driver` injection lands on the
    /// agent `CHILD_CSPACE_*` slots; a claim-spawned domain's Minimal
    /// root occupies slots 0/1 (self CNode + bootstrap Untyped), so the
    /// 27.3 loader mints the same set onto the `DOMAIN_SERVICE_*` band.
    /// The claim arm is the only arm where the domain slots exist.
    #[derive(Clone, Copy)]
    struct ServiceSlots {
        registry: u64,
        service_ep: u64,
        provider_tcb: u64,
        client_ep: u64,
    }

    const SLOTS_LEGACY: ServiceSlots = ServiceSlots {
        registry: CHILD_CSPACE_REGISTRY_SLOT,
        service_ep: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        provider_tcb: CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        client_ep: CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
    };
    const SLOTS_DOMAIN: ServiceSlots = ServiceSlots {
        registry: DOMAIN_SERVICE_REGISTRY_SLOT,
        service_ep: DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        provider_tcb: DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
        client_ep: DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT,
    };

    /// Written before the provider TCB starts (the provider thread has
    /// no argument channel — same handoff pattern as PROVIDER_DRIVER).
    static mut SLOTS: ServiceSlots = SLOTS_LEGACY;

    const OP_TIMEOUT_US: u64 = 5_000_000;
    const VFS_LOOKUP_RETRIES: u32 = 512;

    fn slots() -> ServiceSlots {
        unsafe { SLOTS }
    }

    /// 27.4 ERR taxonomy (P27-R4 / DQ-27-3): the wire keeps the
    /// single-word `D3_OP_ERR`; the provider names every rejection on
    /// serial so the evidence chain can tell the causes apart.
    fn err_marker(op: u64, reason: &str) {
        print("[D3] ERR op=");
        print_hex(op);
        print(" reason=");
        print(reason);
        print("\n");
    }

    /// Register `blk` — a copy of the service door endpoint travels
    /// with the message; the registry hands copies to lookers-up.
    fn register_blk(s: ServiceSlots) {
        let mut reg_msg = MessageRegisters::new();
        reg_msg.words[0] = OP_REGISTER;
        let req = RegisterRequest {
            name: ServiceName::from_str("blk"),
        };
        let req_words = req.name.into_words();
        reg_msg.words[1] = req_words[0];
        reg_msg.words[2] = req_words[1];
        reg_msg.words[3] = req_words[2];
        reg_msg.words[4] = req_words[3];
        reg_msg.info.length = 5;
        reg_msg.cap_transfer[0] = Some(Capability {
            cap_type: CapType::Endpoint,
            object_ref: s.service_ep,
            rights: CapRights::ALL,
            badge: 0,
        });
        reg_msg.info.extra_caps = 1;
        let mut out = RecvOutput::new();
        ipc_call(s.registry, &reg_msg, &mut out, 0);
        if out.words[0] != 0 {
            print("[D3] FAIL reason=blk-register\n");
            park();
        }
        print("[D3] blk provider registered\n");
    }

    /// Spawn the provider server thread (the spawn door pre-provisioned
    /// its TCB; it inherits the driver's VSpace and CSpace, and its
    /// stack is auto-provisioned).
    fn spawn_provider(s: ServiceSlots) {
        if tcb_create(s.provider_tcb, 0) == u64::MAX
            || tcb_configure(s.provider_tcb, provider_server as *const () as u64, 0, 0, 0)
                == u64::MAX
            || tcb_start(s.provider_tcb) != 0
        {
            print("[D3] FAIL reason=provider-thread\n");
            park();
        }
        print("[D3] provider thread started\n");
    }

    /// Hand a server a copy of our client receive endpoint — the same
    /// cap deposit backs the provider `D3_OP_HELLO` and the vfs
    /// `D3_VFS_HELLO`.
    fn hello_deposit(server_ep: u64, op: u64, client_ep: u64) {
        let mut hello = MessageRegisters::new();
        hello.words[0] = op;
        hello.info.length = 1;
        hello.cap_transfer[0] = Some(Capability {
            cap_type: CapType::Endpoint,
            object_ref: client_ep,
            rights: CapRights::ALL,
            badge: 0,
        });
        hello.info.extra_caps = 1;
        ipc_send(server_ep, &hello);
    }

    /// RECV one word on `client_ep`; `expect == D3_OP_ERR` asserts an
    /// ERR reply, anything else asserts the wire terminator arrived.
    fn expect_reply(client_ep: u64, expect_err: bool, rx: &mut [u64; 16]) -> u64 {
        let w = recv_words(client_ep, rx, OP_TIMEOUT_US);
        if expect_err {
            if w != d3::D3_OP_ERR {
                print("[D3] FAIL reason=svc-expected-err\n");
                park();
            }
        } else if w == u64::MAX {
            print("[D3] FAIL reason=svc-timeout\n");
            park();
        }
        w
    }

    /// 27.4 claim-arm session on the domain's own `blk` door — runs
    /// BEFORE registration publishes the name, so this session is the
    /// only requester (the single-requester discipline makes any
    /// registered-path traffic race it):
    ///
    /// * ERR legs (typed provider marker + wire `D3_OP_ERR`):
    ///   request-before-HELLO (its ERR is owed to the HELLO deposit),
    ///   unknown op, oversized range;
    /// * write leg (the storage-d1 profile never exercised it):
    ///   STORE_CHUNK stream + STORE_RANGE program a REAL
    ///   `VIRTIO_BLK_T_OUT` on the claim handle, then LOAD_RANGE reads
    ///   the sector back and byte-verifies — a device write through the
    ///   service boundary.
    fn direct_service_session(s: ServiceSlots, scratch_lba: u64) {
        let door = s.service_ep;
        let client = s.client_ep;
        let mut rx = [0u64; 16];

        // ERR leg 1 — request-before-HELLO: no requester EP exists yet,
        // so the provider names the cause and owes the ERR to HELLO.
        let pre_hello = [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0];
        if send_words(door, &pre_hello) != 0 {
            print("[D3] FAIL reason=svc-send\n");
            park();
        }
        hello_deposit(door, d3::D3_OP_HELLO, client);
        expect_reply(client, true, &mut rx);
        print("[D3] ERR leg no-hello: PASS\n");

        // ERR leg 2 — unknown op.
        let bogus = [0x7fu64, 0, 0, 0, 0, 0, 0, 0];
        if send_words(door, &bogus) != 0 {
            print("[D3] FAIL reason=svc-send\n");
            park();
        }
        expect_reply(client, true, &mut rx);
        print("[D3] ERR leg unknown-op: PASS\n");

        // ERR leg 3 — oversized range (count past D3_MAX_SECTORS).
        let oversized = [d3::D3_OP_LOAD_RANGE, 0, g3::D3_MAX_SECTORS + 1, 0, 0, 0, 0, 0];
        if send_words(door, &oversized) != 0 {
            print("[D3] FAIL reason=svc-send\n");
            park();
        }
        expect_reply(client, true, &mut rx);
        print("[D3] ERR leg oversized-range: PASS\n");

        // Write leg — one sector through the service boundary into the
        // designated writable entry's first LBA (scratch.bin). The D2
        // leg already overwrote this sector in-proc and nothing reads
        // it afterward, so the image stays consistent for the vfs leg.
        if scratch_lba == 0 {
            print("[D3] FAIL reason=scratch-entry-missing\n");
            park();
        }
        let mut pattern = [0u8; 512];
        pattern[..22].copy_from_slice(b"VERIDIAN-P27-SVC-WRITE");
        for (i, byte) in pattern.iter_mut().enumerate().skip(22) {
            *byte = (i & 0xff) as u8;
        }
        let mut off = 0usize;
        while off < pattern.len() {
            let mut msg = [0u64; 8];
            msg[0] = d3::D3_OP_STORE_CHUNK;
            msg[1] = off as u64;
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let base = off + i * 8;
                if base + 8 <= pattern.len() {
                    let mut wb = [0u8; 8];
                    wb.copy_from_slice(&pattern[base..base + 8]);
                    msg[2 + i] = u64::from_le_bytes(wb);
                }
            }
            if send_words(door, &msg) != 0 {
                print("[D3] FAIL reason=svc-store-chunk\n");
                park();
            }
            off += d3::D3_CHUNK_BYTES;
        }
        let store = [d3::D3_OP_STORE_RANGE, scratch_lba, 1, 0, 0, 0, 0, 0];
        if send_words(door, &store) != 0 {
            print("[D3] FAIL reason=svc-store-range\n");
            park();
        }
        if expect_reply(client, false, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=svc-store-not-done\n");
            park();
        }

        // Read-back: LOAD_RANGE the sector and byte-verify — the write
        // is real only if the device hands the same bytes back. Chunk
        // payloads land 48-aligned, so the last message can overshoot
        // the 512-byte stream tail; the buffer covers it.
        let load = [d3::D3_OP_LOAD_RANGE, scratch_lba, 1, 0, 0, 0, 0, 0];
        if send_words(door, &load) != 0 {
            print("[D3] FAIL reason=svc-load-range\n");
            park();
        }
        let mut echo = [0u8; 2048];
        let mut received = 0usize;
        loop {
            let w0 = recv_words(client, &mut rx, OP_TIMEOUT_US);
            if w0 == d3::D3_OP_DONE {
                break;
            }
            if w0 != d3::D3_OP_CHUNK || w0 == u64::MAX {
                print("[D3] FAIL reason=svc-readback-chunk\n");
                park();
            }
            let off = rx[5] as usize;
            if off + d3::D3_CHUNK_BYTES > echo.len() {
                print("[D3] FAIL reason=svc-readback-range\n");
                park();
            }
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let word = rx[6 + i];
                echo[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            received += d3::D3_CHUNK_BYTES;
        }
        if received >= 512 && echo[..512] == pattern[..512] {
            print("[D3] write leg via blk: PASS bytes=512\n");
        } else {
            print("[D3] write leg via blk: FAIL bytes-or-mismatch\n");
            park();
        }
    }

    /// The vfs evidence client: look `vfs` up, HELLO it with the client
    /// endpoint, then OPEN/READ/CLOSE `multisector.bin` and byte-verify
    /// the chunk stream against the D3a device-level truth.
    fn vfs_client_leg(s: ServiceSlots) {
        // Look `vfs` up (bounded retry — the vfs_server must mount first).
        let mut vfs_ep = u64::MAX;
        for _ in 0..VFS_LOOKUP_RETRIES {
            let mut msg = MessageRegisters::new();
            msg.words[0] = OP_LOOKUP;
            let name_words = ServiceName::from_str("vfs").into_words();
            msg.words[1] = name_words[0];
            msg.words[2] = name_words[1];
            msg.words[3] = name_words[2];
            msg.words[4] = name_words[3];
            msg.info.length = 5;
            let mut out = RecvOutput::new();
            ipc_call(s.registry, &msg, &mut out, 0);
            if out.words[0] == 0 && out.extra_caps_count > 0 {
                vfs_ep = out.cap_slots[0];
                break;
            }
            yield_now();
        }
        if vfs_ep == u64::MAX {
            print("[D3] FAIL reason=vfs-lookup\n");
            park();
        }

        // HELLO: hand the vfs server the client receive endpoint (a copy
        // of the client endpoint travels with the SEND).
        hello_deposit(vfs_ep, d3::D3_VFS_HELLO, s.client_ep);

        // OPEN multisector.bin through the server.
        let mut open_msg = MessageRegisters::new();
        open_msg.words[0] = d3::D3_VFS_OPEN;
        let name_words = ServiceName::from_str("multisector.bin").into_words();
        open_msg.words[1] = name_words[0];
        open_msg.words[2] = name_words[1];
        open_msg.words[3] = name_words[2];
        open_msg.words[4] = name_words[3];
        open_msg.info.length = 5;
        ipc_send(vfs_ep, &open_msg);
        let mut rx = [0u64; 16];
        let handle = recv_words(s.client_ep, &mut rx, OP_TIMEOUT_US);
        if handle == d3::D3_OP_ERR || handle == u64::MAX {
            print("[D3] FAIL reason=vfs-open\n");
            park();
        }

        // READ 768 bytes through the server (the chunk stream).
        let mut read_msg = MessageRegisters::new();
        read_msg.words[0] = d3::D3_VFS_READ;
        read_msg.words[1] = handle;
        read_msg.words[2] = 768;
        read_msg.info.length = 3;
        ipc_send(vfs_ep, &read_msg);
        let mut client_read = [0u8; 768];
        let mut received = 0usize;
        loop {
            let w0 = recv_words(s.client_ep, &mut rx, OP_TIMEOUT_US);
            if w0 == d3::D3_OP_DONE {
                break;
            }
            if w0 != d3::D3_OP_CHUNK || w0 == u64::MAX {
                print("[D3] FAIL reason=vfs-read-chunk\n");
                park();
            }
            let off = rx[5] as usize;
            if off + d3::D3_CHUNK_BYTES > client_read.len() {
                print("[D3] FAIL reason=vfs-read-range\n");
                park();
            }
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let word = rx[6 + i];
                client_read[off + i * 8..off + i * 8 + 8]
                    .copy_from_slice(&word.to_le_bytes());
            }
            received += d3::D3_CHUNK_BYTES;
        }

        // CLOSE (fire-and-forget; the boot parks after the verdict).
        let mut close_msg = MessageRegisters::new();
        close_msg.words[0] = d3::D3_VFS_CLOSE;
        close_msg.words[1] = handle;
        close_msg.info.length = 2;
        ipc_send(vfs_ep, &close_msg);

        let truth = unsafe { &*(&raw const CLIENT_TRUTH) };
        if received >= 768 && client_read == *truth {
            print("[D3] client read via server: PASS bytes=768\n");
        } else {
            print("[D3] client read via server: FAIL bytes-or-mismatch\n");
        }
    }

    pub fn start_provider_and_client(
        driver: core::cell::RefCell<VirtioBlkDriver>,
        domain_arm: bool,
        scratch_lba: u64,
    ) -> ! {
        unsafe {
            PROVIDER_DRIVER = Some(driver.into_inner());
            SLOTS = if domain_arm {
                SLOTS_DOMAIN
            } else {
                SLOTS_LEGACY
            };
        }
        let s = slots();
        if domain_arm {
            print("[D3] domain service role on claim handle\n");
            // Provider first: the claim-arm session on the domain's own
            // door must complete before `blk` is published — once the
            // registry hands the door out, a requester (vfs_server's
            // mount) could claim the single REQUESTER_EP mid-leg.
            spawn_provider(s);
            direct_service_session(s, scratch_lba);
            register_blk(s);
        } else {
            register_blk(s);
            spawn_provider(s);
        }
        vfs_client_leg(s);
        park();
    }

    /// The `blk` provider server thread: a pure RECV+SEND loop (no
    /// reply-chain machinery — a gone or mid-send requester can never
    /// wedge it). One device request per range (the D3a streaming), the
    /// IPC carries the range in 8-word chunks. 27.4: every rejection
    /// carries a typed serial marker and the wire `D3_OP_ERR`; a request
    /// that precedes the HELLO deposit is named `no-hello` and its ERR
    /// is owed to the first requester the deposit installs.
    #[unsafe(no_mangle)]
    pub extern "C" fn provider_server() -> ! {
        let door = slots().service_ep;
        let mut out = [0u64; 16];
        loop {
            let w0 = recv_words(door, &mut out, 0);
            let target = unsafe { REQUESTER_EP };
            if w0 == d3::D3_OP_HELLO {
                // cap_slots[0] lands at out[13].
                let ep = out[13];
                unsafe {
                    REQUESTER_EP = ep;
                    if PENDING_ERR {
                        PENDING_ERR = false;
                        send_one(ep, d3::D3_OP_ERR);
                    }
                }
                continue;
            }
            if target == 0 {
                err_marker(w0, "no-hello");
                unsafe {
                    PENDING_ERR = true;
                }
                continue;
            }
            match w0 {
                d3::D3_OP_LOAD_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    let byte_len = count as usize * 512;
                    if count == 0 || count > g3::D3_MAX_SECTORS || byte_len > 2048 {
                        err_marker(w0, "oversized-range");
                        send_one(target, d3::D3_OP_ERR);
                        continue;
                    }
                    let ok = unsafe {
                        let driver = &mut *(&raw mut PROVIDER_DRIVER);
                        driver
                            .as_mut()
                            .map(|driver| {
                                driver
                                    .read_sectors(
                                        lba,
                                        count,
                                        &mut PROVIDER_STAGE[..byte_len],
                                    )
                                    .is_ok()
                            })
                            .unwrap_or(false)
                    };
                    if ok {
                        let stage = unsafe { &*(&raw const PROVIDER_STAGE) };
                        send_chunked(target, &stage[..byte_len]);
                        send_one(target, d3::D3_OP_DONE);
                    } else {
                        err_marker(w0, "device-io");
                        send_one(target, d3::D3_OP_ERR);
                    }
                }
                d3::D3_OP_STORE_CHUNK => {
                    let off = out[5] as usize;
                    if off + d3::D3_CHUNK_BYTES > 2048 {
                        err_marker(w0, "oversized-range");
                        send_one(target, d3::D3_OP_ERR);
                        continue;
                    }
                    let stage = unsafe { &mut *(&raw mut PROVIDER_STAGE) };
                    for i in 0..d3::D3_CHUNK_DATA_WORDS {
                        let word = out[6 + i];
                        stage[off + i * 8..off + i * 8 + 8]
                            .copy_from_slice(&word.to_le_bytes());
                    }
                }
                d3::D3_OP_STORE_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    let byte_len = count as usize * 512;
                    if count == 0 || count > g3::D3_MAX_SECTORS || byte_len > 2048 {
                        err_marker(w0, "oversized-range");
                        send_one(target, d3::D3_OP_ERR);
                        continue;
                    }
                    let ok = unsafe {
                        let driver = &mut *(&raw mut PROVIDER_DRIVER);
                        driver
                            .as_mut()
                            .map(|driver| {
                                driver
                                    .write_sectors(lba, &PROVIDER_STAGE[..byte_len])
                                    .is_ok()
                            })
                            .unwrap_or(false)
                    };
                    if ok {
                        send_one(target, d3::D3_OP_DONE);
                    } else {
                        err_marker(w0, "device-io");
                        send_one(target, d3::D3_OP_ERR);
                    }
                }
                _ => {
                    err_marker(w0, "unknown-op");
                    send_one(target, d3::D3_OP_ERR);
                }
            }
        }
    }

    /// Stream `data` as chunk messages (op + byte_off + 6 data words).
    fn send_chunked(ep: u64, data: &[u8]) {
        let mut off = 0usize;
        while off < data.len() {
            let mut msg = [0u64; 8];
            msg[0] = d3::D3_OP_CHUNK;
            msg[1] = off as u64;
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let base = off + i * 8;
                if base + 8 <= data.len() {
                    let mut word_bytes = [0u8; 8];
                    word_bytes.copy_from_slice(&data[base..base + 8]);
                    msg[2 + i] = u64::from_le_bytes(word_bytes);
                }
            }
            if send_words(ep, &msg) != 0 {
                return;
            }
            off += d3::D3_CHUNK_BYTES;
        }
    }

    /// SYS_SEND of a full 8-word message (word0 in RSI, words[1..8] via
    /// the extra-words channel). Returns the syscall result (0 = delivered).
    fn send_words(ep: u64, words: &[u64; 8]) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 1u64 => ret, // SYS_SEND
                in("rdi") ep,
                in("rsi") words[0],
                in("rdx") 0u64,
                in("r10") 7u64,
                in("r8") words.as_ptr().add(1) as u64,
                in("r9") 0u64,
                in("r12") 0u64,
                in("r15") OP_TIMEOUT_US,
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    /// Single-word SEND (terminators/acks/errors).
    fn send_one(ep: u64, word: u64) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 1u64 => ret, // SYS_SEND
                in("rdi") ep,
                in("rsi") word,
                in("rdx") 0u64,
                in("r10") 0u64,
                in("r8") 0u64,
                in("r9") 0u64,
                in("r12") 0u64,
                in("r15") OP_TIMEOUT_US,
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    /// SYS_RECV with the 128-byte RecvOutput landing in `out` (16 u64
    /// words). Returns the received word0 (rax), or MAX on timeout/error.
    fn recv_words(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 2u64 => ret, // SYS_RECV
                in("rdi") ep,
                in("rsi") 0u64,
                in("rdx") 0u64,
                in("r14") out.as_mut_ptr() as u64,
                in("r15") timeout_us,
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    fn park() -> ! {
        loop {
            yield_now();
        }
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    #[cfg(feature = "storage-d1")]
    fail_and_park("[D1] FAIL reason=driver-panic\n");
    #[cfg(not(feature = "storage-d1"))]
    fail_and_park("[PHASE4] driver panic\n")
}
