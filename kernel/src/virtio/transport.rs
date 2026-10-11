//! # PCI-VirtIO Transport
//!
//! Modern VirtIO over PCI (VirtIO 1.0 / 1.1 Specification).
//!
//! Provides ECAM enumeration, vendor capability parsing (common config, notify,
//! ISR, device config), feature negotiation, and queue configuration.
//!
//! Gated MMIO surface: all physical BAR/config accesses are compiled strictly
//! behind `#[cfg(feature = "pci-program")]`. The pure model and parser are
//! authority-parametric and transport-neutral, containing zero hardware writes.

use crate::pci::device::Bdf;

/// PCI Vendor ID for VirtIO devices (Red Hat / Qumranet).
pub const VIRTIO_PCI_VENDOR_ID: u16 = 0x1af4;

/// Modern non-transitional VirtIO Block device ID (0x1040 + 2).
pub const VIRTIO_PCI_DEVICE_ID_BLOCK: u16 = 0x1042;

/// Transitional VirtIO Block device ID (legacy/transitional).
pub const VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL: u16 = 0x1001;

/// PCI Capability ID for Vendor-Specific capability (VirtIO uses this).
pub const PCI_CAP_ID_VNDR: u8 = 0x09;

/// VirtIO PCI Capability types (VirtIO 1.0 spec §4.1.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VirtioPciCapType {
    CommonCfg = 1,
    NotifyCfg = 2,
    IsrCfg = 3,
    DeviceCfg = 4,
    PciCfg = 5,
    Unknown(u8),
}

impl From<u8> for VirtioPciCapType {
    fn from(val: u8) -> Self {
        match val {
            1 => Self::CommonCfg,
            2 => Self::NotifyCfg,
            3 => Self::IsrCfg,
            4 => Self::DeviceCfg,
            5 => Self::PciCfg,
            other => Self::Unknown(other),
        }
    }
}

/// Parsed VirtIO PCI vendor-specific capability structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtioPciCap {
    pub cap_type: VirtioPciCapType,
    pub bar: u8,
    pub offset: u32,
    pub length: u32,
    pub notify_off_multiplier: Option<u32>,
}

use crate::mm::address::DIRECT_MAP_OFFSET;

/// Compute a direct-mapped MMIO virtual address, failing closed on overflow
/// AND on the access leaving the granted BAR window (`offset + span <=
/// bar_len` — the broker-issued grant extent is the security contract every
/// door is bound by).
///
/// This is exposed outside the `#[cfg(feature = "pci-program")]` `mmio` module
/// so the overflow + grant-bound checks can be unit-tested on the host without
/// bringing in the gated PCI transport surface.
pub fn checked_mmio_addr(
    bar_base_phys: u64,
    offset: u64,
    span: u64,
    bar_len: u64,
) -> Result<u64, TransportError> {
    let end = offset
        .checked_add(span)
        .ok_or(TransportError::AddressOverflow)?;
    if end > bar_len {
        return Err(TransportError::MmioOutsideGrant);
    }
    bar_base_phys
        .checked_add(offset)
        .and_then(|v| v.checked_add(DIRECT_MAP_OFFSET))
        .ok_or(TransportError::AddressOverflow)
}

/// Errors occurring during VirtIO PCI transport discovery and operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    NotVirtioDevice,
    InvalidCapList,
    MissingCommonCfg,
    MissingNotifyCfg,
    MissingIsrCfg,
    InvalidBarIndex(u8),
    BarNotMapped(u8),
    QueueIndexOutOfBounds { index: u16, max: u16 },
    QueueSizeInvalid(u16),
    /// BAR base + offset + direct-map offset would wrap around the address space.
    AddressOverflow,
    /// `offset + span` exceeds the granted BAR extent (`bar_len`).
    MmioOutsideGrant,
    DeviceError,
}

/// Discovered capabilities and registers for a VirtIO PCI device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtioPciDevice {
    pub bdf: Bdf,
    pub vendor_id: u16,
    pub device_id: u16,
    pub common_cfg: Option<VirtioPciCap>,
    pub notify_cfg: Option<VirtioPciCap>,
    pub isr_cfg: Option<VirtioPciCap>,
    pub device_cfg: Option<VirtioPciCap>,
}

impl VirtioPciDevice {
    /// Create a new empty device container for given BDF and device IDs.
    pub const fn new(bdf: Bdf, vendor_id: u16, device_id: u16) -> Self {
        Self {
            bdf,
            vendor_id,
            device_id,
            common_cfg: None,
            notify_cfg: None,
            isr_cfg: None,
            device_cfg: None,
        }
    }

    /// Check if this is a supported VirtIO Block device.
    pub const fn is_virtio_blk(&self) -> bool {
        self.vendor_id == VIRTIO_PCI_VENDOR_ID
            && (self.device_id == VIRTIO_PCI_DEVICE_ID_BLOCK
                || self.device_id == VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL)
    }

    /// Parse VirtIO capabilities from a raw PCI configuration space buffer.
    ///
    /// `config_space` must be at least 256 bytes (standard PCI configuration space).
    pub fn parse_capabilities(&mut self, config_space: &[u8]) -> Result<(), TransportError> {
        if self.vendor_id != VIRTIO_PCI_VENDOR_ID {
            return Err(TransportError::NotVirtioDevice);
        }
        if config_space.len() < 256 {
            return Err(TransportError::InvalidCapList);
        }

        let status = u16::from_le_bytes([config_space[0x06], config_space[0x07]]);
        if status & (1 << 4) == 0 {
            // Capabilities list bit not set
            return Err(TransportError::InvalidCapList);
        }

        let mut cap_ptr = config_space[0x34] as usize;
        let mut hops = 0;

        while cap_ptr != 0 && cap_ptr + 2 <= config_space.len() && hops < 48 {
            hops += 1;
            let cap_id = config_space[cap_ptr];
            let next_ptr = config_space[cap_ptr + 1] as usize;
            // The link is walked BEFORE the cap is parsed so that a
            // `continue` inside the parse still makes progress
            // (corr-w25-virtio, F-VIO-3): a skipped vendor cap must not
            // wedge the walk on this entry.
            let self_loop = next_ptr == cap_ptr;
            let cur = cap_ptr;
            cap_ptr = next_ptr;

            if cap_id == PCI_CAP_ID_VNDR && cur + 16 <= config_space.len() {
                let cap_len = config_space[cur + 2];
                // A 3..15-byte vendor cap is legal PCI -- it simply is
                // not virtio (`cfg_type` is the discriminator), so it is
                // skipped and the walk continues (corr-w25-virtio,
                // F-VIO-3): only a >=16-byte cap can carry the virtio
                // layout, which is still never "read past the declared
                // fields anyway" (F-VIRT-1-8).
                if cap_len < 16 {
                    continue;
                }
                let cfg_type_raw = config_space[cur + 3];
                let bar = config_space[cur + 4];
                let offset = u32::from_le_bytes([
                    config_space[cur + 8],
                    config_space[cur + 9],
                    config_space[cur + 10],
                    config_space[cur + 11],
                ]);
                let length = u32::from_le_bytes([
                    config_space[cur + 12],
                    config_space[cur + 13],
                    config_space[cur + 14],
                    config_space[cur + 15],
                ]);

                // The notify multiplier is present only when the declared
                // `cap_len` covers it — a notify cap without it stays
                // multiplier-less so the door refuses typed
                // (`MissingNotifyCfg`) rather than collapsing every queue's
                // doorbell onto queue 0's offset (F-VIRT-1-8).
                let notify_off_multiplier = if cfg_type_raw == 2
                    && cap_len >= 20
                    && cur + 20 <= config_space.len()
                {
                    Some(u32::from_le_bytes([
                        config_space[cur + 16],
                        config_space[cur + 17],
                        config_space[cur + 18],
                        config_space[cur + 19],
                    ]))
                } else {
                    None
                };
                // A declared `offset + length` that wraps is malformed.
                if offset.checked_add(length).is_none() {
                    return Err(TransportError::InvalidCapList);
                }

                let cap = VirtioPciCap {
                    cap_type: VirtioPciCapType::from(cfg_type_raw),
                    bar,
                    offset,
                    length,
                    notify_off_multiplier,
                };

                match cap.cap_type {
                    VirtioPciCapType::CommonCfg => self.common_cfg = Some(cap),
                    VirtioPciCapType::NotifyCfg => self.notify_cfg = Some(cap),
                    VirtioPciCapType::IsrCfg => self.isr_cfg = Some(cap),
                    VirtioPciCapType::DeviceCfg => self.device_cfg = Some(cap),
                    _ => {}
                }
            }

            if self_loop {
                break;
            }
        }

        Ok(())
    }

    /// Calculate the notify register address for a given queue index and notify offset.
    pub fn compute_notify_offset(
        &self,
        queue_notify_off: u16,
    ) -> Result<(u8, u64), TransportError> {
        let notify = self.notify_cfg.ok_or(TransportError::MissingNotifyCfg)?;
        // A notify cap without its multiplier is unusable — refuse typed
        // rather than computing queue 0's offset for every queue
        // (F-VIRT-1-8).
        let mult = notify
            .notify_off_multiplier
            .ok_or(TransportError::MissingNotifyCfg)?;
        let rel = (queue_notify_off as u64)
            .checked_mul(mult as u64)
            .ok_or(TransportError::DeviceError)?;
        // corr-w25-virtio (F-VIO-5): the device-supplied
        // `queue_notify_off` must land the doorbell inside the notify
        // cap's own declared `length` -- not merely inside the granted
        // BAR -- or it steers doorbell writes across the BAR into
        // unrelated config regions.
        if rel >= u64::from(notify.length) {
            return Err(TransportError::InvalidCapList);
        }
        let offset = (notify.offset as u64)
            .checked_add(rel)
            .ok_or(TransportError::DeviceError)?;
        Ok((notify.bar, offset))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// C-11 Gated MMIO Surface: PCI Config Space & BAR Register Accessors
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(feature = "pci-program")]
pub mod mmio {
    use super::*;

    /// Read an 8-bit value from a mapped BAR register — bounded by the
    /// granted BAR extent (`bar_len`, F-VIRT-1-2).
    #[inline]
    pub fn read_bar8(bar_base_phys: u64, offset: u32, bar_len: u64) -> Result<u8, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 1, bar_len)? as *const u8;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write an 8-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar8(bar_base_phys: u64, offset: u32, val: u8, bar_len: u64) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 1, bar_len)? as *mut u8;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 16-bit value from a mapped BAR register.
    #[inline]
    pub fn read_bar16(bar_base_phys: u64, offset: u32, bar_len: u64) -> Result<u16, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 2, bar_len)? as *const u16;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write a 16-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar16(bar_base_phys: u64, offset: u32, val: u16, bar_len: u64) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 2, bar_len)? as *mut u16;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 32-bit value from a mapped BAR register.
    #[inline]
    pub fn read_bar32(bar_base_phys: u64, offset: u32, bar_len: u64) -> Result<u32, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 4, bar_len)? as *const u32;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write a 32-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar32(bar_base_phys: u64, offset: u32, val: u32, bar_len: u64) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64, 4, bar_len)? as *mut u32;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 64-bit value from a mapped BAR register (two 32-bit reads).
    #[inline]
    pub fn read_bar64(bar_base_phys: u64, offset: u32, bar_len: u64) -> Result<u64, TransportError> {
        let low = read_bar32(bar_base_phys, offset, bar_len)? as u64;
        let high = read_bar32(
            bar_base_phys,
            offset.checked_add(4).ok_or(TransportError::AddressOverflow)?,
            bar_len,
        )? as u64;
        Ok(low | (high << 32))
    }

    /// Write a 64-bit value to a mapped BAR register (two 32-bit writes).
    #[inline]
    pub fn write_bar64(bar_base_phys: u64, offset: u32, val: u64, bar_len: u64) -> Result<(), TransportError> {
        write_bar32(bar_base_phys, offset, val as u32, bar_len)?;
        write_bar32(
            bar_base_phys,
            offset.checked_add(4).ok_or(TransportError::AddressOverflow)?,
            (val >> 32) as u32,
            bar_len,
        )?;
        Ok(())
    }

    /// Read device status register from common config.
    pub fn get_device_status(bar_base: u64, common_offset: u32, bar_len: u64) -> Result<u8, TransportError> {
        read_bar8(bar_base, common_offset + 20, bar_len)
    }

    /// Write device status register to common config.
    pub fn set_device_status(bar_base: u64, common_offset: u32, status: u8, bar_len: u64) -> Result<(), TransportError> {
        write_bar8(bar_base, common_offset + 20, status, bar_len)
    }

    /// Reset the VirtIO device (write status = 0).
    pub fn reset_device(bar_base: u64, common_offset: u32, bar_len: u64) -> Result<(), TransportError> {
        set_device_status(bar_base, common_offset, 0, bar_len)
    }

    /// Read 64-bit device feature bits.
    pub fn read_device_features(bar_base: u64, common_offset: u32, bar_len: u64) -> Result<u64, TransportError> {
        write_bar32(bar_base, common_offset, 0, bar_len)?; // select low 32 bits
        let low = read_bar32(bar_base, common_offset + 4, bar_len)?;
        write_bar32(bar_base, common_offset, 1, bar_len)?; // select high 32 bits
        let high = read_bar32(bar_base, common_offset + 4, bar_len)?;
        Ok((low as u64) | ((high as u64) << 32))
    }

    /// Write 64-bit driver feature bits.
    pub fn write_driver_features(bar_base: u64, common_offset: u32, features: u64, bar_len: u64) -> Result<(), TransportError> {
        write_bar32(bar_base, common_offset + 8, 0, bar_len)?; // select low 32 bits
        write_bar32(bar_base, common_offset + 12, features as u32, bar_len)?;
        write_bar32(bar_base, common_offset + 8, 1, bar_len)?; // select high 32 bits
        write_bar32(bar_base, common_offset + 12, (features >> 32) as u32, bar_len)?;
        Ok(())
    }

    /// Select queue index and read its maximum size.
    pub fn select_queue(bar_base: u64, common_offset: u32, queue_idx: u16, bar_len: u64) -> Result<u16, TransportError> {
        write_bar16(bar_base, common_offset + 22, queue_idx, bar_len)?;
        read_bar16(bar_base, common_offset + 24, bar_len)
    }

    /// Program queue configuration: size, descriptors, avail, used addresses, and enable.
    pub fn setup_queue(
        bar_base: u64,
        common_offset: u32,
        queue_idx: u16,
        queue_size: u16,
        desc_iova: u64,
        avail_iova: u64,
        used_iova: u64,
        bar_len: u64,
    ) -> Result<u16, TransportError> {
        write_bar16(bar_base, common_offset + 22, queue_idx, bar_len)?;
        write_bar16(bar_base, common_offset + 24, queue_size, bar_len)?;
        write_bar64(bar_base, common_offset + 32, desc_iova, bar_len)?;
        write_bar64(bar_base, common_offset + 40, avail_iova, bar_len)?;
        write_bar64(bar_base, common_offset + 48, used_iova, bar_len)?;
        // V-03: once the enable write lands the queue is armed, so an
        // Err return on the notify_off read below would leave the
        // hardware queue ENABLED under a failed setup (earlier partial
        // writes stay inert only while enable == 0). The Err arm
        // disarms best-effort before propagating -- that write can
        // itself fail on a dead BAR, and the residual -- a
        // possibly-armed queue no armed record references -- is
        // covered by the caller's own teardown write to this same
        // register.
        write_bar16(bar_base, common_offset + 28, 1, bar_len)?; // enable queue
        match read_bar16(bar_base, common_offset + 30, bar_len) {
            Ok(queue_notify_off) => Ok(queue_notify_off),
            Err(e) => {
                let _ = write_bar16(bar_base, common_offset + 28, 0, bar_len);
                Err(e)
            }
        }
    }

    /// Notify device that queue `queue_idx` has new available descriptors.
    pub fn notify_queue(notify_bar_base: u64, notify_offset: u64, queue_idx: u16, bar_len: u64) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(notify_bar_base, notify_offset, 2, bar_len)? as *mut u16;
        // SAFETY: `virt` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(virt, queue_idx) };
        Ok(())
    }

    /// Read and acknowledge ISR status (INTx/polling).
    pub fn read_isr_status(isr_bar_base: u64, isr_offset: u32, bar_len: u64) -> Result<u8, TransportError> {
        read_bar8(isr_bar_base, isr_offset, bar_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_mmio_addr_detects_overflow() {
        // A base at the top of the address space plus any non-zero offset
        // must fail closed without dereferencing an invalid pointer.
        assert_eq!(
            checked_mmio_addr(u64::MAX, 1, 1, u64::MAX),
            Err(TransportError::AddressOverflow)
        );
        assert_eq!(
            checked_mmio_addr(u64::MAX - DIRECT_MAP_OFFSET, 1, 1, u64::MAX),
            Err(TransportError::AddressOverflow)
        );
        assert_eq!(
            checked_mmio_addr(u64::MAX, 0, 0, u64::MAX),
            Err(TransportError::AddressOverflow)
        );
        // An offset+span that itself wraps is an overflow.
        assert_eq!(
            checked_mmio_addr(0x1000, u64::MAX, 1, u64::MAX),
            Err(TransportError::AddressOverflow)
        );
    }

    #[test]
    fn checked_mmio_addr_accepts_in_range() {
        assert!(checked_mmio_addr(0x1000, 0x100, 4, 0x1_0000).is_ok());
    }

    #[test]
    fn checked_mmio_addr_bounds_to_the_grant() {
        // `offset + span > bar_len` refuses typed — even when the
        // arithmetic itself cannot overflow (F-VIRT-1-2).
        assert_eq!(
            checked_mmio_addr(0x1000, 0xFFE, 4, 0x1000),
            Err(TransportError::MmioOutsideGrant)
        );
        assert_eq!(
            checked_mmio_addr(0x1000, 0x1000, 1, 0x1000),
            Err(TransportError::MmioOutsideGrant)
        );
        // `offset + span == bar_len` is the inclusive edge — inside.
        assert!(checked_mmio_addr(0x1000, 0xFFC, 4, 0x1000).is_ok());
    }
}
