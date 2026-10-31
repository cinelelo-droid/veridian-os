//! Per-unit VT-d capability snapshot + probe policy (Phase 25.3, DQ-25-9).
//!
//! Pure companion to `intel_encoding.rs`: `probe` decodes a CAP/ECAP
//! register pair into `VtdUnitCaps` — the cached per-unit state that the
//! discovery path (intel_vtd.rs) stores on `IommuUnit` and that decision
//! functions consume instead of re-reading MMIO per call (the re-read
//! pattern flagged in audit DQ-25-9). No `unsafe`, no MMIO.
//!
//! Rulings carried here: P25-R2 (scalable mode is *recorded* via
//! ECS/SMTS, never enabled), P25-R4 (ND-derived DID width bounds the
//! domain-scoped invalidation descriptors).
#![allow(dead_code)]

use super::intel_encoding::{self, VtdCaps};

/// Highest encodable legacy context-entry AW selector (64-bit/6-level).
pub const MAX_AW: u8 = 4;

/// Cached per-unit capability state: the raw register pair, the decoded
/// snapshot, and the policy decisions derived once at discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtdUnitCaps {
    /// CAP register (0x08) exactly as probed.
    pub cap: u64,
    /// ECAP register (0x10) exactly as probed.
    pub ecap: u64,
    /// Decoded CAP/ECAP field snapshot (`intel_encoding::decode_caps`).
    pub caps: VtdCaps,
    /// ECAP.ECS — extended-context indicator, recorded only: scalable
    /// mode stays deferred per P25-R2 (SMTS lands in `caps.scalable`).
    pub ecs: bool,
    /// Context-entry AW chosen by `select_aw` — recorded for the 25.4
    /// context-model and 25.5 invalidation call sites to adopt.
    pub aw: u8,
}

impl VtdUnitCaps {
    /// Byte offset of FRCD record `index` from the unit MMIO base —
    /// capability-derived (CAP.FRO*16 + index*16), never the legacy
    /// hardcoded 0x40 which collides with FEADDR. `None` when `index`
    /// is outside the probed record count (CAP.NFR).
    pub const fn frcd_offset(&self, index: u16) -> Option<u64> {
        if index < self.caps.fault_regs {
            Some(self.caps.frcd_offset + index as u64 * 16)
        } else {
            None
        }
    }

    /// True when `did` is encodable in this unit's ND-derived domain-id
    /// width — the bound P25-R4 domain-scoped invalidation respects.
    pub const fn did_supported(&self, did: u16) -> bool {
        did as u32 <= self.caps.did_max
    }
}

/// Spec-named guest-address width for a context-entry AW value —
/// {30, 39, 48, 57, 64} bits. (intel_encoding::agaw_width answers
/// indexable-coverage bits, 30+9*aw = 66 at aw=4; the AW↔MGAW legality
/// check needs the named width.)
pub const fn agaw_guest_width(aw: u8) -> u8 {
    if aw >= MAX_AW {
        64
    } else {
        30 + 9 * aw
    }
}

/// Byte length of the MMIO window a unit with this CAP/ECAP pair
/// requires (R0.7 25.13c / F-9): `max(CAP.FRO*16 + NFR*16,
/// ECAP.IRO*16 + 16)` — the base page plus the two capability-located
/// blocks that can sit past page 0 (the NFR-record FRCD window, and the
/// IVA+IOTLB register pair at IRO*16). `VtdRegs::map` must cover at
/// least this many bytes; FRO/IRO are 10-bit fields, so the result is
/// bounded by ~0x5000 (5 pages). QEMU's unit (FRO=0x22 → FRCD at 0x220,
/// IRO=0xf → IVA at 0xf0) fits inside page 0 — the single-page mapping
/// was never wrong on the emulation rig; conforming hardware may place
/// either block up to offset 0x3ff0.
pub const fn register_block_len(cap: u64, ecap: u64) -> u64 {
    let frcd_end =
        intel_encoding::cap_frcd_offset(cap) + (intel_encoding::cap_nfr(cap) as u64) * 16;
    let iotlb_end = intel_encoding::ecap_iva_reg_offset(ecap) + 16;
    if frcd_end > iotlb_end {
        frcd_end
    } else {
        iotlb_end
    }
}

/// AW-selection policy: the narrowest adjusted guest-address width that
/// is both advertised in SAGAW and within the unit's reported MGAW.
/// `None` when SAGAW names no width MGAW can carry — such a unit cannot
/// translate and callers must treat it as unprogrammable (fail closed).
pub const fn select_aw(caps: &VtdCaps) -> Option<u8> {
    let mut aw = 0u8;
    while aw <= MAX_AW {
        if caps.sagaw & (1 << aw) != 0 && agaw_guest_width(aw) <= caps.mgaw {
            return Some(aw);
        }
        aw += 1;
    }
    None
}

/// Probe policy over a CAP/ECAP register pair: decode the snapshot and
/// select the context-entry AW. `None` when no legal AGAW exists.
pub const fn probe(cap: u64, ecap: u64) -> Option<VtdUnitCaps> {
    let mut caps = intel_encoding::decode_caps(cap, ecap);
    // P27 (27.7, REV-25 F-16): the context-entry DID field is 16 bits —
    // a CAP.ND=7 unit reports an 18-bit domain-id width, which nothing
    // the CE can express. `did_max` already clamps at 0xffff (25.13a);
    // clamp the recorded width to the same bound so the unit's caps
    // never describe a domain-id range the hardware cannot carry.
    if caps.did_width > 16 {
        caps.did_width = 16;
    }
    let aw = match select_aw(&caps) {
        Some(aw) => aw,
        None => return None,
    };
    Some(VtdUnitCaps {
        cap,
        ecap,
        caps,
        ecs: intel_encoding::ecap_ecs(ecap),
        aw,
    })
}
