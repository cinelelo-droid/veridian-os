//! Selected read-only PCIe Extended Capability evidence (P2-R8-B).
//!
//! Walks the ECAM extended configuration space starting at `0x100` and
//! preserves typed snapshots for a fixed set of capability IDs. Never writes
//! configuration space, never enables ATS/PRI/PASID/SR-IOV/ACS/ARI, and never
//! enumerates VFs.

use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::pci_config::{PciConfigAccess, PciLocation, read_u16_le, read_u32_le};
use crate::platform::adapters::pci_dma::PciConfigLayout;

// ---------------------------------------------------------------------------
// Capability IDs (PCI Code and ID Assignment Specification)
// ---------------------------------------------------------------------------

/// Advanced Error Reporting.
pub const PCI_EXT_CAP_ID_AER: u16 = 0x0001;
/// Access Control Services.
pub const PCI_EXT_CAP_ID_ACS: u16 = 0x000D;
/// Alternative Routing-ID Interpretation.
pub const PCI_EXT_CAP_ID_ARI: u16 = 0x000E;
/// Address Translation Services.
pub const PCI_EXT_CAP_ID_ATS: u16 = 0x000F;
/// Single Root I/O Virtualization.
pub const PCI_EXT_CAP_ID_SRIOV: u16 = 0x0010;
/// Page Request Interface.
pub const PCI_EXT_CAP_ID_PRI: u16 = 0x0013;
/// Resizable BAR.
pub const PCI_EXT_CAP_ID_RESIZABLE_BAR: u16 = 0x0015;
/// Process Address Space ID.
pub const PCI_EXT_CAP_ID_PASID: u16 = 0x001B;

// ---------------------------------------------------------------------------
// Object tags
// ---------------------------------------------------------------------------

/// Base tag for extended-capability firmware evidence (`| capability_id`).
pub const PCI_TAG_EXTENDED_CAPABILITY_BASE: u32 = 0xD000_0000;

/// Base tag for Resizable BAR entry firmware evidence (`| bar_index`).
pub const PCI_TAG_RESIZABLE_BAR_ENTRY_BASE: u32 = 0xD100_0000;

// ---------------------------------------------------------------------------
// Mode
// ---------------------------------------------------------------------------

/// Policy for walking the PCIe Extended Capability linked list.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciExtendedCapabilityDiscovery {
    /// Do not walk extended capability space (R7-compatible).
    Disabled,
    /// Walk ECAM extended space and preserve selected typed evidence.
    SelectedReadOnlyEvidence,
}

// ---------------------------------------------------------------------------
// Header
// ---------------------------------------------------------------------------

/// Decoded Extended Capability header (32-bit dword at each list entry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciExtendedCapabilityHeader {
    capability_id: u16,
    version: u8,
    next_offset: u16,
}

impl PciExtendedCapabilityHeader {
    /// Capability ID (bits 15..0).
    pub const fn capability_id(self) -> u16 {
        self.capability_id
    }

    /// Capability version (bits 19..16).
    pub const fn version(self) -> u8 {
        self.version
    }

    /// Next capability offset (bits 31..20); zero terminates.
    pub const fn next_offset(self) -> u16 {
        self.next_offset
    }

    /// Decodes a little-endian header dword.
    pub const fn from_raw(raw: u32) -> Self {
        let capability_id = (raw & 0xFFFF) as u16;
        let version = ((raw >> 16) & 0xF) as u8;
        let next_offset = ((raw >> 20) & 0xFFF) as u16;
        PciExtendedCapabilityHeader {
            capability_id,
            version,
            next_offset,
        }
    }
}

// ---------------------------------------------------------------------------
// Typed snapshot
// ---------------------------------------------------------------------------

/// Selected typed fields from an Extended Capability (read-only).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PciExtendedCapabilitySnapshot {
    /// AER presence only — volatile status/log registers are not preserved.
    AerPresence,

    /// ACS Capability + Control.
    Acs {
        /// Capability register.
        capability: u16,
        /// Control register.
        control: u16,
    },

    /// ARI Capability + Control.
    Ari {
        /// Capability register.
        capability: u16,
        /// Control register.
        control: u16,
    },

    /// ATS Capability + Control.
    Ats {
        /// Capability register.
        capability: u16,
        /// Control register.
        control: u16,
    },

    /// Selected SR-IOV fields (no VF enable / enumeration).
    Sriov {
        /// SR-IOV Capabilities.
        capabilities: u32,
        /// SR-IOV Control.
        control: u16,
        /// InitialVFs.
        initial_vfs: u16,
        /// TotalVFs.
        total_vfs: u16,
        /// NumVFs (observed; not programmed).
        num_vfs: u16,
        /// First VF Offset.
        first_vf_offset: u16,
        /// VF Stride.
        vf_stride: u16,
        /// VF Device ID.
        vf_device_id: u16,
        /// Supported Page Sizes.
        supported_page_sizes: u32,
        /// System Page Size.
        system_page_size: u32,
    },

    /// PRI Capability + Control.
    Pri {
        /// Capability register.
        capability: u32,
        /// Control register.
        control: u16,
    },

    /// PASID Capability + Control.
    Pasid {
        /// Capability register.
        capability: u16,
        /// Control register.
        control: u16,
    },

    /// Unknown / uninterpreted extended capability ID.
    Other {
        /// Observed capability ID.
        capability_id: u16,
    },
}

// ---------------------------------------------------------------------------
// Resizable BAR entry
// ---------------------------------------------------------------------------

/// One Resizable BAR capability entry snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciResizableBarEntrySnapshot {
    location: PciLocation,
    capability_offset: u16,
    bar_index: u8,
    supported_size_mask: u32,
    current_size_encoding: u8,
    /// Config-space layout of the owning host used during discovery/recheck.
    layout: PciConfigLayout,
}

impl PciResizableBarEntrySnapshot {
    /// Constructs a validated entry snapshot.
    pub fn try_new(
        location: PciLocation,
        capability_offset: u16,
        bar_index: u8,
        supported_size_mask: u32,
        current_size_encoding: u8,
        layout: PciConfigLayout,
    ) -> Result<Self> {
        if bar_index > 5 {
            return Err(AdapterError::InvalidPciResizableBarEntry {
                location,
                capability_offset,
                bar_index,
            });
        }
        Ok(PciResizableBarEntrySnapshot {
            location,
            capability_offset,
            bar_index,
            supported_size_mask,
            current_size_encoding,
            layout,
        })
    }

    /// Owning function location.
    pub const fn location(self) -> PciLocation {
        self.location
    }

    /// Extended capability base offset.
    pub const fn capability_offset(self) -> u16 {
        self.capability_offset
    }

    /// BAR index within the capability.
    pub const fn bar_index(self) -> u8 {
        self.bar_index
    }

    /// Supported size bitmask.
    pub const fn supported_size_mask(self) -> u32 {
        self.supported_size_mask
    }

    /// Current size encoding field.
    pub const fn current_size_encoding(self) -> u8 {
        self.current_size_encoding
    }

    /// Config-space layout of the owning host.
    pub const fn layout(self) -> PciConfigLayout {
        self.layout
    }
}

// ---------------------------------------------------------------------------
// Version policy
// ---------------------------------------------------------------------------

/// How a discovered Extended Capability version should be interpreted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciExtendedCapabilityVersionDisposition {
    /// Version is explicitly supported for typed field reads.
    TypedSupported,
    /// Capability ID is known or unknown but the version is not typed; keep
    /// only generic [`PciExtendedCapabilitySnapshot::Other`] evidence.
    GenericEvidenceOnly,
    /// Version is reserved/invalid for the capability ID.
    Invalid,
}

/// Classifies whether typed body fields may be read for a capability version.
pub fn classify_extended_capability_version(
    capability_id: u16,
    version: u8,
) -> PciExtendedCapabilityVersionDisposition {
    // Version 0 is reserved/invalid for every defined extended capability header.
    if version == 0 {
        return PciExtendedCapabilityVersionDisposition::Invalid;
    }
    match capability_id {
        // Selected typed capabilities support version 1 body layouts.
        PCI_EXT_CAP_ID_AER
        | PCI_EXT_CAP_ID_ACS
        | PCI_EXT_CAP_ID_ARI
        | PCI_EXT_CAP_ID_ATS
        | PCI_EXT_CAP_ID_SRIOV
        | PCI_EXT_CAP_ID_PRI
        | PCI_EXT_CAP_ID_PASID
        | PCI_EXT_CAP_ID_RESIZABLE_BAR => {
            if version == 1 {
                PciExtendedCapabilityVersionDisposition::TypedSupported
            } else {
                // Higher/unknown versions: preserve identity only.
                PciExtendedCapabilityVersionDisposition::GenericEvidenceOnly
            }
        }
        _ => PciExtendedCapabilityVersionDisposition::GenericEvidenceOnly,
    }
}

// ---------------------------------------------------------------------------
// Staging snapshot
// ---------------------------------------------------------------------------

/// One extended capability entry discovered during enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PciExtendedCapabilityEntry {
    pub location: PciLocation,
    pub offset: u16,
    pub header: PciExtendedCapabilityHeader,
    pub snapshot: PciExtendedCapabilitySnapshot,
    /// Config-space layout of the owning host used during discovery/recheck.
    pub layout: PciConfigLayout,
}

// ---------------------------------------------------------------------------
// Walk
// ---------------------------------------------------------------------------

/// Result counters for one function's extended capability walk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExtendedCapWalkCounters {
    pub extended_capabilities: u32,
    pub unknown_extended_capabilities: u32,
    pub aer_capabilities: u32,
    pub acs_capabilities: u32,
    pub ari_capabilities: u32,
    pub ats_capabilities: u32,
    pub sriov_capabilities: u32,
    pub pri_capabilities: u32,
    pub pasid_capabilities: u32,
    pub resizable_bar_capabilities: u32,
    pub resizable_bar_entries: u32,
    pub extended_capability_space_unavailable: u32,
    pub extended_capability_scan_not_applicable: u32,
    pub extended_capability_discovery_deferred: u32,
}

/// Walks extended capabilities for one function under the selected policy.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
pub(crate) fn walk_extended_capabilities<
    A: PciConfigAccess,
    const MAX_EXTENDED: usize,
    const MAX_RBAR: usize,
>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    has_pcie: bool,
    mode: PciExtendedCapabilityDiscovery,
    entries: &mut [Option<PciExtendedCapabilityEntry>; MAX_EXTENDED],
    entry_count: &mut usize,
    rbar_entries: &mut [Option<PciResizableBarEntrySnapshot>; MAX_RBAR],
    rbar_count: &mut usize,
    counters: &mut ExtendedCapWalkCounters,
) -> Result<()> {
    match mode {
        PciExtendedCapabilityDiscovery::Disabled => {
            if has_pcie {
                counters.extended_capability_discovery_deferred = counters
                    .extended_capability_discovery_deferred
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            return Ok(());
        }
        PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence => {}
    }

    if layout == PciConfigLayout::Cam {
        counters.extended_capability_space_unavailable = counters
            .extended_capability_space_unavailable
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        return Ok(());
    }

    if !has_pcie {
        counters.extended_capability_scan_not_applicable = counters
            .extended_capability_scan_not_applicable
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        return Ok(());
    }

    // First header at 0x100.
    let first_raw = read_u32_le(access, location, layout, 0x100)?;
    if first_raw == 0x0000_0000 || first_raw == 0xFFFF_FFFF {
        return Ok(());
    }

    let mut visited = [false; 1024];
    let mut pointer = 0x100u16;

    loop {
        if pointer == 0 {
            break;
        }
        if !(0x100..=0xFFC).contains(&pointer) || !pointer.is_multiple_of(4) {
            return Err(AdapterError::InvalidPciExtendedCapabilityPointer { location, pointer });
        }
        let dword_index = (pointer / 4) as usize;
        if dword_index >= 1024 {
            return Err(AdapterError::InvalidPciExtendedCapabilityPointer { location, pointer });
        }
        if visited[dword_index] {
            return Err(AdapterError::PciExtendedCapabilityCycle { location, pointer });
        }
        visited[dword_index] = true;

        let raw = read_u32_le(access, location, layout, pointer)?;
        // Intermediate zero/all-ones is corruption, not silent end (except first handled above).
        if raw == 0x0000_0000 || raw == 0xFFFF_FFFF {
            return Err(AdapterError::InvalidPciExtendedCapabilityId {
                location,
                offset: pointer,
                capability_id: (raw & 0xFFFF) as u16,
            });
        }

        let header = PciExtendedCapabilityHeader::from_raw(raw);
        if header.capability_id() == 0 || header.capability_id() == 0xFFFF {
            return Err(AdapterError::InvalidPciExtendedCapabilityId {
                location,
                offset: pointer,
                capability_id: header.capability_id(),
            });
        }

        let next = header.next_offset();
        if next != 0 && next == pointer {
            // Self-referential next is a cycle, not a zero-length capability body.
            return Err(AdapterError::PciExtendedCapabilityCycle { location, pointer });
        }
        if next != 0 && (!(0x100..=0xFFC).contains(&next) || !next.is_multiple_of(4)) {
            return Err(AdapterError::InvalidPciExtendedCapabilityPointer {
                location,
                pointer: next,
            });
        }

        // Version disposition is the first decision after a valid header.
        let disposition =
            classify_extended_capability_version(header.capability_id(), header.version());

        let (snapshot, is_unknown) =
            read_typed_snapshot(access, location, layout, pointer, header, next)?;

        // Typed presence counters only for TypedSupported snapshots.
        match snapshot {
            PciExtendedCapabilitySnapshot::AerPresence => {
                counters.aer_capabilities = counters
                    .aer_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Acs { .. } => {
                counters.acs_capabilities = counters
                    .acs_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Ari { .. } => {
                counters.ari_capabilities = counters
                    .ari_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Ats { .. } => {
                counters.ats_capabilities = counters
                    .ats_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Sriov { .. } => {
                counters.sriov_capabilities = counters
                    .sriov_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Pri { .. } => {
                counters.pri_capabilities = counters
                    .pri_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Pasid { .. } => {
                counters.pasid_capabilities = counters
                    .pasid_capabilities
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            PciExtendedCapabilitySnapshot::Other { .. } => {}
        }

        // Resizable BAR entry walk only for typed version 1 layouts. Future
        // versions stay generic evidence (header only; no Capability/Control pairs).
        if header.capability_id() == PCI_EXT_CAP_ID_RESIZABLE_BAR
            && matches!(
                disposition,
                PciExtendedCapabilityVersionDisposition::TypedSupported
            )
        {
            counters.resizable_bar_capabilities = counters
                .resizable_bar_capabilities
                .checked_add(1)
                .ok_or(AdapterError::CounterOverflow)?;
            walk_resizable_bar_entries(
                access,
                location,
                layout,
                pointer,
                next,
                rbar_entries,
                rbar_count,
                counters,
            )?;
        }

        if is_unknown {
            counters.unknown_extended_capabilities = counters
                .unknown_extended_capabilities
                .checked_add(1)
                .ok_or(AdapterError::CounterOverflow)?;
        }

        let mut reused = false;
        for i in 0..*entry_count {
            if let Some(existing) = entries[i]
                && existing.location == location
                && existing.offset == pointer
            {
                if existing.header != header || existing.snapshot != snapshot {
                    return Err(AdapterError::ConflictingPciExtendedCapabilitySnapshot {
                        location,
                        offset: pointer,
                    });
                }
                reused = true;
                break;
            }
        }
        if !reused {
            if *entry_count >= MAX_EXTENDED {
                return Err(AdapterError::PciExtendedCapabilityEvidenceCapacityExceeded);
            }
            entries[*entry_count] = Some(PciExtendedCapabilityEntry {
                location,
                offset: pointer,
                header,
                snapshot,
                layout,
            });
            *entry_count = entry_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
        counters.extended_capabilities = counters
            .extended_capabilities
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;

        pointer = next;
    }

    Ok(())
}

/// Inclusive last-byte offset limit for a capability body.
///
/// `next != 0` → capability occupies `[current, next)`;
/// `next == 0` → capability may extend through the end of ECAM (`0x1000`).
pub(crate) fn extended_capability_limit(
    location: PciLocation,
    current: u16,
    next: u16,
) -> Result<u16> {
    if next != 0 {
        if next <= current {
            return Err(AdapterError::InvalidPciExtendedCapabilityPointer {
                location,
                pointer: next,
            });
        }
        Ok(next)
    } else {
        Ok(0x1000)
    }
}

/// Confirms that the inclusive last mandatory byte of a typed field fits
/// before the next capability (or ECAM end).
fn ensure_field_fits(
    location: PciLocation,
    offset: u16,
    last_byte_inclusive: u16,
    limit: u16,
) -> Result<()> {
    if last_byte_inclusive >= limit {
        return Err(AdapterError::InvalidPciExtendedCapabilityPointer {
            location,
            pointer: offset,
        });
    }
    Ok(())
}

/// Minimum total span (including 4-byte header) for a fully interpreted capability.
fn minimum_length(capability_id: u16) -> u16 {
    match capability_id {
        PCI_EXT_CAP_ID_AER => 4,
        PCI_EXT_CAP_ID_ACS | PCI_EXT_CAP_ID_ARI | PCI_EXT_CAP_ID_ATS | PCI_EXT_CAP_ID_PASID => 8,
        PCI_EXT_CAP_ID_PRI => 12,
        PCI_EXT_CAP_ID_SRIOV => 0x24,
        PCI_EXT_CAP_ID_RESIZABLE_BAR => 12,
        _ => 4,
    }
}

fn read_typed_snapshot<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
    header: PciExtendedCapabilityHeader,
    next: u16,
) -> Result<(PciExtendedCapabilitySnapshot, bool)> {
    // First decision after a valid header: version disposition. Do not apply
    // typed minimum-length or body-field reads until TypedSupported is confirmed.
    match classify_extended_capability_version(header.capability_id(), header.version()) {
        PciExtendedCapabilityVersionDisposition::Invalid => {
            return Err(AdapterError::InvalidPciExtendedCapabilityId {
                location,
                offset,
                capability_id: header.capability_id(),
            });
        }
        PciExtendedCapabilityVersionDisposition::GenericEvidenceOnly => {
            // Header (4 bytes) + next pointer + linked-list integrity only.
            // next = current + 4 is a valid generic span (no body required).
            let _ = extended_capability_limit(location, offset, next)?;
            return Ok((
                PciExtendedCapabilitySnapshot::Other {
                    capability_id: header.capability_id(),
                },
                true,
            ));
        }
        PciExtendedCapabilityVersionDisposition::TypedSupported => {}
    }

    let limit = extended_capability_limit(location, offset, next)?;
    let min = minimum_length(header.capability_id());
    let end = offset
        .checked_add(min)
        .ok_or(AdapterError::OffsetOverflow)?;
    if end > limit {
        return Err(AdapterError::InvalidPciExtendedCapabilityPointer {
            location,
            pointer: offset,
        });
    }

    match header.capability_id() {
        PCI_EXT_CAP_ID_AER => Ok((PciExtendedCapabilitySnapshot::AerPresence, false)),
        PCI_EXT_CAP_ID_ACS => {
            ensure_field_fits(location, offset, offset + 7, limit)?;
            let capability = read_u16_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 6)?;
            Ok((
                PciExtendedCapabilitySnapshot::Acs {
                    capability,
                    control,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_ARI => {
            ensure_field_fits(location, offset, offset + 7, limit)?;
            let capability = read_u16_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 6)?;
            Ok((
                PciExtendedCapabilitySnapshot::Ari {
                    capability,
                    control,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_ATS => {
            ensure_field_fits(location, offset, offset + 7, limit)?;
            let capability = read_u16_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 6)?;
            Ok((
                PciExtendedCapabilitySnapshot::Ats {
                    capability,
                    control,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_SRIOV => {
            // Layout (PCI-SIG SR-IOV): through System Page Size at +0x20.
            ensure_field_fits(location, offset, offset + 0x23, limit)?;
            let capabilities = read_u32_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 8)?;
            let initial_vfs = read_u16_le(access, location, layout, offset + 0x0C)?;
            let total_vfs = read_u16_le(access, location, layout, offset + 0x0E)?;
            let num_vfs = read_u16_le(access, location, layout, offset + 0x10)?;
            let first_vf_offset = read_u16_le(access, location, layout, offset + 0x14)?;
            let vf_stride = read_u16_le(access, location, layout, offset + 0x16)?;
            let vf_device_id = read_u16_le(access, location, layout, offset + 0x1A)?;
            let supported_page_sizes = read_u32_le(access, location, layout, offset + 0x1C)?;
            let system_page_size = read_u32_le(access, location, layout, offset + 0x20)?;
            if num_vfs > total_vfs {
                return Err(AdapterError::InvalidPciSriovVfCount {
                    location,
                    num_vfs,
                    total_vfs,
                });
            }
            if num_vfs > 0 {
                let last_index = num_vfs.checked_sub(1).ok_or(AdapterError::OffsetOverflow)?;
                let _ = first_vf_offset
                    .checked_add(
                        vf_stride
                            .checked_mul(last_index)
                            .ok_or(AdapterError::OffsetOverflow)?,
                    )
                    .ok_or(AdapterError::OffsetOverflow)?;
            }
            Ok((
                PciExtendedCapabilitySnapshot::Sriov {
                    capabilities,
                    control,
                    initial_vfs,
                    total_vfs,
                    num_vfs,
                    first_vf_offset,
                    vf_stride,
                    vf_device_id,
                    supported_page_sizes,
                    system_page_size,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_PRI => {
            ensure_field_fits(location, offset, offset + 9, limit)?;
            let capability = read_u32_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 8)?;
            Ok((
                PciExtendedCapabilitySnapshot::Pri {
                    capability,
                    control,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_PASID => {
            ensure_field_fits(location, offset, offset + 7, limit)?;
            let capability = read_u16_le(access, location, layout, offset + 4)?;
            let control = read_u16_le(access, location, layout, offset + 6)?;
            Ok((
                PciExtendedCapabilitySnapshot::Pasid {
                    capability,
                    control,
                },
                false,
            ))
        }
        PCI_EXT_CAP_ID_RESIZABLE_BAR => {
            // Entries handled separately; capability presence is not "unknown".
            Ok((
                PciExtendedCapabilitySnapshot::Other {
                    capability_id: PCI_EXT_CAP_ID_RESIZABLE_BAR,
                },
                false,
            ))
        }
        other => Ok((
            PciExtendedCapabilitySnapshot::Other {
                capability_id: other,
            },
            true,
        )),
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
fn walk_resizable_bar_entries<A: PciConfigAccess, const MAX_RBAR: usize>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    cap_offset: u16,
    next_cap: u16,
    rbar_entries: &mut [Option<PciResizableBarEntrySnapshot>; MAX_RBAR],
    rbar_count: &mut usize,
    counters: &mut ExtendedCapWalkCounters,
) -> Result<()> {
    // Normative Resizable BAR layout (PCI Express Base Spec):
    // - Header at cap_offset
    // - Each entry is 8 bytes: Capability (u32) + Control (u32), starting at +4
    // - Control[2:0] = BAR Index
    // - Control[7:5] of the *first* entry = Number of Resizable BARs minus one
    // - Capability[31:4] = supported size bitmask
    // - Control[13:8] = current size encoding
    let limit = if next_cap == 0 { 0x1000u16 } else { next_cap };
    let first_pos = cap_offset
        .checked_add(4)
        .ok_or(AdapterError::OffsetOverflow)?;
    let first_end = first_pos
        .checked_add(8)
        .ok_or(AdapterError::OffsetOverflow)?;
    if first_end > limit {
        return Err(AdapterError::InvalidPciResizableBarEntry {
            location,
            capability_offset: cap_offset,
            bar_index: 0xFF,
        });
    }

    let first_ctrl = read_u32_le(access, location, layout, first_pos + 4)?;
    // NBAR field: bits 7:5 encode (number_of_entries - 1); range 0..=5 → 1..=6 entries.
    let nbar_minus_one = ((first_ctrl >> 5) & 0x7) as u8;
    let entry_count_u8 = nbar_minus_one
        .checked_add(1)
        .ok_or(AdapterError::OffsetOverflow)?;
    if entry_count_u8 > 6 {
        return Err(AdapterError::InvalidPciResizableBarEntry {
            location,
            capability_offset: cap_offset,
            bar_index: 0xFF,
        });
    }
    let entry_count = usize::from(entry_count_u8);

    // All declared entries must fit before the next capability; padding is not an entry.
    let needed = (entry_count as u16)
        .checked_mul(8)
        .ok_or(AdapterError::OffsetOverflow)?;
    let body_end = first_pos
        .checked_add(needed)
        .ok_or(AdapterError::OffsetOverflow)?;
    if body_end > limit {
        return Err(AdapterError::InvalidPciResizableBarEntry {
            location,
            capability_offset: cap_offset,
            bar_index: 0xFF,
        });
    }

    let mut seen_bars = [false; 6];
    let mut pos = first_pos;
    for _ in 0..entry_count {
        let cap_reg = read_u32_le(access, location, layout, pos)?;
        let ctrl_reg = read_u32_le(access, location, layout, pos + 4)?;

        let bar_index = (ctrl_reg & 0x7) as u8;
        let supported_size_mask = cap_reg >> 4;
        let current_size_encoding = ((ctrl_reg >> 8) & 0x3F) as u8;

        if bar_index > 5 {
            return Err(AdapterError::InvalidPciResizableBarEntry {
                location,
                capability_offset: cap_offset,
                bar_index,
            });
        }
        if seen_bars[bar_index as usize] {
            return Err(AdapterError::ConflictingPciResizableBarEntry {
                location,
                bar_index,
            });
        }
        seen_bars[bar_index as usize] = true;

        // Current size must be a supported size when the mask is non-zero.
        if supported_size_mask != 0 {
            let bit = 1u32.checked_shl(u32::from(current_size_encoding));
            match bit {
                Some(b) if supported_size_mask & b != 0 => {}
                _ => {
                    return Err(AdapterError::InvalidPciResizableBarEntry {
                        location,
                        capability_offset: cap_offset,
                        bar_index,
                    });
                }
            }
        }

        let snap = PciResizableBarEntrySnapshot::try_new(
            location,
            cap_offset,
            bar_index,
            supported_size_mask,
            current_size_encoding,
            layout,
        )?;

        if *rbar_count >= MAX_RBAR {
            return Err(AdapterError::PciExtendedCapabilityEvidenceCapacityExceeded);
        }
        let mut reused = false;
        for i in 0..*rbar_count {
            if let Some(existing) = rbar_entries[i]
                && existing.location() == location
                && existing.bar_index() == bar_index
            {
                if existing != snap {
                    return Err(AdapterError::ConflictingPciResizableBarEntry {
                        location,
                        bar_index,
                    });
                }
                reused = true;
                break;
            }
        }
        if !reused {
            rbar_entries[*rbar_count] = Some(snap);
            *rbar_count = rbar_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
            counters.resizable_bar_entries = counters
                .resizable_bar_entries
                .checked_add(1)
                .ok_or(AdapterError::CounterOverflow)?;
        }

        pos = pos.checked_add(8).ok_or(AdapterError::OffsetOverflow)?;
    }

    Ok(())
}

/// Rechecks discovered extended capability headers and selected fields.
///
/// Each entry is re-read with **its own** discovery-time layout (never the
/// first host's layout alone). Version policy matches discovery:
/// - `TypedSupported` → header + typed body
/// - `GenericEvidenceOnly` → header only
/// - `Invalid` → error
#[allow(clippy::needless_range_loop)]
pub(crate) fn recheck_extended_capabilities<A: PciConfigAccess, const MAX_EXTENDED: usize>(
    access: &A,
    entries: &[Option<PciExtendedCapabilityEntry>; MAX_EXTENDED],
    entry_count: usize,
) -> Result<u32> {
    let mut rechecks = 0u32;
    for i in 0..entry_count {
        let Some(entry) = entries[i] else {
            continue;
        };
        let layout = entry.layout;
        let raw = read_u32_le(access, entry.location, layout, entry.offset)?;
        let header = PciExtendedCapabilityHeader::from_raw(raw);
        if header != entry.header {
            return Err(AdapterError::PciConfigSnapshotChanged {
                location: entry.location,
            });
        }
        // Version-first: GenericEvidenceOnly rechecks never touch body fields.
        let (snapshot, _) = read_typed_snapshot(
            access,
            entry.location,
            layout,
            entry.offset,
            header,
            header.next_offset(),
        )?;
        if snapshot != entry.snapshot {
            return Err(AdapterError::PciConfigSnapshotChanged {
                location: entry.location,
            });
        }
        rechecks = rechecks
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
    }
    Ok(rechecks)
}

/// Rechecks Resizable BAR Capability/Control pairs and declared entry count.
///
/// Each entry is re-read with **its own** discovery-time layout.
/// Only entries produced by a typed Resizable BAR walk are staged; generic
/// (future-version) RBAR capabilities never contribute entries here.
#[allow(clippy::needless_range_loop)]
pub(crate) fn recheck_resizable_bar_entries<A: PciConfigAccess, const MAX_RBAR: usize>(
    access: &A,
    rbar_entries: &[Option<PciResizableBarEntrySnapshot>; MAX_RBAR],
    rbar_count: usize,
) -> Result<u32> {
    let mut rechecks = 0u32;
    // Group by (location, capability_offset) and re-read declared count + pairs.
    let mut visited_caps: [Option<(PciLocation, u16)>; MAX_RBAR] = [None; MAX_RBAR];
    let mut visited_count = 0usize;

    for i in 0..rbar_count {
        let Some(entry) = rbar_entries[i] else {
            continue;
        };
        let key = (entry.location(), entry.capability_offset());
        let mut already = false;
        for j in 0..visited_count {
            if visited_caps[j] == Some(key) {
                already = true;
                break;
            }
        }
        if already {
            continue;
        }
        if visited_count >= MAX_RBAR {
            return Err(AdapterError::OffsetOverflow);
        }
        visited_caps[visited_count] = Some(key);
        visited_count = visited_count
            .checked_add(1)
            .ok_or(AdapterError::OffsetOverflow)?;

        let layout = entry.layout();
        let raw = read_u32_le(access, entry.location(), layout, entry.capability_offset())?;
        let header = PciExtendedCapabilityHeader::from_raw(raw);
        if header.capability_id() != PCI_EXT_CAP_ID_RESIZABLE_BAR {
            return Err(AdapterError::PciConfigSnapshotChanged {
                location: entry.location(),
            });
        }
        // Staged entries must remain TypedSupported; a version flip is a change.
        if !matches!(
            classify_extended_capability_version(header.capability_id(), header.version()),
            PciExtendedCapabilityVersionDisposition::TypedSupported
        ) {
            return Err(AdapterError::PciConfigSnapshotChanged {
                location: entry.location(),
            });
        }
        let first_pos = entry
            .capability_offset()
            .checked_add(4)
            .ok_or(AdapterError::OffsetOverflow)?;
        let first_ctrl = read_u32_le(access, entry.location(), layout, first_pos + 4)?;
        let nbar_minus_one = ((first_ctrl >> 5) & 0x7) as u8;
        let declared = usize::from(
            nbar_minus_one
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?,
        );

        // Count staged entries for this capability.
        let mut staged = 0usize;
        for k in 0..rbar_count {
            if let Some(e) = rbar_entries[k]
                && e.location() == entry.location()
                && e.capability_offset() == entry.capability_offset()
            {
                staged = staged.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
                // Re-read this entry's registers.
                let pos = first_pos
                    .checked_add(
                        u16::try_from(
                            staged
                                .checked_sub(1)
                                .ok_or(AdapterError::OffsetOverflow)?
                                .checked_mul(8)
                                .ok_or(AdapterError::OffsetOverflow)?,
                        )
                        .map_err(|_| AdapterError::OffsetOverflow)?,
                    )
                    .ok_or(AdapterError::OffsetOverflow)?;
                // Prefer locating by bar_index rather than staging order.
                let _ = pos;
            }
        }
        if staged != declared {
            return Err(AdapterError::PciConfigSnapshotChanged {
                location: entry.location(),
            });
        }

        // Re-validate each staged entry against live registers by bar_index.
        for k in 0..rbar_count {
            let Some(e) = rbar_entries[k] else {
                continue;
            };
            if e.location() != entry.location()
                || e.capability_offset() != entry.capability_offset()
            {
                continue;
            }
            let mut matched = false;
            for ei in 0..declared {
                let pos = first_pos
                    .checked_add(
                        u16::try_from(ei.checked_mul(8).ok_or(AdapterError::OffsetOverflow)?)
                            .map_err(|_| AdapterError::OffsetOverflow)?,
                    )
                    .ok_or(AdapterError::OffsetOverflow)?;
                let cap_reg = read_u32_le(access, e.location(), layout, pos)?;
                let ctrl_reg = read_u32_le(access, e.location(), layout, pos + 4)?;
                let bar_index = (ctrl_reg & 0x7) as u8;
                if bar_index != e.bar_index() {
                    continue;
                }
                let supported = cap_reg >> 4;
                let current = ((ctrl_reg >> 8) & 0x3F) as u8;
                if supported != e.supported_size_mask() || current != e.current_size_encoding() {
                    return Err(AdapterError::PciConfigSnapshotChanged {
                        location: e.location(),
                    });
                }
                matched = true;
                break;
            }
            if !matched {
                return Err(AdapterError::PciConfigSnapshotChanged {
                    location: e.location(),
                });
            }
            rechecks = rechecks
                .checked_add(1)
                .ok_or(AdapterError::CounterOverflow)?;
        }
    }
    Ok(rechecks)
}
