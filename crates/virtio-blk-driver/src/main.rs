#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{compiler_fence, Ordering};
use libveridian::ddenv::{
    DDENV_CLASS_GENERIC, DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_SLOT_NONE, DDENV_VERSION, Ddenv,
};
use libveridian::syscalls::{
    dma_domain_create, interrupt_bind, irq_ack, print, thread_arg0, virtio_device_info,
    virtio_dma_map, virtio_get_status, virtio_notify, virtio_read_isr, virtio_set_status,
    virtio_setup_queue, wait, yield_now,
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
    /// 27.5 IRQ leg: the bound notification never delivered the badge
    /// within the bounded wait, or the arming IRQ_ACK failed.
    IrqWait,
    /// ADR-0014: `SYS_VIRTIO_DEVICE_INFO` refused (bad cap, unknown
    /// selector, unaligned/out-of-window devcfg offset).
    DeviceInfo,
    /// ADR-0014: a request beyond the device-reported capacity
    /// (`sector + count > capacity` blocks) — fail-closed, never
    /// relayed to the device's IOERR verdict.
    OutOfRange,
    /// ADR-0014: write-path op on a device that negotiated
    /// `VIRTIO_BLK_F_RO` — the read-only contract is enforced in the
    /// driver before any descriptor is built.
    ReadOnly,
    /// ADR-0014: FLUSH requested without a negotiated
    /// `VIRTIO_BLK_F_FLUSH` — the spec forbids the request, so it is
    /// refused locally (never sent).
    FlushUnsupported,
}

/// The ADR-0014 error-code map for serial diagnostics (the provider
/// loop prints `drv-err=<code>` on a device leg failure).
impl DriverError {
    fn code(self) -> u64 {
        match self {
            DriverError::DmaMap => 1,
            DriverError::UnexpectedIova => 2,
            DriverError::SetStatus => 3,
            DriverError::StatusRejected => 4,
            DriverError::SetupQueue => 5,
            DriverError::Notify => 6,
            DriverError::PollTimeout => 7,
            DriverError::BadUsedGeometry => 8,
            DriverError::BlockStatus => 9,
            DriverError::InvalidRange => 10,
            DriverError::IrqWait => 11,
            DriverError::DeviceInfo => 12,
            DriverError::OutOfRange => 13,
            DriverError::ReadOnly => 14,
            DriverError::FlushUnsupported => 15,
        }
    }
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
    /// Set only inside the 27.5 IRQ evidence leg — (Interrupt cap,
    /// bound notification). When `Some`, request completion waits on
    /// the bound notification instead of polling the used ring.
    irq: Option<(u64, u64)>,
    /// ADR-0014: the feature word the kernel mirrored at negotiation
    /// (`SYS_VIRTIO_DEVICE_INFO` selector 0). Gates FLUSH and the
    /// read-only write refusal.
    negotiated: u64,
    /// ADR-0014: device capacity in 512-byte blocks (devcfg word 0).
    /// Every request is bounded by it before submission.
    capacity: u64,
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
            irq: None,
            negotiated: 0,
            capacity: 0,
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

        // ADR-0014: learn what actually negotiated and the device
        // capacity — the driver's FLUSH gate, read-only enforcement,
        // and sector bound all ride these two reads (row 95). A typed
        // refusal here is terminal: without knowing the feature word
        // the driver cannot honour either contract.
        let mut driver = driver;
        driver.negotiated = virtio_device_info(
            cap_cptr,
            veridian_shared::d2_contract::VIRTIO_INFO_NEGOTIATED_FEATURES,
            0,
        )
        .map_err(|_| DriverError::DeviceInfo)?;
        driver.capacity = virtio_device_info(
            cap_cptr,
            veridian_shared::d2_contract::VIRTIO_INFO_DEVCFG_U64,
            0,
        )
        .map_err(|_| DriverError::DeviceInfo)?;
        if driver.capacity == 0 {
            return Err(DriverError::DeviceInfo);
        }
        print("[D2] features=");
        print_hex(driver.negotiated);
        print(" capacity=");
        print_u64(driver.capacity);
        print("\n");
        if driver.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_FLUSH != 0 {
            print("[D2] flush negotiated\n");
        } else {
            print("[D2] flush unsupported\n");
        }
        if driver.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_RO != 0 {
            print("[D2] device read-only\n");
        }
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
    ///
    /// A-VIRT-1-8 (carry): the device `capacity` field is never read —
    /// sector bounds ride on `check_range` plus the device's IOERR
    /// verdict. A `SYS_VIRTIO_DEVCFG` read leg is a §8 wire change,
    /// carried to the next ABI amendment cycle (no new door lands here).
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
        // ADR-0014: the capacity bound precedes every submission — the
        // device's IOERR verdict is a backstop, not the check.
        if sector.checked_add(count).is_none_or(|end| end > self.capacity) {
            return Err(DriverError::OutOfRange);
        }
        // 31.7 (A-31-BLK v1.1): drain any entries the device already
        // published — including a late completion of a predecessor
        // that timed out — BEFORE this request can complete, so
        // `expected_used` names THIS request's entry, never a stale
        // one (reconciling after notify would race a fast device).
        self.reconcile_used();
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

        // 27.5 IRQ leg: when `irq` is armed, IRQ_ACK unmasks the line
        // BEFORE the doorbell so a fast completion can't race the wait.
        if let Some((irq_cap, _)) = self.irq {
            if irq_ack(irq_cap).is_err() {
                return Err(self.request_failed(data_desc, DriverError::IrqWait));
            }
        }
        if virtio_notify(self.cap_cptr, 0).is_err() {
            return Err(self.request_failed(data_desc, DriverError::Notify));
        }

        let expected_used = self.used_idx.wrapping_add(1);
        if let Some((irq_cap, notif)) = self.irq {
            // Interrupt-driven completion: bounded poll of the latching
            // notification (SYS_WAIT drains pending bits, returns MAX
            // when none are posted).
            let mut seen = false;
            for _ in 0..10_000_000 {
                if wait(notif) & VBLK_IRQ_BADGE != 0 {
                    seen = true;
                    break;
                }
                yield_now();
            }
            let _ = irq_ack(irq_cap);
            if !seen {
                return Err(self.request_failed(data_desc, DriverError::IrqWait));
            }
        } else {
            // Bounded completion polling: ISR reads plus volatile memory observation.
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
                return Err(self.request_failed(data_desc, DriverError::PollTimeout));
            }
        }
        compiler_fence(Ordering::Acquire);

        unsafe {
            let used_slot = u64::from(self.used_idx % g3::G3_QUEUE_SIZE);
            let elem = self.read::<UsedElem>(g3::OFF_USED + 4 + used_slot * 8);
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || elem.len != (count * g3::DATA_LEN + g3::STATUS_LEN) as u32
            {
                return Err(self.request_failed(data_desc, DriverError::BadUsedGeometry));
            }
            if self.read::<u8>(g3::OFF_STATUS) != g3::VIRTIO_BLK_S_OK {
                return Err(self.request_failed(data_desc, DriverError::BlockStatus));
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
        // ADR-0014: a read-only device refuses before any descriptor is
        // built — the negotiated RO bit is the contract, the device's
        // IOERR verdict would only be the backstop.
        if self.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_RO != 0 {
            return Err(DriverError::ReadOnly);
        }
        // ADR-0014: the capacity bound precedes every submission.
        if sector.checked_add(input.len() as u64 / g3::DATA_LEN).is_none_or(|end| end > self.capacity)
        {
            return Err(DriverError::OutOfRange);
        }
        // 31.7 (A-31-BLK v1.1): same drain-before-submit as
        // read_sectors — a predecessor's late completion must be
        // consumed before this request's baseline is fixed.
        self.reconcile_used();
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

        if virtio_notify(self.cap_cptr, 0).is_err() {
            return Err(self.request_failed(data_desc, DriverError::Notify));
        }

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
            return Err(self.request_failed(data_desc, DriverError::PollTimeout));
        }
        compiler_fence(Ordering::Acquire);

        unsafe {
            let used_slot = u64::from(self.used_idx % g3::G3_QUEUE_SIZE);
            let elem = self.read::<UsedElem>(g3::OFF_USED + 4 + used_slot * 8);
            let payload = input.len() as u32;
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || (elem.len != g3::STATUS_LEN as u32
                    && elem.len != (payload + g3::STATUS_LEN as u32))
            {
                return Err(self.request_failed(data_desc, DriverError::BadUsedGeometry));
            }
            if self.read::<u8>(g3::OFF_STATUS) != g3::VIRTIO_BLK_S_OK {
                return Err(self.request_failed(data_desc, DriverError::BlockStatus));
            }
        }
        self.used_idx = expected_used;
        // The completion is observed — the device is done with the chain;
        // restore the data descriptor to the READ (device-writable) shape,
        // the chain's resting state.
        unsafe { self.restore_data_desc_write(data_desc) };
        Ok(())
    }

    /// ADR-0014: submit one virtio-blk FLUSH (spec §5.2.5 type 4). The
    /// request is header-only — the chain is temporarily re-linked
    /// `header → status` (no data descriptor), the sector field is 0,
    /// and the only device-written byte is the status, so the used
    /// element's length must be exactly `STATUS_LEN`. Requires a
    /// negotiated `VIRTIO_BLK_F_FLUSH`; the refusal is local and typed
    /// (the spec forbids sending the request unnegotiated). When the
    /// device acknowledges, every previously completed write is durable
    /// per the device's flush contract — the D2 journal's commit point.
    fn flush(&mut self) -> Result<(), DriverError> {
        if self.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_FLUSH == 0 {
            return Err(DriverError::FlushUnsupported);
        }
        self.reconcile_used();
        let head_desc = g3::OFF_DESC;
        unsafe {
            // Header: type=4 FLUSH, reserved=0, sector=0 (spec: "the
            // sector field MUST be zero for FLUSH").
            self.write::<u32>(g3::OFF_REQ_HDR, veridian_shared::d2_contract::VIRTIO_BLK_T_FLUSH);
            self.write::<u32>(g3::OFF_REQ_HDR + 4, 0);
            self.write::<u64>(g3::OFF_REQ_HDR + 8, 0);
            self.write::<u8>(g3::OFF_STATUS, 0xff);
            // Re-link the chain header → status for this request.
            let mut head = self.read::<SplitDesc>(head_desc);
            head.next = g3::DESC_STATUS_IDX;
            self.write(head_desc, head);
            // The status descriptor keeps its device-writable shape.

            let avail_slot = u64::from(self.avail_idx % g3::G3_QUEUE_SIZE);
            self.write::<u16>(g3::OFF_AVAIL + 4 + avail_slot * 2, g3::CHAIN_HEAD);
            compiler_fence(Ordering::Release);
            self.avail_idx = self.avail_idx.wrapping_add(1);
            self.write::<u16>(g3::OFF_AVAIL + 2, self.avail_idx);
        }
        if virtio_notify(self.cap_cptr, 0).is_err() {
            return Err(self.request_flush_failed(DriverError::Notify));
        }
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
            return Err(self.request_flush_failed(DriverError::PollTimeout));
        }
        compiler_fence(Ordering::Acquire);
        unsafe {
            let used_slot = u64::from(self.used_idx % g3::G3_QUEUE_SIZE);
            let elem = self.read::<UsedElem>(g3::OFF_USED + 4 + used_slot * 8);
            // Header-only chain: the status byte is the whole
            // device-written extent — exactly STATUS_LEN, never the
            // data-inclusive shapes of the READ/WRITE legs.
            if elem.id != u32::from(g3::CHAIN_HEAD)
                || elem.len != g3::STATUS_LEN as u32
            {
                return Err(self.request_flush_failed(DriverError::BadUsedGeometry));
            }
            if self.read::<u8>(g3::OFF_STATUS) != g3::VIRTIO_BLK_S_OK {
                return Err(self.request_flush_failed(DriverError::BlockStatus));
            }
        }
        self.used_idx = expected_used;
        unsafe { self.restore_chain_after_flush() };
        Ok(())
    }

    /// The flush leg's failure exit: reconcile the cursor and restore the
    /// resting three-descriptor chain (header → data → status).
    fn request_flush_failed(&mut self, error: DriverError) -> DriverError {
        self.reconcile_used();
        unsafe { self.restore_chain_after_flush() };
        error
    }

    /// Restore the header descriptor's link to the data descriptor — the
    /// chain's resting shape after a header-only FLUSH request.
    unsafe fn restore_chain_after_flush(&self) {
        unsafe {
            let head_desc = g3::OFF_DESC;
            let mut head = self.read::<SplitDesc>(head_desc);
            head.next = g3::DESC_DATA_IDX;
            head.len = 16;
            self.write(head_desc, head);
        }
    }

    /// 31.7 (A-31-BLK v1.1): reconcile the consumed-cursor with the
    /// device's published used index — every entry the device posted is
    /// consumed, including the late completion of a request that already
    /// timed out. A published-but-unconsumed entry is the F-30-05-1 wedge:
    /// it leaves `used_idx` permanently behind the device, and the next
    /// request's poll then answers on the stale slot (bad geometry / stale
    /// status — the sticky `device-io` companion mode).
    fn reconcile_used(&mut self) {
        self.used_idx = self.observed_used_idx();
    }

    /// Every request-failure exit runs the same restore (A-31-BLK v1.1:
    /// "the virtqueue consistent on every outcome") — the consumed-cursor
    /// reconciles against whatever the device published and the shared
    /// descriptor chain returns to its resting shape.
    fn request_failed(&mut self, data_desc: u64, error: DriverError) -> DriverError {
        self.reconcile_used();
        unsafe { self.restore_data_desc_write(data_desc) };
        error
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
        DriverError::IrqWait => {
            fail_and_park("[PHASE4] irq-driven wait FAILED\n")
        }
        DriverError::DeviceInfo => {
            fail_and_park("[D2] FAIL reason=device-info\n")
        }
        DriverError::OutOfRange => {
            fail_and_park("[D2] FAIL reason=out-of-range\n")
        }
        DriverError::ReadOnly => {
            fail_and_park("[D2] FAIL reason=read-only\n")
        }
        DriverError::FlushUnsupported => {
            fail_and_park("[D2] FAIL reason=flush-unsupported\n")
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
        DriverError::IrqWait => fail_and_park("[D1] FAIL reason=irq-wait\n"),
        DriverError::DeviceInfo => fail_and_park("[D2] FAIL reason=device-info\n"),
        DriverError::OutOfRange => fail_and_park("[D2] FAIL reason=out-of-range\n"),
        DriverError::ReadOnly => fail_and_park("[D2] FAIL reason=read-only\n"),
        DriverError::FlushUnsupported => fail_and_park("[D2] FAIL reason=flush-unsupported\n"),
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
    "call {entry}",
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
    /// Child-root slot of the claim-window `Interrupt` cap —
    /// `DDENV_SLOT_NONE` when the record authored no `LegacyIsaLine`
    /// (27.6 gates: pin!=0, routed line, no ISA-singleton collision).
    irq_slot: u64,
    /// Claim generation the installed caps were minted under.
    generation: u32,
}

/// 27.5 IRQ leg badge — the bound notification's arrival bits.
const VBLK_IRQ_BADGE: u64 = 0x2476;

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
        irq_slot: if dev.irq_count > 0 {
            u64::from(dev.irq[0].cap_slot)
        } else {
            u64::from(DDENV_SLOT_NONE)
        },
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
    // The created DmaDomain lands at DOMAIN_DMA_EVIDENCE_SLOT — the
    // first child slot above the sync pair (71/72) and below the
    // service band. Deriving off the handle collided with
    // child_i2d_slot on the authored claim shape (handle@66 → 67).
    let dest_slot = veridian_shared::slot_layout::DOMAIN_DMA_EVIDENCE_SLOT;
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

/// 27.5 conditional IRQ leg: `irq_slot` is the claim-window Interrupt
/// cap's child slot when the DMAR authoring accepted the probed line
/// (27.6 fail-closed gates). On an authored line the leg binds the cap
/// to the minted IRQ notification, arms it with IRQ_ACK, and completes
/// one 1-sector READ waiting on the notification — `VBLK_IRQ_DRIVEN`.
/// Un-authored records (pin=0, unrouted, ISA-collision) mint no cap —
/// the leg reports `VBLK_IRQ_ABSENT` instead of fabricating the leg.
#[cfg(feature = "storage-d1")]
fn irq_evidence_leg(driver: &mut VirtioBlkDriver, irq_slot: u64) {
    if irq_slot == u64::from(DDENV_SLOT_NONE) {
        print("[VBLK] VBLK_IRQ_ABSENT reason=no-authored-line\n");
        return;
    }
    let notif = veridian_shared::slot_layout::DOMAIN_SERVICE_IRQ_NOTIF_SLOT;
    if interrupt_bind(irq_slot, notif, VBLK_IRQ_BADGE).is_err() {
        print("[VBLK] VBLK_IRQ_ABSENT reason=bind-failed\n");
        return;
    }
    driver.irq = Some((irq_slot, notif));
    let mut buf = [0u8; 512];
    let ok = driver.read_sectors(0, 1, &mut buf).is_ok();
    driver.irq = None;
    if ok {
        print("[VBLK] VBLK_IRQ_DRIVEN\n");
    } else {
        fail_and_park("[VBLK] FAIL reason=irq-driven-read\n");
    }
}

#[cfg(not(feature = "storage-d1"))]
fn irq_evidence_leg(_driver: &mut VirtioBlkDriver, _irq_slot: u64) {}

extern "C" fn rust_entry() -> ! {
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    print("[VBLK] boot arg0=");
    print_hex(arg0);
    print(" rdi=");
    print_hex(entry_rdi);
    print("\n");

    let (cap_cptr, irq_slot, domain_arm) = if entry_rdi == 0 {
        // Every non-domain spawn keeps R9 = 0 (24.8c) — the legacy
        // broker path provisioned this ELF.
        print("[VBLK] VBLK_LEGACY_MODE reason=no-rdi\n");
        (CHILD_CSPACE_VIRTIO_DEVICE_SLOT, u64::from(DDENV_SLOT_NONE), false)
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
                (dev.handle_slot, dev.irq_slot, true)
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

    let mut driver = match VirtioBlkDriver::new(cap_cptr, window) {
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
    // 27.5 conditional IRQ leg (27.6 merged): when the claim window
    // carried a minted Interrupt cap, bind it to the domain's IRQ
    // notification and complete one request interrupt-driven
    // (Notification wait + IRQ_ACK). Absent cap → honest ABSENT marker.
    if domain_arm {
        irq_evidence_leg(&mut driver, irq_slot);
    }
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
    use libveridian::syscalls::{
        decode_cap_transfer_window, print, signal, tcb_configure, tcb_create, tcb_start,
        thread_id, wait, yield_now,
    };
    use libveridian::types::{
        CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        MessageRegisters, RecvOutput,
    };
    use veridian_shared::d3_contract as d3;
    use veridian_shared::slot_layout::{
        DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
        DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_REQ_NOTIF_SLOT,
        DOMAIN_SERVICE_RSP_NOTIF_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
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
    /// Phase-B reply-bound stream cursor: SYS_REPLY_RECV carries word0
    /// only, so a staged LOAD_RANGE reply arms a per-word NEXT pull.
    static mut STREAM_LEN: usize = 0;
    static mut STREAM_OFF: usize = 0;
    /// ADR-0014: the armed pull serves tagged 7-byte groups (set by
    /// D3_OP_LOAD_TAGGED; a plain NEXT on a tagged stream lapses it —
    /// see the serve loop).
    static mut STREAM_TAGGED: bool = false;
    /// F-D3-A-1 (a-d3-corr): the recorded ride-along tid — the domain's
    /// own probing thread. `door_probe` publishes itself here before
    /// its first op (kernel-delivered `out[0]` can't be forged, and
    /// only the domain's own thread writes this in-vspace slot), so
    /// the door's stream gate can name exactly `{session_tid,
    /// BLK_PROBE_TID}` as the legal sender set. `u64::MAX` = unset —
    /// never a real `sender_tid`, so an unprobed epoch carries no
    /// second rider.
    static mut BLK_PROBE_TID: u64 = u64::MAX;
    fn blk_probe_tid() -> u64 {
        unsafe { BLK_PROBE_TID }
    }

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

    /// 27.5 (DQ-27-6): the revoke-under-service channel — the vblk
    /// spec's `DomainSyncNotifs` mints this pair into the domain CNode
    /// (I2D@71 / D2I@72, mirrored by the init-side choreo thread —
    /// moved above the grown claim window when P33's per-page IoMem
    /// mint stretched blk's claim span to 64..70).
    const SVC_I2D_SLOT: u64 = 71;
    /// IPC-FASE4: contract map only — the unbadged pair mint still
    /// lands at 72; the domain signals via the badged copies.
    #[allow(dead_code)]
    const SVC_D2I_SLOT: u64 = 72;
    /// IPC-FASE4 (badge-authenticated signals): the loader mints a
    /// badged copy of the D2I doorbell at `SVC_D2I_SIG_BASE + i`
    /// carrying `badge = 1 << i` (the doorbells hold no GRANT —
    /// door-8-r1 — so each stage word rides its own cap). 73 is
    /// DOMAIN_DMA_EVIDENCE_SLOT; the window runs 74..77.
    const SVC_D2I_SIG_BASE: u64 = 74;
    const SVC_D2I_BLK_LIVE_SLOT: u64 = SVC_D2I_SIG_BASE;
    const SVC_D2I_LEGS_DONE_SLOT: u64 = SVC_D2I_SIG_BASE + 1;
    const SVC_D2I_DEATH_OK_SLOT: u64 = SVC_D2I_SIG_BASE + 2;
    const SVC_D2I_CONTINUITY_OK_SLOT: u64 = SVC_D2I_SIG_BASE + 3;
    /// 27.5: the domain's own-door session rides an in-vspace mailbox
    /// bridged by two minted notifications (DOMAIN_SERVICE_REQ/RSP
    /// slots 100/101). Endpoint queues on this workload decay — the
    /// r27-5/dbg logs show `reused before delivery` pops, orphaned
    /// entries, and waiters the expired-drain never wakes — while
    /// notification bits latch (a signal posted ahead of the wait is
    /// consumed on entry, never lost) and BlockedOnNotification is
    /// outside every IPC-drain class. The registered door endpoint
    /// still serves real clients (vfs mount/reads, post-handoff door
    /// probes) on the provider's phase-B loop.
    const SVC_REQ_N: u64 = DOMAIN_SERVICE_REQ_NOTIF_SLOT;
    const SVC_RSP_N: u64 = DOMAIN_SERVICE_RSP_NOTIF_SLOT;
    static mut SVC_REQ_MBX: [u64; 8] = [0; 8];
    static mut SVC_RSP_MBX: [u64; 8] = [0; 8];
    /// Internal mailbox-only op: the driver's last phase-A message —
    /// the provider answers DONE and moves to the registered door
    /// loop. Never on the wire to real clients.
    const D3_SVC_HANDOFF: u64 = 0x7e;

    /// One mailbox round-trip: post the request, ring the request
    /// doorbell, block on the reply doorbell, return reply word0. No
    /// resend machinery — latched bits make the transport lossless.
    fn mbx_call(req: &[u64; 8]) -> u64 {
        unsafe {
            SVC_REQ_MBX = *req;
        }
        let _ = signal(SVC_REQ_N);
        let _ = wait(SVC_RSP_N);
        unsafe { SVC_RSP_MBX[0] }
    }
    // IPC-FASE4: word mirrors — delivered via the badged copies.
    #[allow(dead_code)]
    const SVC_D2I_BLK_LIVE: u64 = 1 << 0;
    #[allow(dead_code)]
    const SVC_D2I_LEGS_DONE: u64 = 1 << 1;
    #[allow(dead_code)]
    const SVC_D2I_DEATH_OK: u64 = 1 << 2;
    #[allow(dead_code)]
    const SVC_D2I_CONTINUITY_OK: u64 = 1 << 3;
    const SVC_I2D_REVOKED: u64 = 1 << 0;
    const SVC_I2D_RECLAIMED: u64 = 1 << 1;
    const SVC_I2D_VFS_UP: u64 = 1 << 2;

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
        // Deadline-armed + bounded retry: a dropped reply must not
        // wedge the registration, and a re-issued REGISTER is at worst
        // a duplicate name (LOOKUP takes the first hit).
        let mut registered = false;
        for _ in 0..8 {
            let mut out = RecvOutput::new();
            if call_deadline(s.registry, &reg_msg, &mut out) == 0 {
                registered = true;
                break;
            }
            yield_now();
        }
        if !registered {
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
    /// `D3_VFS_HELLO`. Returns the syscall result so a rejected cap
    /// transfer (e.g. a source cap minted without GRANT) can never
    /// wedge the session on a reply that will never come.
    fn hello_deposit(server_ep: u64, op: u64, client_ep: u64) -> u64 {
        let cptrs = [client_ep, 0, 0];
        // Any nonzero return committed nothing — retry (see send_words);
        // a live send that blocks returns 0 only on delivery.
        for _ in 0..64 {
            let ret: u64;
            unsafe {
                core::arch::asm!(
                    "syscall",
                    inlateout("rax") 1u64 => ret, // SYS_SEND
                    in("rdi") server_ep,
                    in("rsi") op,
                    in("rdx") 0u64,
                    inout("r10") 0u64 => _,
                    inout("r8") 0u64 => _,
                    inout("r9") 1u64 => _,
                    inout("r12") cptrs.as_ptr() as u64 => _,
                    inout("r15") libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US) => _,
                    out("r13") _,    // kernel zeroes r13 on IPC delivery
                    out("rcx") _,
                    out("r11") _,
                    options(nostack)
                );
            }
            if ret == 0 {
                return ret;
            }
            yield_now();
        }
        1
    }

    /// One deadline-bounded, filtered recv on `ep`: `Some(word0)` only
    /// for a populated RecvOutput — a lapsed deadline, a dequeue reject,
    /// or a bare wake (no message copied out) all return `None` so the
    /// caller can resend instead of parking on a reply that never comes.
    fn recv_reply(ep: u64, rx: &mut [u64; 16]) -> Option<u64> {
        rx[2] = 0;
        let w0 = recv_deadline(ep, rx, IPC_REPLY_TIMEOUT_US);
        if w0 == u64::MAX
            || w0 == veridian_shared::syscall_abi::SYS_ERR_IPC_TIMEOUT
            || rx[2] == 0
        {
            return None;
        }
        Some(w0)
    }

    /// Send `req` to `door`, then wait on `client` for a reply word
    /// `accepts`ed by the leg; a lapsed deadline re-sends the request —
    /// every request here is idempotent (a chunk rewrites the same
    /// stage window, a rejected op re-types its ERR). A reply the leg
    /// `skips` (e.g. a stale ACK left by a resend) is consumed and
    /// ignored; any other wrong-class wire reply is a typed FAIL.
    fn exchange(
        door: u64,
        client: u64,
        req: &[u64; 8],
        rx: &mut [u64; 16],
        accepts: fn(u64) -> bool,
        skips: fn(u64) -> bool,
    ) -> u64 {
        let mut resends = 0u64;
        if send_words(door, req) != 0 {
            print("[D3] FAIL reason=svc-send\n");
            park();
        }
        loop {
            match recv_reply(client, rx) {
                Some(w) if accepts(w) => return w,
                Some(w) if skips(w) => continue,
                Some(w) => {
                    print("[D3] FAIL reason=svc-reply-class w=");
                    print_u64(w);
                    print("\n");
                    park();
                }
                None => {
                    resends += 1;
                    print("[D3] reply deadline lapsed; resend ");
                    print_u64(resends);
                    print("\n");
                    if send_words(door, req) != 0 {
                        print("[D3] FAIL reason=svc-send\n");
                        park();
                    }
                }
            }
        }
    }

    /// 27.4 claim-arm session on the domain's own `blk` service — runs
    /// BEFORE registration publishes the name, on the mailbox transport
    /// (the registered door endpoint serves real clients only after the
    /// HANDOFF). Legs:
    ///
    /// * ERR legs (typed provider marker + wire `D3_OP_ERR`):
    ///   request-before-HELLO, unknown op, oversized range;
    /// * write leg (the storage-d1 profile never exercised it):
    ///   STORE_CHUNK stream + STORE_RANGE program a REAL
    ///   `VIRTIO_BLK_T_OUT` on the claim handle, then LOAD_RANGE reads
    ///   the sector back and byte-verifies — a device write through the
    ///   service boundary.
    fn direct_service_session(s: ServiceSlots, scratch_lba: u64) {
        // ERR leg 1 — request-before-HELLO: the provider has no open
        // session yet, so it names the cause (`reason=no-hello`) and
        // the wire carries ERR.
        let pre_hello = [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0];
        if mbx_call(&pre_hello) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=svc-no-hello-reply\n");
            park();
        }
        // HELLO opens the session (the cap-deposit HELLO still backs
        // the door path for real clients — phase B installs it).
        if mbx_call(&[d3::D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]) != d3::D3_OP_ACK {
            print("[D3] FAIL reason=svc-hello\n");
            park();
        }
        print("[D3] ERR leg no-hello: PASS\n");

        // ERR leg 2 — unknown op.
        let bogus = [0x7fu64, 0, 0, 0, 0, 0, 0, 0];
        if mbx_call(&bogus) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=svc-unknown-op-reply\n");
            park();
        }
        print("[D3] ERR leg unknown-op: PASS\n");

        // ERR leg 3 — oversized range (count past D3_MAX_SECTORS).
        let oversized = [d3::D3_OP_LOAD_RANGE, 0, g3::D3_MAX_SECTORS + 1, 0, 0, 0, 0, 0];
        if mbx_call(&oversized) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=svc-oversized-reply\n");
            park();
        }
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
            if mbx_call(&msg) != d3::D3_OP_ACK {
                print("[D3] FAIL reason=svc-store-ack\n");
                park();
            }
            off += d3::D3_CHUNK_BYTES;
        }
        let store = [d3::D3_OP_STORE_RANGE, scratch_lba, 1, 0, 0, 0, 0, 0];
        if mbx_call(&store) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=svc-store-not-done\n");
            park();
        }

        // Read-back: LOAD_RANGE the sector and byte-verify — the write
        // is real only if the device hands the same bytes back. The
        // provider streams the chunks through the reply mailbox; each
        // consumed chunk rings the request doorbell back so the
        // mailbox is never overwritten unread.
        let load = [d3::D3_OP_LOAD_RANGE, scratch_lba, 1, 0, 0, 0, 0, 0];
        let mut echo = [0u8; 2048];
        let mut received = 0usize;
        unsafe {
            SVC_REQ_MBX = load;
        }
        let _ = signal(SVC_REQ_N);
        loop {
            let _ = wait(SVC_RSP_N);
            let rsp = unsafe { SVC_RSP_MBX };
            if rsp[0] == d3::D3_OP_DONE {
                break;
            }
            if rsp[0] != d3::D3_OP_CHUNK {
                print("[D3] FAIL reason=svc-readback-chunk\n");
                park();
            }
            let off = rsp[1] as usize;
            // F-39-2-B: checked arithmetic — `off + D3_CHUNK_BYTES`
            // wraps at `off >= 2^64-48` and the wrapped bound admits
            // `echo[off..]` straight into a slice panic.
            if off
                .checked_add(d3::D3_CHUNK_BYTES)
                .is_none_or(|end| end > echo.len())
            {
                print("[D3] FAIL reason=svc-readback-range\n");
                park();
            }
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let word = rsp[2 + i];
                echo[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            received += d3::D3_CHUNK_BYTES;
            let _ = signal(SVC_REQ_N); // consumed — next chunk
        }
        if received >= 512 && echo[..512] == pattern[..512] {
            print("[D3] write leg via blk: PASS bytes=512\n");
        } else {
            print("[D3] write leg via blk: FAIL bytes-or-mismatch\n");
            park();
        }

        // Hand the provider to the registered door — the domain's own
        // session is done; phase-B traffic (vfs, door probes) rides the
        // real endpoint from here.
        if mbx_call(&[D3_SVC_HANDOFF, 0, 0, 0, 0, 0, 0, 0]) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=svc-handoff\n");
            park();
        }
        let _ = s;
    }

    /// 27.5: one request round-trip on the domain's own `blk` door.
    /// Sends one LOAD_RANGE and drains to the terminal word:
    /// `D3_OP_DONE` behind a chunk stream on a live claim, `D3_OP_ERR`
    /// once the claim is torn down. Returns u64::MAX on timeout.
    /// Door probe on the reply-bound channel: LOAD_RANGE only — a live
    /// device answers CHUNK and the NEXT pull ends at DONE; on dead
    /// caps the op fails typed (`reason=device-io`, wire ERR).
    /// 28.7/DQ-28-9: no HELLO — the single-requester binding would mark
    /// a foreign-sender HELLO `busy`. The probes are the provider
    /// domain's own threads sharing its door, not requesters; they ride
    /// the requester's open session (the choreo mounts vfs before any
    /// probe runs) and never touch the requester binding.
    /// a-d3-corr / F-D3-A-1: the ride-along is now the door's RECORDED
    /// second rider — this thread publishes its kernel-delivered tid
    /// into `BLK_PROBE_TID` before probing, and the stream gate admits
    /// exactly `{session_tid, BLK_PROBE_TID}`.
    fn door_probe(s: ServiceSlots) -> u64 {
        unsafe {
            BLK_PROBE_TID = thread_id();
        }
        let req = [d3::D3_OP_LOAD_RANGE, 0, 1, 0, 0, 0, 0, 0];
        for _ in 0..16 {
            let first = call_words(s.service_ep, &req);
            // ERR covers both a dead handle (device-io) and a delivery
            // whose extra words never landed — retryable in both cases;
            // the window's serial markers name which actually fired.
            if first != d3::D3_OP_CHUNK {
                if first == d3::D3_OP_ERR {
                    continue;
                }
                return first;
            }
            // 64 data words per sector + the DONE terminator.
            for _ in 0..72 {
                let res = call_words(
                    s.service_ep,
                    &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                );
                if res == d3::D3_OP_DONE {
                    return res;
                }
            }
            return d3::D3_OP_ERR;
        }
        d3::D3_OP_ERR
    }

    /// 27.5 (DQ-27-6) revoke-under-service leg — domain arm only. Runs
    /// with the service LIVE (`blk` registered, provider serving, vfs
    /// mounted + one full client leg done). Handshake with init's
    /// `svc_revoke_choreo_thread`:
    ///   LEGS_DONE → init revokes the claim anchor (delivered caps +
    ///     the evidence DmaDomain die) → REVOKED →
    ///   dead-window probes (handle dead + door request types
    ///     `reason=device-io`) → DEATH_OK → init re-claims at a fresh
    ///     generation → RECLAIMED|gen<<8 →
    ///   gen-2 probes (handle live + door DONE) + a second end-to-end
    ///     vfs client leg → CONTINUITY_OK.
    /// Never returns.
    fn svc_revoke_leg(s: ServiceSlots, handle_slot: u64) -> ! {
        let _ = signal(SVC_D2I_LEGS_DONE_SLOT);
        print("[D3] svc legs done\n");

        let mut seen: u64 = 0;
        while seen & SVC_I2D_REVOKED == 0 {
            let got = wait(SVC_I2D_SLOT);
            if got == u64::MAX {
                print("[D3] FAIL reason=svc-i2d-wait\n");
                park();
            }
            seen |= got;
        }
        print("[D3] svc revoke window open\n");

        // Dead-window observation 1: the claim-minted handle is dead
        // under us (the anchor cascade killed it).
        match virtio_get_status(handle_slot) {
            Err(()) => {
                print("[D3] svc probe: claim handle dead\n");
            }
            Ok(_) => {
                print("[D3] FAIL reason=svc-handle-survived\n");
                park();
            }
        };
        // Dead-window observation 2: the provider observes dead caps —
        // a live request fails its device op and the wire carries the
        // typed ERR (provider prints `reason=device-io`).
        if door_probe(s) == d3::D3_OP_ERR {
            print("[D3] svc probe: dead-window door ERR: PASS\n");
        } else {
            print("[D3] FAIL reason=svc-dead-probe-not-err\n");
            park();
        }
        let _ = signal(SVC_D2I_DEATH_OK_SLOT);

        let mut gen2: u64 = 0;
        loop {
            let got = wait(SVC_I2D_SLOT);
            if got == u64::MAX {
                print("[D3] FAIL reason=svc-i2d-wait\n");
                park();
            }
            seen |= got;
            if seen & SVC_I2D_RECLAIMED != 0 {
                gen2 = seen >> 8;
                break;
            }
        }
        print("[D3] svc re-claim gen=");
        print_u64(gen2);
        print("\n");

        // Gen-2 observation 1: a fresh handle cap is live at the same
        // slot — the re-claim re-minted the window.
        match virtio_get_status(handle_slot) {
            Ok(_) => {
                print("[D3] svc probe: gen-2 handle live\n");
            }
            Err(()) => {
                print("[D3] FAIL reason=svc-gen2-handle-dead\n");
                park();
            }
        };
        // Gen-2: the claim window re-minted fresh caps at the same
        // slots — but the provider's stored driver still points at
        // gen-1 queue/device state (dead bindings), and the backend's
        // virtqueue indices persist across generations: without a
        // device reset the backend's last_avail already equals our
        // fresh avail_idx and NOTIFY is a no-op. Reset the device,
        // then re-init the block driver on the fresh handle so the
        // service actually resumes on the new generation.
        let _ = virtio_set_status(handle_slot, 0);
        match VirtioBlkDriver::new(handle_slot, drv_ptr()) {
            Ok(fresh) => unsafe {
                PROVIDER_DRIVER = Some(fresh);
            },
            Err(_) => {
                print("[D3] FAIL reason=svc-gen2-reinit\n");
                park();
            }
        }
        // Gen-2 observation 2: the provider serves on the re-claimed
        // handle — the door answers with the chunk stream + DONE.
        if door_probe(s) == d3::D3_OP_DONE {
            print("[D3] svc probe: gen-2 door PASS\n");
        } else {
            print("[D3] FAIL reason=svc-gen2-probe-not-done\n");
            park();
        }

        // Continuity end-to-end: the vfs server (registered before the
        // revoke) still resolves and serves — a second client leg over
        // the gen-2 claim is the resume evidence.
        vfs_client_leg(s);
        print("[D3] service continuity resumed gen=");
        print_u64(gen2);
        print("\n");
        let _ = signal(SVC_D2I_CONTINUITY_OK_SLOT);
        park();
    }

    /// The vfs evidence client: look `vfs` up, HELLO it with the client
    /// endpoint, then OPEN/READ/CLOSE `multisector.bin` and byte-verify
    /// the chunk stream against the D3a device-level truth.
    fn vfs_client_leg(s: ServiceSlots) {
        // Look `vfs` up (bounded retry — the vfs_server must mount
        // first). The CALL is deadline-armed — a dropped reply would
        // otherwise block this thread forever with no marker.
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
            if call_deadline(s.registry, &msg, &mut out) != 0 {
                yield_now();
                continue;
            }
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

        // HELLO + OPEN + READ + CLOSE on the reply-bound channel —
        // every request is a SYS_CALL, every reply the one-word wire
        // (the stream pull rides D3_OP_NEXT). Bounded retry on a
        // lapsed/dropped call.
        let hello = [d3::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0];
        if call_words(vfs_ep, &hello) != d3::D3_OP_ACK {
            print("[D3] FAIL reason=svc-hello-deposit\n");
            park();
        }

        let name_words = ServiceName::from_str("multisector.bin").into_words();
        let open = [
            d3::D3_VFS_OPEN,
            name_words[0],
            name_words[1],
            name_words[2],
            name_words[3],
            0,
            0,
            0,
        ];
        let mut handle = u64::MAX;
        for _ in 0..16 {
            let w = call_words(vfs_ep, &open);
            if w != u64::MAX && w != u64::MAX - 1 && w != d3::D3_OP_ERR {
                handle = w;
                break;
            }
            yield_now();
        }
        if handle == u64::MAX || handle == d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-open\n");
            park();
        }

        // READ 768 bytes: the reply-bound stream — CHUNK arms the pull,
        // each NEXT carries one u64, DONE terminates.
        let read = [d3::D3_VFS_READ, handle, 768, 0, 0, 0, 0, 0];
        let mut first = u64::MAX;
        for _ in 0..16 {
            let w = call_words(vfs_ep, &read);
            if w == d3::D3_OP_CHUNK {
                first = w;
                break;
            }
            // A dropped-extra-words delivery answers ERR; retry.
            if w != d3::D3_OP_ERR {
                print("[D3] FAIL reason=vfs-read-chunk\n");
                park();
            }
            yield_now();
        }
        if first != d3::D3_OP_CHUNK {
            print("[D3] FAIL reason=vfs-read-chunk\n");
            park();
        }
        let mut client_read = [0u8; 768];
        let mut received = 0usize;
        loop {
            if received >= 768 {
                break;
            }
            let w = call_words(vfs_ep, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
            if w == d3::D3_OP_DONE {
                print("[D3] read DONE at received=");
                print_u64(received as u64);
                print("\n");
                break;
            }
            if w == d3::D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1 {
                print("[D3] FAIL reason=vfs-read-timeout\n");
                park();
            }
            client_read[received..received + 8].copy_from_slice(&w.to_le_bytes());
            received += 8;
        }
        if received < 768 {
            print("[D3] FAIL reason=vfs-read-range\n");
            park();
        }

        // CLOSE (fire-and-forget; the boot parks after the verdict).
        let close = [d3::D3_VFS_CLOSE, handle, 0, 0, 0, 0, 0, 0];
        let _ = call_words(vfs_ep, &close);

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
        // The claim-minted handle slot the svc leg probes — capture it
        // before the driver moves into the provider's static.
        let handle_slot = driver.borrow().cap_cptr;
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
            // mount) could claim the single-requester binding mid-leg.
            spawn_provider(s);
            direct_service_session(s, scratch_lba);
            register_blk(s);
            // 27.5 pacing: `blk` is published → the init choreo
            // releases our vfs leg via VFS_UP (28.5: vfs is a domain
            // peer; the bounded lookup below covers its
            // mount+register).
            let _ = signal(SVC_D2I_BLK_LIVE_SLOT);
            let mut seen: u64 = 0;
            while seen & SVC_I2D_VFS_UP == 0 {
                let got = wait(SVC_I2D_SLOT);
                if got == u64::MAX {
                    print("[D3] FAIL reason=svc-i2d-wait\n");
                    park();
                }
                seen |= got;
            }
        } else {
            register_blk(s);
            spawn_provider(s);
        }
        vfs_client_leg(s);
        if domain_arm {
            // 27.5 (DQ-27-6): the revoke-under-service stretch — parks
            // the thread after the continuity verdict.
            svc_revoke_leg(s, handle_slot);
        }
        park();
    }

    /// The `blk` provider server thread. Phase A (pre-registration)
    /// runs the in-domain mailbox session — wait the request doorbell,
    /// serve, post the reply + ring the reply doorbell — a transport
    /// that cannot lose or orphan a wait. The domain's HANDOFF ends it:
    /// phase B serves the registered door endpoint forever (vfs mount
    /// traffic, door probes) with real endpoint IPC.
    ///
    /// One device request per range (the D3a streaming), the wire
    /// carries the range in 8-word chunks. 27.4: every rejection
    /// carries a typed serial marker and the wire `D3_OP_ERR`.
    #[unsafe(no_mangle)]
    pub extern "C" fn provider_server() -> ! {
        // ── Phase A: mailbox session (the domain's own-door legs) ──
        let mut session_open = false;
        loop {
            let _ = wait(SVC_REQ_N);
            let req = unsafe { SVC_REQ_MBX };
            let w0 = req[0];
            if w0 == D3_SVC_HANDOFF {
                mbx_reply_word(d3::D3_OP_DONE);
                break;
            }
            if w0 == d3::D3_OP_HELLO {
                session_open = true;
                mbx_reply_word(d3::D3_OP_ACK);
                continue;
            }
            if !session_open {
                err_marker(w0, "no-hello");
                mbx_reply_word(d3::D3_OP_ERR);
                continue;
            }
            match w0 {
                d3::D3_OP_LOAD_RANGE => {
                    let lba = req[1];
                    let count = req[2];
                    // F-39-2-B: the count bound precedes the multiply —
                    // `count as usize * 512` wraps for count >= 2^55
                    // (debug panic) when it ran ahead of the bound.
                    if count == 0 || count > g3::D3_MAX_SECTORS {
                        err_marker(w0, "oversized-range");
                        mbx_reply_word(d3::D3_OP_ERR);
                        continue;
                    }
                    let byte_len = count as usize * 512;
                    if byte_len > 2048 {
                        err_marker(w0, "oversized-range");
                        mbx_reply_word(d3::D3_OP_ERR);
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
                        mbx_send_chunked(&stage[..byte_len]);
                        mbx_reply_word(d3::D3_OP_DONE);
                    } else {
                        err_marker(w0, "device-io");
                        mbx_reply_word(d3::D3_OP_ERR);
                    }
                }
                d3::D3_OP_STORE_CHUNK => {
                    let off = req[1] as usize;
                    // F-39-2-B: checked arithmetic — `off + 48` wraps
                    // at off >= 2^64-48, and the old compute-then-check
                    // admitted the wrap straight into `stage[off..]`.
                    if off.checked_add(d3::D3_CHUNK_BYTES).is_none_or(|end| end > 2048) {
                        err_marker(w0, "oversized-range");
                        mbx_reply_word(d3::D3_OP_ERR);
                        continue;
                    }
                    let stage = unsafe { &mut *(&raw mut PROVIDER_STAGE) };
                    for i in 0..d3::D3_CHUNK_DATA_WORDS {
                        let word = req[2 + i];
                        stage[off + i * 8..off + i * 8 + 8]
                            .copy_from_slice(&word.to_le_bytes());
                    }
                    mbx_reply_word(d3::D3_OP_ACK);
                }
                d3::D3_OP_STORE_RANGE => {
                    let lba = req[1];
                    let count = req[2];
                    // F-39-2-B: the count bound precedes the multiply —
                    // same wrap class as the STORE_CHUNK leg.
                    if count == 0 || count > g3::D3_MAX_SECTORS {
                        err_marker(w0, "oversized-range");
                        mbx_reply_word(d3::D3_OP_ERR);
                        continue;
                    }
                    let byte_len = count as usize * 512;
                    if byte_len > 2048 {
                        err_marker(w0, "oversized-range");
                        mbx_reply_word(d3::D3_OP_ERR);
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
                        mbx_reply_word(d3::D3_OP_DONE);
                    } else {
                        err_marker(w0, "device-io");
                        mbx_reply_word(d3::D3_OP_ERR);
                    }
                }
                _ => {
                    err_marker(w0, "unknown-op");
                    mbx_reply_word(d3::D3_OP_ERR);
                }
            }
        }

        // ── Phase B: the registered door, forever — reply-bound ──
        // SYS_REPLY_RECV carries word0 + label + caps only (F-22-2:
        // there is no extra-words channel), so replies are one word
        // and a staged LOAD_RANGE streams one u64 per D3_OP_NEXT
        // call. The reply-binding is also the transport that survives
        // the P27 kernel's endpoint-queue decay — dbg7..dbg10 showed
        // queue-path replies decaying ("receiver slot N reused before
        // delivery") where the registry's reply-bound path never did.
        let door = slots().service_ep;
        let mut out = [0u64; 16];
        // The 27.4 HELLO-first contract binds the door loop exactly as
        // it binds the mailbox loop: the session opens on HELLO and
        // every other op ahead of it is a typed rejection
        // (`no-hello` marker + D3_OP_ERR) — never dispatched, so a
        // pre-HELLO STORE_RANGE can never commit a disk write.
        // 28.7/DQ-28-9(a): the pinned single-requester contract — the
        // first HELLO binds the session to its sender tid; a HELLO from
        // any other tid while the session is open gets the typed
        // `busy` rejection (marker + wire ERR) and the binding stands.
        // Same-sender re-HELLO is idempotent (a retried HELLO after a
        // dropped ACK must not wedge the bound requester). There is no
        // session-close op — one requester per door epoch.
        //
        // 28.8 (28-rev F-6) — amended a-d3-corr / F-D3-A-1: the
        // binding is single-*opener* on the boundary ops and a
        // RECORDED two-tid rider set on the stream arms:
        // `{session_tid, BLK_PROBE_TID}`. `door_probe` (the broker's
        // liveness probe) is exactly such a ride-along — it publishes
        // its own tid into the recorded slot before probing, so it
        // keeps working; every OTHER tid now takes the same typed
        // `busy` refusal a foreign HELLO/CLOSE takes. The pre-
        // corrective doctrine let ANY tid ride the open session — the
        // WRITE-mint reach the audit filed; the recorded set is the
        // real one.
        // 31.7 (A-31-BLK v1.1): the session boundary ops are HELLO and
        // the appended D3_OP_CLOSE — teardown lapses the armed pull,
        // clears the binding, and ACKs (idempotent on a dead epoch); a
        // foreign-tid CLOSE is the same typed `busy` refusal a foreign
        // HELLO takes. The pull cursor lapses on the arrival of ANY op
        // that is not D3_OP_NEXT — the stream is thereby abandoned and
        // the arriving op dispatches on its own merits (ratified text:
        // a lapsed cursor serves DONE forever, never stale bytes).
        let mut session_open = false;
        let mut session_tid: u64 = 0;
        let mut w0 = recv_msg(door, &mut out);
        loop {
            if w0 != d3::D3_OP_NEXT && w0 != d3::D3_OP_NEXT_TAGGED {
                unsafe {
                    STREAM_LEN = 0;
                    STREAM_OFF = 0;
                    STREAM_TAGGED = false;
                }
            }
            let reply = match w0 {
                d3::D3_OP_HELLO => {
                    if session_open && out[0] != session_tid {
                        err_marker(w0, "busy");
                        d3::D3_OP_ERR
                    } else {
                        session_open = true;
                        session_tid = out[0];
                        // cap_slots[0] lands at out[13] — the
                        // reply-bound wire needs no deposit (27-rev
                        // F-8: nothing consumes the slot).
                        print("[D3] HELLO deposit slot=");
                        print_u64(out[13]);
                        print("\n");
                        d3::D3_OP_ACK
                    }
                }
                d3::D3_OP_CLOSE => {
                    // v1.1 teardown: the bound sender's CLOSE lapses the
                    // armed pull (already lapsed above — the op is
                    // non-NEXT), clears the epoch, and ACKs; dead-epoch
                    // CLOSE still ACKs (resend-safe teardown). Only the
                    // bound opener may close — foreign tid on an open
                    // epoch is the `busy` refusal.
                    if session_open && out[0] != session_tid {
                        err_marker(w0, "busy");
                        d3::D3_OP_ERR
                    } else {
                        if session_open {
                            print("[D3] CLOSE epoch-teardown\n");
                        }
                        session_open = false;
                        session_tid = 0;
                        d3::D3_OP_ACK
                    }
                }
                _ if !session_open => {
                    err_marker(w0, "no-hello");
                    d3::D3_OP_ERR
                }
                // F-D3-A-1 (a-d3-corr): the stream arms carry the
                // boundary ops' own check — a stream op from a tid
                // outside the recorded rider set `{session_tid,
                // BLK_PROBE_TID}` is the same typed `busy` refusal a
                // foreign HELLO/CLOSE takes.
                d3::D3_OP_LOAD_RANGE
                | d3::D3_OP_NEXT
                | d3::D3_OP_STORE_CHUNK
                | d3::D3_OP_STORE_RANGE
                // ADR-0014: the D2 stream/mode arms ride the same
                // recorded rider set.
                | d3::D3_OP_LOAD_TAGGED
                | d3::D3_OP_NEXT_TAGGED
                | d3::D3_OP_FLUSH_DEV
                | d3::D3_OP_MODE
                | d3::D3_OP_CAPACITY
                    if out[0] != session_tid && out[0] != blk_probe_tid() =>
                {
                    err_marker(w0, "busy");
                    d3::D3_OP_ERR
                }
                d3::D3_OP_LOAD_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    // F-39-2-B: the count bound precedes the multiply —
                    // `count * 512` wraps ahead of the bound for
                    // count >= 2^55 (debug panic).
                    if count == 0 || count > g3::D3_MAX_SECTORS {
                        err_marker(w0, "oversized-range");
                        d3::D3_OP_ERR
                    } else {
                        let byte_len = count as usize * 512;
                        if byte_len > 2048 {
                            err_marker(w0, "oversized-range");
                            d3::D3_OP_ERR
                        } else {
                            let verdict = unsafe {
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
                                            .err()
                                    })
                                    .flatten()
                            };
                            if verdict.is_none() {
                                unsafe {
                                    STREAM_LEN = byte_len;
                                    STREAM_OFF = 0;
                                }
                                // CHUNK arms the caller's NEXT pull.
                                d3::D3_OP_CHUNK
                            } else {
                                err_marker(w0, "device-io");
                                print(" drv-err=");
                                print_u64(verdict.unwrap() as u64);
                                d3::D3_OP_ERR
                            }
                        }
                    }
                }
                d3::D3_OP_NEXT => {
                    let off = unsafe { STREAM_OFF };
                    let len = unsafe { STREAM_LEN };
                    let tagged = unsafe { STREAM_TAGGED };
                    if tagged {
                        // ADR-0014: mode mismatch — the plain pull never
                        // serves from a tagged cursor (an 8-byte slice of
                        // a 7-byte group stream would desync it); the
                        // stream is abandoned, DONE forever after.
                        unsafe {
                            STREAM_LEN = 0;
                            STREAM_OFF = 0;
                            STREAM_TAGGED = false;
                        }
                        d3::D3_OP_DONE
                    } else if off < len {
                        unsafe {
                            STREAM_OFF = off + 8;
                        }
                        let stage = unsafe { &*(&raw const PROVIDER_STAGE) };
                        let mut b = [0u8; 8];
                        b.copy_from_slice(&stage[off..off + 8]);
                        u64::from_le_bytes(b)
                    } else {
                        d3::D3_OP_DONE
                    }
                }
                d3::D3_OP_STORE_CHUNK => {
                    let off = out[5] as usize;
                    // F-39-2-B: checked arithmetic — `off + 48` wraps
                    // at off >= 2^64-48; the old compute-then-check
                    // admitted the wrap into `stage[off..]`.
                    if off.checked_add(d3::D3_CHUNK_BYTES).is_none_or(|end| end > 2048) {
                        err_marker(w0, "oversized-range");
                        d3::D3_OP_ERR
                    } else {
                        let stage = unsafe { &mut *(&raw mut PROVIDER_STAGE) };
                        for i in 0..d3::D3_CHUNK_DATA_WORDS {
                            let word = out[6 + i];
                            stage[off + i * 8..off + i * 8 + 8]
                                .copy_from_slice(&word.to_le_bytes());
                        }
                        d3::D3_OP_ACK
                    }
                }
                d3::D3_OP_STORE_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    // F-39-2-B: the count bound precedes the multiply —
                    // same wrap class as the STORE_CHUNK leg.
                    if count == 0 || count > g3::D3_MAX_SECTORS {
                        err_marker(w0, "oversized-range");
                        d3::D3_OP_ERR
                    } else {
                        let byte_len = count as usize * 512;
                        if byte_len > 2048 {
                            err_marker(w0, "oversized-range");
                            d3::D3_OP_ERR
                        } else {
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
                                d3::D3_OP_DONE
                            } else {
                                err_marker(w0, "device-io");
                                d3::D3_OP_ERR
                            }
                        }
                    }
                }
                // ── ADR-0014: the D2 provider arms (domain arm only —
                // the phase-A mailbox loop answers these `unknown-op`;
                // a D2 mount requires the reply-bound door) ──
                d3::D3_OP_CAPACITY => {
                    let cap = unsafe {
                        let driver = &*(&raw const PROVIDER_DRIVER);
                        driver.as_ref().map(|driver| driver.capacity)
                    };
                    match cap {
                        Some(capacity) => d3::d3_vfs_val(d3::D3_OP_ACK, capacity),
                        None => {
                            err_marker(w0, "no-driver");
                            d3::D3_OP_ERR
                        }
                    }
                }
                d3::D3_OP_FLUSH_DEV => {
                    let verdict = unsafe {
                        let driver = &mut *(&raw mut PROVIDER_DRIVER);
                        driver.as_mut().map(|driver| driver.flush().err()).flatten()
                    };
                    match verdict {
                        None => d3::D3_OP_DONE,
                        Some(err) => {
                            err_marker(w0, "flush");
                            print(" drv-err=");
                            print_u64(err.code());
                            d3::D3_OP_ERR
                        }
                    }
                }
                d3::D3_OP_MODE => {
                    let mode = unsafe {
                        let driver = &*(&raw const PROVIDER_DRIVER);
                        driver.as_ref()
                    };
                    match mode {
                        Some(driver) => {
                            let mut bits = 0u64;
                            if driver.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_RO
                                == 0
                            {
                                bits |= d3::D3_MODE_WRITABLE;
                            }
                            if driver.negotiated & veridian_shared::d2_contract::VIRTIO_BLK_F_FLUSH
                                != 0
                            {
                                bits |= d3::D3_MODE_FLUSH;
                            }
                            d3::d3_vfs_val(d3::D3_OP_ACK, bits)
                        }
                        None => {
                            err_marker(w0, "no-driver");
                            d3::D3_OP_ERR
                        }
                    }
                }
                d3::D3_OP_LOAD_TAGGED => {
                    let lba = out[5];
                    let count = out[6];
                    // F-39-2-B class: the count bound precedes the
                    // multiply.
                    if count == 0 || count > g3::D3_MAX_SECTORS {
                        err_marker(w0, "oversized-range");
                        d3::D3_OP_ERR
                    } else {
                        let byte_len = count as usize * 512;
                        if byte_len > 2048 {
                            err_marker(w0, "oversized-range");
                            d3::D3_OP_ERR
                        } else {
                            let verdict = unsafe {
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
                                            .err()
                                    })
                                    .flatten()
                            };
                            if verdict.is_none() {
                                unsafe {
                                    STREAM_LEN = byte_len;
                                    STREAM_OFF = 0;
                                    STREAM_TAGGED = true;
                                }
                                // CHUNK arms the caller's TAGGED pull.
                                d3::D3_OP_CHUNK
                            } else {
                                err_marker(w0, "device-io");
                                print(" drv-err=");
                                print_u64(verdict.unwrap().code());
                                d3::D3_OP_ERR
                            }
                        }
                    }
                }
                d3::D3_OP_NEXT_TAGGED => {
                    let off = unsafe { STREAM_OFF };
                    let len = unsafe { STREAM_LEN };
                    let tagged = unsafe { STREAM_TAGGED };
                    if !tagged {
                        // Mode mismatch — the tagged pull never serves
                        // from a plain cursor; DONE forever after.
                        unsafe {
                            STREAM_LEN = 0;
                            STREAM_OFF = 0;
                        }
                        d3::D3_OP_DONE
                    } else if off < len {
                        unsafe {
                            STREAM_OFF = off + 7;
                        }
                        let stage = unsafe { &*(&raw const PROVIDER_STAGE) };
                        // a-d3-corr/F-D3-A-5 twin: the tail group
                        // zero-pads past `len`, never serves residue.
                        let mut group = [0u8; 7];
                        let take = core::cmp::min(7, len - off);
                        group[..take].copy_from_slice(&stage[off..off + take]);
                        veridian_shared::d2_contract::d3_tag_data(group)
                    } else {
                        d3::D3_OP_DONE
                    }
                }
                _ => {
                    err_marker(w0, "unknown-op");
                    d3::D3_OP_ERR
                }
            };
            w0 = reply_recv_word(door, reply, &mut out);
        }
    }

    /// Post a reply message into the mailbox and ring the reply
    /// doorbell — the latching bit means the driver's wait consumes it
    /// no matter how late it starts.
    fn mbx_reply(msg: &[u64; 8]) {
        unsafe {
            SVC_RSP_MBX = *msg;
        }
        let _ = signal(SVC_RSP_N);
    }

    /// Single-word reply variant (ERR/ACK/DONE/D3-class terminators).
    fn mbx_reply_word(w0: u64) {
        let mut msg = [0u64; 8];
        msg[0] = w0;
        mbx_reply(&msg);
    }

    /// Stream `data` as mailbox chunk messages (op + byte_off + 6 data
    /// words), ping-ponging on the request doorbell so the driver
    /// always consumes a chunk before the next lands.
    fn mbx_send_chunked(data: &[u8]) {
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
            mbx_reply(&msg);
            let _ = wait(SVC_REQ_N); // consumed-ack
            off += d3::D3_CHUNK_BYTES;
        }
    }

    /// Stream `data` as chunk messages (op + byte_off + 6 data words).
    /// SYS_REPLY_RECV: reply `word` to the bound caller and block for
    /// the next message on `ep`. Returns the next word0; `out` carries
    /// its words (out[4..12]). Reply-bound delivery never touches the
    /// endpoint send queue.
    fn reply_recv_word(ep: u64, word: u64, out: &mut [u64; 16]) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 34u64 => ret, // SYS_REPLY_RECV
                inout("rdi") ep => _,
                inout("rsi") word => _,
                inout("rdx") 0u64 => _,
                inout("r10") 0u64 => _,
                inout("r8") 0u64 => _,
                inout("r9") 0u64 => _,
                inout("r12") 0u64 => _,
                inout("r14") out.as_mut_ptr() as u64 => _,
                inout("r15") 0u64 => _,
                out("r13") _,    // kernel zeroes r13 on IPC delivery
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    /// A deadline-armed SYS_CALL of an 8-word message; returns the
    /// reply's word0 (the caller's only reply channel — SYS_REPLY_RECV
    /// carries one word). `u64::MAX`/`u64::MAX - 1` on error/timeout.
    fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
        let mut msg = MessageRegisters::new();
        for i in 0..8 {
            msg.words[i] = words[i];
        }
        msg.info.length = 8;
        let mut out = RecvOutput::new();
        call_deadline(ep, &msg, &mut out)
    }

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
    /// Every svc-path block carries the reply deadline in r15: a send
    /// whose queue entry was orphaned (consumed by a dequeue reject or
    /// a stale-entry pop) would otherwise hang forever — the armed
    /// deadline lapses it into SYS_ERR_IPC_TIMEOUT and the retry
    /// re-queues it. A nonzero return never committed anything, so the
    /// bounded retry is honest.
    fn send_words(ep: u64, words: &[u64; 8]) -> u64 {
        for _ in 0..64 {
            let ret: u64;
            unsafe {
                core::arch::asm!(
                    "syscall",
                    inlateout("rax") 1u64 => ret, // SYS_SEND
                    in("rdi") ep,
                    in("rsi") words[0],
                    in("rdx") 0u64,
                    inout("r10") 7u64 => _,
                    inout("r8") words.as_ptr().add(1) as u64 => _,
                    inout("r9") 0u64 => _,
                    inout("r12") 0u64 => _,
                    inout("r15") libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US) => _,
                    out("r13") _,    // kernel zeroes r13 on IPC delivery
                    out("rcx") _,
                    out("r11") _,
                    options(nostack)
                );
            }
            if ret == 0 {
                return ret;
            }
            yield_now();
        }
        1
    }

    /// Single-word SEND (terminators/acks/errors). Same armed-deadline
    /// retry rule as send_words — a nonzero return never delivered
    /// anything, and a wedged send-block lapses instead of parking the
    /// provider.
    fn send_one(ep: u64, word: u64) -> u64 {
        for _ in 0..64 {
            let ret: u64;
            unsafe {
                core::arch::asm!(
                    "syscall",
                    inlateout("rax") 1u64 => ret, // SYS_SEND
                    in("rdi") ep,
                    in("rsi") word,
                    in("rdx") 0u64,
                    inout("r10") 0u64 => _,
                    inout("r8") 0u64 => _,
                    inout("r9") 0u64 => _,
                    inout("r12") 0u64 => _,
                    inout("r15") libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US) => _,
                    out("r13") _,    // kernel zeroes r13 on IPC delivery
                    out("rcx") _,
                    out("r11") _,
                    options(nostack)
                );
            }
            if ret == 0 {
                return ret;
            }
            yield_now();
        }
        1
    }

    /// Receive a real message: retry the dequeue until a populated
    /// RecvOutput lands. Two non-deliveries are filtered:
    ///   * `u64::MAX` — the kernel popped a stale queue entry
    ///     ("reused before delivery") and consumed ours; nothing was
    ///     delivered, so re-block for the real one;
    ///   * `out[2] == 0` — a bare scheduler unblock woke the syscall
    ///     with no pending message (rax is the preserved SYS_RECV
    ///     number, not a word0). Every real send carries length >= 1.
    /// Both leave this thread otherwise alive, so re-blocking is the
    /// honest continuation.
    fn recv_msg(ep: u64, out: &mut [u64; 16]) -> u64 {
        loop {
            out[2] = 0;
            let w0 = recv_words(ep, out);
            if w0 != u64::MAX && out[2] != 0 {
                return w0;
            }
            yield_now();
        }
    }

    /// SYS_RECV with the 128-byte RecvOutput landing in `out` (16 u64
    /// words). Returns the received word0 (rax), or MAX on error. Blocks
    /// without a deadline — see send_words.
    fn recv_words(ep: u64, out: &mut [u64; 16]) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 2u64 => ret, // SYS_RECV
                inout("rdi") ep => _,
                inout("rsi") 0u64 => _,
                inout("rdx") 0u64 => _,
                inout("r10") 0u64 => _,
                inout("r8") 0u64 => _,
                inout("r9") 0u64 => _,
                inout("r12") 0u64 => _,
                inout("r14") out.as_mut_ptr() as u64 => _,
                inout("r15") 0u64 => _,
                out("r13") _,    // kernel zeroes r13 on IPC delivery
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    /// The one armed block on the svc path: a REAL µs deadline the leg
    /// asked for — a lapsed wait returns SYS_ERR_IPC_TIMEOUT so a reply
    /// that was lost to a stale queue entry becomes a resend instead of
    /// a hang. The armed event can linger past a delivered message and
    /// attach to a later block as a false timeout — recv_reply treats
    /// it as a non-delivery and retries, so it is absorbed like any
    /// other spurious wake.
    fn recv_deadline(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
        let ret: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 2u64 => ret, // SYS_RECV
                inout("rdi") ep => _,
                inout("rsi") 0u64 => _,
                inout("rdx") 0u64 => _,
                inout("r10") 0u64 => _,
                inout("r8") 0u64 => _,
                inout("r9") 0u64 => _,
                inout("r12") 0u64 => _,
                inout("r14") out.as_mut_ptr() as u64 => _,
                inout("r15") libveridian::syscalls::ipc_deadline_after(timeout_us) => _,
                out("r13") _,    // kernel zeroes r13 on IPC delivery
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        ret
    }

    /// SYS_CALL with the IPC deadline armed — registry lookup/register
    /// and any call that would otherwise park forever when a reply is
    /// dropped. Returns the reply word0 (rax), or `u64::MAX` /
    /// `u64::MAX - 1` on error/timeout — the caller retries, because a
    /// timed-out CALL can leave the server holding a dropped reply.
    fn call_deadline(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput) -> u64 {
        let extra_count = msg.info.length.saturating_sub(1) as u64;
        let extra_ptr = if extra_count > 0 {
            msg.words[1..].as_ptr() as u64
        } else {
            0
        };
        let extra_caps = msg.info.extra_caps as u64;
        let mut cptrs = [0u64; 3];
        // F-INIT-1-1: a None hole inside the declared window refuses
        // pre-syscall — cptr 0 would mint the sender's root CNode
        // into the receiver's deposit (the shared decode owns the rule).
        if !decode_cap_transfer_window(msg, &mut cptrs) {
            return u64::MAX;
        }
        let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
        let ret: u64;
        let cap_slot: u64;
        let caps_count: u64;
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 33u64 => ret, // SYS_CALL
                in("rdi") ep,
                in("rsi") msg.words[0],
                inlateout("rdx") msg.info.label => out.label,
                inout("r10") extra_count => _,
                inout("r8") extra_ptr => _,
                inlateout("r9") extra_caps => caps_count,
                inlateout("r12") cptrs_ptr => cap_slot,
                inout("r13") 0u64 => _,
                inout("r14") out as *mut RecvOutput as u64 => _,
                inout("r15") libveridian::syscalls::ipc_deadline_after(IPC_REPLY_TIMEOUT_US) => _,
                out("rcx") _,
                out("r11") _,
                options(nostack)
            );
        }
        out.badge = 0;
        out.sender_tid = 0;
        out.words[0] = ret;
        out.extra_caps_count = caps_count;
        if caps_count > 0 {
            out.cap_slots[0] = cap_slot;
        }
        ret
    }

    /// recv_msg with an armed deadline — returns SYS_ERR_IPC_TIMEOUT
    /// (u64::MAX - 1) on lapse so the caller can resend the request
    /// instead of hanging on a dropped reply.
    fn recv_msg_deadline(ep: u64, out: &mut [u64; 16], timeout_us: u64) -> u64 {
        loop {
            out[2] = 0;
            let w0 = recv_deadline(ep, out, timeout_us);
            if w0 == u64::MAX - 1 {
                return w0;
            }
            if w0 != u64::MAX && out[2] != 0 {
                return w0;
            }
            yield_now();
        }
    }

    /// Per-wait reply deadline for door legs (µs — the scheduler's
    /// local_ticks domain). Generous under TCG; resends are idempotent
    /// so a premature lapse only costs a duplicate request.
    const IPC_REPLY_TIMEOUT_US: u64 = 400_000;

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
