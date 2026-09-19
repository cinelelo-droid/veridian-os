//! Prepared IOMMU table ownership metadata.

#![allow(dead_code)]

use crate::mm::address::PhysAddr;
use super::intel_encoding::VTD_ROOT_ENTRIES;

/// Intel interrupt-remapping table (the IRTA-pointed IRTE array): base +
/// the IRTA size field selecting `2^(size_sel+1)` 16-byte slots
/// (encoding §9.10; indexing is direct-mapped — slot index == VT-d
/// source-id, see `intel_ir`).
#[derive(Debug, Clone, Copy)]
pub struct IntelIrTable {
    pub base: PhysAddr,
    pub size_sel: u8,
}

impl IntelIrTable {
    /// Number of IRTE slots the size field selects.
    pub const fn entries(&self) -> u32 {
        super::intel_encoding::irta_entry_count(self.size_sel)
    }
}

/// Per-bus context-table ownership for one VT-d unit (P25-R3, GAP-25-2).
///
/// The spec shape is one context table *per covered bus*: root entry `b`
/// points at the table whose `(dev<<3|fn)` slots belong to devices on bus
/// `b`. The prior model pointed every root entry at a single shared page,
/// so a dev:fn slot aliased every same-dev:fn device on every bus of the
/// segment.
///
/// A bus with no installed table keeps a not-present root entry — the
/// fault path denies translation for it at the same strength as a zeroed
/// context page, at zero pages. Tables are therefore installed lazily and
/// only for buses the unit's scope actually covers.
#[derive(Debug, Clone, Copy)]
pub struct IntelContextMap {
    tables: [Option<PhysAddr>; VTD_ROOT_ENTRIES],
}

impl IntelContextMap {
    pub const fn new() -> Self {
        Self {
            tables: [None; VTD_ROOT_ENTRIES],
        }
    }

    /// Context-table address installed for `bus`, if any.
    pub const fn table(&self, bus: u8) -> Option<PhysAddr> {
        self.tables[bus as usize]
    }

    /// Record `table` for `bus`, returning the table the root entry must
    /// point at. An already-installed table wins: re-pointing a live root
    /// entry would orphan its programmed contexts.
    pub fn install(&mut self, bus: u8, table: PhysAddr) -> PhysAddr {
        let slot = &mut self.tables[bus as usize];
        match *slot {
            Some(existing) => existing,
            None => {
                *slot = Some(table);
                table
            }
        }
    }

    /// Every installed `(bus, table)` pair, in bus order.
    pub fn entries(&self) -> impl Iterator<Item = (u8, PhysAddr)> + '_ {
        self.tables
            .iter()
            .enumerate()
            .filter_map(|(bus, table)| table.map(|table| (bus as u8, table)))
    }

    /// Number of buses with an installed context table.
    pub fn allocated(&self) -> usize {
        self.tables.iter().flatten().count()
    }
}

/// Queued-invalidation ring state for one VT-d unit (§6.5.2, 26.9
/// M-2): `queue_base` is a 256-entry ring of 16-byte descriptors (one
/// 4 KiB page, QS = 0), `status_base` a separate page whose dword 0
/// receives Wait-descriptor SW status writes; `tail` is the software
/// ring position (descriptor index mod 256) and `marker` the status
/// value the most recent wait descriptor was armed to write.
#[derive(Debug, Clone, Copy)]
pub struct IntelInvQueue {
    pub queue_base: PhysAddr,
    pub status_base: PhysAddr,
    pub tail: usize,
    pub marker: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct IommuUnitTables {
    pub intel_root: Option<PhysAddr>,
    /// Per-bus VT-d context tables — the GAP-25-2 model (the shared
    /// `intel_context` page is gone).
    pub intel_contexts: IntelContextMap,
    /// IRTE table allocated when the unit's ECAP.IR is set and the §5.4
    /// sequence ran — `None` marks the unit IR-absent (fail closed at the
    /// §5.1 attach gate).
    pub intel_ir: Option<IntelIrTable>,
    /// Queued-invalidation ring — allocated only on units whose IR
    /// enable sequence programmed it; IEC invalidations submit through
    /// it. `ir.enabled` without a queue is a program guard violation.
    pub intel_invq: Option<IntelInvQueue>,
    pub amd_device: Option<PhysAddr>,
    pub amd_command: Option<PhysAddr>,
    pub amd_event: Option<PhysAddr>,
}

impl IommuUnitTables {
    pub const fn empty() -> Self {
        Self {
            intel_root: None,
            intel_contexts: IntelContextMap::new(),
            intel_ir: None,
            intel_invq: None,
            amd_device: None,
            amd_command: None,
            amd_event: None,
        }
    }
}
