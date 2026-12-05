//! Static device identity and IOMMU ownership topology.
//!
//! The model contains only firmware-derived topology facts. It does not probe
//! PCI configuration space, touch I/O ports, discover hardware, or program an
//! IOMMU. All storage is bounded by compile-time array capacities.

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::{InterruptSource, PciBdf};

/// A strongly typed platform-device identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceId {
    /// A PCI segment/bus/device/function identity.
    Pci(PciBdf),
    /// A platform-specific identity in a named namespace.
    Platform {
        /// Namespace assigned by the describing firmware source.
        namespace: u32,
        /// Identity within the namespace.
        identifier: u64,
    },
}

impl DeviceId {
    /// Construct a PCI device identity.
    #[must_use]
    pub const fn pci(bdf: PciBdf) -> Self {
        Self::Pci(bdf)
    }

    /// Construct a generic platform device identity.
    #[must_use]
    pub const fn platform(namespace: u32, identifier: u64) -> Self {
        Self::Platform {
            namespace,
            identifier,
        }
    }

    /// Return the PCI BDF when this is a PCI identity.
    #[must_use]
    pub const fn as_pci(self) -> Option<PciBdf> {
        match self {
            Self::Pci(bdf) => Some(bdf),
            Self::Platform { .. } => None,
        }
    }
}

/// High-level device classification used by platform policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceType {
    /// Network interface or network controller.
    Network,
    /// Block, storage, or storage-controller device.
    Storage,
    /// Display or graphics device.
    Display,
    /// Human-interface or input device.
    Input,
    /// Serial or console device.
    Serial,
    /// Other device class identified by a stable policy tag.
    Generic(u16),
}

/// A device record in the static platform tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformDevice {
    id: DeviceId,
    device_type: DeviceType,
    capabilities: DeviceCapabilities,
    interrupt_source: InterruptSource,
}

impl PlatformDevice {
    /// Construct a device record linking its capabilities and PM-2 interrupt
    /// source identity.
    #[must_use]
    pub const fn new(
        id: DeviceId,
        device_type: DeviceType,
        capabilities: DeviceCapabilities,
        interrupt_source: InterruptSource,
    ) -> Self {
        Self {
            id,
            device_type,
            capabilities,
            interrupt_source,
        }
    }

    /// Return the unique device identity.
    #[must_use]
    pub const fn id(self) -> DeviceId {
        self.id
    }

    /// Return the high-level device classification.
    #[must_use]
    pub const fn device_type(self) -> DeviceType {
        self.device_type
    }

    /// Return the device capability bitmask.
    #[must_use]
    pub const fn capabilities(self) -> DeviceCapabilities {
        self.capabilities
    }

    /// Return the PM-2 interrupt source linked to this device.
    #[must_use]
    pub const fn interrupt_source(self) -> InterruptSource {
        self.interrupt_source
    }
}

/// A deterministic set-like scope of devices managed by one IOMMU unit.
///
/// The variants are intentionally small and explicit. Scope overlap is
/// decidable without enumerating devices: a segment contains its buses and
/// exact PCI devices, while a platform namespace contains exact platform IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceScope {
    /// One exact device identity.
    Exact(DeviceId),
    /// Every PCI device in one segment group.
    PciSegment {
        /// PCI segment group.
        segment: u16,
    },
    /// Every PCI device on one bus in one segment group.
    PciBus {
        /// PCI segment group.
        segment: u16,
        /// PCI bus number.
        bus: u8,
    },
    /// Every platform device in one namespace.
    PlatformNamespace {
        /// Platform identity namespace.
        namespace: u32,
    },
}

impl DeviceScope {
    /// Construct an exact-device scope.
    #[must_use]
    pub const fn exact(device: DeviceId) -> Self {
        Self::Exact(device)
    }

    /// Construct a whole-PCI-segment scope.
    #[must_use]
    pub const fn pci_segment(segment: u16) -> Self {
        Self::PciSegment { segment }
    }

    /// Construct a PCI-bus scope.
    #[must_use]
    pub const fn pci_bus(segment: u16, bus: u8) -> Self {
        Self::PciBus { segment, bus }
    }

    /// Construct a platform-namespace scope.
    #[must_use]
    pub const fn platform_namespace(namespace: u32) -> Self {
        Self::PlatformNamespace { namespace }
    }

    /// Return whether this scope contains the supplied device identity.
    #[must_use]
    pub fn contains(self, device: DeviceId) -> bool {
        match (self, device) {
            (Self::Exact(expected), actual) => expected == actual,
            (Self::PciSegment { segment }, DeviceId::Pci(bdf)) => bdf.segment() == segment,
            (Self::PciBus { segment, bus }, DeviceId::Pci(bdf)) => {
                bdf.segment() == segment && bdf.bus() == bus
            }
            (
                Self::PlatformNamespace { namespace },
                DeviceId::Platform {
                    namespace: actual, ..
                },
            ) => namespace == actual,
            (Self::PciSegment { .. }, DeviceId::Platform { .. })
            | (Self::PciBus { .. }, DeviceId::Platform { .. })
            | (Self::PlatformNamespace { .. }, DeviceId::Pci(_)) => false,
        }
    }

    /// Return whether two scopes share at least one possible device identity.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => left == right,
            (Self::Exact(device), scope) | (scope, Self::Exact(device)) => scope.contains(device),
            (Self::PciSegment { segment: left }, Self::PciSegment { segment: right }) => {
                left == right
            }
            (
                Self::PciSegment { segment },
                Self::PciBus {
                    segment: bus_segment,
                    ..
                },
            )
            | (
                Self::PciBus {
                    segment: bus_segment,
                    ..
                },
                Self::PciSegment { segment },
            ) => segment == bus_segment,
            (
                Self::PciBus {
                    segment: left_segment,
                    bus: left_bus,
                },
                Self::PciBus {
                    segment: right_segment,
                    bus: right_bus,
                },
            ) => left_segment == right_segment && left_bus == right_bus,
            (
                Self::PlatformNamespace { namespace: left },
                Self::PlatformNamespace { namespace: right },
            ) => left == right,
            (Self::PciSegment { .. }, Self::PlatformNamespace { .. })
            | (Self::PciBus { .. }, Self::PlatformNamespace { .. })
            | (Self::PlatformNamespace { .. }, Self::PciSegment { .. })
            | (Self::PlatformNamespace { .. }, Self::PciBus { .. }) => false,
        }
    }
}

/// A uniquely identified IOMMU unit and its firmware-derived device scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IommuUnit {
    id: IommuUnitId,
    scope: DeviceScope,
}

impl IommuUnit {
    /// Construct an IOMMU unit policy record.
    #[must_use]
    pub const fn new(id: IommuUnitId, scope: DeviceScope) -> Self {
        Self { id, scope }
    }

    /// Return the unique IOMMU unit identity.
    #[must_use]
    pub const fn id(self) -> IommuUnitId {
        self.id
    }

    /// Return the unit's managed-device scope.
    #[must_use]
    pub const fn scope(self) -> DeviceScope {
        self.scope
    }
}

/// Stable identifier for an IOMMU unit in the static topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IommuUnitId(u32);

impl IommuUnitId {
    /// Construct an IOMMU unit identifier.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// Return the identifier value.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A bounded static device and IOMMU topology.
///
/// Both device and IOMMU storage are bounded by `MAX_DEVICES`; no dynamic
/// allocation is used. IOMMU scopes are checked pairwise on registration, so
/// a successful lookup can return at most one owning unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceTree<const MAX_DEVICES: usize> {
    devices: [Option<PlatformDevice>; MAX_DEVICES],
    iommu_units: [Option<IommuUnit>; MAX_DEVICES],
    device_count: usize,
    iommu_count: usize,
}

impl<const MAX_DEVICES: usize> DeviceTree<MAX_DEVICES> {
    /// Construct an empty static device tree.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            devices: [None; MAX_DEVICES],
            iommu_units: [None; MAX_DEVICES],
            device_count: 0,
            iommu_count: 0,
        }
    }

    /// Return the number of registered devices.
    #[must_use]
    pub const fn device_count(self) -> usize {
        self.device_count
    }

    /// Return the number of registered IOMMU units.
    #[must_use]
    pub const fn iommu_count(self) -> usize {
        self.iommu_count
    }

    /// Register a device, rejecting duplicate identities transactionally.
    pub fn register_device(&mut self, device: PlatformDevice) -> Result<()> {
        if self
            .devices
            .iter()
            .flatten()
            .any(|existing| existing.id() == device.id())
        {
            return Err(PlatformError::DuplicateDevice);
        }
        let slot = self
            .devices
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(device);
        self.device_count += 1;
        Ok(())
    }

    /// Register an IOMMU unit after rejecting duplicate IDs and overlapping
    /// scopes.
    pub fn register_iommu(&mut self, unit: IommuUnit) -> Result<()> {
        if self
            .iommu_units
            .iter()
            .flatten()
            .any(|existing| existing.id() == unit.id())
        {
            return Err(PlatformError::DuplicateIommuUnit);
        }
        if self
            .iommu_units
            .iter()
            .flatten()
            .any(|existing| existing.scope().overlaps(unit.scope()))
        {
            return Err(PlatformError::IommuScopeCollision);
        }
        let slot = self
            .iommu_units
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::IommuCapacityExceeded)?;
        *slot = Some(unit);
        self.iommu_count += 1;
        Ok(())
    }

    /// Return a registered device record, if present.
    #[must_use]
    pub fn device(&self, id: &DeviceId) -> Option<PlatformDevice> {
        self.devices
            .iter()
            .flatten()
            .find(|device| device.id() == *id)
            .copied()
    }

    /// Resolve a registered device to its unique IOMMU unit, if scoped.
    #[must_use]
    pub fn resolve_device_iommu(&self, id: &DeviceId) -> Option<IommuUnitId> {
        self.device(id)?;
        self.iommu_units
            .iter()
            .flatten()
            .find(|unit| unit.scope().contains(*id))
            .map(|unit| unit.id())
    }

    /// Alias for [`Self::resolve_device_iommu`] used by topology policy code.
    #[must_use]
    pub fn resolve_iommu(&self, id: &DeviceId) -> Option<IommuUnitId> {
        self.resolve_device_iommu(id)
    }

    /// Resolve a registered device to its PM-2 interrupt source, if present.
    #[must_use]
    pub fn resolve_interrupt_source(&self, id: &DeviceId) -> Option<InterruptSource> {
        self.device(id).map(PlatformDevice::interrupt_source)
    }

    /// Iterate registered devices without allocating.
    pub fn devices(&self) -> impl Iterator<Item = &PlatformDevice> + '_ {
        self.devices.iter().flatten()
    }

    /// Iterate registered IOMMU units without allocating.
    pub fn iommu_units(&self) -> impl Iterator<Item = &IommuUnit> + '_ {
        self.iommu_units.iter().flatten()
    }
}

impl<const MAX_DEVICES: usize> Default for DeviceTree<MAX_DEVICES> {
    fn default() -> Self {
        Self::new()
    }
}
