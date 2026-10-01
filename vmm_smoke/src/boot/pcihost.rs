//! The PCI 00:00.0 host-bridge function -- an i440FX-class platform
//! header for the linux_leg carrier (corr-w13-virtio-rng, closing
//! F-W13VR-REV-1).
//!
//! The guest's `pci_direct_probe` runs `pci_sanity_check` first: a
//! devfn 0..0xFF scan on bus 0 that must find a HOST_BRIDGE or VGA
//! class, or an Intel/Compaq vendor, or `raw_pci_ops` stays NULL and
//! every function on the bus is dead (`PCI: Fatal: No config space
//! access function found` -> `PCI: System does not support PCI`).
//! Until this model the leg's mechanism-1 CF8/CFC bridge answered the
//! latches but every devfn -- including 00:00.0, where a host bridge
//! must sit -- decoded to the dead-bus default. This unit serves the
//! identity header the sanity check hunts: Intel vendor `0x8086`,
//! device `0x1237` (i440FX PMC/Natoma, QEMU `-M pc`'s 00:00.0), class
//! `0x0600` (bridge/host), revision `0x02`.
//!
//! The image is the honest minimum the sanity check + a bus-0 walk
//! owe: the type-0 header, the QEMU-shaped subsystem pair, and the
//! INTx-unwired line/pin bytes (the platform convention). Writable
//! surface: COMMAND, the cache-line/latency pair, and the PMC
//! register block at 0x40.. -- the identity fields, the BAR/ROM/cap
//! cells (the function carries none -- hardwired 0), and the INTx
//! pair are read-only and drop writes per PCI convention. The wider
//! platform decode (PAM/DRAM semantics, companion functions, the
//! ISA/IDE/ACPI block QEMU co-locates) is parked -- the
//! pci-hostbridge lane owns it.

/// Config-space image size (the type-0 header + the PMC block).
pub const HOST_CFG_BYTES: usize = 256;

/// Vendor id -- Intel: the `pci_sanity_check` vendor arm.
pub const HOST_VENDOR: u16 = 0x8086;
/// Device id -- the i440FX PMC/Natoma (QEMU `-M pc`'s 00:00.0).
pub const HOST_DEVICE: u16 = 0x1237;
/// Revision -- QEMU's i440FX rev byte.
pub const HOST_REV: u8 = 0x02;
/// The `PCI_CLASS_DEVICE` word -- `0x0600` = bridge/host (subclass
/// 0x00, prog-if 0x00): the `pci_sanity_check` class arm.
pub const HOST_CLASS: u16 = 0x0600;
/// Subsystem vendor -- the QEMU shape the virtio functions carry.
pub const HOST_SUBSYS_VENDOR: u16 = 0x1AF4;
/// Subsystem device id -- QEMU's platform pair for `-M pc`.
pub const HOST_SUBSYS_ID: u16 = 0x1100;

/// The mechanism-1 `dev` field the function answers (00:00.0 -- the
/// slot a host bridge must sit on).
pub const HOST_DEVNO: u32 = 0;
/// The decode slot the leg's `w11_cfg_decode` assigns it (0/1/2 are
/// the w11/w12/w13 virtio functions).
pub const HOST_SLOT: usize = 3;

/// The 00:00.0 host bridge's config-space image.
pub struct PciHostBridge {
    cfg: [u8; HOST_CFG_BYTES],
}

impl PciHostBridge {
    /// The reset image: the identity header + subsystem pair + the
    /// INTx-unwired bytes; every other cell reads 0 like an
    /// unprogrammed PMC (no BARs, no cap list).
    pub const fn new() -> Self {
        let mut cfg = [0u8; HOST_CFG_BYTES];
        cfg[0x00] = HOST_VENDOR as u8;
        cfg[0x01] = (HOST_VENDOR >> 8) as u8;
        cfg[0x02] = HOST_DEVICE as u8;
        cfg[0x03] = (HOST_DEVICE >> 8) as u8;
        cfg[0x08] = HOST_REV;
        cfg[0x0A] = HOST_CLASS as u8;
        cfg[0x0B] = (HOST_CLASS >> 8) as u8;
        cfg[0x2C] = HOST_SUBSYS_VENDOR as u8;
        cfg[0x2D] = (HOST_SUBSYS_VENDOR >> 8) as u8;
        cfg[0x2E] = HOST_SUBSYS_ID as u8;
        cfg[0x2F] = (HOST_SUBSYS_ID >> 8) as u8;
        cfg[0x3C] = 0xFF; // IRQ line: unconnected
        cfg[0x3D] = 0x00; // IRQ pin: none (INTx unwired)
        Self { cfg }
    }

    /// Read `size` bytes (1/2/4) at `off` of the config image; `None`
    /// for a malformed access (the caller's dead-bus default).
    pub fn cfg_read(&self, off: u16, size: u8) -> Option<u32> {
        if !matches!(size, 1 | 2 | 4) {
            return None;
        }
        let at = usize::from(off);
        let n = usize::from(size);
        if at + n > HOST_CFG_BYTES {
            return None;
        }
        let mut buf = [0u8; 4];
        buf[..n].copy_from_slice(&self.cfg[at..at + n]);
        Some(u32::from_le_bytes(buf))
    }

    /// Write `size` bytes (1/2/4) at `off`. COMMAND (0x04-0x05), the
    /// cache-line/latency pair (0x0C-0x0D), and the PMC block (0x40..)
    /// land verbatim; every other cell is read-only and the write
    /// drops per PCI convention.
    pub fn cfg_write(&mut self, off: u16, size: u8, val: u32) {
        if !matches!(size, 1 | 2 | 4) {
            return;
        }
        let at = usize::from(off);
        let n = usize::from(size);
        if at + n > HOST_CFG_BYTES {
            return;
        }
        for (i, b) in val.to_le_bytes().iter().take(n).enumerate() {
            let a = at + i;
            if Self::writable(a) {
                self.cfg[a] = *b;
            }
        }
    }

    /// The writable surface -- COMMAND + cache-line/latency + the
    /// PMC register block; the identity header, BAR/ROM/cap/INTx
    /// cells (all absent on this function) stay read-only.
    fn writable(a: usize) -> bool {
        matches!(a, 0x04..=0x05 | 0x0C..=0x0D) || a >= 0x40
    }
}
