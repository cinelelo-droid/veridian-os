#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{compiler_fence, Ordering};
use libveridian::syscalls::{
    print, virtio_dma_map, virtio_get_status, virtio_notify, virtio_read_isr, virtio_set_status,
    virtio_setup_queue, yield_now,
};
#[cfg(not(feature = "storage-d1"))]
use libveridian::syscalls::virtio_roundtrip_result;
use libveridian::types::CHILD_CSPACE_VIRTIO_DEVICE_SLOT;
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
    data: [u8; 512],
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
    data: [0; 512],
    status: [0xFF],
};

fn fail_and_park(msg: &str) -> ! {
    print(msg);
    loop {
        yield_now();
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
}

/// Single-threaded queue-0 driver. The raw window pointer is never promoted to
/// a Rust reference because the device concurrently reads and writes it.
struct VirtioBlkDriver {
    cap_cptr: u64,
    window: *mut u8,
    dma_iova: u64,
    avail_idx: u16,
    used_idx: u16,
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

    /// Submit one real virtio-blk READ using the reusable three-descriptor chain.
    fn read_sector(&mut self, sector: u64, output: &mut [u8; 512]) -> Result<(), DriverError> {
        unsafe {
            // Request header: type=0 READ, reserved=0, followed by the sector.
            self.write::<u32>(g3::OFF_REQ_HDR, g3::VIRTIO_BLK_T_IN);
            self.write::<u32>(g3::OFF_REQ_HDR + 4, 0);
            self.write::<u64>(g3::OFF_REQ_HDR + 8, sector);
            self.write::<u8>(g3::OFF_STATUS, 0xff);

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
                || elem.len != (g3::DATA_LEN + g3::STATUS_LEN) as u32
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
        Ok(())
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
    fn write_sector(&mut self, sector: u64, input: &[u8; 512]) -> Result<(), DriverError> {
        let data_desc = g3::OFF_DESC + core::mem::size_of::<SplitDesc>() as u64;
        unsafe {
            let mut desc = self.read::<SplitDesc>(data_desc);
            desc.flags = VRING_DESC_F_NEXT; // no F_WRITE: device reads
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
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || (elem.len != g3::STATUS_LEN as u32
                    && elem.len != (g3::DATA_LEN + g3::STATUS_LEN) as u32)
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
    }
}

#[cfg(not(feature = "storage-d1"))]
fn run(mut driver: VirtioBlkDriver) -> ! {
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
fn run(mut driver: VirtioBlkDriver) -> ! {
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

    // ADR-0008 (PLAN-PHASE9 9.4): both sector accessors share the single
    // driver instance — the reader submits type-0 (READ) requests, the
    // writer type-1 (WRITE) through the same T6-validated R|W window.
    let driver = core::cell::RefCell::new(driver);
    let transport = match BlockVfsTransport::new(
        |lba, sector| {
            driver
                .borrow_mut()
                .read_sector(lba, sector)
                .map_err(|_| VfsError::IoError)
        },
        |lba, sector| {
            driver
                .borrow_mut()
                .write_sector(lba, sector)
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

    loop {
        yield_now();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(_arg0: u64, _arg1: u64) -> ! {
    let cap_cptr = CHILD_CSPACE_VIRTIO_DEVICE_SLOT;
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
    run(driver)
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    #[cfg(feature = "storage-d1")]
    fail_and_park("[D1] FAIL reason=driver-panic\n");
    #[cfg(not(feature = "storage-d1"))]
    fail_and_park("[PHASE4] driver panic\n")
}
