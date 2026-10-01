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
//!
//! w13-pci-hostbridge (fused with corr-w13-virtio-rng's model): this
//! unit also carries the honest mechanism-1 transaction path the
//! probe rides -- `PciCf8`, the byte-windowed CONFIG_ADDRESS latch
//! (sub-dword writes merge lanes independently; reads window-fill
//! `0xFF` past lane 3; a write straddling `0xCFC` partitions between
//! latch lanes and a real data-window cycle), `PciRoute`, the
//! enable/bus/dev/func dispatch, `PciCensus`, and the model's own
//! malformed / read-only-drop ledgers.

use core::cell::Cell;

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
    /// Config accesses rejected on size/range (malformed -- the
    /// caller's dead-bus default answers them).
    malformed: Cell<u64>,
    /// Config writes that dropped at least one read-only lane.
    ro_writes: Cell<u64>,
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
        Self {
            cfg,
            malformed: Cell::new(0),
            ro_writes: Cell::new(0),
        }
    }

    /// Config accesses rejected on size/range so far.
    #[must_use]
    pub fn malformed(&self) -> u64 {
        self.malformed.get()
    }

    /// Config writes that dropped at least one read-only lane.
    #[must_use]
    pub fn ro_writes(&self) -> u64 {
        self.ro_writes.get()
    }

    /// Read `size` bytes (1/2/4) at `off` of the config image; `None`
    /// for a malformed access (the caller's dead-bus default).
    /// Rejected accesses count toward `malformed`.
    pub fn cfg_read(&self, off: u16, size: u8) -> Option<u32> {
        if !matches!(size, 1 | 2 | 4) {
            self.malformed.set(self.malformed.get() + 1);
            return None;
        }
        let at = usize::from(off);
        let n = usize::from(size);
        if at + n > HOST_CFG_BYTES {
            self.malformed.set(self.malformed.get() + 1);
            return None;
        }
        let mut buf = [0u8; 4];
        buf[..n].copy_from_slice(&self.cfg[at..at + n]);
        Some(u32::from_le_bytes(buf))
    }

    /// Write `size` bytes (1/2/4) at `off`. COMMAND (0x04-0x05), the
    /// cache-line/latency pair (0x0C-0x0D), and the PMC block (0x40..)
    /// land verbatim; every other cell is read-only and the write
    /// drops per PCI convention. Rejected accesses count toward
    /// `malformed`; a call that dropped at least one read-only lane
    /// counts once toward `ro_writes`.
    pub fn cfg_write(&mut self, off: u16, size: u8, val: u32) {
        if !matches!(size, 1 | 2 | 4) {
            self.malformed.set(self.malformed.get() + 1);
            return;
        }
        let at = usize::from(off);
        let n = usize::from(size);
        if at + n > HOST_CFG_BYTES {
            self.malformed.set(self.malformed.get() + 1);
            return;
        }
        let mut dropped = false;
        for (i, b) in val.to_le_bytes().iter().take(n).enumerate() {
            let a = at + i;
            if Self::writable(a) {
                self.cfg[a] = *b;
            } else {
                dropped = true;
            }
        }
        if dropped {
            self.ro_writes.set(self.ro_writes.get() + 1);
        }
    }

    /// The writable surface -- COMMAND + cache-line/latency + the
    /// PMC register block; the identity header, BAR/ROM/cap/INTx
    /// cells (all absent on this function) stay read-only.
    fn writable(a: usize) -> bool {
        matches!(a, 0x04..=0x05 | 0x0C..=0x0D) || a >= 0x40
    }
}

// -- W13 (pci-hostbridge): the mechanism-1 transaction path ----------

/// Config space byte count a type-0 header exposes (256 bytes -- the
/// same bound `HOST_CFG_BYTES` names for this function).
pub const CFG_SPACE_BYTES: usize = HOST_CFG_BYTES;

// -- Bus-0 topology --------------------------------------------------

/// The host bridge's device number (00:00.0).
pub const DEV_HOST_BRIDGE: u8 = HOST_DEVNO as u8;
/// virtio-blk's device number (00:02.0) -- `W11_PCI_DEVNO` in
/// linux_leg.rs.
pub const DEV_VIRTIO_BLK: u8 = 2;
/// virtio-net's device number (00:03.0) -- `W12_PCI_DEVNO`.
pub const DEV_VIRTIO_NET: u8 = 3;
/// virtio-rng's device number (00:04.0) -- `W13_PCI_DEVNO` (the
/// corr-w13-virtio-rng lane mounts it).
pub const DEV_VIRTIO_RNG: u8 = 4;

/// One mounted function's slot in the dispatch table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PciFunc {
    /// The i440FX host bridge at 00:00.0.
    HostBridge,
    /// The w11 virtio-blk device at 00:02.0.
    VirtioBlk,
    /// The w12 virtio-net device at 00:03.0.
    VirtioNet,
    /// The w13 virtio-rng device at 00:04.0.
    VirtioRng,
}

/// Where a CFC-window access routes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PciRoute {
    /// A mounted function; the payload is the effective config-space
    /// byte offset (`reg + cfc_off`).
    Function(PciFunc, u16),
    /// The latch enabled a decode whose bus/dev/func has no mounted
    /// function: reads return the dead-bus `0xFF` fill and writes
    /// drop, per spec.
    Absent,
    /// The latch's enable bit is clear -- dead bus too, but a
    /// distinct census class (the guest's pre-enable strobe traffic).
    Disabled,
}

// -- The CONFIG_ADDRESS latch ---------------------------------------

/// The `0xCF8` CONFIG_ADDRESS register: a 32-bit latch holding
/// enable(bit 31) | bus(23:16) | dev(15:11) | func(10:8) | reg(7:0).
/// Byte-windowed: a write merges the addressed lanes and leaves the
/// rest latched (the honest decode of sub-dword `out`s at
/// `0xCF8..0xCFB`); a read returns the latched lanes with bytes
/// outside the window reading `0xFF` dead.
#[derive(Clone, Copy)]
pub struct PciCf8 {
    raw: u32,
}

impl PciCf8 {
    /// Reset value: all zero (enable clear -- dead bus).
    pub const fn new() -> Self {
        Self { raw: 0 }
    }

    /// The latched dword.
    #[must_use]
    pub fn raw(&self) -> u32 {
        self.raw
    }

    /// Byte-windowed write: `size` low lanes of `val` merge at
    /// `port_off` (the access's first byte inside the 4-byte window);
    /// lanes that fall past lane 3 drop.
    pub fn write(&mut self, port_off: u8, size: u8, val: u32) {
        let mut raw = self.raw.to_le_bytes();
        for i in 0..usize::from(size) {
            let at = usize::from(port_off) + i;
            if at < raw.len() {
                raw[at] = val.to_le_bytes()[i];
            }
        }
        self.raw = u32::from_le_bytes(raw);
    }

    /// Byte-windowed read: `size` lanes starting at `port_off`;
    /// lanes past the window read `0xFF` (dead bus).
    #[must_use]
    pub fn read(&self, port_off: u8, size: u8) -> u32 {
        let raw = self.raw.to_le_bytes();
        let mut v = 0u32;
        for i in 0..usize::from(size) {
            if i >= 4 {
                break;
            }
            let at = usize::from(port_off) + i;
            let b = if at < raw.len() { raw[at] } else { 0xFF };
            v |= u32::from(b) << (8 * i);
        }
        v
    }

    /// The enable bit (31) -- a clear latch routes every data-window
    /// access to [`PciRoute::Disabled`].
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.raw & 0x8000_0000 != 0
    }

    /// The bus field (23:16).
    #[must_use]
    pub fn bus(&self) -> u8 {
        (self.raw >> 16) as u8
    }

    /// The device field (15:11).
    #[must_use]
    pub fn dev(&self) -> u8 {
        ((self.raw >> 11) & 0x1F) as u8
    }

    /// The function field (10:8).
    #[must_use]
    pub fn func(&self) -> u8 {
        ((self.raw >> 8) & 7) as u8
    }

    /// The register field, dword-aligned (bits 1:0 always zero --
    /// type-1 writes address the dword; the CFC port selects the
    /// byte/word lanes inside it).
    #[must_use]
    pub fn reg(&self) -> u16 {
        u16::from(self.raw as u8 & 0xFC)
    }

    /// Route a data-window access whose first byte sits `cfc_off`
    /// lanes into the `0xCFC..0xD00` window (`port - 0xCFC`).
    #[must_use]
    pub fn route(&self, cfc_off: u16) -> PciRoute {
        let off = self.reg() + cfc_off;
        if !self.enabled() {
            return PciRoute::Disabled;
        }
        if self.bus() != 0 || self.func() != 0 {
            return PciRoute::Absent;
        }
        match self.dev() {
            DEV_HOST_BRIDGE => PciRoute::Function(PciFunc::HostBridge, off),
            DEV_VIRTIO_BLK => PciRoute::Function(PciFunc::VirtioBlk, off),
            DEV_VIRTIO_NET => PciRoute::Function(PciFunc::VirtioNet, off),
            DEV_VIRTIO_RNG => PciRoute::Function(PciFunc::VirtioRng, off),
            _ => PciRoute::Absent,
        }
    }
}

// -- The census -------------------------------------------------------

/// The leg's per-access evidence counters over the mechanism: latch
/// and data-window traffic each direction and the dispatch outcome
/// mix; the malformed / RO-drop counts live on the function models
/// (`PciHostBridge::malformed`/`ro_writes`).
#[derive(Default)]
pub struct PciCensus {
    /// Writes that merged lanes into the CF8 latch.
    pub latch_writes: u64,
    /// Reads served from the CF8 latch.
    pub latch_reads: u64,
    /// Writes that dispatched through the CFC window.
    pub data_writes: u64,
    /// Reads that dispatched through the CFC window.
    pub data_reads: u64,
    /// Data cycles that hit the host bridge.
    pub host: u64,
    /// Data cycles that hit virtio-blk.
    pub blk: u64,
    /// Data cycles that hit virtio-net.
    pub net: u64,
    /// Data cycles that hit virtio-rng.
    pub rng: u64,
    /// Data cycles at an enabled-but-unmounted bus/dev/func.
    pub absent: u64,
    /// Data cycles while the latch's enable bit was clear.
    pub disabled: u64,
}
