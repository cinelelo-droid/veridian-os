//! virtio-net (modern PCI) driver over broker-delivered caps only.
//!
//! * MMIO: the `IoMem` page caps of the claim, mapped at [`MMIO_VADDR`];
//! * DMA: one window of frames this domain owns, mapped into the NIC's
//!   IOMMU domain by `SYS_VIRTIO_DMA_MAP` (the kernel authorizes exactly
//!   that range);
//! * IRQ: none. The rings are polled and the device is told not to raise
//!   any.
//!
//! Queue 0 is armed through `SYS_VIRTIO_SETUP_QUEUE`, so the kernel's armed
//! record (its handle for draining the device) stays truthful. That record
//! has one slot, so queue 1 is programmed through the claimed MMIO window;
//! the IOMMU bounds what either ring can reach.
//!
//! Everything the device writes is untrusted: ring indexes, buffer ids and
//! lengths are range-checked, and a frame is copied out of DMA memory once
//! before anything parses it.

use core::sync::atomic::{fence, Ordering};

use libveridian::ddenv::{DdenvDevice, DdenvMmio, DDENV_SLOT_NONE};
use libveridian::syscalls::{
    device_cfg_read, retype, virtio_dma_map, virtio_setup_queue, vspace_map_frame, yield_now,
};
use libveridian::types::CapType;
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::time::Instant;
use veridian_net_core::stack::DeviceStats;
use veridian_shared::netd_contract::*;
use veridian_shared::syscall_abi::FRAME_MAP_WRITE;

const MMIO_VADDR: u64 = 0x4020_0000;
/// Largest register window mapped (QEMU's BAR4 is 16 KiB).
const MMIO_MAX_PAGES: u64 = 16;
/// Own-CNode slots for the DMA frames: above the claim window (64..72)
/// and the service band (96..104).
const DMA_BLOCK_SLOT: u64 = 127;
const DMA_FRAME_SLOT: u64 = 128;
const DMA_PAGES: u64 = NETD_DMA_WINDOW_LEN / 4096;
/// 64 KiB: the smallest power of two holding the window.
const DMA_BLOCK_BITS: u64 = 16;
const _: () = assert!(NETD_DMA_WINDOW_LEN <= 1 << DMA_BLOCK_BITS);

const PCI_CAP_VENDOR: u8 = 0x09;
const CFG_COMMON: u8 = 1;
const CFG_NOTIFY: u8 = 2;
const CFG_DEVICE: u8 = 4;

// Common configuration offsets (VirtIO 4.1.4.3).
const C_DEV_FEAT_SEL: u64 = 0;
const C_DEV_FEAT: u64 = 4;
const C_DRV_FEAT_SEL: u64 = 8;
const C_DRV_FEAT: u64 = 12;
const C_STATUS: u64 = 20;
const C_QUEUE_SEL: u64 = 22;
const C_QUEUE_SIZE: u64 = 24;
const C_QUEUE_ENABLE: u64 = 28;
const C_QUEUE_NOTIFY_OFF: u64 = 30;
const C_QUEUE_DESC: u64 = 32;
const C_QUEUE_DRIVER: u64 = 40;
const C_QUEUE_DEVICE: u64 = 48;
const COMMON_LEN: u64 = 56;

const S_ACK: u8 = 1;
const S_DRIVER: u8 = 2;
const S_DRIVER_OK: u8 = 4;
const S_FEATURES_OK: u8 = 8;
const S_NEEDS_RESET: u8 = 64;

// Feature bits, low and high dword. No offloads, no mergeable buffers: one
// frame per buffer and full checksums are what the parsers expect.
const F_MAC: u32 = 1 << 5;
const F_STATUS: u32 = 1 << 16;
const FH_VERSION_1: u32 = 1 << 0;
const FH_ACCESS_PLATFORM: u32 = 1 << 1;

const DESC_F_WRITE: u16 = 2;
const AVAIL_F_NO_INTERRUPT: u16 = 1;

const QSIZE: u16 = NETD_QUEUE_SIZE;
const HDR: usize = NETD_VIRTIO_NET_HDR_LEN as usize;

/// A mapped register region, bounds-checked per access.
#[derive(Clone, Copy)]
struct Region {
    base: u64,
    len: u64,
}

impl Region {
    fn ptr<T>(&self, off: u64) -> Option<*mut T> {
        let end = off.checked_add(core::mem::size_of::<T>() as u64)?;
        (end <= self.len).then_some((self.base + off) as *mut T)
    }
    fn read<T: Copy + Default>(&self, off: u64) -> T {
        match self.ptr::<T>(off) {
            // SAFETY: inside a live, uncached mapping of the claimed BAR.
            Some(p) => unsafe { core::ptr::read_volatile(p) },
            None => T::default(),
        }
    }
    fn write<T>(&self, off: u64, v: T) {
        if let Some(p) = self.ptr::<T>(off) {
            // SAFETY: as in `read`.
            unsafe { core::ptr::write_volatile(p, v) }
        }
    }
}

// DMA window accessors. Offsets are contract constants plus indexes
// already reduced below the queue size.
fn dma_read<T: Copy>(off: u64) -> T {
    // SAFETY: `off` stays inside the mapped window (contract layout).
    unsafe { core::ptr::read_volatile((NETD_DMA_IOVA_BASE + off) as *const T) }
}
fn dma_write<T>(off: u64, v: T) {
    // SAFETY: as in `dma_read`.
    unsafe { core::ptr::write_volatile((NETD_DMA_IOVA_BASE + off) as *mut T, v) }
}

struct Ring {
    desc: u64,
    avail: u64,
    used: u64,
    next_avail: u16,
    seen_used: u16,
    /// Descriptors the device currently owns.
    posted: u16,
}

impl Ring {
    fn new(desc: u64, avail: u64, used: u64) -> Self {
        Self { desc, avail, used, next_avail: 0, seen_used: 0, posted: 0 }
    }

    fn post(&mut self, id: u16, buf_off: u64, len: u32, flags: u16) {
        let d = self.desc + id as u64 * 16;
        dma_write(d, NETD_DMA_IOVA_BASE + buf_off);
        dma_write(d + 8, len);
        dma_write(d + 12, flags);
        dma_write(d + 14, 0u16);
        dma_write(self.avail + 4 + (self.next_avail % QSIZE) as u64 * 2, id);
        self.next_avail = self.next_avail.wrapping_add(1);
        self.posted |= 1 << id;
        fence(Ordering::SeqCst);
        dma_write(self.avail + 2, self.next_avail);
        fence(Ordering::SeqCst);
    }

    /// Next completion as `(id, len)`. `Err` when the device's ring state
    /// is impossible.
    fn take_used(&mut self) -> Result<Option<(u16, u32)>, ()> {
        let idx: u16 = dma_read(self.used + 2);
        let ready = idx.wrapping_sub(self.seen_used);
        if ready == 0 {
            return Ok(None);
        }
        if ready > QSIZE {
            return Err(());
        }
        fence(Ordering::SeqCst);
        let e = self.used + 4 + (self.seen_used % QSIZE) as u64 * 8;
        let (id, len): (u32, u32) = (dma_read(e), dma_read(e + 4));
        self.seen_used = self.seen_used.wrapping_add(1);
        if id >= QSIZE as u32 || self.posted & (1 << id) == 0 {
            return Err(());
        }
        self.posted &= !(1 << id);
        Ok(Some((id as u16, len)))
    }
}

pub struct Nic {
    common: Region,
    device: Region,
    rx_bell: (Region, u64),
    tx_bell: (Region, u64),
    rx: Ring,
    tx: Ring,
    rx_frame: [u8; NETD_FRAME_MAX],
    tx_frame: [u8; NETD_FRAME_MAX],
    mac: [u8; 6],
    broken: bool,
    rx_frames: u64,
    tx_frames: u64,
    rx_dropped: u64,
}

struct Cap {
    bar: u8,
    offset: u64,
    len: u64,
}

/// Find a virtio vendor capability; returns its config-space offset too.
fn find_cap(handle: u64, cfg_type: u8) -> Option<(Cap, u64)> {
    let mut at = u64::from(device_cfg_read(handle, 0x34).ok()? & 0xFC);
    // 48 capabilities fill the 192 bytes after the header; the bound also
    // ends a looping list.
    for _ in 0..48 {
        if at < 0x40 {
            return None;
        }
        let dw0 = device_cfg_read(handle, at).ok()?;
        let bytes = dw0.to_le_bytes();
        if bytes[0] == PCI_CAP_VENDOR && bytes[3] == cfg_type {
            let cap = Cap {
                bar: device_cfg_read(handle, at + 4).ok()? as u8,
                offset: device_cfg_read(handle, at + 8).ok()?.into(),
                len: device_cfg_read(handle, at + 12).ok()?.into(),
            };
            return Some((cap, at));
        }
        at = u64::from(bytes[1] & 0xFC);
    }
    None
}

/// Physical base of a memory BAR.
fn bar_base(handle: u64, bar: u8) -> Option<u64> {
    if bar > 5 {
        return None;
    }
    let reg = 0x10 + bar as u64 * 4;
    let lo = device_cfg_read(handle, reg).ok()?;
    if lo & 1 != 0 {
        return None;
    }
    let hi = if lo & 0b110 == 0b100 && bar < 5 {
        device_cfg_read(handle, reg + 4).ok()?
    } else {
        0
    };
    Some((hi as u64) << 32 | (lo & !0xF) as u64)
}

/// Map the claimed register window whose base is `phys`.
fn map_window(windows: &[DdenvMmio], phys: u64) -> Result<Region, &'static str> {
    let w = windows.iter().find(|w| w.phys_base == phys).ok_or("bar-unclaimed")?;
    let pages = w.len / 4096;
    // One 4 KiB cap per page; a larger chunk is not mappable piecemeal.
    if pages == 0 || pages > MMIO_MAX_PAGES || w.chunk_count as u64 != pages {
        return Err("bar-shape");
    }
    for i in 0..pages {
        if vspace_map_frame(w.cap_slot as u64 + i, MMIO_VADDR + i * 4096, FRAME_MAP_WRITE) != 0 {
            return Err("bar-map");
        }
    }
    Ok(Region { base: MMIO_VADDR, len: pages * 4096 })
}

fn sub(window: Region, cap: &Cap, min: u64) -> Result<Region, &'static str> {
    let end = cap.offset.checked_add(cap.len).ok_or("cap-range")?;
    if cap.len < min || end > window.len {
        return Err("cap-range");
    }
    Ok(Region { base: window.base + cap.offset, len: cap.len })
}

fn map_dma_window(handle: u64) -> Result<(), &'static str> {
    // The window must be physically contiguous (SYS_VIRTIO_DMA_MAP
    // verifies). Slot 1 is an Untyped init also carves from, so take one
    // private block out of it and cut the frames from that.
    if retype(1, DMA_BLOCK_SLOT, CapType::Untyped as u64, DMA_BLOCK_BITS, 1) == u64::MAX {
        return Err("dma-block");
    }
    for i in 0..DMA_PAGES {
        if retype(DMA_BLOCK_SLOT, DMA_FRAME_SLOT + i, CapType::Frame as u64, 12, 1) == u64::MAX {
            return Err("dma-frame");
        }
        let va = NETD_DMA_IOVA_BASE + i * 4096;
        if vspace_map_frame(DMA_FRAME_SLOT + i, va, FRAME_MAP_WRITE) != 0 {
            return Err("dma-map-self");
        }
        // SAFETY: the page was just mapped writable and is ours alone.
        unsafe { core::ptr::write_bytes(va as *mut u8, 0, 4096) };
    }
    match virtio_dma_map(handle, NETD_DMA_IOVA_BASE, NETD_DMA_WINDOW_LEN, 3) {
        Ok(iova) if iova == NETD_DMA_IOVA_BASE => Ok(()),
        _ => Err("dma-map"),
    }
}

impl Nic {
    pub fn init(dev: &DdenvDevice) -> Result<Nic, &'static str> {
        if dev.handle_slot == DDENV_SLOT_NONE {
            return Err("no-device-handle");
        }
        let handle = dev.handle_slot as u64;
        let id = device_cfg_read(handle, 0).map_err(|_| "config-read")?;
        if id != (NETD_PCI_DEVICE as u32) << 16 | NETD_PCI_VENDOR as u32 {
            return Err("not-virtio-net");
        }
        let (common_cap, _) = find_cap(handle, CFG_COMMON).ok_or("no-common-cfg")?;
        let (notify_cap, notify_at) = find_cap(handle, CFG_NOTIFY).ok_or("no-notify-cfg")?;
        let (device_cap, _) = find_cap(handle, CFG_DEVICE).ok_or("no-device-cfg")?;
        if notify_cap.bar != common_cap.bar || device_cap.bar != common_cap.bar {
            return Err("split-bars");
        }
        let multiplier = device_cfg_read(handle, notify_at + 16).map_err(|_| "config-read")? as u64;
        let windows = dev.mmio.get(..dev.mmio_count as usize).ok_or("mmio-count")?;
        let window = map_window(windows, bar_base(handle, common_cap.bar).ok_or("bar")?)?;
        let common = sub(window, &common_cap, COMMON_LEN)?;
        let notify = sub(window, &notify_cap, 2)?;
        let device = sub(window, &device_cap, 8)?;

        map_dma_window(handle)?;

        reset(common)?;
        common.write(C_STATUS, S_ACK);
        common.write(C_STATUS, S_ACK | S_DRIVER);
        let offered = |sel: u32| {
            common.write(C_DEV_FEAT_SEL, sel);
            common.read::<u32>(C_DEV_FEAT)
        };
        let (lo, hi) = (offered(0), offered(1));
        // Without ACCESS_PLATFORM the device would bypass the IOMMU.
        if hi & (FH_VERSION_1 | FH_ACCESS_PLATFORM) != FH_VERSION_1 | FH_ACCESS_PLATFORM {
            return Err("no-iommu-platform");
        }
        if lo & F_MAC == 0 {
            return Err("no-mac");
        }
        common.write(C_DRV_FEAT_SEL, 0u32);
        common.write(C_DRV_FEAT, lo & (F_MAC | F_STATUS));
        common.write(C_DRV_FEAT_SEL, 1u32);
        common.write(C_DRV_FEAT, FH_VERSION_1 | FH_ACCESS_PLATFORM);
        common.write(C_STATUS, S_ACK | S_DRIVER | S_FEATURES_OK);
        if common.read::<u8>(C_STATUS) & S_FEATURES_OK == 0 {
            return Err("features-refused");
        }

        for avail in [NETD_RX_AVAIL_OFF, NETD_TX_AVAIL_OFF] {
            dma_write(avail, AVAIL_F_NO_INTERRUPT);
        }
        for q in [NETD_RX_QUEUE, NETD_TX_QUEUE] {
            common.write(C_QUEUE_SEL, q);
            if common.read::<u16>(C_QUEUE_SIZE) < QSIZE {
                return Err("queue-size");
            }
        }
        virtio_setup_queue(
            handle,
            NETD_RX_QUEUE,
            QSIZE,
            NETD_DMA_IOVA_BASE + NETD_RX_DESC_OFF,
            NETD_DMA_IOVA_BASE + NETD_RX_AVAIL_OFF,
            NETD_DMA_IOVA_BASE + NETD_RX_USED_OFF,
        )
        .map_err(|_| "rx-queue")?;
        common.write(C_QUEUE_SEL, NETD_TX_QUEUE);
        common.write(C_QUEUE_SIZE, QSIZE);
        common.write(C_QUEUE_DESC, NETD_DMA_IOVA_BASE + NETD_TX_DESC_OFF);
        common.write(C_QUEUE_DRIVER, NETD_DMA_IOVA_BASE + NETD_TX_AVAIL_OFF);
        common.write(C_QUEUE_DEVICE, NETD_DMA_IOVA_BASE + NETD_TX_USED_OFF);
        common.write(C_QUEUE_ENABLE, 1u16);

        let bell = |q: u16| {
            common.write(C_QUEUE_SEL, q);
            let off = common.read::<u16>(C_QUEUE_NOTIFY_OFF) as u64 * multiplier;
            match notify.ptr::<u16>(off) {
                Some(_) => Ok((notify, off)),
                None => Err("notify-range"),
            }
        };
        let (rx_bell, tx_bell) = (bell(NETD_RX_QUEUE)?, bell(NETD_TX_QUEUE)?);

        let mut mac = [0u8; 6];
        for (i, b) in mac.iter_mut().enumerate() {
            *b = device.read(i as u64);
        }
        if mac[0] & 1 != 0 || mac == [0; 6] {
            return Err("bad-mac");
        }

        common.write(C_STATUS, S_ACK | S_DRIVER | S_FEATURES_OK | S_DRIVER_OK);
        if common.read::<u8>(C_STATUS) & (S_DRIVER_OK | S_NEEDS_RESET) != S_DRIVER_OK {
            return Err("driver-ok-refused");
        }

        let mut nic = Nic {
            common,
            device,
            rx_bell,
            tx_bell,
            rx: Ring::new(NETD_RX_DESC_OFF, NETD_RX_AVAIL_OFF, NETD_RX_USED_OFF),
            tx: Ring::new(NETD_TX_DESC_OFF, NETD_TX_AVAIL_OFF, NETD_TX_USED_OFF),
            rx_frame: [0; NETD_FRAME_MAX],
            tx_frame: [0; NETD_FRAME_MAX],
            mac,
            broken: false,
            rx_frames: 0,
            tx_frames: 0,
            rx_dropped: 0,
        };
        for id in 0..QSIZE {
            nic.post_rx(id);
        }
        nic.rx_bell.0.write(nic.rx_bell.1, NETD_RX_QUEUE);
        Ok(nic)
    }

    pub fn mac(&self) -> [u8; 6] {
        self.mac
    }

    /// The device broke the ring protocol or asked for a reset.
    pub fn broken(&self) -> bool {
        self.broken || self.common.read::<u8>(C_STATUS) & S_NEEDS_RESET != 0
    }

    pub fn stats(&self) -> DeviceStats {
        DeviceStats {
            link_up: !self.broken && self.device.read::<u16>(6) & 1 != 0,
            rx_frames: self.rx_frames,
            tx_frames: self.tx_frames,
            rx_dropped: self.rx_dropped,
        }
    }

    /// Stop all DMA. The device is unusable afterwards.
    pub fn shutdown(&mut self) {
        self.broken = true;
        let _ = reset(self.common);
    }

    fn post_rx(&mut self, id: u16) {
        self.rx.post(
            id,
            NETD_RX_BUF_BASE + id as u64 * NETD_BUF_LEN,
            NETD_BUF_LEN as u32,
            DESC_F_WRITE,
        );
    }

    /// Copy the next good frame into `rx_frame` and give its buffer back.
    fn next_frame(&mut self) -> Option<usize> {
        // Bounded: a device that completes garbage forever cannot hold us.
        for _ in 0..QSIZE {
            let (id, len) = match self.rx.take_used() {
                Ok(Some(c)) => c,
                Ok(None) => return None,
                Err(()) => {
                    self.broken = true;
                    return None;
                }
            };
            let frame = (len as usize).checked_sub(HDR);
            let good = frame.filter(|n| (NETD_FRAME_MIN..=NETD_FRAME_MAX).contains(n));
            if let Some(n) = good {
                let src = NETD_DMA_IOVA_BASE + NETD_RX_BUF_BASE + id as u64 * NETD_BUF_LEN + HDR as u64;
                // SAFETY: id < QSIZE and HDR + n <= NETD_BUF_LEN; the source
                // is device memory, copied once into a private buffer.
                unsafe {
                    core::ptr::copy_nonoverlapping(src as *const u8, self.rx_frame.as_mut_ptr(), n)
                };
            }
            self.post_rx(id);
            self.rx_bell.0.write(self.rx_bell.1, NETD_RX_QUEUE);
            match good {
                Some(n) => {
                    self.rx_frames += 1;
                    return Some(n);
                }
                None => self.rx_dropped += 1,
            }
        }
        None
    }

    fn free_tx(&mut self) -> Option<u16> {
        loop {
            match self.tx.take_used() {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(()) => {
                    self.broken = true;
                    return None;
                }
            }
        }
        (0..QSIZE).find(|id| self.tx.posted & (1 << id) == 0)
    }
}

fn reset(common: Region) -> Result<(), &'static str> {
    common.write(C_STATUS, 0u8);
    for _ in 0..10_000 {
        if common.read::<u8>(C_STATUS) == 0 {
            return Ok(());
        }
        yield_now();
    }
    Err("reset")
}

pub struct Rx<'a>(&'a [u8]);
pub struct Tx<'a> {
    id: u16,
    frame: &'a mut [u8; NETD_FRAME_MAX],
    ring: &'a mut Ring,
    bell: (Region, u64),
    count: &'a mut u64,
}

impl RxToken for Rx<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}

impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        // smoltcp honours the MTU below, so `len` always fits.
        let len = len.min(NETD_FRAME_MAX);
        let r = f(&mut self.frame[..len]);
        let off = NETD_TX_BUF_BASE + self.id as u64 * NETD_BUF_LEN;
        let dst = (NETD_DMA_IOVA_BASE + off) as *mut u8;
        // SAFETY: id < QSIZE, HDR + len <= NETD_BUF_LEN, and the device
        // does not own this descriptor.
        unsafe {
            core::ptr::write_bytes(dst, 0, HDR);
            core::ptr::copy_nonoverlapping(self.frame.as_ptr(), dst.add(HDR), len);
        }
        self.ring.post(self.id, off, (HDR + len) as u32, 0);
        self.bell.0.write(self.bell.1, NETD_TX_QUEUE);
        *self.count += 1;
        r
    }
}

impl Device for Nic {
    type RxToken<'a> = Rx<'a>;
    type TxToken<'a> = Tx<'a>;

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ethernet;
        caps.max_transmission_unit = NETD_FRAME_MAX;
        caps
    }

    fn receive(&mut self, _now: Instant) -> Option<(Rx<'_>, Tx<'_>)> {
        if self.broken {
            return None;
        }
        // A reply token comes with every frame: no free descriptor, no frame.
        let id = self.free_tx()?;
        let n = self.next_frame()?;
        let tx = Tx {
            id,
            frame: &mut self.tx_frame,
            ring: &mut self.tx,
            bell: self.tx_bell,
            count: &mut self.tx_frames,
        };
        Some((Rx(&self.rx_frame[..n]), tx))
    }

    fn transmit(&mut self, _now: Instant) -> Option<Tx<'_>> {
        if self.broken {
            return None;
        }
        let id = self.free_tx()?;
        Some(Tx {
            id,
            frame: &mut self.tx_frame,
            ring: &mut self.tx,
            bell: self.tx_bell,
            count: &mut self.tx_frames,
        })
    }
}
