//! W13 (pci-hostbridge): the PCI config mechanism-1 surface for the
//! linux_leg carrier -- the `0xCF8` CONFIG_ADDRESS latch, the
//! `0xCFC..0xCFF` CONFIG_DATA window, and the bus-0 function topology
//! those ports dispatch into.
//!
//! Until this lane the leg answered only `port == 0xCF8` writes as a
//! flat 32-bit latch and `0xCFC..=0xCFF` accesses decoded straight to
//! the two virtio slots; no function sat at 00:00.0, so the guest's
//! `pci_sanity_check` (the class/vendor scan behind
//! `pci_direct_probe`) found no host bridge, no Intel/Compaq vendor,
//! and no VGA -- `raw_pci_ops` stayed NULL and the whole virtio set
//! was guest-invisible (rev-w13-virtio-rng F-1).
//!
//! Model scope:
//!
//!   * `PciCf8` -- the latch: a byte-windowed 32-bit register (the
//!     honest form of "sub-dword writes": each byte lane merges
//!     independently, and a write straddling `0xCFC` partitions
//!     between the latch lanes and a real data-window cycle, which is
//!     what the chipset's two independent decodes do on silicon).
//!     `route()` maps the latched enable/bus/dev/func plus a
//!     CFC-window lane offset to the dispatch.
//!   * `PciFunc` -- the mounted topology: 00:00.0 host bridge,
//!     00:02.0 virtio-blk, 00:03.0 virtio-net, 00:04.0 virtio-rng
//!     (the corr-w13-virtio-rng lane's function, re-armed here
//!     through the same `route()` table -- one decode owner per
//!     function slot).
//!   * `PciHostBridge` -- the i440FX 82441FX PMC identity
//!     (0x8086:0x1237 rev 02, class 0x06 "host bridge") -- one
//!     function satisfies both `pci_sanity_check` predicates the
//!     guest tests. Writable surface mirrors QEMU's
//!     `pci_default_write_config` on a type-0 header: PCI_COMMAND
//!     bits IO/MEM/BME + INTx-disable, cache-line-size, latency
//!     timer, and the interrupt-line byte; BARs and the ID fields are
//!     read-only (writes drop and count).
//!   * `PciCensus` -- the leg's per-cycle evidence counters; the
//!     census line prints at the halt waypoint (ahead of
//!     `w9_halt_census`, which overflows the domain stack at this
//!     bound) and again at end-of-run.
//!
//! Parked: ECAM/MCFG (the guest has no MCFG table -- the CF8/CFC
//! path is the honest mechanism for this surface), bus > 0 decodes
//! (the topology mounts bus 0 only -- other buses route Absent), and
//! the PIIX3 ISA bridge at 00:01.0 (the virtio legs use MSI-X, not
//! legacy INTx links -- no function mounts there).
//!
//! Pure `no_std` model: the leg binds ports and census; host tests
//! drive the latch, the route matrix, and the cfg image directly.

/// Config space byte count a type-0 header exposes (256 bytes).
pub const CFG_SPACE_BYTES: usize = 256;

// -- Bus-0 topology --------------------------------------------------

/// The host bridge's device number (00:00.0).
pub const DEV_HOST_BRIDGE: u8 = 0;
/// virtio-blk's device number (00:02.0) -- `W11_PCI_DEVNO` in
/// linux_leg.rs.
pub const DEV_VIRTIO_BLK: u8 = 2;
/// virtio-net's device number (00:03.0) -- `W12_PCI_DEVNO`.
pub const DEV_VIRTIO_NET: u8 = 3;
/// virtio-rng's device number (00:04.0) -- `W13_PCI_DEVNO`. The
/// corr-w13-virtio-rng lane's dev-4 arm, carried into this table by
/// corr-w13-pci-hostbridge (rev F-1).
pub const DEV_VIRTIO_RNG: u8 = 4;
/// virtio-console's device number (00:05.0) -- `W22_PCI_DEVNO`. The
/// w22-virtio-console lane mounts it only when the opt-in feature
/// flag built the leg in: feature-off keeps the topology (and the
/// sibling scan census) byte-identical.
#[cfg(feature = "w22-virtio-console")]
pub const DEV_VIRTIO_CONSOLE: u8 = 5;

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
    /// The w22 virtio-console device at 00:05.0 (feature-gated).
    #[cfg(feature = "w22-virtio-console")]
    VirtioConsole,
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

    /// Power-on reset: the latched dword returns to the reset
    /// value (enable clear -- dead bus).
    pub fn reset(&mut self) {
        self.raw = 0;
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
        for i in 0..usize::from(size.min(4)) {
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
            #[cfg(feature = "w22-virtio-console")]
            DEV_VIRTIO_CONSOLE => PciRoute::Function(PciFunc::VirtioConsole, off),
            _ => PciRoute::Absent,
        }
    }
}

// -- The 00:00.0 host bridge -----------------------------------------

/// i440FX host-bridge vendor (Intel) -- satisfies the guest's
/// vendor-predicate sanity branch.
pub const HB_VENDOR: u16 = 0x8086;
/// i440FX host-bridge device id (82441FX PMC -- the QEMU pc
/// machine's 00:00.0).
pub const HB_DEVICE: u16 = 0x1237;
/// The part's revision id.
pub const HB_REVISION: u8 = 0x02;
/// PCI class byte at offset 0x0B: `PCI_CLASS_BRIDGE_HOST` -- the
/// class-predicate sanity branch.
pub const HB_CLASS_BYTE: u8 = 0x06;

/// Config-space field offsets (PCI type-0 header).
const CFG_COMMAND: usize = 0x04;
const CFG_CLASS_BYTE: usize = 0x0B;
const CFG_CLSZ: usize = 0x0C;
const CFG_LATENCY: usize = 0x0D;
const CFG_IRQ_LINE: usize = 0x3C;

/// PCI_COMMAND's writable bits -- IO/MEM/BME plus INTx-disable, the
/// same mask the virtio models apply (`PCI_COMMAND_WRITABLE`).
const COMMAND_WRITABLE: u16 = 0x0007 | (1 << 10);

/// A malformed config transaction on the host bridge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PciCfgError {
    /// Access size not 1/2/4 bytes.
    BadAccessSize {
        /// The rejected size.
        size: u8,
    },
    /// The byte range `offset..offset+size` leaves the 256-byte
    /// config space.
    OffsetOutOfRange {
        /// The rejected offset.
        offset: u16,
    },
}

/// The 00:00.0 function: one i440FX host bridge. The config image is
/// a flat 256-byte type-0 header; writes to read-only lanes drop per
/// PCI convention and count toward `ro_writes`.
pub struct PciHostBridge {
    cfg: [u8; CFG_SPACE_BYTES],
    malformed: u64,
    ro_writes: u64,
}

impl PciHostBridge {
    /// The reset image: the 82441FX identity dword, revision 02,
    /// class 0x06 (host bridge), single-function header, no BARs, no
    /// caps pointer, the QEMU-shaped subsystem pair the fused
    /// corr-w13-virtio-rng image carried at 0x2C, and the
    /// INTx-unwired line byte `0xFF` (pin 0x00 -- this model has no
    /// legacy interrupt route).
    #[must_use]
    pub fn new() -> Self {
        let mut cfg = [0u8; CFG_SPACE_BYTES];
        cfg[0x00..0x02].copy_from_slice(&HB_VENDOR.to_le_bytes());
        cfg[0x02..0x04].copy_from_slice(&HB_DEVICE.to_le_bytes());
        cfg[0x08] = HB_REVISION;
        cfg[CFG_CLASS_BYTE] = HB_CLASS_BYTE;
        cfg[0x2C..0x2E].copy_from_slice(&HOST_SUBSYS_VENDOR.to_le_bytes());
        cfg[0x2E..0x30].copy_from_slice(&HOST_SUBSYS_ID.to_le_bytes());
        cfg[CFG_IRQ_LINE] = 0xFF;
        Self {
            cfg,
            malformed: 0,
            ro_writes: 0,
        }
    }

    /// The writable mask for one config byte (`0` = read-only lane):
    /// the PCI_COMMAND halves plus the CLS/latency/IRQ-line bytes --
    /// the set QEMU's `pci_default_write_config` latches on a type-0
    /// header.
    fn lane_mask(at: usize) -> u8 {
        match at {
            CFG_COMMAND => COMMAND_WRITABLE as u8,
            x if x == CFG_COMMAND + 1 => (COMMAND_WRITABLE >> 8) as u8,
            CFG_CLSZ | CFG_LATENCY | CFG_IRQ_LINE => 0xFF,
            _ => 0,
        }
    }

    /// Read `size in {1,2,4}` bytes at `offset`.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, PciCfgError> {
        if size != 1 && size != 2 && size != 4 {
            return Err(PciCfgError::BadAccessSize { size });
        }
        let off = usize::from(offset);
        let end = off
            .checked_add(usize::from(size))
            .ok_or(PciCfgError::OffsetOutOfRange { offset })?;
        if end > CFG_SPACE_BYTES {
            return Err(PciCfgError::OffsetOutOfRange { offset });
        }
        let mut buf = [0u8; 4];
        buf[..usize::from(size)].copy_from_slice(&self.cfg[off..end]);
        Ok(u32::from_le_bytes(buf))
    }

    /// Write `size in {1,2,4}` bytes at `offset`. Writable lanes latch
    /// through their field masks; read-only lanes drop per PCI
    /// convention and one drop counts once.
    pub fn cfg_write(&mut self, offset: u16, size: u8, val: u32) -> Result<(), PciCfgError> {
        if size != 1 && size != 2 && size != 4 {
            self.malformed += 1;
            return Err(PciCfgError::BadAccessSize { size });
        }
        let off = usize::from(offset);
        let end = off
            .checked_add(usize::from(size))
            .ok_or(PciCfgError::OffsetOutOfRange { offset })?;
        if end > CFG_SPACE_BYTES {
            self.malformed += 1;
            return Err(PciCfgError::OffsetOutOfRange { offset });
        }
        let bytes = val.to_le_bytes();
        let mut dropped = false;
        for (i, b) in bytes[..usize::from(size)].iter().enumerate() {
            let at = off + i;
            let mask = Self::lane_mask(at);
            if mask == 0 {
                dropped = true;
            } else {
                self.cfg[at] = (self.cfg[at] & !mask) | (b & mask);
            }
        }
        if dropped {
            self.ro_writes += 1;
        }
        Ok(())
    }

    /// Config writes that erred on size/range.
    #[must_use]
    pub fn malformed(&self) -> u64 {
        self.malformed
    }

    /// Config writes that touched at least one read-only lane.
    #[must_use]
    pub fn ro_writes(&self) -> u64 {
        self.ro_writes
    }
}

// -- The census -------------------------------------------------------

/// The leg's per-access evidence counters over the mechanism: latch
/// and data-window traffic each direction, the dispatch outcome mix,
/// and the malformed/RO drop counts the host bridge reports.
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
    /// Data cycles that hit virtio-console (feature-gated; absent
    /// from the build when the w22 flag is off -- the census shape
    /// stays byte-identical to the pre-lane surface).
    #[cfg(feature = "w22-virtio-console")]
    pub con: u64,
    /// Data cycles at an enabled-but-unmounted bus/dev/func.
    pub absent: u64,
    /// Data cycles while the latch's enable bit was clear.
    pub disabled: u64,
    /// Data cycles a function rejected on size/range.
    pub malformed: u64,
}

// -- Union carry-over (fuse @1f2194da0) ------------------------------

// The integration-merged corr-w13-virtio-rng model's public const
// surface, kept verbatim by the add/add union: its `PciHostBridge`
// struct itself is superseded by this lane's (two 00:00.0 models
// answering one function cannot coexist -- the overlap is the
// reviewed collision), but the const names carry over so the
// sibling pin surface still binds. `HOST_SLOT`/`HOST_DEVNO` name
// the dropped flat-decode arm's wiring; this lane's topology
// table answers the same function through `PciFunc::HostBridge`.

/// Config-space image size on the dropped model (same 256 bytes).
pub const HOST_CFG_BYTES: usize = 256;
/// Vendor id -- Intel (same value as [`HB_VENDOR`]).
pub const HOST_VENDOR: u16 = HB_VENDOR;
/// Device id -- the i440FX PMC/Natoma (same value as [`HB_DEVICE`]).
pub const HOST_DEVICE: u16 = HB_DEVICE;
/// Revision -- QEMU's i440FX rev byte (same value as
/// [`HB_REVISION`]).
pub const HOST_REV: u8 = HB_REVISION;
/// The `PCI_CLASS_DEVICE` word for a host bridge (0x0600).
pub const HOST_CLASS: u16 = 0x0600;
/// Subsystem vendor on the fused image (the QEMU shape --
/// corr-w13-pci-hostbridge restored the dropped pair at 0x2C).
pub const HOST_SUBSYS_VENDOR: u16 = 0x1AF4;
/// Subsystem device id on the fused image.
pub const HOST_SUBSYS_ID: u16 = 0x1100;
/// The mechanism-1 `dev` field the function answers (00:00.0 --
/// same slot [`DEV_HOST_BRIDGE`] mounts).
pub const HOST_DEVNO: u32 = 0;
/// The flat-decode slot the dropped model's arm bound (this lane's
/// decode homes the bridge at slot 2).
pub const HOST_SLOT: usize = 3;
