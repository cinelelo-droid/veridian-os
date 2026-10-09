//! ACPI MADT parsing and normalized, read-only platform topology.
//!
//! This module is deliberately independent from AP startup, LAPIC MMIO, and
//! interrupt routing.  R0.2A only turns firmware records into a bounded model
//! which later phases may consume after an explicit policy review.

use heapless::Vec;

pub const MADT_HEADER_LEN: usize = 44;
pub const MAX_MADT_CPUS: usize = 64;
pub const MAX_MADT_IO_APICS: usize = 16;
pub const MAX_MADT_OVERRIDES: usize = 32;
pub const MAX_MADT_NMIS: usize = 32;
pub const MAX_MADT_UNKNOWN: usize = 32;
pub const MAX_SELECTED_CPUS: usize = 4;

const TYPE_LOCAL_APIC: u8 = 0;
const TYPE_IO_APIC: u8 = 1;
const TYPE_INTERRUPT_OVERRIDE: u8 = 2;
const TYPE_LOCAL_APIC_NMI: u8 = 4;
const TYPE_LAPIC_ADDRESS_OVERRIDE: u8 = 5;
const TYPE_LOCAL_X2APIC: u8 = 9;
const TYPE_LOCAL_X2APIC_NMI: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadtError {
    TooShort,
    BadSignature,
    InvalidLength,
    InvalidChecksum,
    EntryTruncated,
    ZeroLengthEntry,
    EntryTooShort { kind: u8 },
    CapacityExceeded { kind: u8 },
    InvalidInterruptFlags,
    InvalidLapicAddress,
    DuplicateApicId { apic_id: u32 },
    DuplicateFirmwareUid { uid: u32 },
    MixedInterfaceConflict { uid: u32 },
    DuplicateIoApicId { io_apic_id: u8 },
    ConflictingInterruptOverride { source_irq: u8 },
    ConflictingLapicOverride,
    BspMissing { apic_id: u32 },
    BspNotBootCandidate { apic_id: u32 },
    InconsistentCpuEntry { apic_id: u32 },
    /// F-ACPI-5 (w25-fix-acpi-firmware): an x2APIC id of `u32::MAX`
    /// is the "not present" sentinel, never a live CPU id -- a MADT
    /// naming it must not mint a boot candidate.
    ReservedApicId { apic_id: u32 },
    /// F-ACPI-7 (w25-fix-acpi-firmware): a MADT entry reserved byte
    /// must read zero, same strictness the rest of the record parser
    /// applies to reserved fields.
    ReservedByteNonzero { kind: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApicInterface {
    XApic,
    X2Apic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuAvailability {
    Enabled,
    OnlineCapable,
    Disabled,
    Inconsistent,
}

impl CpuAvailability {
    pub const fn from_flags(flags: u32) -> Self {
        if flags & !0b11 != 0 {
            Self::Inconsistent
        } else if flags & 1 != 0 {
            Self::Enabled
        } else if flags & 2 != 0 {
            Self::OnlineCapable
        } else {
            Self::Disabled
        }
    }

    pub const fn is_boot_candidate(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawCpu {
    pub firmware_uid: u32,
    pub apic_id: u32,
    pub interface: ApicInterface,
    pub availability: CpuAvailability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoApicDescriptor {
    pub id: u8,
    pub address: u32,
    pub gsi_base: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptPolarity {
    Conforms,
    ActiveHigh,
    ActiveLow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptTriggerMode {
    Conforms,
    Edge,
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterruptOverride {
    pub bus: u8,
    pub source_irq: u8,
    pub gsi: u32,
    pub polarity: InterruptPolarity,
    pub trigger_mode: InterruptTriggerMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NmiDescriptor {
    pub firmware_uid: u32,
    pub interface: ApicInterface,
    pub flags: u16,
    pub lint: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownEntry {
    pub kind: u8,
    pub length: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Madt {
    pub local_apic_address: u32,
    pub flags: u32,
    pub cpus: Vec<RawCpu, MAX_MADT_CPUS>,
    pub io_apics: Vec<IoApicDescriptor, MAX_MADT_IO_APICS>,
    pub interrupt_overrides: Vec<InterruptOverride, MAX_MADT_OVERRIDES>,
    pub nmis: Vec<NmiDescriptor, MAX_MADT_NMIS>,
    pub lapic_address_overrides: Vec<u64, 4>,
    pub unknown_entries: Vec<UnknownEntry, MAX_MADT_UNKNOWN>,
    pub unknown_entry_count: u16,
}

impl Madt {
    pub const fn empty(local_apic_address: u32, flags: u32) -> Self {
        Self {
            local_apic_address,
            flags,
            cpus: Vec::new(),
            io_apics: Vec::new(),
            interrupt_overrides: Vec::new(),
            nmis: Vec::new(),
            lapic_address_overrides: Vec::new(),
            unknown_entries: Vec::new(),
            unknown_entry_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuDescriptor {
    pub logical_id: Option<u8>,
    pub firmware_uid: u32,
    pub apic_id: u32,
    pub interface: ApicInterface,
    pub availability: CpuAvailability,
    pub is_bsp: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformTopology {
    pub local_apic_address: u64,
    pub cpus: Vec<CpuDescriptor, MAX_MADT_CPUS>,
    pub io_apics: Vec<IoApicDescriptor, MAX_MADT_IO_APICS>,
    pub interrupt_overrides: Vec<InterruptOverride, MAX_MADT_OVERRIDES>,
    pub nmis: Vec<NmiDescriptor, MAX_MADT_NMIS>,
    pub discovered_cpu_count: usize,
    pub boot_candidate_count: usize,
    pub selected_cpu_count: usize,
    pub unknown_entry_count: u16,
}

/// Parse an already-bounded MADT byte buffer.  The declared ACPI length must
/// exactly match `bytes`, so no sub-parser can escape the validated buffer.
pub fn parse(bytes: &[u8]) -> Result<Madt, MadtError> {
    if bytes.len() < MADT_HEADER_LEN {
        return Err(MadtError::TooShort);
    }
    if bytes.get(0..4) != Some(b"APIC".as_slice()) {
        return Err(MadtError::BadSignature);
    }
    let length = read_u32(bytes, 4).ok_or(MadtError::TooShort)? as usize;
    if length < MADT_HEADER_LEN || length != bytes.len() {
        return Err(MadtError::InvalidLength);
    }
    if !checksum_ok(bytes) {
        return Err(MadtError::InvalidChecksum);
    }

    let mut madt = Madt::empty(
        read_u32(bytes, 36).ok_or(MadtError::TooShort)?,
        read_u32(bytes, 40).ok_or(MadtError::TooShort)?,
    );
    let mut offset = MADT_HEADER_LEN;
    while offset < length {
        let kind = *bytes.get(offset).ok_or(MadtError::EntryTruncated)?;
        let entry_len = *bytes.get(offset + 1).ok_or(MadtError::EntryTruncated)? as usize;
        if entry_len == 0 {
            return Err(MadtError::ZeroLengthEntry);
        }
        let end = offset
            .checked_add(entry_len)
            .filter(|end| *end <= length)
            .ok_or(MadtError::EntryTruncated)?;
        let entry = &bytes[offset..end];
        match kind {
            TYPE_LOCAL_APIC => {
                require_len(entry, 8, kind)?;
                // F-ACFIX-REV-6 (corr-w25-acfix-rev): 0xFF is the
                // xAPIC id-space's not-usable sentinel -- a record
                // naming it must not mint a boot candidate, same
                // defect class as the x2APIC u32::MAX arm.
                if entry[3] == 0xFF {
                    return Err(MadtError::ReservedApicId {
                        apic_id: 0xFF,
                    });
                }
                push(
                    &mut madt.cpus,
                    RawCpu {
                        firmware_uid: entry[2] as u32,
                        apic_id: entry[3] as u32,
                        interface: ApicInterface::XApic,
                        availability: CpuAvailability::from_flags(read_u32(entry, 4).unwrap()),
                    },
                    kind,
                )?;
            }
            TYPE_IO_APIC => {
                require_len(entry, 12, kind)?;
                // F-ACPI-7 (w25-fix-acpi-firmware): the reserved byte
                // at entry[3] is checked like every other reserved
                // field in this parser -- nonzero refuses the table.
                if entry[3] != 0 {
                    return Err(MadtError::ReservedByteNonzero { kind });
                }
                push(
                    &mut madt.io_apics,
                    IoApicDescriptor {
                        id: entry[2],
                        address: read_u32(entry, 4).unwrap(),
                        gsi_base: read_u32(entry, 8).unwrap(),
                    },
                    kind,
                )?;
            }
            TYPE_INTERRUPT_OVERRIDE => {
                require_len(entry, 10, kind)?;
                let flags = read_u16(entry, 8).unwrap();
                let (polarity, trigger_mode) = decode_interrupt_flags(flags)?;
                push(
                    &mut madt.interrupt_overrides,
                    InterruptOverride {
                        bus: entry[2],
                        source_irq: entry[3],
                        gsi: read_u32(entry, 4).unwrap(),
                        polarity,
                        trigger_mode,
                    },
                    kind,
                )?;
            }
            TYPE_LOCAL_APIC_NMI => {
                require_len(entry, 6, kind)?;
                push(
                    &mut madt.nmis,
                    NmiDescriptor {
                        firmware_uid: entry[2] as u32,
                        interface: ApicInterface::XApic,
                        flags: read_u16(entry, 3).unwrap(),
                        lint: entry[5],
                    },
                    kind,
                )?;
            }
            TYPE_LAPIC_ADDRESS_OVERRIDE => {
                require_len(entry, 12, kind)?;
                // F-ACFIX-REV-5 (corr-w25-acfix-rev): reserved u16
                // entry[2..4] -- nonzero is a spec violation like
                // every other reserved field in this sweep.
                if read_u16(entry, 2).unwrap() != 0 {
                    return Err(MadtError::ReservedByteNonzero { kind });
                }
                let address = read_u64(entry, 4).unwrap();
                if address == 0 {
                    return Err(MadtError::InvalidLapicAddress);
                }
                push(&mut madt.lapic_address_overrides, address, kind)?;
            }
            TYPE_LOCAL_X2APIC => {
                require_len(entry, 16, kind)?;
                // F-ACFIX-REV-5 (corr-w25-acfix-rev): reserved u16
                // entry[2..4] -- nonzero is a spec violation like
                // every other reserved field in this sweep.
                if read_u16(entry, 2).unwrap() != 0 {
                    return Err(MadtError::ReservedByteNonzero { kind });
                }
                // F-ACPI-5 (w25-fix-acpi-firmware): 0xFFFF_FFFF is
                // the x2APIC "not present" sentinel -- refuse it as a
                // CPU id before it mints a boot candidate.
                if read_u32(entry, 4).unwrap() == u32::MAX {
                    return Err(MadtError::ReservedApicId {
                        apic_id: u32::MAX,
                    });
                }
                push(
                    &mut madt.cpus,
                    RawCpu {
                        firmware_uid: read_u32(entry, 12).unwrap(),
                        apic_id: read_u32(entry, 4).unwrap(),
                        interface: ApicInterface::X2Apic,
                        availability: CpuAvailability::from_flags(read_u32(entry, 8).unwrap()),
                    },
                    kind,
                )?;
            }
            TYPE_LOCAL_X2APIC_NMI => {
                require_len(entry, 12, kind)?;
                // F-ACFIX-REV-5 (corr-w25-acfix-rev): reserved bytes
                // entry[9..12] -- nonzero is a spec violation like
                // every other reserved field in this sweep.
                if entry[9..12].iter().any(|b| *b != 0) {
                    return Err(MadtError::ReservedByteNonzero { kind });
                }
                push(
                    &mut madt.nmis,
                    NmiDescriptor {
                        firmware_uid: read_u32(entry, 4).unwrap(),
                        interface: ApicInterface::X2Apic,
                        flags: read_u16(entry, 2).unwrap(),
                        lint: entry[8],
                    },
                    kind,
                )?;
            }
            _ => {
                madt.unknown_entry_count = madt.unknown_entry_count.saturating_add(1);
                let _ = madt.unknown_entries.push(UnknownEntry {
                    kind,
                    length: entry_len as u8,
                });
            }
        }
        offset = end;
    }
    Ok(madt)
}

/// Convert MADT records into a deterministic bounded topology.  The BSP is
/// selected first, then remaining enabled CPUs in ascending APIC-ID order.
pub fn normalize(madt: &Madt, bsp_apic_id: u32) -> Result<PlatformTopology, MadtError> {
    validate_uniqueness(madt)?;
    // I.3B: inconsistent CPU entries (undefined MADT flag bits) are rejected
    // before selection — they must never be silently dropped or downgraded.
    for cpu in madt.cpus.iter() {
        if cpu.availability == CpuAvailability::Inconsistent {
            return Err(MadtError::InconsistentCpuEntry {
                apic_id: cpu.apic_id,
            });
        }
    }
    let mut local_apic_address = madt.local_apic_address as u64;
    if let Some(first) = madt.lapic_address_overrides.first().copied() {
        for address in madt.lapic_address_overrides.iter().copied() {
            if address != first {
                return Err(MadtError::ConflictingLapicOverride);
            }
        }
        local_apic_address = first;
    }
    validate_interrupt_overrides(madt)?;

    let bsp_index = madt
        .cpus
        .iter()
        .position(|cpu| cpu.apic_id == bsp_apic_id)
        .ok_or(MadtError::BspMissing {
            apic_id: bsp_apic_id,
        })?;
    if !madt.cpus[bsp_index].availability.is_boot_candidate() {
        return Err(MadtError::BspNotBootCandidate {
            apic_id: bsp_apic_id,
        });
    }

    let mut topology = PlatformTopology {
        local_apic_address,
        cpus: Vec::new(),
        io_apics: madt.io_apics.clone(),
        interrupt_overrides: madt.interrupt_overrides.clone(),
        nmis: madt.nmis.clone(),
        discovered_cpu_count: madt.cpus.len(),
        boot_candidate_count: madt
            .cpus
            .iter()
            .filter(|cpu| cpu.availability.is_boot_candidate())
            .count(),
        selected_cpu_count: 0,
        unknown_entry_count: madt.unknown_entry_count,
    };
    for cpu in madt.cpus.iter().copied() {
        let is_bsp = cpu.apic_id == bsp_apic_id;
        push(
            &mut topology.cpus,
            CpuDescriptor {
                logical_id: None,
                firmware_uid: cpu.firmware_uid,
                apic_id: cpu.apic_id,
                interface: cpu.interface,
                availability: cpu.availability,
                is_bsp,
                selected: false,
            },
            TYPE_LOCAL_APIC,
        )?;
    }

    select_cpu(&mut topology, bsp_index, 0)?;
    let mut logical_id = 1u8;
    while (logical_id as usize) < MAX_SELECTED_CPUS {
        let mut best: Option<usize> = None;
        for (index, cpu) in topology.cpus.iter().enumerate() {
            if cpu.selected || !cpu.availability.is_boot_candidate() {
                continue;
            }
            if best
                .map(|old| cpu.apic_id < topology.cpus[old].apic_id)
                .unwrap_or(true)
            {
                best = Some(index);
            }
        }
        let Some(index) = best else { break };
        select_cpu(&mut topology, index, logical_id)?;
        logical_id = logical_id.saturating_add(1);
    }
    Ok(topology)
}

/// Read the architectural local APIC ID without enabling x2APIC or touching
/// APIC MMIO.  CPUID topology leaves carry the full ID when available; the
/// legacy leaf-1 value is only the fallback.
#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)] // Host targets require these intrinsics to be unsafe; the freestanding target does not.
pub fn current_bsp_apic_id() -> u32 {
    // SAFETY: CPUID leaf selection is bounded by the max-leaf probe on this path.
    unsafe {
        let max_basic = core::arch::x86_64::__cpuid(0).eax;
        if max_basic >= 0x1f {
            let topology = core::arch::x86_64::__cpuid_count(0x1f, 0);
            if topology.ebx != 0 {
                return topology.edx;
            }
        }
        if max_basic >= 0x0b {
            let topology = core::arch::x86_64::__cpuid_count(0x0b, 0);
            if topology.ebx != 0 {
                return topology.edx;
            }
        }
        core::arch::x86_64::__cpuid(1).ebx >> 24
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowClassification {
    Match,
    CompatibleDifference,
    UnsafeMismatch,
    UnsupportedTopology,
}

/// Temporal outcome for R0.2A.1.  `PendingBringup` is intentionally distinct
/// from a mismatch: before the AP barrier there is no stable online topology
/// to compare with MADT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconcileClassification {
    PendingBringup,
    Match,
    CompatibleDifference,
    UnsafeMismatch,
    UnsupportedTopology,
}

/// Snapshot of the logical CPU masks used by the R0.2A.1 reconciliation
/// barrier. Every mask is indexed by logical CPU, never by APIC ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReconcileSnapshot {
    pub boot_candidate_count: usize,
    pub selected_mask: u64,
    pub online_mask: u64,
    pub ready_mask: u64,
    pub barrier_complete: bool,
    pub fixed_bootstrap_matches: bool,
}

/// Classify only after a logical-mask barrier. Extra bits, a missing selected
/// CPU, or an online/ready disagreement are all unsafe after that barrier.
pub const fn classify_reconciliation(snapshot: ReconcileSnapshot) -> ReconcileClassification {
    if snapshot.boot_candidate_count > MAX_SELECTED_CPUS {
        return ReconcileClassification::UnsupportedTopology;
    }
    if !snapshot.barrier_complete {
        return ReconcileClassification::PendingBringup;
    }
    if snapshot.selected_mask == 0
        || snapshot.online_mask != snapshot.selected_mask
        || snapshot.ready_mask != snapshot.selected_mask
    {
        return ReconcileClassification::UnsafeMismatch;
    }
    if snapshot.fixed_bootstrap_matches {
        ReconcileClassification::Match
    } else {
        ReconcileClassification::CompatibleDifference
    }
}

/// Translate observed APIC IDs through a selected logical mapping.  This is a
/// pure helper so no caller can accidentally use an APIC ID as a bit index.
pub fn logical_mask_from_apic_ids(mapping: &[(u32, u8)], observed_apic_ids: &[u32]) -> Option<u64> {
    let mut mask = 0u64;
    for apic_id in observed_apic_ids {
        let (_, logical_id) = mapping.iter().find(|(known, _)| known == apic_id)?;
        if *logical_id >= 64 {
            return None;
        }
        let bit = 1u64 << *logical_id;
        if mask & bit != 0 {
            return None;
        }
        mask |= bit;
    }
    Some(mask)
}

/// Classify the existing fixed xAPIC bootstrap against the normalized shadow
/// topology.  This function only compares facts; it never changes boot state.
pub fn classify_shadow(
    topology: &PlatformTopology,
    bsp_apic_id: u32,
    online_mask: u64,
) -> ShadowClassification {
    if topology.boot_candidate_count > MAX_SELECTED_CPUS {
        return ShadowClassification::UnsupportedTopology;
    }
    let selected = topology.cpus.iter().filter(|cpu| cpu.selected).count();
    if selected == 0 || topology.selected_cpu_count != selected {
        return ShadowClassification::UnsafeMismatch;
    }
    let expected_online_mask = if selected >= 64 {
        u64::MAX
    } else {
        (1u64 << selected) - 1
    };
    if online_mask != expected_online_mask {
        return ShadowClassification::UnsafeMismatch;
    }
    let fixed_bootstrap_matches = bsp_apic_id == 0
        && selected == MAX_SELECTED_CPUS
        && topology
            .cpus
            .iter()
            .filter(|cpu| cpu.selected)
            .all(|cpu| cpu.apic_id == cpu.logical_id.unwrap_or(u8::MAX) as u32);
    if fixed_bootstrap_matches {
        ShadowClassification::Match
    } else {
        ShadowClassification::CompatibleDifference
    }
}

fn select_cpu(
    topology: &mut PlatformTopology,
    index: usize,
    logical_id: u8,
) -> Result<(), MadtError> {
    let cpu = topology
        .cpus
        .get_mut(index)
        .ok_or(MadtError::BspMissing { apic_id: 0 })?;
    cpu.logical_id = Some(logical_id);
    cpu.selected = true;
    topology.selected_cpu_count += 1;
    Ok(())
}

fn validate_uniqueness(madt: &Madt) -> Result<(), MadtError> {
    for (index, cpu) in madt.cpus.iter().enumerate() {
        for other in madt.cpus.iter().skip(index + 1) {
            if cpu.apic_id == other.apic_id {
                return Err(MadtError::DuplicateApicId {
                    apic_id: cpu.apic_id,
                });
            }
            if cpu.firmware_uid == other.firmware_uid {
                if cpu.interface != other.interface {
                    return Err(MadtError::MixedInterfaceConflict {
                        uid: cpu.firmware_uid,
                    });
                }
                return Err(MadtError::DuplicateFirmwareUid {
                    uid: cpu.firmware_uid,
                });
            }
        }
    }
    for (index, io_apic) in madt.io_apics.iter().enumerate() {
        if madt
            .io_apics
            .iter()
            .skip(index + 1)
            .any(|other| other.id == io_apic.id)
        {
            return Err(MadtError::DuplicateIoApicId {
                io_apic_id: io_apic.id,
            });
        }
    }
    Ok(())
}

fn validate_interrupt_overrides(madt: &Madt) -> Result<(), MadtError> {
    for (index, entry) in madt.interrupt_overrides.iter().enumerate() {
        if madt
            .interrupt_overrides
            .iter()
            .skip(index + 1)
            .any(|other| other.bus == entry.bus && other.source_irq == entry.source_irq)
        {
            return Err(MadtError::ConflictingInterruptOverride {
                source_irq: entry.source_irq,
            });
        }
    }
    Ok(())
}

fn decode_interrupt_flags(
    flags: u16,
) -> Result<(InterruptPolarity, InterruptTriggerMode), MadtError> {
    let polarity = match flags & 0b11 {
        0 => InterruptPolarity::Conforms,
        1 => InterruptPolarity::ActiveHigh,
        3 => InterruptPolarity::ActiveLow,
        _ => return Err(MadtError::InvalidInterruptFlags),
    };
    let trigger = match (flags >> 2) & 0b11 {
        0 => InterruptTriggerMode::Conforms,
        1 => InterruptTriggerMode::Edge,
        3 => InterruptTriggerMode::Level,
        _ => return Err(MadtError::InvalidInterruptFlags),
    };
    if flags & !0b1111 != 0 {
        return Err(MadtError::InvalidInterruptFlags);
    }
    Ok((polarity, trigger))
}

fn require_len(entry: &[u8], minimum: usize, kind: u8) -> Result<(), MadtError> {
    if entry.len() < minimum {
        Err(MadtError::EntryTooShort { kind })
    } else {
        Ok(())
    }
}

fn push<T, const N: usize>(target: &mut Vec<T, N>, item: T, kind: u8) -> Result<(), MadtError> {
    target
        .push(item)
        .map_err(|_| MadtError::CapacityExceeded { kind })
}

fn checksum_ok(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == 0
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let raw = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[&[u8]]) -> std::vec::Vec<u8> {
        let length = MADT_HEADER_LEN + entries.iter().map(|entry| entry.len()).sum::<usize>();
        let mut bytes = std::vec![0u8; length];
        bytes[0..4].copy_from_slice(b"APIC");
        bytes[4..8].copy_from_slice(&(length as u32).to_le_bytes());
        bytes[36..40].copy_from_slice(&0xfee0_0000u32.to_le_bytes());
        let mut offset = MADT_HEADER_LEN;
        for entry in entries {
            bytes[offset..offset + entry.len()].copy_from_slice(entry);
            offset += entry.len();
        }
        let checksum =
            0u8.wrapping_sub(bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)));
        bytes[9] = checksum;
        bytes
    }

    fn lapic(uid: u8, apic: u8, flags: u32) -> [u8; 8] {
        [
            0,
            8,
            uid,
            apic,
            flags as u8,
            (flags >> 8) as u8,
            (flags >> 16) as u8,
            (flags >> 24) as u8,
        ]
    }

    fn x2apic(uid: u32, apic: u32, flags: u32) -> [u8; 16] {
        let mut entry = [0u8; 16];
        entry[0] = 9;
        entry[1] = 16;
        entry[4..8].copy_from_slice(&apic.to_le_bytes());
        entry[8..12].copy_from_slice(&flags.to_le_bytes());
        entry[12..16].copy_from_slice(&uid.to_le_bytes());
        entry
    }

    #[test]
    fn xapic_simple_and_bsp_not_first() {
        let a = lapic(1, 2, 1);
        let b = lapic(2, 7, 1);
        let topology = normalize(&parse(&table(&[&a, &b])).unwrap(), 7).unwrap();
        assert_eq!(topology.cpus[1].logical_id, Some(0));
        assert_eq!(topology.cpus[0].logical_id, Some(1));
    }
    #[test]
    fn x2apic_simple() {
        let a = x2apic(4, 0x1234, 1);
        let topology = normalize(&parse(&table(&[&a])).unwrap(), 0x1234).unwrap();
        assert_eq!(topology.cpus[0].interface, ApicInterface::X2Apic);
    }
    #[test]
    fn valid_mixed_interfaces() {
        let a = lapic(1, 0, 1);
        let b = x2apic(2, 9, 1);
        assert_eq!(
            normalize(&parse(&table(&[&a, &b])).unwrap(), 0)
                .unwrap()
                .selected_cpu_count,
            2
        );
    }
    #[test]
    fn four_and_more_than_four_cpus_are_bounded() {
        let entries = [
            lapic(0, 0, 1),
            lapic(1, 1, 1),
            lapic(2, 2, 1),
            lapic(3, 3, 1),
            lapic(4, 4, 1),
        ];
        let refs = entries
            .iter()
            .map(|x| x.as_slice())
            .collect::<std::vec::Vec<_>>();
        let topology = normalize(&parse(&table(&refs)).unwrap(), 0).unwrap();
        assert_eq!(topology.discovered_cpu_count, 5);
        assert_eq!(topology.selected_cpu_count, 4);
        assert!(!topology.cpus[4].selected);
    }
    #[test]
    fn disabled_and_online_capable_are_not_candidates() {
        let a = lapic(0, 0, 1);
        let b = lapic(1, 1, 0);
        let c = lapic(2, 2, 2);
        let topology = normalize(&parse(&table(&[&a, &b, &c])).unwrap(), 0).unwrap();
        assert_eq!(topology.selected_cpu_count, 1);
        assert_eq!(
            topology.cpus[2].availability,
            CpuAvailability::OnlineCapable
        );
    }
    #[test]
    fn inconsistent_cpu_entry_is_rejected() {
        // Undefined flag bits (outside 0b11) classify as Inconsistent and must
        // fail normalization instead of being silently excluded.
        let a = lapic(0, 0, 1);
        let bad = lapic(1, 1, 0x10);
        assert_eq!(
            normalize(&parse(&table(&[&a, &bad])).unwrap(), 0),
            Err(MadtError::InconsistentCpuEntry { apic_id: 1 })
        );
    }
    #[test]
    fn unknown_entries_continue() {
        let a = lapic(0, 0, 1);
        let unknown = [42, 4, 9, 9];
        assert_eq!(
            parse(&table(&[&a, &unknown])).unwrap().unknown_entry_count,
            1
        );
    }
    #[test]
    fn truncated_zero_and_short_entries_fail() {
        let mut bad = table(&[&[0, 8, 0, 0]]);
        bad[4..8].copy_from_slice(&48u32.to_le_bytes());
        assert_eq!(parse(&bad), Err(MadtError::EntryTruncated));
        assert_eq!(parse(&table(&[&[42, 0]])), Err(MadtError::ZeroLengthEntry));
        assert_eq!(
            parse(&table(&[&[0, 2]])),
            Err(MadtError::EntryTooShort { kind: 0 })
        );
    }
    #[test]
    fn checksum_and_table_length_fail() {
        let mut bad = table(&[]);
        bad[10] ^= 1;
        assert_eq!(parse(&bad), Err(MadtError::InvalidChecksum));
        assert_eq!(parse(&[0; 10]), Err(MadtError::TooShort));
    }
    #[test]
    fn duplicate_apic_and_uid_fail() {
        let a = lapic(1, 0, 1);
        let b = lapic(2, 0, 1);
        assert_eq!(
            normalize(&parse(&table(&[&a, &b])).unwrap(), 0),
            Err(MadtError::DuplicateApicId { apic_id: 0 })
        );
        let c = lapic(1, 2, 1);
        assert_eq!(
            normalize(&parse(&table(&[&a, &c])).unwrap(), 0),
            Err(MadtError::DuplicateFirmwareUid { uid: 1 })
        );
    }
    #[test]
    fn xapic_x2apic_conflict_fails() {
        let a = lapic(1, 0, 1);
        let b = x2apic(1, 9, 1);
        assert_eq!(
            normalize(&parse(&table(&[&a, &b])).unwrap(), 0),
            Err(MadtError::MixedInterfaceConflict { uid: 1 })
        );
    }
    #[test]
    fn lapic_override_ioapic_iso_and_nmi_parse() {
        let a = lapic(0, 0, 1);
        let io = [1, 12, 2, 0, 0, 0, 0xc0, 0xfe, 0, 0, 0, 0];
        let iso = [2, 10, 0, 1, 9, 0, 0, 0, 0x0d, 0];
        let nmi = [4, 6, 0, 5, 0, 1];
        let mut over = [0u8; 12];
        over[0] = 5;
        over[1] = 12;
        over[4..12].copy_from_slice(&0xfee0_1000u64.to_le_bytes());
        let topology =
            normalize(&parse(&table(&[&a, &io, &iso, &nmi, &over])).unwrap(), 0).unwrap();
        assert_eq!(topology.local_apic_address, 0xfee0_1000);
        assert_eq!(topology.io_apics.len(), 1);
        assert_eq!(topology.interrupt_overrides[0].gsi, 9);
        assert_eq!(topology.nmis.len(), 1);
    }
    #[test]
    fn invalid_iso_and_duplicate_ioapic_fail() {
        let a = lapic(0, 0, 1);
        let iso = [2, 10, 0, 1, 9, 0, 0, 0, 2, 0];
        assert_eq!(
            parse(&table(&[&a, &iso])),
            Err(MadtError::InvalidInterruptFlags)
        );
        let io = [1, 12, 2, 0, 0, 0, 0xc0, 0xfe, 0, 0, 0, 0];
        assert_eq!(
            normalize(&parse(&table(&[&a, &io, &io])).unwrap(), 0),
            Err(MadtError::DuplicateIoApicId { io_apic_id: 2 })
        );
    }
    #[test]
    fn bsp_absent_or_disabled_fail() {
        let a = lapic(0, 1, 1);
        assert_eq!(
            normalize(&parse(&table(&[&a])).unwrap(), 0),
            Err(MadtError::BspMissing { apic_id: 0 })
        );
        let b = lapic(0, 0, 0);
        assert_eq!(
            normalize(&parse(&table(&[&b])).unwrap(), 0),
            Err(MadtError::BspNotBootCandidate { apic_id: 0 })
        );
    }
    #[test]
    fn every_prefix_is_rejected_or_parsed_without_panic() {
        let a = lapic(0, 0, 1);
        let bytes = table(&[&a]);
        for end in 0..bytes.len() {
            let _ = parse(&bytes[..end]);
        }
    }

    #[test]
    fn multiple_ioapics_and_compatible_lapic_overrides_are_preserved() {
        let a = lapic(0, 0, 1);
        let io0 = [1, 12, 2, 0, 0, 0, 0xc0, 0xfe, 0, 0, 0, 0];
        let io1 = [1, 12, 3, 0, 0, 0, 0xd0, 0xfe, 0, 0, 0, 0];
        let mut over0 = [0u8; 12];
        over0[0] = 5;
        over0[1] = 12;
        over0[4..12].copy_from_slice(&0xfee0_1000u64.to_le_bytes());
        let over1 = over0;
        let topology = normalize(
            &parse(&table(&[&a, &io0, &io1, &over0, &over1])).unwrap(),
            0,
        )
        .unwrap();
        assert_eq!(topology.io_apics.len(), 2);
        assert_eq!(topology.local_apic_address, 0xfee0_1000);
    }

    #[test]
    fn conflicting_overrides_are_rejected() {
        let a = lapic(0, 0, 1);
        let iso0 = [2, 10, 0, 1, 9, 0, 0, 0, 0, 0];
        let iso1 = [2, 10, 0, 1, 10, 0, 0, 0, 0, 0];
        assert_eq!(
            normalize(&parse(&table(&[&a, &iso0, &iso1])).unwrap(), 0),
            Err(MadtError::ConflictingInterruptOverride { source_irq: 1 })
        );
        let mut over0 = [0u8; 12];
        over0[0] = 5;
        over0[1] = 12;
        over0[4..12].copy_from_slice(&0xfee0_1000u64.to_le_bytes());
        let mut over1 = over0;
        over1[4..12].copy_from_slice(&0xfee0_2000u64.to_le_bytes());
        assert_eq!(
            normalize(&parse(&table(&[&a, &over0, &over1])).unwrap(), 0),
            Err(MadtError::ConflictingLapicOverride)
        );
    }

    #[test]
    fn normalized_selection_is_deterministic_when_entries_are_reordered() {
        let bsp = lapic(0, 7, 1);
        let a = lapic(1, 9, 1);
        let b = lapic(2, 3, 1);
        let c = lapic(3, 5, 1);
        let first = normalize(&parse(&table(&[&b, &a, &bsp, &c])).unwrap(), 7).unwrap();
        let second = normalize(&parse(&table(&[&c, &bsp, &a, &b])).unwrap(), 7).unwrap();
        let ids = |topology: &PlatformTopology| {
            let mut selected = [(u8::MAX, u32::MAX); MAX_SELECTED_CPUS];
            for cpu in topology.cpus.iter().filter(|cpu| cpu.selected) {
                selected[cpu.logical_id.unwrap() as usize] = (cpu.logical_id.unwrap(), cpu.apic_id);
            }
            selected
        };
        assert_eq!(ids(&first), [(0, 7), (1, 3), (2, 5), (3, 9)]);
        assert_eq!(ids(&first), ids(&second));
    }

    #[test]
    fn malformed_records_and_capacity_are_bounded() {
        let mut bad_signature = table(&[]);
        bad_signature[0] = b'X';
        assert_eq!(parse(&bad_signature), Err(MadtError::BadSignature));
        let mut truncated = table(&[&[42, 4, 1, 2]]);
        truncated[45] = 8;
        truncated[9] = 0;
        truncated[9] = 0u8.wrapping_sub(
            truncated
                .iter()
                .fold(0u8, |sum, byte| sum.wrapping_add(*byte)),
        );
        assert_eq!(parse(&truncated), Err(MadtError::EntryTruncated));
        let entries = (0..65)
            .map(|id| lapic(id as u8, id as u8, 1))
            .collect::<std::vec::Vec<_>>();
        let refs = entries
            .iter()
            .map(|entry| entry.as_slice())
            .collect::<std::vec::Vec<_>>();
        assert_eq!(
            parse(&table(&refs)),
            Err(MadtError::CapacityExceeded { kind: 0 })
        );
    }

    #[test]
    fn parser_fuzz_smoke_and_shadow_classification_are_deterministic() {
        let mut seed = 0x5a17_2c91u32;
        for len in 0..160 {
            let mut bytes = std::vec![0u8; len];
            for byte in &mut bytes {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *byte = (seed >> 24) as u8;
            }
            let _ = parse(&bytes);
        }
        let cpus = [
            lapic(0, 0, 1),
            lapic(1, 1, 1),
            lapic(2, 2, 1),
            lapic(3, 3, 1),
        ];
        let refs = cpus
            .iter()
            .map(|entry| entry.as_slice())
            .collect::<std::vec::Vec<_>>();
        let topology = normalize(&parse(&table(&refs)).unwrap(), 0).unwrap();
        assert_eq!(
            classify_shadow(&topology, 0, 0b1111),
            ShadowClassification::Match
        );
        assert_eq!(
            classify_shadow(&topology, 0, 0b0011),
            ShadowClassification::UnsafeMismatch
        );
    }

    fn reconcile(
        candidates: usize,
        selected: u64,
        online: u64,
        ready: u64,
        barrier: bool,
        fixed: bool,
    ) -> ReconcileClassification {
        classify_reconciliation(ReconcileSnapshot {
            boot_candidate_count: candidates,
            selected_mask: selected,
            online_mask: online,
            ready_mask: ready,
            barrier_complete: barrier,
            fixed_bootstrap_matches: fixed,
        })
    }

    #[test]
    fn reconcile_before_barrier_is_pending_not_unsafe() {
        assert_eq!(
            reconcile(4, 0b1111, 1, 1, false, true),
            ReconcileClassification::PendingBringup
        );
    }

    #[test]
    fn reconcile_one_cpu_is_compatible_after_barrier() {
        assert_eq!(
            reconcile(1, 1, 1, 1, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }

    #[test]
    fn reconcile_two_complete_cpus_are_compatible_after_barrier() {
        assert_eq!(
            reconcile(2, 0b11, 0b11, 0b11, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }

    #[test]
    fn reconcile_four_complete_cpus_match_fixed_profile() {
        assert_eq!(
            reconcile(4, 0b1111, 0b1111, 0b1111, true, true),
            ReconcileClassification::Match
        );
    }

    #[test]
    fn reconcile_delayed_ap_is_pending_until_barrier_then_valid() {
        assert_eq!(
            reconcile(2, 0b11, 0b01, 0b01, false, false),
            ReconcileClassification::PendingBringup
        );
        assert_eq!(
            reconcile(2, 0b11, 0b11, 0b11, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }

    #[test]
    fn reconcile_ap_timeout_is_unsafe_only_after_barrier() {
        assert_eq!(
            reconcile(2, 0b11, 0b01, 0b01, true, false),
            ReconcileClassification::UnsafeMismatch
        );
    }

    #[test]
    fn reconcile_selected_mask_differs_from_discovered_without_failure() {
        assert_eq!(
            reconcile(4, 0b0011, 0b0011, 0b0011, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }

    #[test]
    fn reconcile_noncontiguous_apic_ids_map_to_logical_bits() {
        assert_eq!(
            logical_mask_from_apic_ids(&[(0, 0), (8, 1)], &[0, 8]),
            Some(0b11)
        );
    }

    #[test]
    fn reconcile_apic_id_eight_is_not_logical_bit_eight() {
        assert_eq!(
            logical_mask_from_apic_ids(&[(0, 0), (8, 1)], &[8]),
            Some(0b10)
        );
    }

    #[test]
    fn reconcile_release_acquire_snapshot_after_barrier_is_complete() {
        assert_eq!(
            reconcile(2, 0b11, 0b11, 0b11, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }

    #[test]
    fn reconcile_online_bit_outside_selected_limit_is_unsafe() {
        assert_eq!(
            reconcile(2, 0b11, 0b111, 0b111, true, false),
            ReconcileClassification::UnsafeMismatch
        );
    }

    #[test]
    fn reconcile_scheduler_ready_without_online_is_unsafe() {
        assert_eq!(
            reconcile(2, 0b11, 0b01, 0b11, true, false),
            ReconcileClassification::UnsafeMismatch
        );
    }

    #[test]
    fn reconcile_online_without_scheduler_ready_is_unsafe() {
        assert_eq!(
            reconcile(2, 0b11, 0b11, 0b01, true, false),
            ReconcileClassification::UnsafeMismatch
        );
    }

    #[test]
    fn reconcile_more_than_four_candidates_is_unsupported() {
        assert_eq!(
            reconcile(5, 0b1111, 0b1111, 0b1111, true, true),
            ReconcileClassification::UnsupportedTopology
        );
    }

    #[test]
    fn reconcile_bsp_only_mask_is_not_an_ap_failure() {
        assert_eq!(
            reconcile(1, 1, 1, 1, true, false),
            ReconcileClassification::CompatibleDifference
        );
    }
}
