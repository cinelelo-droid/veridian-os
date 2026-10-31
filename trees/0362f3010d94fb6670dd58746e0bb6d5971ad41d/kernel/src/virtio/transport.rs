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

/// Highest valid BAR index on a PCI type-0 header (BAR0..BAR5).
///
/// Capability `bar` fields are device-supplied bytes; values above this are
/// malformed (there is no BAR6+ register file to index) and must be rejected
/// before any code indexes the BAR array with them.
pub const MAX_PCI_BAR_INDEX: u8 = 5;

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

/// Compute a direct-mapped MMIO virtual address, failing closed on overflow.
///
/// This is exposed outside the `#[cfg(feature = "pci-program")]` `mmio` module
/// so the overflow check can be unit-tested on the host without bringing in
/// the gated PCI transport surface.
pub fn checked_mmio_addr(bar_base_phys: u64, offset: u64) -> Result<u64, TransportError> {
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
    /// MSI-X capability when the PCI function exposes one (lane-08 IRQ
    /// stage-1). `None` = the transport cannot deliver interrupts and the
    /// ring-3 driver stays on its bounded polling path; `Some` is only a
    /// *decode* — the capability is armed solely via the single-BAR-grant
    /// check in [`crate::virtio::msix`].
    pub msix: Option<crate::virtio::msix::MsixCap>,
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
            msix: None,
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

            // Lane-08 IRQ stage-1: record the PCI MSI-X capability
            // alongside the vendor caps. Decode-only — the BIR fields are
            // raw device claims validated at program time against the
            // granted BAR (`msix::table_entry_in_grant`); a malformed or
            // grant-escaping table is refused there, never trusted here.
            // A device with no MSI-X cap simply keeps `msix: None` and
            // the driver stays on polling.
            if cap_id == crate::virtio::msix::PCI_CAP_ID_MSIX
                && cap_ptr + crate::virtio::msix::MSIX_CAP_LEN <= config_space.len()
            {
                let message_control = u16::from_le_bytes([
                    config_space[cap_ptr + 2],
                    config_space[cap_ptr + 3],
                ]);
                let table = u32::from_le_bytes([
                    config_space[cap_ptr + 4],
                    config_space[cap_ptr + 5],
                    config_space[cap_ptr + 6],
                    config_space[cap_ptr + 7],
                ]);
                let pba = u32::from_le_bytes([
                    config_space[cap_ptr + 8],
                    config_space[cap_ptr + 9],
                    config_space[cap_ptr + 10],
                    config_space[cap_ptr + 11],
                ]);
                self.msix = Some(crate::virtio::msix::MsixCap {
                    cap_offset: cap_ptr as u8,
                    message_control,
                    table_bir: (table & 0x7) as u8,
                    table_offset: table & !0x7,
                    pba_bir: (pba & 0x7) as u8,
                    pba_offset: pba & !0x7,
                });
            }

            if cap_id == PCI_CAP_ID_VNDR && cap_ptr + 16 <= config_space.len() {
                let _cap_len = config_space[cap_ptr + 2];
                let cfg_type_raw = config_space[cap_ptr + 3];
                let bar = config_space[cap_ptr + 4];
                let offset = u32::from_le_bytes([
                    config_space[cap_ptr + 8],
                    config_space[cap_ptr + 9],
                    config_space[cap_ptr + 10],
                    config_space[cap_ptr + 11],
                ]);
                let length = u32::from_le_bytes([
                    config_space[cap_ptr + 12],
                    config_space[cap_ptr + 13],
                    config_space[cap_ptr + 14],
                    config_space[cap_ptr + 15],
                ]);

                let notify_off_multiplier =
                    if cfg_type_raw == 2 && cap_ptr + 20 <= config_space.len() {
                        Some(u32::from_le_bytes([
                            config_space[cap_ptr + 16],
                            config_space[cap_ptr + 17],
                            config_space[cap_ptr + 18],
                            config_space[cap_ptr + 19],
                        ]))
                    } else {
                        None
                    };

                let cap = VirtioPciCap {
                    cap_type: VirtioPciCapType::from(cfg_type_raw),
                    bar,
                    offset,
                    length,
                    notify_off_multiplier,
                };

                match cap.cap_type {
                    VirtioPciCapType::CommonCfg
                    | VirtioPciCapType::NotifyCfg
                    | VirtioPciCapType::IsrCfg
                    | VirtioPciCapType::DeviceCfg => {
                        // Fail closed on a BAR index that cannot name a real
                        // BAR: callers index the BAR array with this field and
                        // would otherwise read a non-BAR config dword as a
                        // physical address.
                        if cap.bar > MAX_PCI_BAR_INDEX {
                            return Err(TransportError::InvalidBarIndex(cap.bar));
                        }
                        match cap.cap_type {
                            VirtioPciCapType::CommonCfg => self.common_cfg = Some(cap),
                            VirtioPciCapType::NotifyCfg => self.notify_cfg = Some(cap),
                            VirtioPciCapType::IsrCfg => self.isr_cfg = Some(cap),
                            VirtioPciCapType::DeviceCfg => self.device_cfg = Some(cap),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }

            if next_ptr == cap_ptr {
                break;
            }
            cap_ptr = next_ptr;
        }

        Ok(())
    }

    /// Calculate the notify register address for a given queue index and notify offset.
    pub fn compute_notify_offset(
        &self,
        queue_notify_off: u16,
    ) -> Result<(u8, u64), TransportError> {
        let notify = self.notify_cfg.ok_or(TransportError::MissingNotifyCfg)?;
        let mult = notify.notify_off_multiplier.unwrap_or(0);
        let offset = (notify.offset as u64)
            .checked_add(
                (queue_notify_off as u64)
                    .checked_mul(mult as u64)
                    .ok_or(TransportError::DeviceError)?,
            )
            .ok_or(TransportError::DeviceError)?;
        Ok((notify.bar, offset))
    }

    /// The single BAR index all runtime-dereferenced capabilities agree on.
    ///
    /// The handoff model grants exactly one MMIO BAR (`entry.bar_phys`,
    /// resolved from `common_cfg`), and every gated MMIO path computes its
    /// target as `bar_phys + cap.offset`. VirtIO §4.1.4.1 legally permits each
    /// capability to name a *different* BAR; such a device is outside the
    /// single-grant model and must fail closed at registration instead of
    /// silently addressing the wrong register file (e.g. a doorbell write that
    /// ignores `notify_cfg.bar`).
    ///
    /// Returns the agreed BAR index, or `Err`:
    /// - `MissingCommonCfg` — no common config capability at all.
    /// - `InvalidBarIndex` — a recorded cap names a BAR index above
    ///   [`MAX_PCI_BAR_INDEX`] (also enforced at parse time, but hand-built
    ///   devices bypass the parser).
    /// - `BarNotMapped` — a recorded cap names a different BAR than
    ///   `common_cfg`; the grant only covers the common cap's BAR.
    pub fn mmio_bar(&self) -> Result<u8, TransportError> {
        let common = self.common_cfg.ok_or(TransportError::MissingCommonCfg)?;
        if common.bar > MAX_PCI_BAR_INDEX {
            return Err(TransportError::InvalidBarIndex(common.bar));
        }
        for cap in [self.notify_cfg, self.isr_cfg, self.device_cfg]
            .into_iter()
            .flatten()
        {
            if cap.bar > MAX_PCI_BAR_INDEX {
                return Err(TransportError::InvalidBarIndex(cap.bar));
            }
            if cap.bar != common.bar {
                return Err(TransportError::BarNotMapped(cap.bar));
            }
        }
        Ok(common.bar)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// C-11 Gated MMIO Surface: PCI Config Space & BAR Register Accessors
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(feature = "pci-program")]
pub mod mmio {
    use super::*;

    /// Read an 8-bit value from a mapped BAR register.
    #[inline]
    pub fn read_bar8(bar_base_phys: u64, offset: u32) -> Result<u8, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *const u8;
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write an 8-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar8(bar_base_phys: u64, offset: u32, val: u8) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *mut u8;
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 16-bit value from a mapped BAR register.
    #[inline]
    pub fn read_bar16(bar_base_phys: u64, offset: u32) -> Result<u16, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *const u16;
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write a 16-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar16(bar_base_phys: u64, offset: u32, val: u16) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *mut u16;
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 32-bit value from a mapped BAR register.
    #[inline]
    pub fn read_bar32(bar_base_phys: u64, offset: u32) -> Result<u32, TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *const u32;
        Ok(unsafe { core::ptr::read_volatile(virt) })
    }

    /// Write a 32-bit value to a mapped BAR register.
    #[inline]
    pub fn write_bar32(bar_base_phys: u64, offset: u32, val: u32) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(bar_base_phys, offset as u64)? as *mut u32;
        unsafe { core::ptr::write_volatile(virt, val) };
        Ok(())
    }

    /// Read a 64-bit value from a mapped BAR register (two 32-bit reads).
    #[inline]
    pub fn read_bar64(bar_base_phys: u64, offset: u32) -> Result<u64, TransportError> {
        let low = read_bar32(bar_base_phys, offset)? as u64;
        let high = read_bar32(
            bar_base_phys,
            offset.checked_add(4).ok_or(TransportError::AddressOverflow)?,
        )? as u64;
        Ok(low | (high << 32))
    }

    /// Write a 64-bit value to a mapped BAR register (two 32-bit writes).
    #[inline]
    pub fn write_bar64(bar_base_phys: u64, offset: u32, val: u64) -> Result<(), TransportError> {
        write_bar32(bar_base_phys, offset, val as u32)?;
        write_bar32(
            bar_base_phys,
            offset.checked_add(4).ok_or(TransportError::AddressOverflow)?,
            (val >> 32) as u32,
        )?;
        Ok(())
    }

    /// Read device status register from common config.
    pub fn get_device_status(bar_base: u64, common_offset: u32) -> Result<u8, TransportError> {
        read_bar8(bar_base, common_offset + 20)
    }

    /// Write device status register to common config.
    pub fn set_device_status(bar_base: u64, common_offset: u32, status: u8) -> Result<(), TransportError> {
        write_bar8(bar_base, common_offset + 20, status)
    }

    /// Reset the VirtIO device (write status = 0).
    pub fn reset_device(bar_base: u64, common_offset: u32) -> Result<(), TransportError> {
        set_device_status(bar_base, common_offset, 0)
    }

    /// Read 64-bit device feature bits.
    pub fn read_device_features(bar_base: u64, common_offset: u32) -> Result<u64, TransportError> {
        write_bar32(bar_base, common_offset, 0)?; // select low 32 bits
        let low = read_bar32(bar_base, common_offset + 4)?;
        write_bar32(bar_base, common_offset, 1)?; // select high 32 bits
        let high = read_bar32(bar_base, common_offset + 4)?;
        Ok((low as u64) | ((high as u64) << 32))
    }

    /// Write 64-bit driver feature bits.
    pub fn write_driver_features(bar_base: u64, common_offset: u32, features: u64) -> Result<(), TransportError> {
        write_bar32(bar_base, common_offset + 8, 0)?; // select low 32 bits
        write_bar32(bar_base, common_offset + 12, features as u32)?;
        write_bar32(bar_base, common_offset + 8, 1)?; // select high 32 bits
        write_bar32(bar_base, common_offset + 12, (features >> 32) as u32)?;
        Ok(())
    }

    /// Read the device-reported queue count (common_cfg `num_queues`, 0x12).
    pub fn read_num_queues(bar_base: u64, common_offset: u32) -> Result<u16, TransportError> {
        read_bar16(bar_base, common_offset + 18)
    }

    /// Select queue index and read its maximum size.
    pub fn select_queue(bar_base: u64, common_offset: u32, queue_idx: u16) -> Result<u16, TransportError> {
        write_bar16(bar_base, common_offset + 22, queue_idx)?;
        read_bar16(bar_base, common_offset + 24)
    }

    /// Roll back a (possibly partially) programmed queue: clear `queue_enable`
    /// FIRST so the device stops treating the GPAs as a live DMA surface,
    /// then zero the ring addresses and size. Used on every post-select
    /// setup failure so a rejected/failed syscall leaves no armed queue.
    /// `queue_msix_vector` returns to the no-vector sentinel (lane-08 IRQ
    /// stage-1) so a cleared queue can never deliver into a stale entry.
    pub fn clear_queue(bar_base: u64, common_offset: u32, queue_idx: u16) -> Result<(), TransportError> {
        write_bar16(bar_base, common_offset + 22, queue_idx)?; // select
        write_bar16(bar_base, common_offset + 28, 0)?; // queue_enable = 0
        write_bar16(bar_base, common_offset + 26, 0xFFFF)?; // queue_msix_vector = none
        write_bar64(bar_base, common_offset + 32, 0)?; // queue_desc = 0
        write_bar64(bar_base, common_offset + 40, 0)?; // queue_avail = 0
        write_bar64(bar_base, common_offset + 48, 0)?; // queue_used = 0
        write_bar16(bar_base, common_offset + 24, 0)?; // queue_size = 0
        Ok(())
    }

    /// Program queue configuration: size, MSI-X vector (lane-08 IRQ
    /// stage-1 — written BEFORE `queue_enable` per VirtIO §4.1.4.3.1, so
    /// the first completion cannot arrive unrouted), descriptors, avail,
    /// used addresses, and enable. `msix_vector` is the value for
    /// `queue_msix_vector`: a table entry index or `0xFFFF` (no vector).
    pub fn setup_queue(
        bar_base: u64,
        common_offset: u32,
        queue_idx: u16,
        queue_size: u16,
        msix_vector: u16,
        desc_iova: u64,
        avail_iova: u64,
        used_iova: u64,
    ) -> Result<u16, TransportError> {
        write_bar16(bar_base, common_offset + 22, queue_idx)?;
        write_bar16(bar_base, common_offset + 24, queue_size)?;
        write_bar16(bar_base, common_offset + 26, msix_vector)?; // queue_msix_vector
        write_bar64(bar_base, common_offset + 32, desc_iova)?;
        write_bar64(bar_base, common_offset + 40, avail_iova)?;
        write_bar64(bar_base, common_offset + 48, used_iova)?;
        write_bar16(bar_base, common_offset + 28, 1)?; // enable queue
        read_bar16(bar_base, common_offset + 30) // return queue_notify_off
    }

    /// Notify device that queue `queue_idx` has new available descriptors.
    pub fn notify_queue(notify_bar_base: u64, notify_offset: u64, queue_idx: u16) -> Result<(), TransportError> {
        let virt = checked_mmio_addr(notify_bar_base, notify_offset)? as *mut u16;
        unsafe { core::ptr::write_volatile(virt, queue_idx) };
        Ok(())
    }

    /// Read and acknowledge ISR status (INTx/polling).
    pub fn read_isr_status(isr_bar_base: u64, isr_offset: u32) -> Result<u8, TransportError> {
        read_bar8(isr_bar_base, isr_offset)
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
            checked_mmio_addr(u64::MAX, 1),
            Err(TransportError::AddressOverflow)
        );
        assert_eq!(
            checked_mmio_addr(u64::MAX - DIRECT_MAP_OFFSET, 1),
            Err(TransportError::AddressOverflow)
        );
        assert_eq!(
            checked_mmio_addr(u64::MAX, 0),
            Err(TransportError::AddressOverflow)
        );
    }

    #[test]
    fn checked_mmio_addr_accepts_in_range() {
        assert!(checked_mmio_addr(0x1000, 0x100).is_ok());
    }
}
