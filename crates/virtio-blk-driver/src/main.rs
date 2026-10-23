#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{compiler_fence, Ordering};
use libveridian::syscalls::{
    interrupt_bind, irq_ack, print, virtio_dma_map, virtio_dma_unmap, virtio_get_status,
    virtio_notify, virtio_read_isr, virtio_set_status, virtio_setup_queue, wait_timeout, yield_now,
};
#[cfg(not(feature = "storage-d1"))]
use libveridian::syscalls::virtio_roundtrip_result;
use libveridian::types::{
    CHILD_CSPACE_VIRTIO_DEVICE_SLOT, CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT,
    CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT,
};
use veridian_shared::g3_contract as g3;
use veridian_shared::syscall_abi::SYS_ERR_IPC_TIMEOUT;
use veridian_shared::virtio_irq_wait::{wait_for_used_idx, WaitOutcome, WaitVerdict};

/// Lane-08 IRQ stage-1: badge the kernel latches into the IRQ
/// notification's word when the virtio-blk MSI-X vector arrives. The
/// value is a marker only — completion is arbitrated on the used ring,
/// never on badge bits, so spurious/coalesced wakes are safe.
const IRQ_NOTIF_BADGE: u64 = 0xB1;
/// Per-wait deadline for `wait_timeout` on the IRQ notification. A
/// delivered MSI-X interrupt lands in µs even under TCG; two seconds
/// exists solely to un-wedge a dead line, after which `irq_armed` drops
/// and the bounded poll below is the completion path for the rest of
/// the boot.
const IRQ_WAIT_US: u64 = 2_000_000;
/// Bound on notification waits per request: every wake (real or
/// spurious shared-vector) consumes one. On a live line the first wait
/// delivers; a dead line exits the IRQ path on its first timeout.
const IRQ_MAX_WAITS: u32 = 8;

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
    /// Lane-08 IRQ stage-1: the interrupt delivery pair — notification the
    /// kernel signals on queue IRQs, and the narrowed Interrupt cap bound
    /// to it. `irq_armed` is false when the bind was refused (or after a
    /// first bounded-wait timeout proves the line dead): either way the
    /// bounded poll loop is the completion path.
    irq_notif_cptr: u64,
    irq_cap_cptr: u64,
    irq_armed: bool,
    /// One-shot log latch so the IRQ-wake evidence line prints once.
    irq_woke_logged: bool,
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
            // Spawn rollback: the grant succeeded, so this failure path must
            // return the device-visible window before erroring out — a DMA
            // window left mapped on a dead provisioning is stale DMA
            // authority. The kernel unmap retires the recorded window too.
            let _ = virtio_dma_unmap(cap_cptr, dma_iova, g3::G3_DMA_WINDOW_LEN);
            return Err(DriverError::UnexpectedIova);
        }

        let mut driver = Self {
            cap_cptr,
            window,
            dma_iova,
            avail_idx: 0,
            used_idx: 0,
            read_ops: 0,
            irq_notif_cptr: CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT,
            irq_cap_cptr: CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT,
            irq_armed: false,
            irq_woke_logged: false,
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
        if virtio_setup_queue(
            cap_cptr,
            0,
            g3::G3_QUEUE_SIZE,
            dma_iova + g3::OFF_DESC,
            dma_iova + g3::OFF_AVAIL,
            dma_iova + g3::OFF_USED,
        )
        .is_err()
        {
            // Spawn rollback: queue setup failed after the DMA window was
            // granted — revoke the window so no stale device-visible
            // translation survives the failed provisioning.
            let _ = virtio_dma_unmap(cap_cptr, dma_iova, g3::G3_DMA_WINDOW_LEN);
            return Err(DriverError::SetupQueue);
        }

        // LANE-08 IRQ stage-1: bind the provisioned interrupt pair once.
        // Slot 6 = the notification the kernel signals when the MSI-X
        // vector arrives; slot 7 = the Interrupt cap narrowed to the
        // virtio-blk token. The queue is already armed (MSI-X vector
        // programmed inside setup_queue) so the first notify can deliver.
        // A refused bind — unprovisioned spawn, unclaimed token, or a
        // full registry — leaves `irq_armed` false and every request
        // falls back to the bounded poll, byte-identical to before.
        driver.irq_armed = interrupt_bind(
            driver.irq_cap_cptr,
            driver.irq_notif_cptr,
            IRQ_NOTIF_BADGE,
        )
        .is_ok();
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

    /// Lane-08 IRQ stage-1: completion wait ladder for one in-flight
    /// request — fast-path drain → bounded IRQ waits (drain-then-ack per
    /// wake) → the unchanged bounded poll as the final floor.
    ///
    /// Ordering safety: the used ring is re-read BEFORE every
    /// `irq_ack` (drain-then-ack), and a completion that lands between
    /// the fast-path check and `SYS_WAIT` entry is still observed —
    /// the kernel latches notification signals, so the wake word waits
    /// for the syscall rather than racing it. A dead line (MSI-X never
    /// programmed, bind refused earlier) costs one bounded timeout, then
    /// `irq_armed` drops permanently so the wedge cannot recur per
    /// request.
    fn await_completion(&mut self, expected_used: u16) -> bool {
        if unsafe { self.read::<u16>(g3::OFF_USED + 2) } == expected_used {
            return true;
        }
        if self.irq_armed {
            // Copy the fields the closures need — the wait ladder borrows
            // them, not `self`.
            let window = self.window;
            let cap = self.cap_cptr;
            let notif = self.irq_notif_cptr;
            let irq_cap = self.irq_cap_cptr;
            // Set when the ladder actually parked on the notification —
            // distinguishes an IRQ-delivered wake from a fast-path drain.
            let mut parked = false;
            let verdict = wait_for_used_idx(
                expected_used,
                IRQ_MAX_WAITS,
                IRQ_WAIT_US,
                &mut || unsafe {
                    core::ptr::read_volatile(window.add((g3::OFF_USED + 2) as usize).cast::<u16>())
                },
                &mut |timeout_us| {
                    parked = true;
                    match wait_timeout(notif, timeout_us) {
                        SYS_ERR_IPC_TIMEOUT => WaitOutcome::TimedOut,
                        u64::MAX => WaitOutcome::Failed,
                        _ => WaitOutcome::Woke,
                    }
                },
                &mut || {
                    // Drain-then-ack: the ISR read is informational under
                    // MSI-X (bit0 may stay clear) but keeps the fault-snapshot
                    // arm exercised; `irq_ack` is a bookkeeping no-op for the
                    // message-signalled token and the real unmask for any
                    // IOAPIC fallback line.
                    let _ = virtio_read_isr(cap);
                    let _ = irq_ack(irq_cap);
                },
            );
            match verdict {
                WaitVerdict::Delivered => {
                    if parked && !self.irq_woke_logged {
                        self.irq_woke_logged = true;
                        let _ = print("[BLK] irq wake path live");
                    }
                    return true;
                }
                WaitVerdict::FallBackToPoll => {
                    self.irq_armed = false;
                    let _ = print("[BLK] irq path disabled, polling");
                }
            }
        }

        // Bounded completion polling: ISR reads plus volatile memory
        // observation — the bring-up floor, byte-identical to before.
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
        let observed = unsafe { self.read::<u16>(g3::OFF_USED + 2) };
        observed == expected_used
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

        // Completion wait: IRQ notification ladder first (when armed),
        // bounded poll as the correctness floor (lane-08 IRQ stage-1).
        let expected_used = self.used_idx.wrapping_add(1);
        if !self.await_completion(expected_used) {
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

        // Completion wait: IRQ notification ladder first (when armed),
        // bounded poll as the correctness floor (lane-08 IRQ stage-1).
        let expected_used = self.used_idx.wrapping_add(1);
        if !self.await_completion(expected_used) {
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

    // ADR-0009 §7 (D3a evidence): locate `multisector.bin` by name in the
    // fixed directory (ADR-0006 layout: entries of 80 bytes from offset 16 —
    // name[64], lba_start u64, byte_len u64; the deterministic image places
    // the 1.5-sector file there).
    let entry_count = u32::from_le_bytes(superblock[8..12].try_into().unwrap()) as usize;
    let mut multi_lba = 0u64;
    let mut multi_len = 0u64;
    for index in 0..entry_count {
        let base = 16 + index * 80;
        let name = &superblock[base..base + 64];
        let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(64);
        if &name[..name_len] == b"multisector.bin" {
            multi_lba = u64::from_le_bytes(superblock[base + 64..base + 72].try_into().unwrap());
            multi_len = u64::from_le_bytes(superblock[base + 72..base + 80].try_into().unwrap());
        }
    }
    if multi_lba == 0 || multi_len < 768 {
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
    d3b::start_provider_and_client(driver)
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

/// ADR-0009 §4 + the 10.6 addendum (PLAN-PHASE10 10.6): the D3b server
/// split. The driver's provider thread serves `blk` on the self endpoint
/// (SEND+RECV chunk protocol, one device request per range); the main
/// thread registers `blk`, spawns the provider, then acts as the evidence
/// client: it looks `vfs` up and reads `multisector.bin` THROUGH the
/// separate vfs_server, verifying byte equality against its own device
/// read, then writes `scratch.bin` (the writable-masked entry) through a
/// D3_VFS_WCHUNK stream + D3_VFS_WRITE commit and reads it back through a
/// fresh handle. After the unmount/remount persistence round-trip it
/// exercises the navigation ops: D3_VFS_LIST must enumerate all four
/// mounted files with their sizes, D3_VFS_STAT must report scratch.bin's
/// size/type/writability, and a stat on a missing name must answer a
/// clean ERR — never a hang. The two roles are separate threads and use
/// separate receive endpoints (the loader provisions both).
#[cfg(feature = "storage-d1")]
mod d3b {
    use super::*;
    use libveridian::ipc::{OP_LOOKUP, OP_REGISTER, RegisterRequest, ServiceName};
    use libveridian::syscalls::{
        ipc_call, ipc_send, print, tcb_configure, tcb_create_named, tcb_start, yield_now,
    };
    use libveridian::types::{
        CapRights, CapType, Capability, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
        MessageRegisters, RecvOutput,
    };
    use veridian_shared::d3_contract as d3;

    /// The D3a streamed bytes — the D3b client verifies its server-read
    /// against this device-level truth.
    pub static mut CLIENT_TRUTH: [u8; 768] = [0; 768];
    /// Handed to the provider thread before it starts; the main thread
    /// never touches the driver again.
    static mut PROVIDER_DRIVER: Option<VirtioBlkDriver> = None;
    /// The provider's staging buffer (the whole range moves over the
    /// device in ONE request, then the IPC carries it in chunks). Sized
    /// to `D3_VFS_STAGE_PADDED` — every range's last wire chunk is
    /// zero-padded to `D3_CHUNK_BYTES`, so a full `D3_VFS_STAGE_BYTES`
    /// range needs one chunk slot of runway or the tail is dropped
    /// silently. `STORE_RANGE` still writes only `stage[..byte_len]`
    /// (`byte_len <= D3_VFS_STAGE_BYTES`), so the pad never reaches the
    /// device.
    static mut PROVIDER_STAGE: [u8; d3::D3_VFS_STAGE_PADDED] =
        [0; d3::D3_VFS_STAGE_PADDED];
    /// The requester's receive endpoint (deposited by the HELLO cap
    /// transfer) — the provider SENDs chunks/DONE/ERR here.
    static mut REQUESTER_EP: u64 = 0;

    const OP_TIMEOUT_US: u64 = 5_000_000;
    const VFS_LOOKUP_RETRIES: u32 = 65536;
    /// The D3b write pattern — also the persistence round-trip's truth.
    /// It differs from the D2 in-process pattern, so a stale-content
    /// readback cannot masquerade as a landed write.
    const D3B_PATTERN: &[u8; 48] = b"VERIDIAN-D3B-SERVER-WRITE-0 fedcba98765432101234";

    pub fn start_provider_and_client(driver: core::cell::RefCell<VirtioBlkDriver>) -> ! {
        unsafe {
            PROVIDER_DRIVER = Some(driver.into_inner());
        }

        // Register `blk` — a copy of the self endpoint travels with the
        // message; the registry hands copies to lookers-up.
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
            object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
            rights: CapRights::ALL,
            badge: 0,
        });
        reg_msg.info.extra_caps = 1;
        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);
        if out.words[0] != 0 {
            print("[D3] FAIL reason=blk-register\n");
            park();
        }
        print("[D3] blk provider registered\n");

        // Spawn the provider server thread (the loader pre-provisioned
        // its TCB; it inherits the driver's VSpace and CSpace, and its
        // stack is auto-provisioned).
        if tcb_create_named(CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT, 0, b"blk-provider")
            == u64::MAX
            || tcb_configure(
                CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT,
                provider_server as *const () as u64,
                0,
                0,
                0,
            ) == u64::MAX
            || tcb_start(CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT) != 0
        {
            print("[D3] FAIL reason=provider-thread\n");
            park();
        }
        print("[D3] provider thread started\n");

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
            ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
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
        // of the loader-provisioned client endpoint travels with the SEND).
        let mut hello = MessageRegisters::new();
        hello.words[0] = d3::D3_VFS_HELLO;
        hello.info.length = 1;
        hello.cap_transfer[0] = Some(Capability {
            cap_type: CapType::Endpoint,
            object_ref: CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT,
            rights: CapRights::ALL,
            badge: 0,
        });
        hello.info.extra_caps = 1;
        ipc_send(vfs_ep, &hello);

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
        let handle = recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, &mut rx, OP_TIMEOUT_US);
        // IPC errors ride the top of the u64 range (MAX generic, MAX-1
        // timeout, MAX-2 copyout) — the recv_words timeout is *not* MAX.
        if handle == d3::D3_OP_ERR || handle >= u64::MAX - 2 {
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
            let w0 = recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, &mut rx, OP_TIMEOUT_US);
            if w0 == d3::D3_OP_DONE {
                break;
            }
            if w0 != d3::D3_OP_CHUNK || w0 >= u64::MAX - 2 {
                // Fail-visible: dump the unexpected word0 (ERR/timeout/
                // stray) so a dropped reply is distinguishable from a
                // server-side reject.
                print("[D3] read-chunk w0=");
                print_hex(w0);
                print("\n");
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
            park();
        }

        // The close reply (one 0 word) still sits in the client endpoint's
        // queue — consume it before any further request stream.
        if recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, &mut rx, OP_TIMEOUT_US) != 0 {
            print("[D3] FAIL reason=vfs-close-ack\n");
            park();
        }

        // ── Write through the server (the writable-masked scratch.bin
        // entry): WCHUNK stream + D3_VFS_WRITE commit + read-back.
        write_via_server(vfs_ep);

        // ── Persistence round-trip: SYNC → UNMOUNT → REMOUNT, then read
        // scratch.bin back through the fresh mount and verify the
        // written bytes survived the mount cycle.
        persistence_roundtrip(vfs_ep);

        // ── File-navigation ops on the same wire: LIST must enumerate
        // every mounted file (names + sizes, superblock order), STAT on
        // scratch.bin must report the size the remounted FS still
        // carries, and STAT on a name that does not resolve must
        // answer a clean ERR word — bounded, never a hang.
        navigation_ops(vfs_ep);
        // ── Lane-08 churn increment: repeated unmount→remount→read
        // cycles interleaved with writes — the queue-lifecycle soak the
        // single round-trip never reaches.
        mount_churn(vfs_ep);

        // ── File-mutation ops on the same wire: CREATE mints a fresh
        // writable tail entry, a write+readback round proves its data
        // path, LIST verifies the grown table, DELETE compacts it away,
        // and a closing LIST + STAT prove the name resolves nowhere.
        // Runs last — after the mount churn (persistence round-trip)
        // and the navigation probes — and removes its entry before
        // parking, so the chain leaves the image at its four-entry
        // ground truth.
        mutation_ops(vfs_ep);

        // ── Created-file persistence + recreate lifecycle: CREATE
        // `persist.bin`, land a distinct payload, SYNC, then UNMOUNT →
        // REMOUNT — the minted entry must come back out of the persisted
        // superblock (LIST=5, STAT hit, byte-verified extent). DELETE it
        // and cycle the mount again: the shrunk table must persist too —
        // LIST=4 and a STAT miss on the fresh mount, not just the live
        // one. Finally recreate `persist.bin` at a NEW byte_len as a
        // fresh tail entry, byte-verify, delete, park.
        created_persistence(vfs_ep);

        // ── Filesystem semantics on the same wire: the write ceiling is
        // the declared byte_len (a commit one byte past refuses and
        // lands nothing; exactly byte_len commits), reopen(WRITE) is
        // write-in-place with the tail retained (TRUNC/APPEND/CREATE
        // flag opens refuse outright — there is no truncate path), the
        // open-handle table pins at 16 with close-refill, two live
        // handles keep independent offsets and never cross streams (the
        // staged-coverage gate refuses a mid-flight-switched commit),
        // and DELETE on a live-handled victim refuses until close.
        semantics_ops(vfs_ep);
        park();
    }

    /// Client-side OPEN through the server: name + raw OpenFlags word
    /// (message word5, the wire extension). Returns the reply word — the
    /// handle, `D3_OP_ERR`, or `u64::MAX` on timeout.
    fn vfs_open(vfs_ep: u64, name: &str, flags_raw: u64, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_OPEN;
        let name_words = ServiceName::from_str(name).into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.words[5] = flags_raw;
        msg.info.length = 6;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Client-side READ through the server: collects the chunk stream into
    /// `buf` until DONE (the requester's chunk reassembly — same bound and
    /// terminator discipline as the D3a read above).
    fn vfs_read(vfs_ep: u64, handle: u64, buf: &mut [u8], rx: &mut [u64; 16]) -> Result<usize, ()> {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_READ;
        msg.words[1] = handle;
        msg.words[2] = buf.len() as u64;
        msg.info.length = 3;
        ipc_send(vfs_ep, &msg);
        let mut received = 0usize;
        loop {
            let w0 = recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US);
            if w0 == d3::D3_OP_DONE {
                return Ok(received);
            }
            if w0 != d3::D3_OP_CHUNK || w0 >= u64::MAX - 2 {
                return Err(());
            }
            let off = rx[5] as usize;
            if off + d3::D3_CHUNK_BYTES > buf.len() {
                return Err(());
            }
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let word = rx[6 + i];
                buf[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            received += d3::D3_CHUNK_BYTES;
        }
    }

    /// Client-side CLOSE through the server: returns the reply word
    /// (`0` on success).
    fn vfs_close(vfs_ep: u64, handle: u64, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_CLOSE;
        msg.words[1] = handle;
        msg.info.length = 2;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Send the `D3_VFS_WRITE` commit alone (the WCHUNK stream lands
    /// separately via [`send_wchunks`]): returns the reply word —
    /// `D3_OP_DONE` when `stage[..len]` committed at the handle's
    /// offset, `D3_OP_ERR` on any refusal (len past the stage bound or
    /// past the staged coverage, an unwritable handle, or the entry's
    /// declared-length ceiling). The serve loop drains the staged
    /// coverage on every commit either way, so the next stream always
    /// starts clean.
    fn vfs_write_commit(vfs_ep: u64, handle: u64, len: u64, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_WRITE;
        msg.words[1] = handle;
        msg.words[2] = len;
        msg.info.length = 3;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Stream `data` as D3_VFS_WCHUNK messages (op + byte_off + 6 data
    /// words) — the requester-side mirror of the provider's STORE_CHUNK
    /// stream; the D3_VFS_WRITE commit lands separately.
    fn send_wchunks(ep: u64, data: &[u8]) -> bool {
        let mut off = 0usize;
        while off < data.len() {
            let mut msg = [0u64; 8];
            msg[0] = d3::D3_VFS_WCHUNK;
            msg[1] = off as u64;
            // Partial tail words carry their real bytes (zero-padded) —
            // a whole-words-only copy would silently zero the last
            // len%8 bytes of the write stream.
            let end = core::cmp::min(off + d3::D3_CHUNK_BYTES, data.len());
            msg[2..8].copy_from_slice(&d3::pack_chunk_words(&data[off..end]));
            if send_words(ep, &msg) != 0 {
                return false;
            }
            off += d3::D3_CHUNK_BYTES;
        }
        true
    }

    /// Write-through-server evidence: opens the writable-masked
    /// `scratch.bin` (the ADR-0008 entry), streams a pattern through
    /// WCHUNK + the D3_VFS_WRITE commit, then reads it back through a
    /// fresh READ handle so the byte check crosses the open path again.
    /// The pattern differs from the D2 in-process one — a stale-content
    /// readback cannot masquerade as a landed write.
    fn write_via_server(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let whandle = vfs_open(
            vfs_ep,
            "scratch.bin",
            u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw()),
            &mut rx,
        );
        if whandle == d3::D3_OP_ERR || whandle >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-open-write\n");
            park();
        }
        if !send_wchunks(vfs_ep, D3B_PATTERN) {
            print("[D3] FAIL reason=vfs-write-chunk\n");
            park();
        }
        let mut commit = MessageRegisters::new();
        commit.words[0] = d3::D3_VFS_WRITE;
        commit.words[1] = whandle;
        commit.words[2] = D3B_PATTERN.len() as u64;
        commit.info.length = 3;
        ipc_send(vfs_ep, &commit);
        if recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, &mut rx, OP_TIMEOUT_US)
            != d3::D3_OP_DONE
        {
            print("[D3] FAIL reason=vfs-write-commit\n");
            park();
        }
        if vfs_close(vfs_ep, whandle, &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-close-write\n");
            park();
        }

        let rhandle = vfs_open(
            vfs_ep,
            "scratch.bin",
            u64::from(veridian_vfs_proto::OpenFlags::READ.raw()),
            &mut rx,
        );
        if rhandle == d3::D3_OP_ERR || rhandle >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-open-readback\n");
            park();
        }
        let mut echo = [0u8; 48];
        if vfs_read(vfs_ep, rhandle, &mut echo, &mut rx).is_err() {
            print("[D3] FAIL reason=vfs-readback\n");
            park();
        }
        let _ = vfs_close(vfs_ep, rhandle, &mut rx);
        if echo == *D3B_PATTERN {
            print("[D3] client write via server: PASS bytes=48\n");
        } else {
            print("[D3] client write via server: FAIL bytes-or-mismatch\n");
        }
    }

    /// Send one no-payload op word and return the server's reply.
    fn vfs_op(vfs_ep: u64, op: u64, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = op;
        msg.info.length = 1;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Persistence round-trip: SYNC re-asserts the write-through commit
    /// point; UNMOUNT drops the server's mounted client (every handle
    /// and the staged write coverage die with it); REMOUNT rebuilds the
    /// mount from a fresh superblock probe through the provider — a real
    /// device round-trip, not a cached structure. The scratch.bin
    /// readback then runs through a handle minted on the NEW mount, so a
    /// PASS proves the written bytes survived the whole mount cycle.
    fn persistence_roundtrip(vfs_ep: u64) {
        let mut rx = [0u64; 16];

        if vfs_op(vfs_ep, d3::D3_VFS_SYNC, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-sync\n");
            park();
        }
        print("[D3] client sync via server: PASS\n");

        if vfs_op(vfs_ep, d3::D3_VFS_UNMOUNT, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-unmount\n");
            park();
        }
        // The server prints '[D3] vfs server: unmount ok' before its
        // DONE — ordered into the chain by this handshake.

        if vfs_op(vfs_ep, d3::D3_VFS_REMOUNT, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-remount\n");
            park();
        }
        // Likewise '[D3] vfs server: remount ok'.

        // Fresh READ handle on the NEW mount — the bytes must come off
        // the device, never the dropped mount's memory.
        let rhandle = vfs_open(
            vfs_ep,
            "scratch.bin",
            u64::from(veridian_vfs_proto::OpenFlags::READ.raw()),
            &mut rx,
        );
        if rhandle == d3::D3_OP_ERR || rhandle >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-open-persist\n");
            park();
        }
        let mut echo = [0u8; 48];
        if vfs_read(vfs_ep, rhandle, &mut echo, &mut rx).is_err() {
            print("[D3] FAIL reason=vfs-read-persist\n");
            park();
        }
        let _ = vfs_close(vfs_ep, rhandle, &mut rx);
        if echo == *D3B_PATTERN {
            print("[D3] client persistence readback: PASS bytes=48\n");
        } else {
            print("[D3] client persistence readback: FAIL bytes-or-mismatch\n");
            park();
        }
    }

    /// Client-side LIST through the server: `[D3_VFS_LIST]` alone — the
    /// reply is a chunk stream of fixed [`d3::D3_VFS_LIST_ENTRY_BYTES`]
    /// records + DONE (the READ reply discipline minus the handle).
    /// `buf` bounds the accepted payload; the caller validates the
    /// whole-record count.
    fn vfs_list(vfs_ep: u64, buf: &mut [u8], rx: &mut [u64; 16]) -> Result<usize, ()> {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_LIST;
        msg.info.length = 1;
        ipc_send(vfs_ep, &msg);
        let mut received = 0usize;
        loop {
            let w0 = recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US);
            if w0 == d3::D3_OP_DONE {
                // The chunk tail is zero-padded to the 48-byte stride
                // (the READ reply discipline has no length word), so the
                // counted extent overshoots the real payload by < 48
                // bytes. The payload is whole 80-byte records and the
                // padding always fits inside one record slot, so the
                // record floor of the extent is the exact length.
                return Ok(received - received % d3::D3_VFS_LIST_ENTRY_BYTES);
            }
            if w0 != d3::D3_OP_CHUNK || w0 >= u64::MAX - 2 {
                return Err(());
            }
            let off = rx[5] as usize;
            if off + d3::D3_CHUNK_BYTES > buf.len() {
                return Err(());
            }
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let word = rx[6 + i];
                buf[off + i * 8..off + i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            received += d3::D3_CHUNK_BYTES;
        }
    }

    /// Client-side STAT through the server: `[D3_VFS_STAT, name0..3]`.
    /// Returns the reply word0 — on a `D3_VFS_STAT` tag the fields land
    /// at `rx[5..9]` (exists, byte_len, file_type, writable). A name
    /// miss replies `D3_OP_ERR` — a clean, bounded error that can never
    /// alias a transport failure (a hang rides the top of u64).
    fn vfs_stat(vfs_ep: u64, name: &str, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_STAT;
        let name_words = ServiceName::from_str(name).into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.length = 5;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Client-side CREATE through the server: `[D3_VFS_CREATE,
    /// name0..3, byte_len]` — STAT's name shape plus the declared fixed
    /// length at message word5. Returns the reply word0; on the
    /// `D3_VFS_CREATE` tag the minted entry's (created, byte_len,
    /// file_type, writable) fields land at `rx[5..9]` — the same typed
    /// reply decode STAT uses. A reject answers `D3_OP_ERR`.
    fn vfs_create(vfs_ep: u64, name: &str, byte_len: u64, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_CREATE;
        let name_words = ServiceName::from_str(name).into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.words[5] = byte_len;
        msg.info.length = 6;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// Client-side DELETE through the server: `[D3_VFS_DELETE,
    /// name0..3]` — STAT's request shape. Returns the reply word0; on
    /// the `D3_VFS_DELETE` tag the removed entry's former fields land
    /// at `rx[5..9]`. A name that does not resolve answers
    /// `D3_OP_ERR` — a clean, bounded error, never a hang.
    fn vfs_delete(vfs_ep: u64, name: &str, rx: &mut [u64; 16]) -> u64 {
        let mut msg = MessageRegisters::new();
        msg.words[0] = d3::D3_VFS_DELETE;
        let name_words = ServiceName::from_str(name).into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.length = 5;
        ipc_send(vfs_ep, &msg);
        recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
    }

    /// One write-through-server round on a single handle: open `name`
    /// WRITE, stream `data` as WCHUNKs, commit D3_VFS_WRITE, close.
    /// False on any wire-level rejection (ERR, timeout, failed commit).
    fn vfs_write_file(vfs_ep: u64, name: &str, data: &[u8], rx: &mut [u64; 16]) -> bool {
        let handle = vfs_open(
            vfs_ep,
            name,
            u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw()),
            rx,
        );
        if handle == d3::D3_OP_ERR || handle >= u64::MAX - 2 {
            return false;
        }
        if !send_wchunks(vfs_ep, data) {
            return false;
        }
        let mut commit = MessageRegisters::new();
        commit.words[0] = d3::D3_VFS_WRITE;
        commit.words[1] = handle;
        commit.words[2] = data.len() as u64;
        commit.info.length = 3;
        ipc_send(vfs_ep, &commit);
        if recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, rx, OP_TIMEOUT_US)
            != d3::D3_OP_DONE
        {
            return false;
        }
        vfs_close(vfs_ep, handle, rx) == 0
    }

    /// One read-through-server round on a single handle: open `name`
    /// READ, splice the reply chunk stream into `buf` until DONE,
    /// close. `buf` must hold the stream's zero-padded extent — a
    /// `len`-byte file lands `ceil(len/48)` chunks. Returns the padded
    /// byte count received.
    fn vfs_read_file(
        vfs_ep: u64,
        name: &str,
        buf: &mut [u8],
        rx: &mut [u64; 16],
    ) -> Result<usize, ()> {
        let handle = vfs_open(
            vfs_ep,
            name,
            u64::from(veridian_vfs_proto::OpenFlags::READ.raw()),
            rx,
        );
        if handle == d3::D3_OP_ERR || handle >= u64::MAX - 2 {
            return Err(());
        }
        let received = vfs_read(vfs_ep, handle, buf, rx)?;
        let _ = vfs_close(vfs_ep, handle, rx);
        Ok(received)
    }

    /// The mounted image's four fixed entries — the LIST/STAT ground
    /// truth every phase checks against.
    const IMAGE_ENTRIES: [(&[u8], u64); 4] = [
        (b"hello.txt", 49),
        (b"about.txt", 57),
        (b"multisector.bin", 768),
        (b"scratch.bin", 512),
    ];

    /// LIST + record walk shared by the navigation and mutation
    /// phases: the chunk-streamed payload must parse into exactly
    /// `expected` (name, byte_len) pairs, each appearing once — a
    /// duplicate, an unknown name, a wrong size, or a torn record
    /// fails closed.
    fn list_matches(vfs_ep: u64, expected: &[(&[u8], u64)]) -> bool {
        let mut rx = [0u64; 16];
        let mut listing = [0u8; d3::D3_VFS_LIST_MAX_BYTES];
        let listed = match vfs_list(vfs_ep, &mut listing, &mut rx) {
            Ok(bytes) if bytes % d3::D3_VFS_LIST_ENTRY_BYTES == 0 => bytes,
            _ => return false,
        };
        if listed / d3::D3_VFS_LIST_ENTRY_BYTES != expected.len() {
            return false;
        }
        let mut seen = 0u32;
        for rec in listing[..listed].chunks_exact(d3::D3_VFS_LIST_ENTRY_BYTES) {
            let name_len = u64::from_le_bytes(rec[..8].try_into().unwrap()) as usize;
            if name_len == 0 || name_len > d3::D3_VFS_LIST_NAME_LEN {
                return false;
            }
            let byte_len = u64::from_le_bytes(rec[8..16].try_into().unwrap());
            let name = &rec[16..16 + name_len];
            match expected.iter().position(|(want, _)| *want == name) {
                Some(index) if expected[index].1 == byte_len && seen & (1 << index) == 0 => {
                    seen |= 1 << index;
                }
                _ => return false,
            }
        }
        seen == (1 << expected.len()) - 1
    }

    /// File-navigation evidence after the persistence readback: LIST
    /// must enumerate all four mounted files with their on-device
    /// sizes, STAT on scratch.bin must report the size the remounted
    /// FS still carries (write-in-place lands bytes, never metadata —
    /// the entry's byte_len is the file's declared size), and STAT on
    /// a name that does not resolve must answer a clean ERR word.
    fn navigation_ops(vfs_ep: u64) {
        let mut rx = [0u64; 16];

        // LIST — one chunk stream of fixed [name_len][byte_len][name]
        // records, whole records only.
        if list_matches(vfs_ep, &IMAGE_ENTRIES) {
            print("[D3] client list via server: PASS files=4\n");
        } else {
            print("[D3] FAIL reason=vfs-list-entries\n");
            park();
        }

        // STAT hit — scratch.bin reports its fixed-length size after the
        // write round-trip; the ADR-0008 mask bit rides word4 of the
        // typed reply.
        let hit = vfs_stat(vfs_ep, "scratch.bin", &mut rx);
        let stat_ok = hit == d3::D3_VFS_STAT
            && rx[5] == 1 // exists
            && rx[6] == 512 // byte_len
            && rx[7] == u64::from(veridian_vfs_proto::FileType::File.raw())
            && rx[8] == 1; // writable mask bit
        if !stat_ok {
            print("[D3] FAIL reason=vfs-stat\n");
            park();
        }

        // STAT miss — a name that does not resolve answers a clean ERR
        // word, bounded: a hang (a silent server) would ride the top of
        // u64 off the recv timeout instead, and a typed reply with
        // exists=0 would pass the tag check — neither counts.
        let miss = vfs_stat(vfs_ep, "nonexistent.bin", &mut rx);
        if miss != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-stat-miss\n");
            park();
        }
        print("[D3] client stat via server: PASS size=512 miss=err\n");
    }

    /// Lane-08 churn increment (queue-lifecycle soak): CHURN_CYCLES rounds
    /// of write → sync → unmount → remount → readback through the server.
    /// Every remount re-probes the superblock THROUGH the provider (a real
    /// device round-trip) and every write/read commits a real device
    /// request on queue 0, so the loop beats on the virtqueue's
    /// descriptor/avail→used cycle and the provider/serve endpoint
    /// exchanges far past the single round-trip: descriptor drift, a
    /// suppressed notify losing a completion, or an endpoint/slot leak
    /// would all stall this loop where the one-shot paths never reach.
    /// The per-cycle pattern stamps the cycle index, so a readback of an
    /// earlier cycle's bytes (or the D3B pattern) fails the byte check.
    fn mount_churn(vfs_ep: u64) {
        const CHURN_CYCLES: u64 = 12;
        let mut rx = [0u64; 16];
        for cycle in 1..=CHURN_CYCLES {
            // Distinct 48-byte payload per cycle: the printable head
            // carries the cycle number, the tail a per-cycle fill byte.
            let mut pattern = [0u8; 48];
            pattern[..19].copy_from_slice(b"VERIDIAN-D3-CHURN c");
            pattern[19] = b'0' + (cycle / 10) as u8;
            pattern[20] = b'0' + (cycle % 10) as u8;
            pattern[21] = b' ';
            for byte in &mut pattern[22..] {
                *byte = b'A' + (cycle as u8 - 1);
            }

            // Interleaved write: land this cycle's pattern on the device
            // through the server before tearing the mount down.
            let whandle = vfs_open(
                vfs_ep,
                "scratch.bin",
                u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw()),
                &mut rx,
            );
            if whandle == d3::D3_OP_ERR || whandle >= u64::MAX - 2 {
                print("[D3] FAIL reason=churn-open-write\n");
                park();
            }
            if !send_wchunks(vfs_ep, &pattern) {
                print("[D3] FAIL reason=churn-write-chunk\n");
                park();
            }
            let mut commit = MessageRegisters::new();
            commit.words[0] = d3::D3_VFS_WRITE;
            commit.words[1] = whandle;
            commit.words[2] = pattern.len() as u64;
            commit.info.length = 3;
            ipc_send(vfs_ep, &commit);
            if recv_words(CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, &mut rx, OP_TIMEOUT_US)
                != d3::D3_OP_DONE
            {
                print("[D3] FAIL reason=churn-write-commit\n");
                park();
            }
            if vfs_close(vfs_ep, whandle, &mut rx) != 0 {
                print("[D3] FAIL reason=churn-close-write\n");
                park();
            }

            // SYNC, then the mount teardown/rebuild pair whose replies
            // order the server's 'unmount ok'/'remount ok' prints.
            if vfs_op(vfs_ep, d3::D3_VFS_SYNC, &mut rx) != d3::D3_OP_DONE {
                print("[D3] FAIL reason=churn-sync\n");
                park();
            }
            if vfs_op(vfs_ep, d3::D3_VFS_UNMOUNT, &mut rx) != d3::D3_OP_DONE {
                print("[D3] FAIL reason=churn-unmount\n");
                park();
            }
            if vfs_op(vfs_ep, d3::D3_VFS_REMOUNT, &mut rx) != d3::D3_OP_DONE {
                print("[D3] FAIL reason=churn-remount\n");
                park();
            }

            // Fresh READ handle on the NEW mount — this cycle's bytes
            // must come off the device, never the dropped mount's state.
            let rhandle = vfs_open(
                vfs_ep,
                "scratch.bin",
                u64::from(veridian_vfs_proto::OpenFlags::READ.raw()),
                &mut rx,
            );
            if rhandle == d3::D3_OP_ERR || rhandle >= u64::MAX - 2 {
                print("[D3] FAIL reason=churn-open-read\n");
                park();
            }
            let mut echo = [0u8; 48];
            if vfs_read(vfs_ep, rhandle, &mut echo, &mut rx).is_err() {
                print("[D3] FAIL reason=churn-read\n");
                park();
            }
            let _ = vfs_close(vfs_ep, rhandle, &mut rx);
            if echo != pattern {
                print("[D3] FAIL reason=churn-bytes\n");
                park();
            }

            // Per-cycle progress marker: '[D3] churn cycle NN/12 ok'.
            let mut line = [0u8; 32];
            line[..17].copy_from_slice(b"[D3] churn cycle ");
            line[17] = b'0' + (cycle / 10) as u8;
            line[18] = b'0' + (cycle % 10) as u8;
            line[19..26].copy_from_slice(b"/12 ok\n");
            // All-ASCII by construction — a decode failure is impossible.
            print(core::str::from_utf8(&line[..26]).unwrap_or("[D3] churn cycle ??/12 ok\n"));
        }
        print("[D3] churn complete: PASS cycles=12\n");
    }

    /// The pattern written onto the minted entry's extent — distinct
    /// from the D2 and D3B patterns, so a stale-content readback can
    /// never masquerade as a landed write.
    const CREATED_PATTERN: &[u8; 48] = b"VERIDIAN-D3-CREATED-FILE-0 0123456789abcdef01234";

    /// File-mutation evidence after the navigation probes: CREATE mints
    /// a fresh writable tail entry (`created.bin`, 512-byte declared
    /// extent), a write+readback through it proves the minted extent's
    /// data path, a LIST verify asserts the grown five-entry table,
    /// DELETE compacts the entry away, and the closing LIST + STAT
    /// prove the name resolves nowhere — every reply tagged on the
    /// STAT field shape or a clean ERR, never a hang. Runs after the
    /// navigation probes as the chain's last phase: the created entry
    /// is deleted before parking, so the image is left at its
    /// four-entry ground truth.
    fn mutation_ops(vfs_ep: u64) {
        let mut rx = [0u64; 16];

        // CREATE mints the entry — the tagged reply reports it on the
        // STAT field shape (created, byte_len, file_type, writable).
        let created = vfs_create(vfs_ep, "created.bin", 512, &mut rx);
        if created != d3::D3_VFS_CREATE
            || rx[5] != 1
            || rx[6] != 512
            || rx[7] != u64::from(veridian_vfs_proto::FileType::File.raw())
            || rx[8] != 1
        {
            print("[D3] FAIL reason=vfs-create\n");
            park();
        }
        // A duplicate name must answer a clean ERR — never a silent
        // overwrite of a live entry.
        if vfs_create(vfs_ep, "created.bin", 512, &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-create-dup\n");
            park();
        }

        // WRITE the pattern onto the minted extent, then read the whole
        // 512-byte extent back: the pattern must head a zero-filled
        // sector — the create's zero-fill means no abandoned extent's
        // stale bytes can surface as the fresh file's content. The
        // buffer is chunk-extent sized (512 + 48): the last chunk's
        // wire pad lands at [512, 528), and bytes past it stay 0xFF —
        // an overrun canary.
        if !vfs_write_file(vfs_ep, "created.bin", CREATED_PATTERN, &mut rx) {
            print("[D3] FAIL reason=vfs-create-write\n");
            park();
        }
        let mut extent = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        match vfs_read_file(vfs_ep, "created.bin", &mut extent, &mut rx) {
            Ok(_)
                if extent[..CREATED_PATTERN.len()] == *CREATED_PATTERN
                    && extent[CREATED_PATTERN.len()..512].iter().all(|&b| b == 0)
                    && extent[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-create-readback\n");
                park();
            }
        }

        // LIST verify: the grown table carries the image's four plus
        // the minted entry.
        let grown: [(&[u8], u64); 5] = [
            (b"hello.txt", 49),
            (b"about.txt", 57),
            (b"multisector.bin", 768),
            (b"scratch.bin", 512),
            (b"created.bin", 512),
        ];
        if !list_matches(vfs_ep, &grown) {
            print("[D3] FAIL reason=vfs-create-list\n");
            park();
        }
        print("[D3] client create via server: PASS files=5\n");

        // DELETE compacts the entry away — the tagged reply reports its
        // former attributes — and a repeat delete is the clean miss,
        // never a silent success.
        let deleted = vfs_delete(vfs_ep, "created.bin", &mut rx);
        if deleted != d3::D3_VFS_DELETE || rx[5] != 1 || rx[6] != 512 || rx[8] != 1 {
            print("[D3] FAIL reason=vfs-delete\n");
            park();
        }
        if vfs_delete(vfs_ep, "created.bin", &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-delete-miss\n");
            park();
        }
        // LIST verify: back to the image's four — and a STAT on the
        // deleted name answers the bounded miss, proving the entry is
        // gone from the mounted table.
        if !list_matches(vfs_ep, &IMAGE_ENTRIES)
            || vfs_stat(vfs_ep, "created.bin", &mut rx) != d3::D3_OP_ERR
        {
            print("[D3] FAIL reason=vfs-delete-list\n");
            park();
        }
        print("[D3] client delete via server: PASS files=4\n");
    }

    /// The payload landed on `persist.bin`'s minted extent — distinct
    /// from D3B_PATTERN and CREATED_PATTERN, so a stale-content readback
    /// after the unmount/remount can never masquerade as a survived
    /// write. 96 bytes: the [48..96) span doubles as the canary range
    /// for the recreate's zero-fill (the recreated extent reuses the
    /// same tail LBA — a skipped zero-fill would surface these bytes).
    const PERSIST_PATTERN: &[u8; 96] =
        b"VERIDIAN-D3-PERSIST-0 0123456789abcdef0123456789abcdef VERIDIAN-D3-PERSIST-TAIL-0 0123456789abcd";

    /// The second payload — written to the RECREATED `persist.bin` (the
    /// same name at a new declared length), again distinct so the fresh
    /// extent's bytes can never be confused with the deleted file's.
    const RECREATE_PATTERN: &[u8; 48] = b"VERIDIAN-D3-RECREATED-0 fedcba987654321001234567";

    /// The grown table during the created-file persistence phase: the
    /// image's four entries plus `persist.bin` at its declared 512.
    const PERSIST_ENTRIES: [(&[u8], u64); 5] = [
        (b"hello.txt", 49),
        (b"about.txt", 57),
        (b"multisector.bin", 768),
        (b"scratch.bin", 512),
        (b"persist.bin", 512),
    ];

    /// Created-file persistence + recreate lifecycle, run after
    /// `mutation_ops` as the chain's last phase:
    ///
    /// a. CREATE `persist.bin` (512-byte declared extent — a distinct
    ///    name and payload from `created.bin`), land PERSIST_PATTERN,
    ///    SYNC.
    /// b. UNMOUNT → REMOUNT through the server: the mounted client —
    ///    handles, staged coverage, the in-memory table — dies; the
    ///    fresh mount re-probes the superblock off the device.
    /// c. On the NEW mount LIST must report five entries and STAT must
    ///    hit `persist.bin` with its minted attributes — the persisted
    ///    superblock carried the created entry, not just the live table.
    /// d. Read the full extent through a handle minted on the new mount
    ///    and byte-verify: pattern head + zero-fill tail.
    /// e. DELETE it, UNMOUNT → REMOUNT again: the shrunk table must
    ///    persist likewise — LIST back to the image's four and a STAT
    ///    miss on the fresh mount (the tombstone is the persisted
    ///    superblock's entry_count, not a live-table shadow).
    /// f. RECREATE `persist.bin` at byte_len 256: the delete left no
    ///    lingering tombstone, so the mint succeeds as a fresh tail
    ///    entry at the same LBA the deleted extent occupied. STAT must
    ///    report the NEW declared length and the readback's chunk
    ///    extent must be bounded by it (288 wire bytes for a 256-byte
    ///    file — a stale 512-byte entry would stream 528). The
    ///    zero-fill proves out: bytes [48..256) read zero even though
    ///    [48..96) held the deleted file's pattern tail. DELETE again
    ///    leaves the image at its four-entry ground truth; park clean.
    fn created_persistence(vfs_ep: u64) {
        let mut rx = [0u64; 16];

        // (a) CREATE + payload + SYNC — the superblock persist inside
        // create_entry lands the metadata before the mount cycles.
        let created = vfs_create(vfs_ep, "persist.bin", 512, &mut rx);
        if created != d3::D3_VFS_CREATE
            || rx[5] != 1
            || rx[6] != 512
            || rx[7] != u64::from(veridian_vfs_proto::FileType::File.raw())
            || rx[8] != 1
        {
            print("[D3] FAIL reason=vfs-persist-create\n");
            park();
        }
        if !vfs_write_file(vfs_ep, "persist.bin", PERSIST_PATTERN, &mut rx) {
            print("[D3] FAIL reason=vfs-persist-write\n");
            park();
        }
        if vfs_op(vfs_ep, d3::D3_VFS_SYNC, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-persist-sync\n");
            park();
        }

        // (b) UNMOUNT → REMOUNT — a created entry that only lived in the
        // mounted table is gone after this pair.
        if vfs_op(vfs_ep, d3::D3_VFS_UNMOUNT, &mut rx) != d3::D3_OP_DONE
            || vfs_op(vfs_ep, d3::D3_VFS_REMOUNT, &mut rx) != d3::D3_OP_DONE
        {
            print("[D3] FAIL reason=vfs-persist-cycle\n");
            park();
        }

        // (c) The remounted table carries the minted entry — LIST=5 and
        // a STAT hit reporting (512, file, writable).
        if !list_matches(vfs_ep, &PERSIST_ENTRIES) {
            print("[D3] FAIL reason=vfs-persist-list\n");
            park();
        }
        let hit = vfs_stat(vfs_ep, "persist.bin", &mut rx);
        if hit != d3::D3_VFS_STAT
            || rx[5] != 1
            || rx[6] != 512
            || rx[7] != u64::from(veridian_vfs_proto::FileType::File.raw())
            || rx[8] != 1
        {
            print("[D3] FAIL reason=vfs-persist-stat\n");
            park();
        }

        // (d) Byte-verify through a handle on the NEW mount — the bytes
        // come off the device, never the dropped mount's memory. The
        // chunk-extent buffer mirrors mutation_ops: a 512-byte file
        // streams 528 wire bytes, [528..560) stays 0xFF (overrun
        // canary).
        let mut extent = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        match vfs_read_file(vfs_ep, "persist.bin", &mut extent, &mut rx) {
            Ok(received)
                if received == 528
                    && extent[..PERSIST_PATTERN.len()] == *PERSIST_PATTERN
                    && extent[PERSIST_PATTERN.len()..512].iter().all(|&b| b == 0)
                    && extent[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-persist-readback\n");
                park();
            }
        }
        print("[D3] client persisted create: PASS files=5 bytes=512\n");

        // (e) DELETE, then UNMOUNT → REMOUNT again: the tombstone must
        // live in the persisted superblock — the fresh mount's table
        // answers LIST=4 and the STAT miss, not the dropped mount's.
        let deleted = vfs_delete(vfs_ep, "persist.bin", &mut rx);
        if deleted != d3::D3_VFS_DELETE || rx[5] != 1 || rx[6] != 512 || rx[8] != 1 {
            print("[D3] FAIL reason=vfs-persist-delete\n");
            park();
        }
        if vfs_op(vfs_ep, d3::D3_VFS_UNMOUNT, &mut rx) != d3::D3_OP_DONE
            || vfs_op(vfs_ep, d3::D3_VFS_REMOUNT, &mut rx) != d3::D3_OP_DONE
        {
            print("[D3] FAIL reason=vfs-persist-cycle2\n");
            park();
        }
        if !list_matches(vfs_ep, &IMAGE_ENTRIES)
            || vfs_stat(vfs_ep, "persist.bin", &mut rx) != d3::D3_OP_ERR
        {
            print("[D3] FAIL reason=vfs-persist-tombstone\n");
            park();
        }
        print("[D3] client persisted tombstone: PASS files=4 miss=err\n");

        // (f) RECREATE the same name at a NEW declared length — no
        // lingering tombstone blocks the mint, and the fresh tail entry
        // lands at the LBA the deleted extent abandoned. STAT reports
        // 256 (the persisted table carries the new length), and the
        // readback's padded stream extent (6 chunks = 288 wire bytes)
        // is bounded by the NEW length — a stale 512-byte table entry
        // would stream 528. The fresh zero-fill means [48..256) reads
        // zero despite the deleted file's pattern tail occupying
        // [48..96) of that same sector.
        let recreated = vfs_create(vfs_ep, "persist.bin", 256, &mut rx);
        if recreated != d3::D3_VFS_CREATE || rx[5] != 1 || rx[6] != 256 || rx[8] != 1 {
            print("[D3] FAIL reason=vfs-recreate\n");
            park();
        }
        let restat = vfs_stat(vfs_ep, "persist.bin", &mut rx);
        if restat != d3::D3_VFS_STAT || rx[5] != 1 || rx[6] != 256 {
            print("[D3] FAIL reason=vfs-recreate-stat\n");
            park();
        }
        if !vfs_write_file(vfs_ep, "persist.bin", RECREATE_PATTERN, &mut rx) {
            print("[D3] FAIL reason=vfs-recreate-write\n");
            park();
        }
        let mut extent = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        match vfs_read_file(vfs_ep, "persist.bin", &mut extent, &mut rx) {
            Ok(received)
                if received == 288
                    && extent[..RECREATE_PATTERN.len()] == *RECREATE_PATTERN
                    && extent[RECREATE_PATTERN.len()..256].iter().all(|&b| b == 0)
                    && extent[288..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-recreate-readback\n");
                park();
            }
        }
        let redeleted = vfs_delete(vfs_ep, "persist.bin", &mut rx);
        if redeleted != d3::D3_VFS_DELETE || rx[5] != 1 || rx[6] != 256 || rx[8] != 1 {
            print("[D3] FAIL reason=vfs-recreate-delete\n");
            park();
        }
        // Closing verify: the chain leaves the image at its four-entry
        // ground truth — the deleted name resolves nowhere.
        if !list_matches(vfs_ep, &IMAGE_ENTRIES)
            || vfs_stat(vfs_ep, "persist.bin", &mut rx) != d3::D3_OP_ERR
        {
            print("[D3] FAIL reason=vfs-recreate-list\n");
            park();
        }
        print("[D3] client persisted recreate: PASS bytes=256 files=4\n");
    }

    /// Reopen/write-in-place + open-handle semantics — the chain's last
    /// phase, run after `created_persistence` leaves the image at its
    /// four-entry ground truth. The phase mints `sem.bin` (512 B
    /// declared extent) and removes it again before returning.
    ///
    /// a. WRITE boundary is the declared byte_len — byte-exact: a 513 B
    ///    commit on the 512 B entry refuses ERR and lands nothing (the
    ///    minted extent still reads all-zero); a commit at exactly
    ///    byte_len commits — the length never grows, STAT stays 512.
    /// b. Reopen(WRITE) is write-in-place at offset 0 — the fixed
    ///    layout has no truncate at all: OPEN carrying the TRUNC,
    ///    APPEND, or CREATE flag bits refuses ERR outright, and a
    ///    shorter second write leaves the previous extent readable
    ///    past the new prefix (the tail is retained content, not a
    ///    leak — no logical shrink exists for it to escape).
    /// c. The open-handle table pins at D1_MAX_OPEN_HANDLES (16):
    ///    the 17th simultaneous open answers ERR, and closing one slot
    ///    refills cleanly.
    /// d. Handles are independent: two live READ handles keep
    ///    per-handle offsets (interleaved reads return each stream's
    ///    own bytes), and two live WRITE handles land their staged
    ///    streams in their own extents — while the single global stage
    ///    still refuses a commit that outruns staged coverage (a
    ///    stream switched mid-flight: staged 48 < len 96 → ERR, and
    ///    nothing lands in either file).
    /// e. DELETE-busy: a live handle on the victim refuses the delete
    ///    (Busy → ERR), keeps reading consistent bytes afterward, and
    ///    the delete succeeds once the handle closes — leaving the
    ///    image at its four-entry ground truth.
    /// Filesystem semantics over the same wire — five phases, each its
    /// own function. The ring-3 stack is one page plus a guard page
    /// (auto-provisioned), so no single frame may carry every phase's
    /// staging, readback, and truth buffers at once; the marker order
    /// below is the append order the smoke profile expects.
    fn semantics_ops(vfs_ep: u64) {
        semantics_boundary(vfs_ep);
        semantics_reopen(vfs_ep);
        semantics_handle_bound(vfs_ep);
        semantics_isolation(vfs_ep);
        semantics_delete_busy(vfs_ep);
    }

    /// (a) Byte-exact write ceiling: CREATE `sem.bin` (512 B, tail
    /// entry), then prove a 513-byte commit refuses ERR and lands
    /// nothing — the extent is still the create's zero-fill — while a
    /// commit of exactly byte_len lands whole. Position-tagged fills
    /// mean a landed prefix could never hide as zeros, and later phases
    /// re-derive the same formula instead of keeping the pattern live.
    #[inline(never)]
    fn semantics_boundary(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let write_flags = u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw());

        // CREATE the phase's scratch entry — the tagged reply reports it.
        let created = vfs_create(vfs_ep, "sem.bin", 512, &mut rx);
        if created != d3::D3_VFS_CREATE
            || rx[5] != 1
            || rx[6] != 512
            || rx[7] != u64::from(veridian_vfs_proto::FileType::File.raw())
            || rx[8] != 1
        {
            print("[D3] FAIL reason=vfs-sem-create\n");
            park();
        }

        let sem_w = vfs_open(vfs_ep, "sem.bin", write_flags, &mut rx);
        if sem_w == d3::D3_OP_ERR || sem_w >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-sem-open-w\n");
            park();
        }
        // One work buffer serves every staging/readback step of this
        // phase — the 4 KiB ring-3 stack cannot carry per-step arrays.
        let mut work = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        for (i, b) in work[..513].iter_mut().enumerate() {
            *b = (i as u8) ^ 0xC3;
        }
        if !send_wchunks(vfs_ep, &work[..513]) {
            print("[D3] FAIL reason=vfs-sem-over-chunk\n");
            park();
        }
        if vfs_write_commit(vfs_ep, sem_w, 513, &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-sem-over-commit\n");
            park();
        }
        if vfs_close(vfs_ep, sem_w, &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-sem-over-close\n");
            park();
        }
        for b in work.iter_mut() {
            *b = 0xFF;
        }
        match vfs_read_file(vfs_ep, "sem.bin", &mut work, &mut rx) {
            Ok(received)
                if received == 528
                    && work[..512].iter().all(|&b| b == 0)
                    && work[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-sem-over-landed\n");
                park();
            }
        }
        // The boundary itself commits: exactly byte_len lands whole.
        // The fill is position-tagged (`b[i] = i ^ 0xA5`) so the later
        // readbacks can prove the retained tail byte-for-byte without
        // carrying this buffer out of frame.
        for (i, b) in work[..512].iter_mut().enumerate() {
            *b = (i as u8) ^ 0xA5;
        }
        if !vfs_write_file(vfs_ep, "sem.bin", &work[..512], &mut rx) {
            print("[D3] FAIL reason=vfs-sem-fill-write\n");
            park();
        }
        let hit = vfs_stat(vfs_ep, "sem.bin", &mut rx);
        if hit != d3::D3_VFS_STAT || rx[5] != 1 || rx[6] != 512 {
            print("[D3] FAIL reason=vfs-sem-boundary-stat\n");
            park();
        }
        print("[D3] client write-boundary: PASS len512=done len513=err\n");
    }

    /// (b) There is no truncate on this wire: the flag bits that would
    /// mean create/truncate/append are format-level rejections on ANY
    /// entry, so an open for write can only ever be write-in-place at
    /// offset 0. A shorter payload leaves the previous tail READABLE:
    /// the declared length never shrank, so bytes [32..512) must be the
    /// retained fill from phase (a), position-exact.
    #[inline(never)]
    fn semantics_reopen(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let write_flags = u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw());
        let trunc_flags = write_flags | u64::from(veridian_vfs_proto::OpenFlags::TRUNC.raw());
        let append_flags = write_flags | u64::from(veridian_vfs_proto::OpenFlags::APPEND.raw());
        let create_flags = write_flags | u64::from(veridian_vfs_proto::OpenFlags::CREATE.raw());
        if vfs_open(vfs_ep, "sem.bin", trunc_flags, &mut rx) != d3::D3_OP_ERR
            || vfs_open(vfs_ep, "sem.bin", append_flags, &mut rx) != d3::D3_OP_ERR
            || vfs_open(vfs_ep, "sem.bin", create_flags, &mut rx) != d3::D3_OP_ERR
        {
            print("[D3] FAIL reason=vfs-sem-flag-open\n");
            park();
        }
        // A plain WRITE reopen overwrites from offset 0 — `i ^ 0x5A`
        // for 32 bytes.
        let mut shrt = [0u8; 32];
        for (i, b) in shrt.iter_mut().enumerate() {
            *b = (i as u8) ^ 0x5A;
        }
        if !vfs_write_file(vfs_ep, "sem.bin", &shrt, &mut rx) {
            print("[D3] FAIL reason=vfs-sem-reopen-write\n");
            park();
        }
        let mut extent = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        match vfs_read_file(vfs_ep, "sem.bin", &mut extent, &mut rx) {
            Ok(received)
                if received == 528
                    && extent[..32] == shrt[..]
                    && extent[32..512]
                        .iter()
                        .enumerate()
                        .all(|(i, &b)| b == ((32 + i) as u8) ^ 0xA5)
                    && extent[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-sem-reopen-readback\n");
                park();
            }
        }
        let hit = vfs_stat(vfs_ep, "sem.bin", &mut rx);
        if hit != d3::D3_VFS_STAT || rx[5] != 1 || rx[6] != 512 {
            print("[D3] FAIL reason=vfs-sem-reopen-stat\n");
            park();
        }
        print("[D3] client reopen-write: PASS bytes=512 tail=kept\n");
    }

    /// (c) The handle table pins at 16: opens 1..16 succeed, the 17th
    /// answers the clean ERR, and a close frees the slot for a
    /// successful refill.
    #[inline(never)]
    fn semantics_handle_bound(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let read_flags = u64::from(veridian_vfs_proto::OpenFlags::READ.raw());
        let mut handles = [0u64; 16];
        for slot in handles.iter_mut() {
            *slot = vfs_open(vfs_ep, "sem.bin", read_flags, &mut rx);
            if *slot == d3::D3_OP_ERR || *slot >= u64::MAX - 2 {
                print("[D3] FAIL reason=vfs-sem-open16\n");
                park();
            }
        }
        if vfs_open(vfs_ep, "sem.bin", read_flags, &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-sem-open17\n");
            park();
        }
        if vfs_close(vfs_ep, handles[0], &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-sem-close-slot\n");
            park();
        }
        handles[0] = vfs_open(vfs_ep, "sem.bin", read_flags, &mut rx);
        if handles[0] == d3::D3_OP_ERR || handles[0] >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-sem-refill\n");
            park();
        }
        for slot in handles.iter() {
            if vfs_close(vfs_ep, *slot, &mut rx) != 0 {
                print("[D3] FAIL reason=vfs-sem-close16\n");
                park();
            }
        }
        print("[D3] client handle-bound: PASS max=16 refill=ok\n");
    }

    /// (d) Two live handles are independent streams: interleaved reads
    /// keep per-handle offsets, and staged write streams land in the
    /// committing handle's own extent. The stage is global — a commit
    /// that outruns its staged coverage refuses (a stream switched
    /// mid-flight can never land short bytes).
    #[inline(never)]
    fn semantics_isolation(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let write_flags = u64::from(veridian_vfs_proto::OpenFlags::WRITE.raw());
        let read_flags = u64::from(veridian_vfs_proto::OpenFlags::READ.raw());

        let ra = vfs_open(vfs_ep, "multisector.bin", read_flags, &mut rx);
        let rb = vfs_open(vfs_ep, "hello.txt", read_flags, &mut rx);
        if ra == d3::D3_OP_ERR || ra >= u64::MAX - 2 || rb == d3::D3_OP_ERR || rb >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-sem-open-pair\n");
            park();
        }
        // read r_a [0..48), r_b [0..48), then r_a again — a shared or
        // cross-charged offset would serve [96..144), not [48..96).
        let truth = unsafe { &*(&raw const CLIENT_TRUTH) };
        const HELLO_CONTENT: &[u8; 49] = b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n";
        let mut first_a = [0u8; 48];
        let mut first_b = [0u8; 48];
        let mut second_a = [0u8; 48];
        let interleaved_ok = vfs_read(vfs_ep, ra, &mut first_a, &mut rx) == Ok(48)
            && first_a[..] == truth[..48]
            && vfs_read(vfs_ep, rb, &mut first_b, &mut rx) == Ok(48)
            && first_b[..] == HELLO_CONTENT[..48]
            && vfs_read(vfs_ep, ra, &mut second_a, &mut rx) == Ok(48)
            && second_a[..] == truth[48..96];
        if !interleaved_ok {
            print("[D3] FAIL reason=vfs-sem-offsets\n");
            park();
        }
        if vfs_close(vfs_ep, ra, &mut rx) != 0 || vfs_close(vfs_ep, rb, &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-sem-close-pair\n");
            park();
        }

        // Two live WRITE handles on two files: the full stream commits
        // into sem.bin through h_a; a partial stream switched to h_b's
        // commit len fails the coverage gate and lands nothing; the
        // drained stage then takes a fresh stream into scratch.bin.
        let ha = vfs_open(vfs_ep, "sem.bin", write_flags, &mut rx);
        let hb = vfs_open(vfs_ep, "scratch.bin", write_flags, &mut rx);
        if ha == d3::D3_OP_ERR || ha >= u64::MAX - 2 || hb == d3::D3_OP_ERR || hb >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-sem-open-wpair\n");
            park();
        }
        let mut iso_a = [0u8; 96];
        for (i, b) in iso_a.iter_mut().enumerate() {
            *b = (i as u8) ^ 0x33;
        }
        if !send_wchunks(vfs_ep, &iso_a) {
            print("[D3] FAIL reason=vfs-sem-isoa-chunk\n");
            park();
        }
        if vfs_write_commit(vfs_ep, ha, iso_a.len() as u64, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-sem-isoa-commit\n");
            park();
        }
        // The refused commit must land NOTHING in scratch.bin. Snapshot
        // the file before the mid-flight stream — earlier phases may
        // already have rewritten it — then compare byte-for-byte after.
        let mut work = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        let mut snap = [0u8; 512 + 64];
        let snap_len = match vfs_read_file(vfs_ep, "scratch.bin", &mut work, &mut rx) {
            Ok(received) if received <= snap.len() => {
                snap[..received].copy_from_slice(&work[..received]);
                received
            }
            _ => {
                print("[D3] FAIL reason=vfs-sem-switch-snap
");
                park();
            }
        };
        // Mid-flight-switched stream: 48 bytes stage for h_b's file but
        // the commit asks for 96 — coverage refuses (48 < 96) and the
        // stage drains. Neither file may change.
        let mut iso_b = [0u8; 48];
        for (i, b) in iso_b.iter_mut().enumerate() {
            *b = (i as u8) ^ 0x66;
        }
        if !send_wchunks(vfs_ep, &iso_b) {
            print("[D3] FAIL reason=vfs-sem-isob-chunk\n");
            park();
        }
        if vfs_write_commit(vfs_ep, hb, 96, &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-sem-switch-commit\n");
            park();
        }
        let post = match vfs_read_file(vfs_ep, "scratch.bin", &mut work, &mut rx) {
            Ok(received) => received,
            _ => {
                print("[D3] FAIL reason=vfs-sem-switch-landed
");
                park();
            }
        };
        if post != snap_len || work[..post] != snap[..post] {
            print("[D3] FAIL reason=vfs-sem-switch-landed
");
            park();
        }
        // The drained stage takes the fresh stream whole: h_b's 48
        // bytes land in scratch.bin at the handle's offset — still 0,
        // since the refused commit never advanced it — so [0..48)
        // carries iso_b.
        if !send_wchunks(vfs_ep, &iso_b) {
            print("[D3] FAIL reason=vfs-sem-isob-rechunk\n");
            park();
        }
        if vfs_write_commit(vfs_ep, hb, iso_b.len() as u64, &mut rx) != d3::D3_OP_DONE {
            print("[D3] FAIL reason=vfs-sem-isob-commit\n");
            park();
        }
        if vfs_close(vfs_ep, ha, &mut rx) != 0 || vfs_close(vfs_ep, hb, &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-sem-close-wpair\n");
            park();
        }
        // Byte-exact readback of both files: sem.bin holds iso_a's 96
        // bytes then the retained fill tail (`pos ^ 0xA5`); scratch.bin
        // holds iso_b then zeros. Nothing crossed handles.
        for b in work.iter_mut() {
            *b = 0xFF;
        }
        match vfs_read_file(vfs_ep, "sem.bin", &mut work, &mut rx) {
            Ok(received)
                if received == 528
                    && work[..96] == iso_a[..]
                    && work[96..512]
                        .iter()
                        .enumerate()
                        .all(|(i, &b)| b == ((96 + i) as u8) ^ 0xA5)
                    && work[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-sem-isoa-readback\n");
                park();
            }
        }
        for b in work.iter_mut() {
            *b = 0xFF;
        }
        match vfs_read_file(vfs_ep, "scratch.bin", &mut work, &mut rx) {
            Ok(received)
                if received == 528
                    && work[..48] == iso_b[..]
                    && work[48..512].iter().all(|&b| b == 0)
                    && work[528..].iter().all(|&b| b == 0xFF) => {}
            _ => {
                print("[D3] FAIL reason=vfs-sem-isob-readback\n");
                park();
            }
        }
        print("[D3] client stream-isolation: PASS files=2 gate=err\n");
    }

    /// (e) DELETE on a live-handled victim refuses (Busy → ERR); the
    /// open handle still reads consistent bytes — the entry never
    /// moved — and the delete succeeds once the handle closes.
    #[inline(never)]
    fn semantics_delete_busy(vfs_ep: u64) {
        let mut rx = [0u64; 16];
        let read_flags = u64::from(veridian_vfs_proto::OpenFlags::READ.raw());
        let hdel = vfs_open(vfs_ep, "sem.bin", read_flags, &mut rx);
        if hdel == d3::D3_OP_ERR || hdel >= u64::MAX - 2 {
            print("[D3] FAIL reason=vfs-sem-open-del\n");
            park();
        }
        if vfs_delete(vfs_ep, "sem.bin", &mut rx) != d3::D3_OP_ERR {
            print("[D3] FAIL reason=vfs-sem-delete-busy\n");
            park();
        }
        // Post-refusal consistency: the live handle reads the entry's
        // current content — iso_a's head (`i ^ 0x33`) + the retained
        // fill tail (`pos ^ 0xA5`) — undisturbed by the refused delete.
        let mut extent = [0xFFu8; 512 + d3::D3_CHUNK_BYTES];
        let held_ok = vfs_read(vfs_ep, hdel, &mut extent, &mut rx) == Ok(528)
            && extent[..96]
                .iter()
                .enumerate()
                .all(|(i, &b)| b == (i as u8) ^ 0x33)
            && extent[96..512]
                .iter()
                .enumerate()
                .all(|(i, &b)| b == ((96 + i) as u8) ^ 0xA5)
            && extent[528..].iter().all(|&b| b == 0xFF);
        if !held_ok {
            print("[D3] FAIL reason=vfs-sem-busy-readback\n");
            park();
        }
        if vfs_close(vfs_ep, hdel, &mut rx) != 0 {
            print("[D3] FAIL reason=vfs-sem-close-del\n");
            park();
        }
        let deleted = vfs_delete(vfs_ep, "sem.bin", &mut rx);
        if deleted != d3::D3_VFS_DELETE || rx[5] != 1 || rx[6] != 512 || rx[8] != 1 {
            print("[D3] FAIL reason=vfs-sem-delete\n");
            park();
        }
        if !list_matches(vfs_ep, &IMAGE_ENTRIES)
            || vfs_stat(vfs_ep, "sem.bin", &mut rx) != d3::D3_OP_ERR
        {
            print("[D3] FAIL reason=vfs-sem-delete-list\n");
            park();
        }
        print("[D3] client delete-busy: PASS open=err closed=ok\n");
    }

    /// The `blk` provider server thread: a pure RECV+SEND loop (no
    /// reply-chain machinery — a gone or mid-send requester can never
    /// wedge it). One device request per range (the D3a streaming), the
    /// IPC carries the range in 8-word chunks.
    #[unsafe(no_mangle)]
    pub extern "C" fn provider_server() -> ! {
        let mut out = [0u64; 16];
        loop {
            let w0 = recv_words(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, 0);
            let target = unsafe { REQUESTER_EP };
            match w0 {
                d3::D3_OP_HELLO => {
                    // cap_slots[0] lands at out[13].
                    unsafe {
                        REQUESTER_EP = out[13];
                    }
                    print("[D3] provider hello ok\n");
                }
                d3::D3_OP_LOAD_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    let byte_len = count as usize * 512;
                    let has_driver = unsafe { (*(&raw const PROVIDER_DRIVER)).is_some() };
                    let ok = byte_len <= 2048
                        && unsafe {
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
                        if byte_len > 2048 {
                            print("[D3] provider range over-large\n");
                        } else if !has_driver {
                            print("[D3] provider no driver\n");
                        } else {
                            print("[D3] provider read err\n");
                        }
                        send_one(target, d3::D3_OP_ERR);
                    }
                }
                d3::D3_OP_STORE_CHUNK => {
                    let off = out[5] as usize;
                    if off + d3::D3_CHUNK_BYTES <= d3::D3_VFS_STAGE_PADDED {
                        let stage = unsafe { &mut *(&raw mut PROVIDER_STAGE) };
                        for i in 0..d3::D3_CHUNK_DATA_WORDS {
                            let word = out[6 + i];
                            stage[off + i * 8..off + i * 8 + 8]
                                .copy_from_slice(&word.to_le_bytes());
                        }
                    }
                }
                d3::D3_OP_STORE_RANGE => {
                    let lba = out[5];
                    let count = out[6];
                    let byte_len = count as usize * 512;
                    let ok = byte_len <= 2048
                        && unsafe {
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
                    send_one(target, if ok { d3::D3_OP_DONE } else { d3::D3_OP_ERR });
                }
                _ => {
                    print("[D3] provider unknown op\n");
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
            // Provider ranges are 512-multiples, but the zero-pad tail
            // still goes through pack_chunk_words — same partial-word
            // discipline as every other sender on this wire.
            let end = core::cmp::min(off + d3::D3_CHUNK_BYTES, data.len());
            msg[2..8].copy_from_slice(&d3::pack_chunk_words(&data[off..end]));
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
    /// words). Returns the received word0 (rax); IPC errors ride the top
    /// of the u64 range — MAX (generic), MAX-1 (SYS_ERR_IPC_TIMEOUT),
    /// MAX-2 (SYS_ERR_IPC_COPYOUT).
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

    /// Hex dump of one u64 (serial-only diagnostic aid, failure paths).
    fn print_hex(v: u64) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut buf = [0u8; 18];
        buf[0] = b'0';
        buf[1] = b'x';
        for i in 0..16 {
            buf[2 + i] = HEX[((v >> (60 - i * 4)) & 0xf) as usize];
        }
        print(unsafe { core::str::from_utf8_unchecked(&buf) });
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
