//! Conservative IOMMU fault/event logging helpers.
//!
//! Phase 25.9 (P25-R8, DQ-25-7, GAP-25-10): the module also carries the
//! pure drain-policy core of the polled VT-d fault drain — FRCD→`DmaFault`
//! translation, oldest-first record ordering, the per-domain delivery
//! budget, and the FSTS acknowledge mask. No `unsafe`, no MMIO, no locks:
//! the MMIO walker is `intel_vtd::drain_unit_faults` and the invocation
//! point is `iommu::drain_faults` at the DMA-family syscall boundary.
#![allow(dead_code)]

use heapless::Vec;

use crate::dma_domain::DmaFault;
use crate::platform::broker::authority::DeviceAttachmentId;
use crate::platform::device_tree::DeviceId;
use crate::platform::interrupt::PciBdf;

use super::intel_encoding::{
    context_entry_did, root_entry_present, VtdFaultRecord, FSTS_AFO, FSTS_APF, FSTS_ICE,
    FSTS_IQE, FSTS_ITE, FSTS_PFO, FSTS_PPF, VTD_CE_P,
};

/// FRCD records consumed per unit per drain pass. Records still pending
/// beyond the bound keep FSTS.PPF set — the hardware itself marks the
/// residue for the next pass instead of the drain flooding domain logs
/// in one syscall boundary.
pub const FAULT_DRAIN_PASS_BUDGET: usize = 8;

/// `process_fault` deliveries to one domain per pass, sized at the
/// fault-log depth (`MAX_DMA_FAULT_LOG`): a storming device cannot push
/// the owner-notification path beyond one log's worth of records.
pub const FAULT_DRAIN_DOMAIN_BUDGET: u8 = crate::dma_domain::MAX_DMA_FAULT_LOG as u8;

/// VT-d fault family of an FRCD reason code (spec §7.2 ranges). The
/// family travels in the packed `DmaFault.reason` so post-mortem
/// consumers can split legacy translation faults from interrupt-remap
/// and PASID/scalable ones without re-deriving the range tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VtdFaultClass {
    /// Legacy root/context/second-level translation faults (FR < 0x20
    /// plus the TTM/RTADDR family 0x30–0x3F).
    Translation,
    /// Interrupt-remapping faults (FR 0x20–0x2F).
    InterruptRemap,
    /// Scalable-mode / PASID-path faults (FR 0x40–0x5B, 0x80–0xFF).
    ScalablePasid,
}

/// Fault family of an FRCD reason code.
pub const fn classify_reason(reason: u8) -> VtdFaultClass {
    match reason {
        0x20..=0x2f => VtdFaultClass::InterruptRemap,
        0x40..=0x5b | 0x80..=0xff => VtdFaultClass::ScalablePasid,
        _ => VtdFaultClass::Translation,
    }
}

/// `DmaFault.reason` packing for a hardware-recorded fault: [7:0] is FR
/// verbatim — the low byte keeps the spec reason code so `get_fault` and
/// the §4.6 notification `word0` keep their meaning — [8] is T
/// (read/atomic), [10:9] AT, [11] PP, [31:12] PV (PASID value), and
/// [34:32] the `VtdFaultClass` (0/1/2).
pub const fn pack_fault_reason(rec: &VtdFaultRecord) -> u64 {
    let class = match classify_reason(rec.reason) {
        VtdFaultClass::Translation => 0u64,
        VtdFaultClass::InterruptRemap => 1,
        VtdFaultClass::ScalablePasid => 2,
    };
    (rec.reason as u64)
        | ((rec.read_type as u64) << 8)
        | (((rec.address_type as u64) & 0x3) << 9)
        | ((rec.pasid_present as u64) << 11)
        | (((rec.pasid as u64) & 0xF_FFFF) << 12)
        | (class << 32)
}

/// Translate one decoded FRCD record into the domain-level fault record.
/// `device_attachment_id` is the segment-qualified requester id in the
/// `DeviceAttachmentId::from_device_id` shape (packed BDF + 1), so a
/// logged fault matches the domain's `attached_devices` tokens; `iova` is
/// the page-aligned fault address (FRCD.FI). The hardware DID is not
/// carried by the record — the drain resolves it from the faulting
/// device's context entry (`context_domain_did`).
pub fn fault_record_to_dma(rec: &VtdFaultRecord, segment: u16) -> DmaFault {
    let bus = (rec.source_id >> 8) as u8;
    let device = ((rec.source_id >> 3) & 0x1f) as u8;
    let function = (rec.source_id & 0x7) as u8;
    let attachment = match PciBdf::new(segment, bus, device, function) {
        Ok(bdf) => match DeviceAttachmentId::from_device_id(DeviceId::Pci(bdf)) {
            Ok(id) => id.get(),
            Err(_) => 0,
        },
        Err(_) => 0,
    };
    DmaFault {
        reason: pack_fault_reason(rec),
        iova: rec.fault_iova,
        device_attachment_id: attachment,
    }
}

/// The domain id a faulting request was routed under. FRCD carries no
/// DID — it lives in the device's context entry (hi[23:8]) — so the
/// drain reads the requester's root→context pair. `None` when either
/// entry is not present (the request was already resolving through the
/// blocked table, i.e. no domain was ever bound).
pub const fn context_domain_did(root_lo: u64, ctx_lo: u64, ctx_hi: u64) -> Option<u16> {
    if !root_entry_present(root_lo) || ctx_lo & VTD_CE_P == 0 {
        return None;
    }
    Some(context_entry_did(ctx_hi))
}

/// Bounded, oldest-first drain order over the pending record indices.
/// `pending` is the ascending set of FRCD indices with F set; the
/// hardware FRI names the oldest record, so the pass starts there and
/// wraps modulo NFR. At most `FAULT_DRAIN_PASS_BUDGET` entries — the
/// residue keeps FSTS.PPF set for the next pass.
///
/// F-IOMMU-1-6 (audit-iommu-1): `nfr` and the record indices are u16 —
/// a 256-register unit (`cap_nfr` = 256) no longer wraps the bound.
/// `fri` stays u8: FSTS.FRI is a genuine 8-bit hardware field.
pub fn drain_order(fri: u8, nfr: u16, pending: &[u16]) -> Vec<u16, FAULT_DRAIN_PASS_BUDGET> {
    let mut order = Vec::new();
    if nfr == 0 {
        return order;
    }
    let fri = if u16::from(fri) < nfr {
        u16::from(fri)
    } else {
        0
    };
    let start = pending
        .iter()
        .position(|&index| index >= fri)
        .unwrap_or(0);
    for k in 0..pending.len() {
        let index = pending[(start + k) % pending.len()];
        if order.push(index).is_err() {
            break;
        }
    }
    order
}

/// FSTS bits a drain pass may write-1-clear afterwards. The unit-level
/// status bits (PFO/AFO/APF/IQE/ICE/ITE) are acked whenever seen — PFO is
/// *observed* (records were dropped before the drain ran) and must not
/// stay sticky. PPF is acked only when no pending record remains: a
/// fault is never acked before its FRCD was consumed (no lost faults),
/// and a consumed record's F is released exactly once per pass (no
/// double-acked records).
pub const fn fsts_ack_mask(fsts: u32, pending_remain: bool) -> u32 {
    let mut ack = fsts
        & (FSTS_PFO | FSTS_AFO | FSTS_APF | FSTS_IQE | FSTS_ICE | FSTS_ITE);
    if !pending_remain {
        ack |= fsts & FSTS_PPF;
    }
    ack
}

/// Per-pass delivery bound over domain objects: at most
/// `FAULT_DRAIN_DOMAIN_BUDGET` `process_fault` deliveries per domain per
/// pass. Further records for the same domain are still consumed (the
/// FRCD is released — a record is acked exactly once) but only marked at
/// kernel level, so a storming device cannot flood a fault log or the
/// owner-notification path inside one pass.
pub struct DomainDrainBudget {
    counts: [(u64, u8); crate::dma_domain::MAX_DMA_DOMAINS],
    len: usize,
}

impl DomainDrainBudget {
    pub const fn new() -> Self {
        Self {
            counts: [(0, 0); crate::dma_domain::MAX_DMA_DOMAINS],
            len: 0,
        }
    }

    /// True while domain `object` may take another delivery this pass.
    pub fn admit(&mut self, object: u64) -> bool {
        for entry in self.counts[..self.len].iter_mut() {
            if entry.0 == object {
                if entry.1 >= FAULT_DRAIN_DOMAIN_BUDGET {
                    return false;
                }
                entry.1 += 1;
                return true;
            }
        }
        if self.len == self.counts.len() {
            return false;
        }
        self.counts[self.len] = (object, 1);
        self.len += 1;
        true
    }
}

/// One drain pass's bookkeeping (summed across units).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DrainStats {
    /// FRCD records consumed and released.
    pub records: u32,
    /// Records delivered into a `DmaDomainObject` fault log.
    pub delivered: u32,
    /// Records whose DID no live domain claims (kernel-level record).
    pub unresolved: u32,
    /// Records consumed but only marked (per-domain delivery bound hit).
    pub marked: u32,
    /// Pending records left for the next pass (pass budget reached).
    pub deferred: u32,
    /// Passes that observed FSTS.PFO — hardware dropped records.
    pub overflows: u32,
}

impl DrainStats {
    pub fn merge(&mut self, other: &Self) {
        self.records += other.records;
        self.delivered += other.delivered;
        self.unresolved += other.unresolved;
        self.marked += other.marked;
        self.deferred += other.deferred;
        self.overflows += other.overflows;
    }
}

pub fn log_intel_fault_status(unit: usize, fsts: u32, frcd_low: u64, frcd_high: u64) {
    if fsts == 0 {
        crate::serial_println!("[IOMMU][VT-d] unit={} fault status clear", unit);
        return;
    }

    let source_id = (frcd_high & 0xffff) as u16;
    let reason = ((frcd_high >> 32) & 0xff) as u8;
    crate::serial_println!(
        "[IOMMU][VT-d] unit={} fault status={:#010x} source_id={:#06x} reason={:#04x} frcd_low={:#018x} frcd_high={:#018x}",
        unit,
        fsts,
        source_id,
        reason,
        frcd_low,
        frcd_high
    );
}

pub fn log_amd_event_status(unit: usize, status: u64) {
    if status == 0 {
        crate::serial_println!("[IOMMU][AMD-Vi] unit={} event status clear", unit);
    } else {
        crate::serial_println!(
            "[IOMMU][AMD-Vi] unit={} event status raw={:#018x}",
            unit,
            status
        );
    }
}
