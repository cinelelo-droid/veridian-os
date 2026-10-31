//! Read-only PCI enumeration: DeviceNode emission and fabric hierarchy (P2-R7).
//!
//! Observes a preconfigured PCI snapshot through [`PciConfigAccess`], imports
//! R6 PCI hosts / whole-host IOMMU managers, and emits a semantic fragment.
//! Never assigns bus numbers, sizes BARs, or writes configuration space.

use crate::platform::attributes::{BusClass, DeviceCapabilities, DeviceClass};
use crate::platform::node::{BusNode, DeviceNode, IommuUnitNode};
use crate::platform::{
    FirmwareSource, NodeId, PlatformError, PlatformGraph, PlatformNode, RelationKind,
};

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentNodeId,
    FragmentRelation,
};
use crate::platform::adapters::pci_config::{
    PciBarKind, PciConfigAccess, PciLocation, read_exact, read_u8, read_u16_le, read_u32_le,
};
use crate::platform::adapters::pci_dma::{PciConfigLayout, pci_host_bus_range};
use crate::platform::adapters::semantic::{
    SemanticAdapterOutput, SemanticSourceObjectMap, SemanticSourceObjectOrigin,
    add_relation_checked, emit_described_by_firmware, emit_firmware_node, emit_firmware_parent,
    provenance_for, record_node_delta, validate_semantic_output,
};

// ---------------------------------------------------------------------------
// Object tags (classification only)
// ---------------------------------------------------------------------------

/// Compact classification tag for a PCI host firmware evidence node.
pub const PCI_TAG_HOST: u32 = u32::from_le_bytes(*b"PHST");

/// Compact classification tag for a PCI fabric bus firmware evidence node.
pub const PCI_TAG_BUS: u32 = u32::from_le_bytes(*b"PBUS");

/// Compact classification tag for a PCI function firmware evidence node.
pub const PCI_TAG_FUNCTION: u32 = u32::from_le_bytes(*b"PCIF");

/// Base tag for assigned BAR firmware evidence (`| bar_index`).
pub const PCI_TAG_BAR_BASE: u32 = 0xB000_0000;

/// Base tag for standard capability firmware evidence (`| capability_id`).
pub const PCI_TAG_CAPABILITY_BASE: u32 = 0xC000_0000;

/// Compact classification tag for an imported whole-host IOMMU firmware node.
pub const PCI_TAG_IMPORTED_IOMMU: u32 = u32::from_le_bytes(*b"PIOM");

// ---------------------------------------------------------------------------
// Fabric bus identity namespace
// ---------------------------------------------------------------------------

/// Namespace marker for concrete PCI fabric bus ids (distinct from R6 hosts).
pub const PCI_FABRIC_BUS_ID_BASE: u32 = 0x4000_0000;

/// Encodes a fabric bus number into a model `bus_id`.
pub fn pci_fabric_bus_id(bus: u8) -> u32 {
    PCI_FABRIC_BUS_ID_BASE | u32::from(bus)
}

/// Decodes a fabric `bus_id` into a bus number.
pub fn pci_fabric_bus_number(bus_id: u32) -> Result<u8> {
    if bus_id & PCI_FABRIC_BUS_ID_BASE != PCI_FABRIC_BUS_ID_BASE {
        return Err(AdapterError::InvalidPciFabricBusId { bus_id });
    }
    // Only the low 8 bits may be set besides the namespace marker.
    if bus_id & !PCI_FABRIC_BUS_ID_BASE & !0xFF != 0 {
        return Err(AdapterError::InvalidPciFabricBusId { bus_id });
    }
    Ok((bus_id & 0xFF) as u8)
}

// ---------------------------------------------------------------------------
// Modes and configuration
// ---------------------------------------------------------------------------

/// Selects whether PCI configuration space is observed.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciEnumerationMode {
    /// Return an empty valid fragment without consulting configuration space.
    Disabled,
    /// Observe a read-only snapshot of a preconfigured PCI hierarchy.
    ReadOnlyConfiguredSnapshot,
}

/// Policy for interpreting BAR register values.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciBarEvidenceMode {
    /// Do not interpret BAR registers.
    Disabled,
    /// Materialize only BARs with non-zero assigned bases (no sizing writes).
    AssignedOnly,
}

/// Policy for walking the standard capability linked list.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciCapabilityDiscovery {
    /// Do not walk capability lists.
    Disabled,
    /// Walk the standard linked list within the first 256 configuration bytes.
    StandardLinkedList,
}

/// Policy for inheriting whole-host IOMMU management from the R6 base graph.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciIommuInheritance {
    /// Do not emit Device/Bus → IOMMU relations.
    Disabled,
    /// Inherit only proven R6 host `ManagedByIommu` coverage.
    WholeHostOnly,
}

/// Explicit configuration for [`enumerate_pci_semantics`].
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciEnumerationConfig {
    source_instance: u32,
    mode: PciEnumerationMode,
    bar_evidence: PciBarEvidenceMode,
    capability_discovery: PciCapabilityDiscovery,
    iommu_inheritance: PciIommuInheritance,
    extended_capability_discovery: crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityDiscovery,
}

impl PciEnumerationConfig {
    /// Constructs an explicit enumeration configuration.
    pub fn try_new(
        source_instance: u32,
        mode: PciEnumerationMode,
        bar_evidence: PciBarEvidenceMode,
        capability_discovery: PciCapabilityDiscovery,
        iommu_inheritance: PciIommuInheritance,
        extended_capability_discovery: crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityDiscovery,
    ) -> Result<Self> {
        Ok(PciEnumerationConfig {
            source_instance,
            mode,
            bar_evidence,
            capability_discovery,
            iommu_inheritance,
            extended_capability_discovery,
        })
    }

    /// Source instance stamped on all PCI Enumeration provenance.
    pub const fn source_instance(self) -> u32 {
        self.source_instance
    }

    /// Enumeration operating mode.
    pub const fn mode(self) -> PciEnumerationMode {
        self.mode
    }

    /// BAR evidence policy.
    pub const fn bar_evidence(self) -> PciBarEvidenceMode {
        self.bar_evidence
    }

    /// Capability discovery policy.
    pub const fn capability_discovery(self) -> PciCapabilityDiscovery {
        self.capability_discovery
    }

    /// IOMMU inheritance policy.
    pub const fn iommu_inheritance(self) -> PciIommuInheritance {
        self.iommu_inheritance
    }

    /// Extended capability discovery policy.
    pub const fn extended_capability_discovery(
        self,
    ) -> crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityDiscovery {
        self.extended_capability_discovery
    }
}

// ---------------------------------------------------------------------------
// Class code
// ---------------------------------------------------------------------------

/// PCI Class Code triple from the configuration header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciClassCode {
    base: u8,
    subclass: u8,
    programming_interface: u8,
}

impl PciClassCode {
    /// Constructs a class code triple.
    pub const fn new(base: u8, subclass: u8, programming_interface: u8) -> Self {
        PciClassCode {
            base,
            subclass,
            programming_interface,
        }
    }

    /// Base class byte.
    pub const fn base(self) -> u8 {
        self.base
    }

    /// Subclass byte.
    pub const fn subclass(self) -> u8 {
        self.subclass
    }

    /// Programming interface byte.
    pub const fn programming_interface(self) -> u8 {
        self.programming_interface
    }

    /// Maps the class code onto the portable model [`DeviceClass`].
    pub const fn device_class(self) -> DeviceClass {
        match self.base {
            0x01 => DeviceClass::Storage,
            0x02 => DeviceClass::Network,
            0x03 => DeviceClass::Graphics,
            0x09 => DeviceClass::Input,
            0x08 => match self.subclass {
                0x00 => DeviceClass::InterruptController,
                0x02 | 0x03 => DeviceClass::Timer,
                _ => DeviceClass::Unknown,
            },
            0x05 | 0x06 | 0x07 | 0x0B | 0x0C | 0x12 => DeviceClass::Platform,
            _ => DeviceClass::Unknown,
        }
    }
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

/// Decoder report for a successful PCI enumeration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PciEnumerationReport {
    /// PCI hosts selected from the base graph.
    pub hosts_selected: u32,
    /// Selected hosts that carry a whole-host IOMMU manager.
    pub hosts_with_whole_iommu: u32,

    /// Fabric buses scanned (including root).
    pub buses_scanned: u32,
    /// Fabric bus nodes emitted.
    pub buses_emitted: u32,

    /// Function-0 configuration probes.
    pub function_zero_probes: u32,
    /// Additional function 1..=7 probes.
    pub additional_function_probes: u32,
    /// Present functions observed.
    pub functions_present: u32,
    /// DeviceNodes emitted (must equal `functions_present`).
    pub devices_emitted: u32,

    /// Function-0 headers with the multifunction bit set.
    pub multifunction_devices: u32,

    /// Header-type bridge functions observed.
    pub bridges_present: u32,
    /// Bridges with a usable secondary/subordinate range.
    pub configured_bridges: u32,
    /// Bridges that do not introduce a child bus.
    pub unconfigured_bridges: u32,
    /// Secondary fabric buses introduced by configured bridges.
    pub secondary_buses_discovered: u32,

    /// BAR registers read under AssignedOnly.
    pub bar_registers_read: u32,
    /// BAR firmware objects emitted.
    pub bar_objects_emitted: u32,
    /// BAR registers observed as zero / unassigned.
    pub bar_registers_zero_or_unassigned: u32,
    /// 64-bit BAR pairs consumed.
    pub bar_64bit_pairs: u32,

    /// Standard capability entries observed.
    pub standard_capabilities: u32,
    /// Unknown standard capability IDs preserved as evidence.
    pub unknown_standard_capabilities: u32,
    /// Functions with MSI capability.
    pub msi_devices: u32,
    /// Functions with MSI-X capability.
    pub msix_devices: u32,
    /// Functions with PCI Express capability ID.
    pub pcie_capabilities_observed: u32,
    /// Status.CapabilitiesList clear while the capability pointer was non-zero.
    ///
    /// The pointer is observed once and ignored; the list is not walked.
    pub capability_pointer_ignored_without_status_bit: u32,
    /// Policy counter: extended capability discovery deferred (`Disabled` on PCIe function).
    pub extended_capability_discovery_deferred: u32,

    /// Extended capability entries observed under SelectedReadOnlyEvidence.
    pub extended_capabilities: u32,
    /// Unknown extended capability IDs preserved as generic evidence.
    pub unknown_extended_capabilities: u32,
    /// AER capabilities observed.
    pub aer_capabilities: u32,
    /// ACS capabilities observed.
    pub acs_capabilities: u32,
    /// ARI capabilities observed.
    pub ari_capabilities: u32,
    /// ATS capabilities observed.
    pub ats_capabilities: u32,
    /// SR-IOV capabilities observed.
    pub sriov_capabilities: u32,
    /// PRI capabilities observed.
    pub pri_capabilities: u32,
    /// PASID capabilities observed.
    pub pasid_capabilities: u32,
    /// Resizable BAR capabilities observed.
    pub resizable_bar_capabilities: u32,
    /// Resizable BAR entries observed.
    pub resizable_bar_entries: u32,
    /// CAM functions that cannot expose extended space.
    pub extended_capability_space_unavailable: u32,
    /// ECAM functions without a standard PCIe capability (scan not applicable).
    pub extended_capability_scan_not_applicable: u32,
    /// Extended capability snapshot rechecks performed.
    pub extended_capability_snapshot_rechecks: u32,

    /// Imported whole-host IOMMU units.
    pub imported_iommu_units: u32,
    /// Bus → IOMMU relations emitted.
    pub bus_iommu_relations: u32,
    /// Device → IOMMU relations emitted.
    pub device_iommu_relations: u32,
    /// Devices on unmanaged hosts (IOMMU relation deferred).
    pub device_iommu_relations_deferred: u32,

    /// Functions with unsupported header types (basic evidence kept).
    pub unsupported_header_types: u32,
    /// Snapshot rechecks performed after progressive reads.
    pub snapshot_rechecks: u32,

    /// Firmware evidence nodes emitted.
    pub firmware_nodes: u32,
}

impl PciEnumerationReport {
    fn bump(counter: &mut u32) -> Result<()> {
        *counter = counter
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Internal snapshots
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct HostSnapshot {
    segment: u16,
    layout: PciConfigLayout,
    bus_start: u8,
    bus_end: u8,
    bus_node: BusNode,
    iommu: Option<IommuUnitNode>,
}

#[derive(Clone, Copy)]
struct PciFunctionHeader {
    location: PciLocation,
    vendor_id: u16,
    device_id: u16,
    command: u16,
    status: u16,
    revision: u8,
    programming_interface: u8,
    subclass: u8,
    base_class: u8,
    header_type: u8,
    multifunction: bool,
    interrupt_line: u8,
    interrupt_pin: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PciBridgeSnapshot {
    location: PciLocation,
    primary: u8,
    secondary: u8,
    subordinate: u8,
    configured: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PciBusSnapshot {
    segment: u16,
    bus: u8,
    host_index: usize,
    /// Parent fabric bus number, or `None` when the parent is the PCI host.
    parent_fabric_bus: Option<u8>,
    /// Bridge function that introduced this secondary bus (None for root).
    bridge_location: Option<PciLocation>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PciFunctionSnapshot {
    header: PciFunctionHeader,
    host_index: usize,
    bridge: Option<PciBridgeSnapshot>,
    header_layout: u8,
    capabilities: DeviceCapabilities,
    has_msi: bool,
    has_msix: bool,
    has_pcie: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PciBarSnapshot {
    location: PciLocation,
    index: u8,
    kind: PciBarKind,
    base: u64,
    prefetchable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PciCapabilitySnapshot {
    location: PciLocation,
    offset: u16,
    capability_id: u8,
    next: u8,
}

// Manual PartialEq for header (used in conflict detection)
impl PartialEq for PciFunctionHeader {
    fn eq(&self, other: &Self) -> bool {
        self.location == other.location
            && self.vendor_id == other.vendor_id
            && self.device_id == other.device_id
            && self.command == other.command
            && self.status == other.status
            && self.revision == other.revision
            && self.programming_interface == other.programming_interface
            && self.subclass == other.subclass
            && self.base_class == other.base_class
            && self.header_type == other.header_type
            && self.multifunction == other.multifunction
            && self.interrupt_line == other.interrupt_line
            && self.interrupt_pin == other.interrupt_pin
    }
}

impl Eq for PciFunctionHeader {}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Enumerates preconfigured PCI functions into a semantic adapter fragment.
///
/// `base` must contain R6 PCI hosts (and optional whole-host IOMMU relations).
/// Configuration space is observed only through `access`.
///
/// On any error the entire output is discarded (atomicity).
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
pub fn enumerate_pci_semantics<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_HOSTS: usize,
    const MAX_BUSES: usize,
    const MAX_FUNCTIONS: usize,
    const MAX_BAR_OBJECTS: usize,
    const MAX_CAPABILITY_OBJECTS: usize,
    const MAX_EXTENDED_CAPABILITY_OBJECTS: usize,
    A: PciConfigAccess,
>(
    fragment_id: FragmentId,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    access: &A,
    config: PciEnumerationConfig,
) -> Result<SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, PciEnumerationReport>> {
    // MAX_EXTENDED_CAPABILITY_OBJECTS bounds both extended-capability FirmwareNodes
    // and Resizable BAR entry objects in this monomorphisation (shared budget).
    let source = FirmwareSource::PciEnumeration;
    let source_instance = config.source_instance();

    if config.mode() == PciEnumerationMode::Disabled {
        return empty_output(fragment_id, source, source_instance);
    }

    let mut hosts: [Option<HostSnapshot>; MAX_HOSTS] = [None; MAX_HOSTS];
    let host_count = select_hosts(base, config.iommu_inheritance(), &mut hosts)?;

    if host_count == 0 {
        return empty_output(fragment_id, source, source_instance);
    }

    let mut buses: [Option<PciBusSnapshot>; MAX_BUSES] = [None; MAX_BUSES];
    let mut bus_count = 0usize;
    let mut functions: [Option<PciFunctionSnapshot>; MAX_FUNCTIONS] = [None; MAX_FUNCTIONS];
    let mut function_count = 0usize;
    let mut bars: [Option<PciBarSnapshot>; MAX_BAR_OBJECTS] = [None; MAX_BAR_OBJECTS];
    let mut bar_count = 0usize;
    let mut capabilities: [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS] =
        [None; MAX_CAPABILITY_OBJECTS];
    let mut capability_count = 0usize;
    let mut extended_caps: [Option<crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityEntry>;
        MAX_EXTENDED_CAPABILITY_OBJECTS] = [None; MAX_EXTENDED_CAPABILITY_OBJECTS];
    let mut extended_cap_count = 0usize;
    let mut rbar_entries: [Option<crate::platform::adapters::pci_extended_capabilities::PciResizableBarEntrySnapshot>;
        MAX_EXTENDED_CAPABILITY_OBJECTS] = [None; MAX_EXTENDED_CAPABILITY_OBJECTS];
    let mut rbar_count = 0usize;
    let mut report = PciEnumerationReport {
        hosts_selected: u32::try_from(host_count).map_err(|_| AdapterError::CounterOverflow)?,
        ..PciEnumerationReport::default()
    };

    for host_index in 0..host_count {
        let host =
            hosts[host_index].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        if host.iommu.is_some() {
            PciEnumerationReport::bump(&mut report.hosts_with_whole_iommu)?;
        }
        scan_host(
            host_index,
            &host,
            access,
            config,
            &mut buses,
            &mut bus_count,
            &mut functions,
            &mut function_count,
            &mut bars,
            &mut bar_count,
            &mut capabilities,
            &mut capability_count,
            &mut extended_caps,
            &mut extended_cap_count,
            &mut rbar_entries,
            &mut rbar_count,
            &mut report,
        )?;
    }

    // Stable ordering: functions by BDF, buses by segment/bus.
    sort_functions(&mut functions, function_count);
    sort_buses(&mut buses, bus_count);
    sort_bars(&mut bars, bar_count);
    sort_capabilities(&mut capabilities, capability_count);

    // Emit fragment.
    let mut objects = SemanticSourceObjectMap::<MAX_OBJECTS>::try_new(source, source_instance)?;
    let mut builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        source,
        source_instance,
    )?;
    let mut adapter_report = AdapterReport::default();

    // Maps from staging indices to local handles.
    let mut host_handles: [Option<FragmentNodeId>; MAX_HOSTS] = [None; MAX_HOSTS];
    let mut host_fw_handles: [Option<FragmentNodeId>; MAX_HOSTS] = [None; MAX_HOSTS];
    let mut iommu_handles: [Option<FragmentNodeId>; MAX_HOSTS] = [None; MAX_HOSTS];
    let mut iommu_fw_handles: [Option<FragmentNodeId>; MAX_HOSTS] = [None; MAX_HOSTS];
    let mut bus_handles: [Option<FragmentNodeId>; MAX_BUSES] = [None; MAX_BUSES];
    let mut bus_fw_handles: [Option<FragmentNodeId>; MAX_BUSES] = [None; MAX_BUSES];
    // Function firmware handle keyed by function staging index.
    let mut function_fw_handles: [Option<FragmentNodeId>; MAX_FUNCTIONS] = [None; MAX_FUNCTIONS];

    // 1. Imported hosts
    for host_index in 0..host_count {
        let host =
            hosts[host_index].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let origin = SemanticSourceObjectOrigin::PciHost {
            segment: host.segment,
            layout: host.layout,
            bus_start: host.bus_start,
            bus_end: host.bus_end,
        };
        let (fw, obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            origin,
            PCI_TAG_HOST,
            &mut adapter_report,
        )?;
        PciEnumerationReport::bump(&mut report.firmware_nodes)?;
        host_fw_handles[host_index] = Some(fw);

        let mut bus = host.bus_node;
        bus.provenance = provenance_for(source, source_instance, obj);
        let before = builder.node_count();
        let handle = builder.add_node(PlatformNode::Bus(bus))?;
        record_node_delta(before, builder.node_count(), &mut adapter_report)?;
        emit_described_by_firmware(&mut builder, handle, fw, &mut adapter_report)?;
        host_handles[host_index] = Some(handle);
    }

    // 2. Imported IOMMUs
    if config.iommu_inheritance() == PciIommuInheritance::WholeHostOnly {
        for host_index in 0..host_count {
            let host =
                hosts[host_index].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            if let Some(mut unit) = host.iommu {
                let origin = SemanticSourceObjectOrigin::PciImportedIommu {
                    unit_id: unit.unit_id,
                };
                let (fw, obj) = emit_firmware_node(
                    &mut builder,
                    &mut objects,
                    origin,
                    PCI_TAG_IMPORTED_IOMMU,
                    &mut adapter_report,
                )?;
                PciEnumerationReport::bump(&mut report.firmware_nodes)?;
                iommu_fw_handles[host_index] = Some(fw);

                unit.provenance = provenance_for(source, source_instance, obj);
                let before = builder.node_count();
                let handle = builder.add_node(PlatformNode::Iommu(unit))?;
                record_node_delta(before, builder.node_count(), &mut adapter_report)?;
                emit_described_by_firmware(&mut builder, handle, fw, &mut adapter_report)?;
                iommu_handles[host_index] = Some(handle);
                PciEnumerationReport::bump(&mut report.imported_iommu_units)?;

                // host ManagedByIommu
                let host_h = host_handles[host_index]
                    .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
                emit_managed_by_iommu(&mut builder, host_h, handle, &mut adapter_report)?;
                PciEnumerationReport::bump(&mut report.bus_iommu_relations)?;
            }
        }
    }

    // 3. Fabric buses (root firmware parent now; secondary deferred until functions exist)
    for i in 0..bus_count {
        let snap = buses[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let origin = SemanticSourceObjectOrigin::PciBus {
            segment: snap.segment,
            bus: snap.bus,
        };
        let (fw, obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            origin,
            PCI_TAG_BUS,
            &mut adapter_report,
        )?;
        PciEnumerationReport::bump(&mut report.firmware_nodes)?;
        bus_fw_handles[i] = Some(fw);

        if snap.bridge_location.is_none() {
            // root fabric bus firmware → host firmware
            let host_fw = host_fw_handles[snap.host_index]
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            emit_firmware_parent(&mut builder, fw, host_fw, &mut adapter_report)?;
        }

        let provenance = provenance_for(source, source_instance, obj);
        let bus_node = BusNode {
            bus_id: pci_fabric_bus_id(snap.bus),
            class: BusClass::Pci,
            addressing_domain: snap.segment,
            hotplug_capable: false,
            dma_capable: true,
            provenance,
        };
        let before = builder.node_count();
        let handle = builder.add_node(PlatformNode::Bus(bus_node))?;
        record_node_delta(before, builder.node_count(), &mut adapter_report)?;
        emit_described_by_firmware(&mut builder, handle, fw, &mut adapter_report)?;
        bus_handles[i] = Some(handle);
        PciEnumerationReport::bump(&mut report.buses_emitted)?;
    }

    // AttachedToBus hierarchy for fabric buses
    for i in 0..bus_count {
        let snap = buses[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let bus_h = bus_handles[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        match snap.parent_fabric_bus {
            None => {
                let host_h = host_handles[snap.host_index]
                    .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
                emit_attached_to_bus(&mut builder, bus_h, host_h, &mut adapter_report)?;
            }
            Some(parent_bus) => {
                let parent_h =
                    find_bus_handle(&buses, bus_count, &bus_handles, snap.segment, parent_bus)?;
                emit_attached_to_bus(&mut builder, bus_h, parent_h, &mut adapter_report)?;
            }
        }

        if config.iommu_inheritance() == PciIommuInheritance::WholeHostOnly
            && let Some(iommu_h) = iommu_handles[snap.host_index]
        {
            emit_managed_by_iommu(&mut builder, bus_h, iommu_h, &mut adapter_report)?;
            PciEnumerationReport::bump(&mut report.bus_iommu_relations)?;
        }
    }

    // 4. DeviceNodes + function firmware
    for fi in 0..function_count {
        let snap = functions[fi].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let location = snap.header.location;
        let origin = SemanticSourceObjectOrigin::PciFunction {
            location,
            header_layout: snap.header_layout,
            base_class: snap.header.base_class,
            subclass: snap.header.subclass,
            programming_interface: snap.header.programming_interface,
        };
        let (fw, obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            origin,
            PCI_TAG_FUNCTION,
            &mut adapter_report,
        )?;
        PciEnumerationReport::bump(&mut report.firmware_nodes)?;
        function_fw_handles[fi] = Some(fw);

        let bus_fw = find_bus_fw(
            &buses,
            bus_count,
            &bus_fw_handles,
            location.segment(),
            location.bus(),
        )?;
        emit_firmware_parent(&mut builder, fw, bus_fw, &mut adapter_report)?;

        let provenance = provenance_for(source, source_instance, obj);
        let device = DeviceNode {
            class: PciClassCode::new(
                snap.header.base_class,
                snap.header.subclass,
                snap.header.programming_interface,
            )
            .device_class(),
            vendor_id: Some(snap.header.vendor_id),
            device_id: Some(snap.header.device_id),
            revision: Some(snap.header.revision),
            locator: location.locator(),
            capabilities: snap.capabilities,
            provenance,
        };
        let before = builder.node_count();
        let handle = builder.add_node(PlatformNode::Device(device))?;
        record_node_delta(before, builder.node_count(), &mut adapter_report)?;
        emit_described_by_firmware(&mut builder, handle, fw, &mut adapter_report)?;
        PciEnumerationReport::bump(&mut report.devices_emitted)?;

        let bus_h = find_bus_handle(
            &buses,
            bus_count,
            &bus_handles,
            location.segment(),
            location.bus(),
        )?;
        emit_attached_to_bus(&mut builder, handle, bus_h, &mut adapter_report)?;

        if config.iommu_inheritance() == PciIommuInheritance::WholeHostOnly {
            if let Some(iommu_h) = iommu_handles[snap.host_index] {
                emit_managed_by_iommu(&mut builder, handle, iommu_h, &mut adapter_report)?;
                PciEnumerationReport::bump(&mut report.device_iommu_relations)?;
            } else {
                PciEnumerationReport::bump(&mut report.device_iommu_relations_deferred)?;
            }
        }
    }

    // Secondary bus evidence: firmware parent + DescribedByFirmware via bridge function.
    for i in 0..bus_count {
        let snap = buses[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        if let Some(bridge_loc) = snap.bridge_location {
            let bus_fw =
                bus_fw_handles[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let bus_h =
                bus_handles[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let bridge_fw =
                find_function_fw(&functions, function_count, &function_fw_handles, bridge_loc)?;
            emit_firmware_parent(&mut builder, bus_fw, bridge_fw, &mut adapter_report)?;
            emit_described_by_firmware(&mut builder, bus_h, bridge_fw, &mut adapter_report)?;
        }
    }

    // 5. BAR firmware objects
    if config.bar_evidence() == PciBarEvidenceMode::AssignedOnly {
        for bi in 0..bar_count {
            let bar = bars[bi].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let origin = SemanticSourceObjectOrigin::PciBar {
                location: bar.location,
                index: bar.index,
                kind: bar.kind,
                base: bar.base,
                prefetchable: bar.prefetchable,
            };
            let tag = PCI_TAG_BAR_BASE | u32::from(bar.index);
            let (fw, _) =
                emit_firmware_node(&mut builder, &mut objects, origin, tag, &mut adapter_report)?;
            PciEnumerationReport::bump(&mut report.firmware_nodes)?;
            PciEnumerationReport::bump(&mut report.bar_objects_emitted)?;
            let parent_fw = find_function_fw(
                &functions,
                function_count,
                &function_fw_handles,
                bar.location,
            )?;
            emit_firmware_parent(&mut builder, fw, parent_fw, &mut adapter_report)?;
        }
    }

    // 6. Capability firmware objects
    if config.capability_discovery() == PciCapabilityDiscovery::StandardLinkedList {
        for ci in 0..capability_count {
            let cap =
                capabilities[ci].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let origin = SemanticSourceObjectOrigin::PciCapability {
                location: cap.location,
                offset: cap.offset,
                capability_id: cap.capability_id,
            };
            let tag = PCI_TAG_CAPABILITY_BASE | u32::from(cap.capability_id);
            let (fw, _) =
                emit_firmware_node(&mut builder, &mut objects, origin, tag, &mut adapter_report)?;
            PciEnumerationReport::bump(&mut report.firmware_nodes)?;
            let parent_fw = find_function_fw(
                &functions,
                function_count,
                &function_fw_handles,
                cap.location,
            )?;
            emit_firmware_parent(&mut builder, fw, parent_fw, &mut adapter_report)?;
        }
    }

    // 7. Extended capability FirmwareNodes (recheck before any fragment output).
    if config.extended_capability_discovery()
        == crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence
    {
        // Recheck all staged extended capability snapshots against live config.
        // Each entry is re-read with the layout recorded at discovery time.
        if extended_cap_count > 0 || rbar_count > 0 {
            let rechecks = crate::platform::adapters::pci_extended_capabilities::recheck_extended_capabilities(
                access,
                &extended_caps,
                extended_cap_count,
            )?;
            report.extended_capability_snapshot_rechecks = report
                .extended_capability_snapshot_rechecks
                .checked_add(rechecks)
                .ok_or(AdapterError::CounterOverflow)?;
            let rbar_rechecks = crate::platform::adapters::pci_extended_capabilities::recheck_resizable_bar_entries(
                access,
                &rbar_entries,
                rbar_count,
            )?;
            report.extended_capability_snapshot_rechecks = report
                .extended_capability_snapshot_rechecks
                .checked_add(rbar_rechecks)
                .ok_or(AdapterError::CounterOverflow)?;
        }

        // Sort extended caps by (segment, bus, device, function, offset).
        for i in 1..extended_cap_count {
            let mut j = i;
            while j > 0 {
                let (a, b) = match (extended_caps[j - 1], extended_caps[j]) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                let ka = (
                    a.location.segment(),
                    a.location.bus(),
                    a.location.device(),
                    a.location.function(),
                    a.offset,
                );
                let kb = (
                    b.location.segment(),
                    b.location.bus(),
                    b.location.device(),
                    b.location.function(),
                    b.offset,
                );
                if kb < ka {
                    extended_caps.swap(j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
        }

        // Emit extended capability FirmwareNodes + parent to function firmware.
        let mut ext_fw_handles: [Option<FragmentNodeId>; MAX_EXTENDED_CAPABILITY_OBJECTS] =
            [None; MAX_EXTENDED_CAPABILITY_OBJECTS];
        for ei in 0..extended_cap_count {
            let entry = extended_caps[ei]
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let origin = SemanticSourceObjectOrigin::PciExtendedCapability {
                location: entry.location,
                offset: entry.offset,
                version: entry.header.version(),
                snapshot: entry.snapshot,
            };
            let tag = crate::platform::adapters::pci_extended_capabilities::PCI_TAG_EXTENDED_CAPABILITY_BASE
                | u32::from(entry.header.capability_id());
            let (fw, _) =
                emit_firmware_node(&mut builder, &mut objects, origin, tag, &mut adapter_report)?;
            // Emission phase must not re-count discovery counters; only firmware_nodes.
            PciEnumerationReport::bump(&mut report.firmware_nodes)?;
            let parent_fw = find_function_fw(
                &functions,
                function_count,
                &function_fw_handles,
                entry.location,
            )?;
            emit_firmware_parent(&mut builder, fw, parent_fw, &mut adapter_report)?;
            ext_fw_handles[ei] = Some(fw);
        }

        // Sort RBAR entries by (BDF, capability_offset, bar_index).
        for i in 1..rbar_count {
            let mut j = i;
            while j > 0 {
                let (a, b) = match (rbar_entries[j - 1], rbar_entries[j]) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                let ka = (
                    a.location().segment(),
                    a.location().bus(),
                    a.location().device(),
                    a.location().function(),
                    a.capability_offset(),
                    a.bar_index(),
                );
                let kb = (
                    b.location().segment(),
                    b.location().bus(),
                    b.location().device(),
                    b.location().function(),
                    b.capability_offset(),
                    b.bar_index(),
                );
                if kb < ka {
                    rbar_entries.swap(j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
        }

        for ri in 0..rbar_count {
            let entry = rbar_entries[ri]
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let origin = SemanticSourceObjectOrigin::PciResizableBarEntry {
                location: entry.location(),
                capability_offset: entry.capability_offset(),
                bar_index: entry.bar_index(),
                supported_size_mask: entry.supported_size_mask(),
                current_size_encoding: entry.current_size_encoding(),
            };
            let tag = crate::platform::adapters::pci_extended_capabilities::PCI_TAG_RESIZABLE_BAR_ENTRY_BASE
                | u32::from(entry.bar_index());
            let (fw, _) =
                emit_firmware_node(&mut builder, &mut objects, origin, tag, &mut adapter_report)?;
            PciEnumerationReport::bump(&mut report.firmware_nodes)?;
            // Parent is the extended capability FirmwareNode for the same BDF+offset.
            let mut parent: Option<FragmentNodeId> = None;
            for ei in 0..extended_cap_count {
                let Some(cap) = extended_caps[ei] else {
                    continue;
                };
                if cap.location == entry.location()
                    && cap.offset == entry.capability_offset()
                    && cap.header.capability_id()
                        == crate::platform::adapters::pci_extended_capabilities::PCI_EXT_CAP_ID_RESIZABLE_BAR
                {
                    parent = ext_fw_handles[ei];
                    break;
                }
            }
            let parent_fw = parent.ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            emit_firmware_parent(&mut builder, fw, parent_fw, &mut adapter_report)?;
        }
    }

    reconcile_report(&report, config)?;

    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;

    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        report,
    ))
}

// ---------------------------------------------------------------------------
// Empty output
// ---------------------------------------------------------------------------

fn empty_output<const MAX_NODES: usize, const MAX_RELATIONS: usize, const MAX_OBJECTS: usize>(
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, PciEnumerationReport>> {
    let objects = SemanticSourceObjectMap::<MAX_OBJECTS>::try_new(source, source_instance)?;
    let builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        source,
        source_instance,
    )?;
    let adapter_report = AdapterReport::default();
    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        PciEnumerationReport::default(),
    ))
}

/// Empty PCI enumeration output for callers that need a typed R7 handle without
/// discovering functions (for example IORT-only routing against an R6 base that
/// already carries DeviceNodes).
pub fn empty_pci_enumeration_output(
    fragment_id: FragmentId,
    source_instance: u32,
) -> Result<SemanticAdapterOutput<0, 0, 0, PciEnumerationReport>> {
    empty_output(fragment_id, FirmwareSource::PciEnumeration, source_instance)
}

// ---------------------------------------------------------------------------
// Host selection
// ---------------------------------------------------------------------------

#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] host buffer
fn select_hosts<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_HOSTS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    iommu_mode: PciIommuInheritance,
    hosts: &mut [Option<HostSnapshot>; MAX_HOSTS],
) -> Result<usize> {
    // Collect into a temporary side buffer via the output array.
    let mut count = 0usize;

    for (node_id, node) in base.iter_nodes() {
        let PlatformNode::Bus(bus) = node else {
            continue;
        };
        if bus.class != BusClass::Pci {
            continue;
        }
        let Ok((layout, bus_start, bus_end)) = pci_host_bus_range(bus.bus_id) else {
            // Ordinary fabric PCI buses are not hosts.
            continue;
        };
        if bus_start > bus_end {
            return Err(AdapterError::InvalidPciBusRange {
                segment: bus.addressing_domain,
                start: bus_start,
                end: bus_end,
            });
        }

        let iommu = if iommu_mode == PciIommuInheritance::WholeHostOnly {
            find_whole_host_iommu(base, node_id)?
        } else {
            None
        };

        if count >= MAX_HOSTS {
            return Err(AdapterError::PciEnumerationHostCapacityExceeded);
        }
        hosts[count] = Some(HostSnapshot {
            segment: bus.addressing_domain,
            layout,
            bus_start,
            bus_end,
            bus_node: *bus,
            iommu,
        });
        count += 1;
    }

    // Sort hosts: segment, bus_start, bus_end, layout
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let a = hosts[j - 1].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let b = hosts[j].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            let less = (b.segment, b.bus_start, b.bus_end, layout_ord(b.layout))
                < (a.segment, a.bus_start, a.bus_end, layout_ord(a.layout));
            if less {
                hosts.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }

    // Overlap check per segment
    for i in 0..count {
        let a = hosts[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        for j in (i + 1)..count {
            let b = hosts[j].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            if a.segment != b.segment {
                continue;
            }
            if a.bus_start <= b.bus_end && b.bus_start <= a.bus_end {
                return Err(AdapterError::OverlappingPciBusRanges { segment: a.segment });
            }
        }
    }

    Ok(count)
}

fn layout_ord(layout: PciConfigLayout) -> u8 {
    match layout {
        PciConfigLayout::Ecam => 0,
        PciConfigLayout::Cam => 1,
    }
}

fn find_whole_host_iommu<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    host_id: NodeId,
) -> Result<Option<IommuUnitNode>> {
    let mut found: Option<IommuUnitNode> = None;
    for rel in base.iter_relations() {
        if rel.kind != RelationKind::ManagedByIommu {
            continue;
        }
        if rel.source != host_id {
            continue;
        }
        let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
        let PlatformNode::Iommu(unit) = target else {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        };
        if found.is_some() {
            return Err(AdapterError::Model(PlatformError::MultipleParentsForbidden));
        }
        found = Some(*unit);
    }
    Ok(found)
}

// ---------------------------------------------------------------------------
// Host scan
// ---------------------------------------------------------------------------

/// A fixed-array scan deliberately passes all staging buffers explicitly so
/// the operation remains heap-free and transactional.
#[allow(clippy::too_many_arguments)]
fn scan_host<
    A: PciConfigAccess,
    const MAX_BUSES: usize,
    const MAX_FUNCTIONS: usize,
    const MAX_BAR_OBJECTS: usize,
    const MAX_CAPABILITY_OBJECTS: usize,
    const MAX_EXTENDED_CAPABILITY_OBJECTS: usize,
>(
    host_index: usize,
    host: &HostSnapshot,
    access: &A,
    config: PciEnumerationConfig,
    buses: &mut [Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: &mut usize,
    functions: &mut [Option<PciFunctionSnapshot>; MAX_FUNCTIONS],
    function_count: &mut usize,
    bars: &mut [Option<PciBarSnapshot>; MAX_BAR_OBJECTS],
    bar_count: &mut usize,
    capabilities: &mut [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS],
    capability_count: &mut usize,
    extended_caps: &mut [Option<crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityEntry>;
             MAX_EXTENDED_CAPABILITY_OBJECTS],
    extended_cap_count: &mut usize,
    rbar_entries: &mut [Option<crate::platform::adapters::pci_extended_capabilities::PciResizableBarEntrySnapshot>;
             MAX_EXTENDED_CAPABILITY_OBJECTS],
    rbar_count: &mut usize,
    report: &mut PciEnumerationReport,
) -> Result<()> {
    let mut visited = [false; 256];
    let mut queue = [0u8; 256];
    let mut q_head = 0usize;
    let mut q_tail = 0usize;

    // Root fabric bus
    push_bus(
        buses,
        bus_count,
        PciBusSnapshot {
            segment: host.segment,
            bus: host.bus_start,
            host_index,
            parent_fabric_bus: None,
            bridge_location: None,
        },
    )?;
    queue[q_tail] = host.bus_start;
    q_tail += 1;
    visited[host.bus_start as usize] = true;

    while q_head < q_tail {
        let bus = queue[q_head];
        q_head += 1;
        PciEnumerationReport::bump(&mut report.buses_scanned)?;

        for device in 0u8..=31 {
            let loc0 = PciLocation::try_new(host.segment, bus, device, 0)?;
            PciEnumerationReport::bump(&mut report.function_zero_probes)?;
            let present0 = probe_function(
                host_index,
                host,
                access,
                config,
                loc0,
                true,
                functions,
                function_count,
                bars,
                bar_count,
                capabilities,
                capability_count,
                extended_caps,
                extended_cap_count,
                rbar_entries,
                rbar_count,
                report,
            )?;
            let Some(func0) = present0 else {
                continue;
            };

            // Configured bridge may introduce secondary bus.
            if let Some(bridge) = func0.bridge
                && bridge.configured
            {
                introduce_secondary_bus(
                    host_index,
                    host,
                    bus,
                    bridge,
                    &mut visited,
                    &mut queue,
                    &mut q_tail,
                    buses,
                    bus_count,
                    report,
                )?;
            }

            if func0.header.multifunction {
                PciEnumerationReport::bump(&mut report.multifunction_devices)?;
                for function in 1u8..=7 {
                    let loc = PciLocation::try_new(host.segment, bus, device, function)?;
                    PciEnumerationReport::bump(&mut report.additional_function_probes)?;
                    let present = probe_function(
                        host_index,
                        host,
                        access,
                        config,
                        loc,
                        false,
                        functions,
                        function_count,
                        bars,
                        bar_count,
                        capabilities,
                        capability_count,
                        extended_caps,
                        extended_cap_count,
                        rbar_entries,
                        rbar_count,
                        report,
                    )?;
                    if let Some(func) = present
                        && let Some(bridge) = func.bridge
                        && bridge.configured
                    {
                        introduce_secondary_bus(
                            host_index,
                            host,
                            bus,
                            bridge,
                            &mut visited,
                            &mut queue,
                            &mut q_tail,
                            buses,
                            bus_count,
                            report,
                        )?;
                    }
                }
            }
        }
    }

    Ok(())
}

/// Walks fabric-bus parent links without recursion.
///
/// Returns `true` when `possible_ancestor` appears on the path from
/// `descendant` toward the root. Cycles in the already-recorded hierarchy
/// surface as [`AdapterError::PciBridgeBusCycle`]. Hop count is bounded by
/// `bus_count` (never a fixed limit other than staging capacity).
fn is_fabric_bus_ancestor<const MAX_BUSES: usize>(
    buses: &[Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: usize,
    segment: u16,
    possible_ancestor: u8,
    descendant: u8,
) -> Result<bool> {
    if possible_ancestor == descendant {
        return Ok(true);
    }

    let mut current = descendant;
    let mut seen = [false; 256];
    let mut hops = 0usize;

    loop {
        if hops >= bus_count {
            return Err(AdapterError::PciBridgeBusCycle {
                segment,
                bus: current,
            });
        }
        if seen[current as usize] {
            return Err(AdapterError::PciBridgeBusCycle {
                segment,
                bus: current,
            });
        }
        seen[current as usize] = true;
        hops = hops
            .checked_add(1)
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        let Some(idx) = find_bus_index(buses, bus_count, segment, current) else {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        };
        let snap = buses[idx].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        match snap.parent_fabric_bus {
            Some(parent) => {
                if parent == possible_ancestor {
                    return Ok(true);
                }
                current = parent;
            }
            None => return Ok(false),
        }
    }
}

/// Introduces or reuses a secondary fabric bus under explicit bridge authority.
///
/// Reuse requires identical host, parent fabric bus, and bridge BDF. Distinct
/// bridges claiming the same secondary are rejected even when they share a
/// parent bus number.
#[allow(clippy::too_many_arguments)]
fn introduce_secondary_bus<const MAX_BUSES: usize>(
    host_index: usize,
    host: &HostSnapshot,
    current_bus: u8,
    bridge: PciBridgeSnapshot,
    visited: &mut [bool; 256],
    queue: &mut [u8; 256],
    q_tail: &mut usize,
    buses: &mut [Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: &mut usize,
    report: &mut PciEnumerationReport,
) -> Result<()> {
    let secondary = bridge.secondary;

    // 1. Secondary must not be the bus currently being scanned.
    if secondary == current_bus {
        return Err(AdapterError::PciBridgeBusCycle {
            segment: host.segment,
            bus: secondary,
        });
    }

    // 2. Secondary must not be an ancestor of the current bus (incl. root).
    if is_fabric_bus_ancestor(buses, *bus_count, host.segment, secondary, current_bus)? {
        return Err(AdapterError::PciBridgeBusCycle {
            segment: host.segment,
            bus: secondary,
        });
    }

    // 3–4. Existing snapshot: reuse only under identical authority.
    if let Some(existing_idx) = find_bus_index(buses, *bus_count, host.segment, secondary) {
        let existing =
            buses[existing_idx].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        let same_authority = existing.host_index == host_index
            && existing.parent_fabric_bus == Some(current_bus)
            && existing.bridge_location == Some(bridge.location);

        if same_authority {
            // Idempotent observation of the same bridge claim — no re-queue.
            return Ok(());
        }

        // Root fabric bus (no bridge) cannot be reclaimed as a secondary.
        // Never fabricate bridge = 00:00.0 / parent = 0 for that case.
        match (existing.parent_fabric_bus, existing.bridge_location) {
            (None, _) | (_, None) => {
                return Err(AdapterError::PciBridgeBusCycle {
                    segment: host.segment,
                    bus: secondary,
                });
            }
            (Some(first_parent), Some(first_bridge)) => {
                return Err(AdapterError::ConflictingPciBridgeBusClaim {
                    segment: host.segment,
                    bus: secondary,
                    first_bridge,
                    second_bridge: bridge.location,
                    first_parent,
                    second_parent: current_bus,
                });
            }
        }
    }

    // 5. Secondary must not already be marked visited without a snapshot.
    if visited[secondary as usize] {
        return Err(AdapterError::PciBridgeBusCycle {
            segment: host.segment,
            bus: secondary,
        });
    }

    // 6–10. Capacity, insert, mark visited, enqueue, report.
    push_bus(
        buses,
        bus_count,
        PciBusSnapshot {
            segment: host.segment,
            bus: secondary,
            host_index,
            parent_fabric_bus: Some(current_bus),
            bridge_location: Some(bridge.location),
        },
    )?;
    visited[secondary as usize] = true;
    if *q_tail >= 256 {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    queue[*q_tail] = secondary;
    *q_tail += 1;
    PciEnumerationReport::bump(&mut report.secondary_buses_discovered)?;
    Ok(())
}

fn push_bus<const MAX_BUSES: usize>(
    buses: &mut [Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: &mut usize,
    snap: PciBusSnapshot,
) -> Result<()> {
    // Conflict if same segment/bus with different snapshot.
    if let Some(idx) = find_bus_index(buses, *bus_count, snap.segment, snap.bus) {
        let existing = buses[idx].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        if existing != snap {
            return Err(AdapterError::ConflictingPciBusSnapshot {
                segment: snap.segment,
                bus: snap.bus,
            });
        }
        return Ok(());
    }
    if *bus_count >= MAX_BUSES {
        return Err(AdapterError::PciEnumerationBusCapacityExceeded);
    }
    buses[*bus_count] = Some(snap);
    *bus_count += 1;
    Ok(())
}

#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] bus buffer
fn find_bus_index<const MAX_BUSES: usize>(
    buses: &[Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: usize,
    segment: u16,
    bus: u8,
) -> Option<usize> {
    for i in 0..bus_count {
        if let Some(s) = buses[i]
            && s.segment == segment
            && s.bus == bus
        {
            return Some(i);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Function probe
// ---------------------------------------------------------------------------

/// Progressive config reads feed multiple staging buffers; arguments stay
/// explicit so the probe remains heap-free and transactional.
#[allow(clippy::too_many_arguments)]
fn probe_function<
    A: PciConfigAccess,
    const MAX_FUNCTIONS: usize,
    const MAX_BAR_OBJECTS: usize,
    const MAX_CAPABILITY_OBJECTS: usize,
    const MAX_EXTENDED_CAPABILITY_OBJECTS: usize,
>(
    host_index: usize,
    host: &HostSnapshot,
    access: &A,
    config: PciEnumerationConfig,
    location: PciLocation,
    is_function_zero: bool,
    functions: &mut [Option<PciFunctionSnapshot>; MAX_FUNCTIONS],
    function_count: &mut usize,
    bars: &mut [Option<PciBarSnapshot>; MAX_BAR_OBJECTS],
    bar_count: &mut usize,
    capabilities: &mut [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS],
    capability_count: &mut usize,
    extended_caps: &mut [Option<crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilityEntry>;
             MAX_EXTENDED_CAPABILITY_OBJECTS],
    extended_cap_count: &mut usize,
    rbar_entries: &mut [Option<crate::platform::adapters::pci_extended_capabilities::PciResizableBarEntrySnapshot>;
             MAX_EXTENDED_CAPABILITY_OBJECTS],
    rbar_count: &mut usize,
    report: &mut PciEnumerationReport,
) -> Result<Option<PciFunctionSnapshot>> {
    let layout = host.layout;
    let vendor_id = read_u16_le(access, location, layout, 0x00)?;
    if vendor_id == 0xFFFF {
        return Ok(None);
    }
    if vendor_id == 0 {
        return Err(AdapterError::InvalidPciVendorId {
            location,
            vendor_id: 0,
        });
    }

    let device_id = read_u16_le(access, location, layout, 0x02)?;
    let command = read_u16_le(access, location, layout, 0x04)?;
    let status = read_u16_le(access, location, layout, 0x06)?;
    let revision = read_u8(access, location, layout, 0x08)?;
    let programming_interface = read_u8(access, location, layout, 0x09)?;
    let subclass = read_u8(access, location, layout, 0x0A)?;
    let base_class = read_u8(access, location, layout, 0x0B)?;
    let header_type_raw = read_u8(access, location, layout, 0x0E)?;
    let interrupt_line = read_u8(access, location, layout, 0x3C)?;
    let interrupt_pin = read_u8(access, location, layout, 0x3D)?;

    let multifunction = (header_type_raw & 0x80) != 0;
    let header_layout = header_type_raw & 0x7F;

    let header = PciFunctionHeader {
        location,
        vendor_id,
        device_id,
        command,
        status,
        revision,
        programming_interface,
        subclass,
        base_class,
        header_type: header_layout,
        multifunction,
        interrupt_line,
        interrupt_pin,
    };
    let _ = is_function_zero;

    // Bridge / class coherence
    let mut bridge = None;
    let mut unsupported = false;
    match header_layout {
        0x00 => {}
        0x01 => {
            if base_class != 0x06 || subclass != 0x04 {
                return Err(AdapterError::PciBridgeHeaderClassMismatch {
                    location,
                    header_type: header_layout,
                    base_class,
                    subclass,
                });
            }
            let primary = read_u8(access, location, layout, 0x18)?;
            let secondary = read_u8(access, location, layout, 0x19)?;
            let subordinate = read_u8(access, location, layout, 0x1A)?;
            // Classic unconfigured firmware leaves secondary/subordinate at
            // zero with primary zero. A non-zero primary claiming secondary 0
            // is a real (invalid) claim and must be validated for cycles.
            let configured = subordinate >= secondary && !(primary == 0 && secondary == 0);
            if configured {
                if primary != location.bus() {
                    return Err(AdapterError::PciBridgePrimaryBusMismatch {
                        location,
                        expected: location.bus(),
                        observed: primary,
                    });
                }
                if secondary == primary || secondary > subordinate {
                    return Err(AdapterError::InvalidPciBridgeBusRange {
                        location,
                        primary,
                        secondary,
                        subordinate,
                    });
                }
                if secondary < host.bus_start
                    || secondary > host.bus_end
                    || subordinate < host.bus_start
                    || subordinate > host.bus_end
                {
                    return Err(AdapterError::PciBridgeBusOutsideHost {
                        location,
                        secondary,
                        subordinate,
                        host_start: host.bus_start,
                        host_end: host.bus_end,
                    });
                }
            }
            bridge = Some(PciBridgeSnapshot {
                location,
                primary,
                secondary,
                subordinate,
                configured,
            });
            PciEnumerationReport::bump(&mut report.bridges_present)?;
            if configured {
                PciEnumerationReport::bump(&mut report.configured_bridges)?;
            } else {
                PciEnumerationReport::bump(&mut report.unconfigured_bridges)?;
            }
        }
        _ => {
            // CardBus / reserved: basic evidence only.
            unsupported = true;
            PciEnumerationReport::bump(&mut report.unsupported_header_types)?;
            // Class 0x06/0x04 without header type 0x01 is also a mismatch when
            // header is ordinary — checked only for type 0x01 above.
            if base_class == 0x06 && subclass == 0x04 {
                return Err(AdapterError::PciBridgeHeaderClassMismatch {
                    location,
                    header_type: header_layout,
                    base_class,
                    subclass,
                });
            }
        }
    }

    // Also reject ordinary header with bridge class.
    if header_layout == 0x00 && base_class == 0x06 && subclass == 0x04 {
        return Err(AdapterError::PciBridgeHeaderClassMismatch {
            location,
            header_type: header_layout,
            base_class,
            subclass,
        });
    }

    // Capability walk (before capabilities bit construction).
    let mut has_msi = false;
    let mut has_msix = false;
    let mut has_pcie = false;
    if !unsupported && config.capability_discovery() == PciCapabilityDiscovery::StandardLinkedList {
        walk_capabilities(
            access,
            location,
            layout,
            status,
            &mut has_msi,
            &mut has_msix,
            &mut has_pcie,
            capabilities,
            capability_count,
            report,
        )?;
    }

    // BAR parsing
    if !unsupported && config.bar_evidence() == PciBarEvidenceMode::AssignedOnly {
        let bar_slots = match header_layout {
            0x00 => 6u8,
            0x01 => 2u8,
            _ => 0u8,
        };
        parse_bars(access, location, layout, bar_slots, bars, bar_count, report)?;
    }

    // Snapshot recheck of 0x00..0x0F
    recheck_header(access, location, layout, &header, report)?;

    // DeviceCapabilities
    if interrupt_pin > 4 {
        return Err(AdapterError::InvalidPciInterruptPin {
            location,
            pin: interrupt_pin,
        });
    }
    let mut caps = DeviceCapabilities::from_bits(0);
    if (command & (1 << 2)) != 0 {
        caps = DeviceCapabilities::from_bits(caps.bits() | DeviceCapabilities::DMA);
    }
    let interrupt = (1..=4).contains(&interrupt_pin) || has_msi || has_msix;
    if interrupt {
        caps = DeviceCapabilities::from_bits(caps.bits() | DeviceCapabilities::INTERRUPT);
    }
    if has_msi {
        caps = DeviceCapabilities::from_bits(caps.bits() | DeviceCapabilities::MSI);
        PciEnumerationReport::bump(&mut report.msi_devices)?;
    }
    if has_msix {
        caps = DeviceCapabilities::from_bits(caps.bits() | DeviceCapabilities::MSIX);
        PciEnumerationReport::bump(&mut report.msix_devices)?;
    }
    if has_pcie {
        PciEnumerationReport::bump(&mut report.pcie_capabilities_observed)?;
    }

    // Extended capability walk (Disabled / CAM / no-PCIe handled inside).
    {
        use crate::platform::adapters::pci_extended_capabilities::{
            ExtendedCapWalkCounters, walk_extended_capabilities,
        };
        let mut ext_counters = ExtendedCapWalkCounters::default();
        walk_extended_capabilities(
            access,
            location,
            layout,
            has_pcie,
            config.extended_capability_discovery(),
            extended_caps,
            extended_cap_count,
            rbar_entries,
            rbar_count,
            &mut ext_counters,
        )?;
        report.extended_capability_discovery_deferred = report
            .extended_capability_discovery_deferred
            .checked_add(ext_counters.extended_capability_discovery_deferred)
            .ok_or(AdapterError::CounterOverflow)?;
        report.extended_capability_space_unavailable = report
            .extended_capability_space_unavailable
            .checked_add(ext_counters.extended_capability_space_unavailable)
            .ok_or(AdapterError::CounterOverflow)?;
        report.extended_capability_scan_not_applicable = report
            .extended_capability_scan_not_applicable
            .checked_add(ext_counters.extended_capability_scan_not_applicable)
            .ok_or(AdapterError::CounterOverflow)?;
        report.extended_capabilities = report
            .extended_capabilities
            .checked_add(ext_counters.extended_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.unknown_extended_capabilities = report
            .unknown_extended_capabilities
            .checked_add(ext_counters.unknown_extended_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.aer_capabilities = report
            .aer_capabilities
            .checked_add(ext_counters.aer_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.acs_capabilities = report
            .acs_capabilities
            .checked_add(ext_counters.acs_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.ari_capabilities = report
            .ari_capabilities
            .checked_add(ext_counters.ari_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.ats_capabilities = report
            .ats_capabilities
            .checked_add(ext_counters.ats_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.sriov_capabilities = report
            .sriov_capabilities
            .checked_add(ext_counters.sriov_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.pri_capabilities = report
            .pri_capabilities
            .checked_add(ext_counters.pri_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.pasid_capabilities = report
            .pasid_capabilities
            .checked_add(ext_counters.pasid_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.resizable_bar_capabilities = report
            .resizable_bar_capabilities
            .checked_add(ext_counters.resizable_bar_capabilities)
            .ok_or(AdapterError::CounterOverflow)?;
        report.resizable_bar_entries = report
            .resizable_bar_entries
            .checked_add(ext_counters.resizable_bar_entries)
            .ok_or(AdapterError::CounterOverflow)?;
    }

    let snap = PciFunctionSnapshot {
        header,
        host_index,
        bridge,
        header_layout,
        capabilities: caps,
        has_msi,
        has_msix,
        has_pcie,
    };

    push_function(functions, function_count, snap)?;
    PciEnumerationReport::bump(&mut report.functions_present)?;
    Ok(Some(snap))
}

#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] function buffer
fn push_function<const MAX_FUNCTIONS: usize>(
    functions: &mut [Option<PciFunctionSnapshot>; MAX_FUNCTIONS],
    function_count: &mut usize,
    snap: PciFunctionSnapshot,
) -> Result<()> {
    for i in 0..*function_count {
        if let Some(existing) = functions[i]
            && existing.header.location == snap.header.location
        {
            if existing != snap {
                return Err(AdapterError::ConflictingPciFunctionSnapshot {
                    location: snap.header.location,
                });
            }
            return Ok(());
        }
    }
    if *function_count >= MAX_FUNCTIONS {
        return Err(AdapterError::PciEnumerationFunctionCapacityExceeded);
    }
    functions[*function_count] = Some(snap);
    *function_count += 1;
    Ok(())
}

fn recheck_header<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    header: &PciFunctionHeader,
    report: &mut PciEnumerationReport,
) -> Result<()> {
    let mut buf = [0u8; 16];
    read_exact(access, location, layout, 0x00, &mut buf)?;
    let vendor_id = u16::from_le_bytes([buf[0], buf[1]]);
    let device_id = u16::from_le_bytes([buf[2], buf[3]]);
    let command = u16::from_le_bytes([buf[4], buf[5]]);
    let status = u16::from_le_bytes([buf[6], buf[7]]);
    let revision = buf[8];
    let programming_interface = buf[9];
    let subclass = buf[10];
    let base_class = buf[11];
    let header_type_raw = buf[14];
    let header_layout = header_type_raw & 0x7F;
    let multifunction = (header_type_raw & 0x80) != 0;

    if vendor_id != header.vendor_id
        || device_id != header.device_id
        || command != header.command
        || status != header.status
        || revision != header.revision
        || programming_interface != header.programming_interface
        || subclass != header.subclass
        || base_class != header.base_class
        || header_layout != header.header_type
        || multifunction != header.multifunction
    {
        return Err(AdapterError::PciConfigSnapshotChanged { location });
    }
    PciEnumerationReport::bump(&mut report.snapshot_rechecks)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// BARs
// ---------------------------------------------------------------------------

fn parse_bars<A: PciConfigAccess, const MAX_BAR_OBJECTS: usize>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    bar_slots: u8,
    bars: &mut [Option<PciBarSnapshot>; MAX_BAR_OBJECTS],
    bar_count: &mut usize,
    report: &mut PciEnumerationReport,
) -> Result<()> {
    let mut index = 0u8;
    while index < bar_slots {
        let offset = 0x10u16
            .checked_add(
                u16::from(index)
                    .checked_mul(4)
                    .ok_or(AdapterError::OffsetOverflow)?,
            )
            .ok_or(AdapterError::OffsetOverflow)?;
        let raw = read_u32_le(access, location, layout, offset)?;
        PciEnumerationReport::bump(&mut report.bar_registers_read)?;

        if raw & 1 != 0 {
            // I/O BAR
            let base = u64::from(raw & 0xFFFF_FFFC);
            if base == 0 {
                PciEnumerationReport::bump(&mut report.bar_registers_zero_or_unassigned)?;
            } else {
                push_bar(
                    bars,
                    bar_count,
                    PciBarSnapshot {
                        location,
                        index,
                        kind: PciBarKind::Io,
                        base,
                        prefetchable: false,
                    },
                )?;
            }
            index = index.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            continue;
        }

        // Memory BAR
        let mem_type = (raw >> 1) & 0x3;
        let prefetchable = (raw & (1 << 3)) != 0;
        match mem_type {
            0 => {
                let base = u64::from(raw & 0xFFFF_FFF0);
                if base == 0 {
                    PciEnumerationReport::bump(&mut report.bar_registers_zero_or_unassigned)?;
                } else {
                    push_bar(
                        bars,
                        bar_count,
                        PciBarSnapshot {
                            location,
                            index,
                            kind: PciBarKind::Memory32,
                            base,
                            prefetchable,
                        },
                    )?;
                }
                index = index.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            }
            2 => {
                let next = index.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
                if next >= bar_slots {
                    return Err(AdapterError::TruncatedPci64BitBar { location, index });
                }
                let high_offset = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
                let high = read_u32_le(access, location, layout, high_offset)?;
                PciEnumerationReport::bump(&mut report.bar_registers_read)?;
                PciEnumerationReport::bump(&mut report.bar_64bit_pairs)?;
                let low = u64::from(raw & 0xFFFF_FFF0);
                let base = (u64::from(high) << 32) | low;
                if base == 0 {
                    PciEnumerationReport::bump(&mut report.bar_registers_zero_or_unassigned)?;
                } else {
                    push_bar(
                        bars,
                        bar_count,
                        PciBarSnapshot {
                            location,
                            index,
                            kind: PciBarKind::Memory64,
                            base,
                            prefetchable,
                        },
                    )?;
                }
                // High register is not emitted separately; skip it.
                index = next.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            }
            _ => {
                return Err(AdapterError::UnsupportedPciBarEncoding {
                    location,
                    index,
                    raw,
                });
            }
        }
    }
    Ok(())
}

#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] BAR buffer
fn push_bar<const MAX_BAR_OBJECTS: usize>(
    bars: &mut [Option<PciBarSnapshot>; MAX_BAR_OBJECTS],
    bar_count: &mut usize,
    snap: PciBarSnapshot,
) -> Result<()> {
    for i in 0..*bar_count {
        if let Some(existing) = bars[i]
            && existing.location == snap.location
            && existing.index == snap.index
        {
            if existing != snap {
                return Err(AdapterError::ConflictingPciBarSnapshot {
                    location: snap.location,
                    index: snap.index,
                });
            }
            return Ok(());
        }
    }
    if *bar_count >= MAX_BAR_OBJECTS {
        return Err(AdapterError::PciBarEvidenceCapacityExceeded);
    }
    bars[*bar_count] = Some(snap);
    *bar_count += 1;
    Ok(())
}

// ---------------------------------------------------------------------------
// Capabilities
// ---------------------------------------------------------------------------

/// Capability walk mutates discovery flags and staging buffers together so
/// the operation stays heap-free and transactional.
#[allow(clippy::too_many_arguments)]
fn walk_capabilities<A: PciConfigAccess, const MAX_CAPABILITY_OBJECTS: usize>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    status: u16,
    has_msi: &mut bool,
    has_msix: &mut bool,
    has_pcie: &mut bool,
    capabilities: &mut [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS],
    capability_count: &mut usize,
    report: &mut PciEnumerationReport,
) -> Result<()> {
    const STATUS_CAP_LIST: u16 = 1 << 4;
    if status & STATUS_CAP_LIST == 0 {
        // Status bit clear: observe the pointer once, never walk the list.
        let pointer = read_u8(access, location, layout, 0x34)?;
        if pointer != 0 {
            PciEnumerationReport::bump(&mut report.capability_pointer_ignored_without_status_bit)?;
        }
        return Ok(());
    }

    let mut pointer = read_u8(access, location, layout, 0x34)?;
    if pointer == 0 {
        return Ok(());
    }

    let mut visited = [false; 64];
    loop {
        if pointer == 0 {
            break;
        }
        if !(0x40..=0xFC).contains(&pointer) || !pointer.is_multiple_of(4) {
            return Err(AdapterError::InvalidPciCapabilityPointer { location, pointer });
        }
        let dword_index = (pointer / 4) as usize;
        if dword_index >= 64 {
            return Err(AdapterError::InvalidPciCapabilityPointer { location, pointer });
        }
        if visited[dword_index] {
            return Err(AdapterError::PciCapabilityCycle { location, pointer });
        }
        visited[dword_index] = true;

        let offset = u16::from(pointer);
        let cap_id = read_u8(access, location, layout, offset)?;
        let next = read_u8(
            access,
            location,
            layout,
            offset.checked_add(1).ok_or(AdapterError::OffsetOverflow)?,
        )?;

        if cap_id == 0 {
            return Err(AdapterError::InvalidPciCapabilityId {
                location,
                offset,
                capability_id: 0,
            });
        }

        match cap_id {
            0x05 => *has_msi = true,
            0x11 => *has_msix = true,
            0x10 => *has_pcie = true,
            _ => {
                PciEnumerationReport::bump(&mut report.unknown_standard_capabilities)?;
            }
        }

        push_capability(
            capabilities,
            capability_count,
            PciCapabilitySnapshot {
                location,
                offset,
                capability_id: cap_id,
                next,
            },
        )?;
        PciEnumerationReport::bump(&mut report.standard_capabilities)?;
        pointer = next;
    }
    Ok(())
}

#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] capability buffer
fn push_capability<const MAX_CAPABILITY_OBJECTS: usize>(
    capabilities: &mut [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS],
    capability_count: &mut usize,
    snap: PciCapabilitySnapshot,
) -> Result<()> {
    for i in 0..*capability_count {
        if let Some(existing) = capabilities[i]
            && existing.location == snap.location
            && existing.offset == snap.offset
        {
            if existing != snap {
                return Err(AdapterError::ConflictingPciCapabilitySnapshot {
                    location: snap.location,
                    offset: snap.offset,
                });
            }
            return Ok(());
        }
    }
    if *capability_count >= MAX_CAPABILITY_OBJECTS {
        return Err(AdapterError::PciCapabilityEvidenceCapacityExceeded);
    }
    capabilities[*capability_count] = Some(snap);
    *capability_count += 1;
    Ok(())
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

fn emit_attached_to_bus<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    subject: FragmentNodeId,
    bus: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::BusParent,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(bus),
        },
        report,
    )
}

fn emit_managed_by_iommu<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    subject: FragmentNodeId,
    iommu: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::IommuManager,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(iommu),
        },
        report,
    )
}

fn find_function_fw<const MAX_FUNCTIONS: usize>(
    functions: &[Option<PciFunctionSnapshot>; MAX_FUNCTIONS],
    function_count: usize,
    function_fw_handles: &[Option<FragmentNodeId>; MAX_FUNCTIONS],
    location: PciLocation,
) -> Result<FragmentNodeId> {
    for i in 0..function_count {
        if let Some(f) = functions[i]
            && f.header.location == location
        {
            return function_fw_handles[i]
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel));
        }
    }
    Err(AdapterError::Model(PlatformError::InconsistentModel))
}

fn find_bus_handle<const MAX_BUSES: usize>(
    buses: &[Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: usize,
    bus_handles: &[Option<FragmentNodeId>; MAX_BUSES],
    segment: u16,
    bus: u8,
) -> Result<FragmentNodeId> {
    for i in 0..bus_count {
        if let Some(s) = buses[i]
            && s.segment == segment
            && s.bus == bus
        {
            return bus_handles[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel));
        }
    }
    Err(AdapterError::Model(PlatformError::InconsistentModel))
}

fn find_bus_fw<const MAX_BUSES: usize>(
    buses: &[Option<PciBusSnapshot>; MAX_BUSES],
    bus_count: usize,
    bus_fw_handles: &[Option<FragmentNodeId>; MAX_BUSES],
    segment: u16,
    bus: u8,
) -> Result<FragmentNodeId> {
    for i in 0..bus_count {
        if let Some(s) = buses[i]
            && s.segment == segment
            && s.bus == bus
        {
            return bus_fw_handles[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel));
        }
    }
    Err(AdapterError::Model(PlatformError::InconsistentModel))
}

// ---------------------------------------------------------------------------
// Sorting
// ---------------------------------------------------------------------------

fn sort_functions<const MAX_FUNCTIONS: usize>(
    functions: &mut [Option<PciFunctionSnapshot>; MAX_FUNCTIONS],
    count: usize,
) {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (functions[j - 1], functions[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            let ka = (
                a.header.location.segment(),
                a.header.location.bus(),
                a.header.location.device(),
                a.header.location.function(),
            );
            let kb = (
                b.header.location.segment(),
                b.header.location.bus(),
                b.header.location.device(),
                b.header.location.function(),
            );
            if kb < ka {
                functions.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

fn sort_buses<const MAX_BUSES: usize>(
    buses: &mut [Option<PciBusSnapshot>; MAX_BUSES],
    count: usize,
) {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (buses[j - 1], buses[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            if (b.segment, b.bus) < (a.segment, a.bus) {
                buses.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

fn sort_bars<const MAX_BAR_OBJECTS: usize>(
    bars: &mut [Option<PciBarSnapshot>; MAX_BAR_OBJECTS],
    count: usize,
) {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (bars[j - 1], bars[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            let ka = (
                a.location.segment(),
                a.location.bus(),
                a.location.device(),
                a.location.function(),
                a.index,
            );
            let kb = (
                b.location.segment(),
                b.location.bus(),
                b.location.device(),
                b.location.function(),
                b.index,
            );
            if kb < ka {
                bars.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

fn sort_capabilities<const MAX_CAPABILITY_OBJECTS: usize>(
    capabilities: &mut [Option<PciCapabilitySnapshot>; MAX_CAPABILITY_OBJECTS],
    count: usize,
) {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (capabilities[j - 1], capabilities[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            let ka = (
                a.location.segment(),
                a.location.bus(),
                a.location.device(),
                a.location.function(),
                a.offset,
            );
            let kb = (
                b.location.segment(),
                b.location.bus(),
                b.location.device(),
                b.location.function(),
                b.offset,
            );
            if kb < ka {
                capabilities.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Report reconciliation
// ---------------------------------------------------------------------------

fn reconcile_report(report: &PciEnumerationReport, config: PciEnumerationConfig) -> Result<()> {
    if report.functions_present != report.devices_emitted {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    let bridges = report
        .configured_bridges
        .checked_add(report.unconfigured_bridges)
        .ok_or(AdapterError::CounterOverflow)?;
    if bridges != report.bridges_present {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    if config.bar_evidence() == PciBarEvidenceMode::Disabled
        && (report.bar_registers_read != 0
            || report.bar_objects_emitted != 0
            || report.bar_registers_zero_or_unassigned != 0
            || report.bar_64bit_pairs != 0)
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    if config.capability_discovery() == PciCapabilityDiscovery::Disabled
        && (report.standard_capabilities != 0
            || report.unknown_standard_capabilities != 0
            || report.msi_devices != 0
            || report.msix_devices != 0
            || report.pcie_capabilities_observed != 0
            || report.capability_pointer_ignored_without_status_bit != 0)
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    if config.iommu_inheritance() == PciIommuInheritance::Disabled
        && (report.imported_iommu_units != 0
            || report.bus_iommu_relations != 0
            || report.device_iommu_relations != 0)
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    Ok(())
}
