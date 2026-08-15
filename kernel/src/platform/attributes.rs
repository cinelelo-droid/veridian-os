//! Safe attribute and capability bitmasks + small enums.
//!
//! These types classify platform resources without architecture-specific
//! control structures (APIC, GIC, VT-d, etc.). We do not depend on `bitflags`.

use core::fmt;

/// Enablement state for CPUs, domains, devices, and similar resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnabledState {
    /// Resource is discovered and currently enabled for use.
    Enabled,
    /// Resource is discovered but explicitly disabled.
    Disabled,
    /// Present in discovery but not currently usable (e.g. hot-standby).
    PresentButUnavailable,
    /// Enablement is not known from the source description.
    Unknown,
}

/// Portable classification of a physical memory region.
///
/// Kinds are firmware-facing categories (usable RAM, MMIO, ACPI reclaim, etc.)
/// and are part of semantic identity for memory nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryKind {
    /// Ordinary usable system RAM.
    Usable,
    /// Reserved by firmware or hardware; not general-purpose RAM.
    Reserved,
    /// Firmware-owned image or tables region.
    Firmware,
    /// Memory-mapped I/O window.
    Mmio,
    /// Persistent memory (survives power loss under platform policy).
    Persistent,
    /// Non-volatile storage presented as memory.
    NonVolatile,
    /// ACPI reclaimable memory (usable after tables are consumed).
    AcpiReclaimable,
    /// ACPI non-volatile storage region.
    AcpiNvs,
    /// Kernel image or loader-occupied region.
    KernelImage,
    /// UEFI boot-services memory.
    BootServices,
    /// UEFI runtime-services memory.
    RuntimeServices,
    /// Device-private memory not available as general RAM.
    DevicePrivate,
    /// Kind not classified by the source.
    Unknown,
}

/// Architecture class for CPUs (portable, not a full ISA description).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArchitectureClass {
    /// 64-bit x86 family.
    X86_64,
    /// 64-bit Arm architecture.
    Aarch64,
    /// 64-bit RISC-V.
    RiscV64,
    /// Synthetic/test architecture (fixtures only).
    Synthetic,
    /// Unrecognized architecture; payload is a diagnostic tag only.
    Unknown(u16),
}

/// Functional class of an interrupt domain (not vendor APIC/GIC IDs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterruptDomainClass {
    /// Local / per-CPU interrupt domain.
    Local,
    /// Global system interrupt domain.
    Global,
    /// Message-signaled interrupt domain.
    Msi,
    /// Virtualized interrupt domain.
    Virtual,
    /// Platform-defined interrupt domain.
    Platform,
    /// Class not classified by the source.
    Unknown,
}

/// Coarse bus technology classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusClass {
    /// PCI / PCIe hierarchy (architecture-independent bus model).
    Pci,
    /// Platform / system bus.
    Platform,
    /// Memory-mapped bus segment.
    Mmio,
    /// Virtual bus (hypervisor or synthetic).
    Virtual,
    /// USB host controller bus.
    Usb,
    /// Class not classified by the source.
    Unknown,
}

/// Coarse functional classification of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceClass {
    /// Network interface or adapter.
    Network,
    /// Storage controller or device.
    Storage,
    /// Graphics / display device.
    Graphics,
    /// Human-input device.
    Input,
    /// Timer hardware presented as a device node.
    Timer,
    /// Interrupt controller presented as a device node.
    InterruptController,
    /// DMA engine or controller.
    Dma,
    /// Generic platform device.
    Platform,
    /// Virtual / paravirtual device.
    Virtual,
    /// Class not classified by the source.
    Unknown,
}

/// How a device is located in the platform (portable locators).
///
/// A generic PCI locator is allowed: PCI is multi-architecture and is
/// represented without ACPI, ECAM, or x86-specific configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceLocator {
    /// PCI segment/bus/device/function address (BDF).
    Pci {
        /// PCI segment group.
        segment: u16,
        /// Bus number within the segment.
        bus: u8,
        /// Device number (must be ≤ 31 when validated).
        device: u8,
        /// Function number (must be ≤ 7 when validated).
        function: u8,
    },
    /// Memory-mapped register window used as a locator.
    Mmio {
        /// Physical base address of the window.
        base: u64,
        /// Length in bytes (must be non-zero when validated).
        length: u64,
    },
    /// Platform-namespace identifier (e.g. synthetic or SoC fabric id).
    Platform {
        /// Namespace distinguishing platform id schemes.
        namespace: u32,
        /// Identifier within the namespace.
        identifier: u64,
    },
    /// Virtual transport locator (hypervisor / VirtIO-like).
    Virtual {
        /// Transport kind tag.
        transport: u16,
        /// Identifier on that transport.
        identifier: u64,
    },
    /// Locator not available from the source.
    Unknown,
}

impl DeviceLocator {
    /// Returns `true` when a PCI BDF is in range (`device ≤ 31`, `function ≤ 7`).
    ///
    /// Segment and bus are accepted as `u16`/`u8` full range; only device and
    /// function are constrained by the PCI configuration space layout.
    pub fn validate_pci(_segment: u16, _bus: u8, device: u8, function: u8) -> bool {
        device <= 31 && function <= 7
    }
}

/// Policy for whether two memory regions may occupy overlapping PA ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    /// Overlap is permitted by model policy for this pair of kinds.
    Allowed,
    /// Overlap is always rejected.
    Forbidden,
    /// Overlap is allowed only when a priority rule resolves ownership
    /// (not used as free-form permission in P0/P1 acceptance paths).
    RequiresPriority,
}

/// Memory access/attribute bitmask for a memory region.
///
/// Unknown bits are preserved when constructed from firmware-like data so
/// adapters do not silently drop source information.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MemoryAttributes(u32);

impl MemoryAttributes {
    /// Region may be read.
    pub const READABLE: u32 = 1 << 0;
    /// Region may be written.
    pub const WRITABLE: u32 = 1 << 1;
    /// Region may be executed.
    pub const EXECUTABLE: u32 = 1 << 2;
    /// Region is cacheable under platform policy.
    pub const CACHEABLE: u32 = 1 << 3;
    /// Region is prefetchable.
    pub const PREFETCHABLE: u32 = 1 << 4;
    /// Region is volatile (not persistent).
    pub const VOLATILE: u32 = 1 << 5;

    /// Empty attribute set (no known bits set).
    pub const fn empty() -> Self {
        MemoryAttributes(0)
    }

    /// Construct from a raw bitmask, preserving unknown bits for firmware fidelity.
    pub const fn from_bits(bits: u32) -> Self {
        MemoryAttributes(bits)
    }

    /// Returns the raw bitmask, including any unknown bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if every bit in `flag` is set.
    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    /// Returns `true` if any bit in `mask` is set.
    pub const fn intersects(self, mask: u32) -> bool {
        (self.0 & mask) != 0
    }

    /// Sets all bits in `flag`.
    pub const fn insert(&mut self, flag: u32) {
        self.0 |= flag;
    }

    /// Clears all bits in `flag`.
    pub const fn remove(&mut self, flag: u32) {
        self.0 &= !flag;
    }
}

impl fmt::Debug for MemoryAttributes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MemoryAttributes(0x{:08x})", self.0)
    }
}

/// Device capability bitmask (DMA, interrupts, hotplug, MSI/MSI-X).
///
/// Bits are portable capability flags, not architecture-specific feature
/// registers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DeviceCapabilities(u32);

impl DeviceCapabilities {
    /// Device can perform DMA.
    pub const DMA: u32 = 1 << 0;
    /// Device can raise interrupts.
    pub const INTERRUPT: u32 = 1 << 1;
    /// Device supports hotplug.
    pub const HOTPLUG: u32 = 1 << 2;
    /// Device supports MSI.
    pub const MSI: u32 = 1 << 3;
    /// Device supports MSI-X.
    pub const MSIX: u32 = 1 << 4;

    /// Construct from a raw bitmask (unknown bits preserved).
    pub const fn from_bits(bits: u32) -> Self {
        DeviceCapabilities(bits)
    }

    /// Returns the raw capability bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if every bit in `flag` is set.
    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }
}

impl fmt::Debug for DeviceCapabilities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceCapabilities(0x{:08x})", self.0)
    }
}

/// Interrupt signaling capability bitmask for interrupt domains/controllers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct InterruptCapabilities(u32);

impl InterruptCapabilities {
    /// Edge-triggered interrupts are supported.
    pub const EDGE_TRIGGERED: u32 = 1 << 0;
    /// Level-triggered interrupts are supported.
    pub const LEVEL_TRIGGERED: u32 = 1 << 1;
    /// Active-high polarity is supported.
    pub const ACTIVE_HIGH: u32 = 1 << 2;
    /// Active-low polarity is supported.
    pub const ACTIVE_LOW: u32 = 1 << 3;
    /// MSI-style message interrupts are supported.
    pub const MSI: u32 = 1 << 4;

    /// Construct from a raw bitmask (unknown bits preserved).
    pub const fn from_bits(bits: u32) -> Self {
        InterruptCapabilities(bits)
    }

    /// Returns the raw capability bits.
    pub const fn bits(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for InterruptCapabilities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InterruptCapabilities(0x{:08x})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pci_bdf_validation() {
        assert!(DeviceLocator::validate_pci(0, 0, 0, 0));
        assert!(DeviceLocator::validate_pci(0, 0, 31, 7));
        assert!(!DeviceLocator::validate_pci(0, 0, 32, 0));
        assert!(!DeviceLocator::validate_pci(0, 0, 0, 8));
    }

    #[test]
    fn memory_attributes_preserve_unknown_bits() {
        let m = MemoryAttributes::from_bits(0xFFFF_FFFF);
        assert!(m.contains(MemoryAttributes::READABLE));
        assert_eq!(m.bits(), 0xFFFF_FFFF);
    }
}
