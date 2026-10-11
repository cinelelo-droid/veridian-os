//! Pure Intel VT-d (DMAR) table/register encoders — bit-exact, no MMIO, no unsafe.
//!
//! These encode exactly what the QEMU 10.x `intel-iommu` model consumes and
//! what the VT-d spec (§9) defines: legacy *and* scalable-mode root/context
//! entries, second-level page-table entries (SLPT), the register-interface
//! invalidation commands (CCMD + IOTLB/IVA, P25-R4), interrupt-remapping table
//! entries (IRTE, for step 25.8), the FRCD fault-record format (for 25.9), and
//! CAP/ECAP capability field extraction (for 25.3 unit binding).
//!
//! Scalable-mode structures are encoded for completeness — the format must be
//! expressible — but scalable mode stays deferred per P25-R2; nothing here
//! selects a runtime mode. QI (queued-invalidation) descriptor encoders
//! (§6.5.2) are included — once a unit's QI interface is armed the
//! register-based invalidation interface is non-functional, so all
//! invalidation traffic routes through the ring (26.10a).
//!
//! No `unsafe`, no MMIO access: this module describes formats; the MMIO layer
//! (`intel_vtd.rs`) adopts these encoders from step 25.3 onward.
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// MMIO register offsets (DMAR register map; QEMU `intel_iommu_internal.h`).
// FRCD and IOTLB/IVA block offsets are *capability-derived* — see `cap_fro` /
// `ecap_iro` below — not fixed constants.
// ---------------------------------------------------------------------------

pub const VT_D_VER_REG: u64 = 0x00;
pub const VT_D_CAP_REG: u64 = 0x08;
pub const VT_D_ECAP_REG: u64 = 0x10;
pub const VT_D_GCMD_REG: u64 = 0x18;
pub const VT_D_GSTS_REG: u64 = 0x1c;
pub const VT_D_RTADDR_REG: u64 = 0x20;
pub const VT_D_CCMD_REG: u64 = 0x28;
pub const VT_D_FSTS_REG: u64 = 0x34;
pub const VT_D_FECTL_REG: u64 = 0x38;
pub const VT_D_FEDATA_REG: u64 = 0x3c;
pub const VT_D_FEADDR_REG: u64 = 0x40;
pub const VT_D_FEUADDR_REG: u64 = 0x44;
pub const VT_D_AFLOG_REG: u64 = 0x58;
pub const VT_D_PMEN_REG: u64 = 0x64;
pub const VT_D_IQH_REG: u64 = 0x80;
pub const VT_D_IQT_REG: u64 = 0x88;
pub const VT_D_IQA_REG: u64 = 0x90;
pub const VT_D_ICS_REG: u64 = 0x9c;
pub const VT_D_IECTL_REG: u64 = 0xa0;
pub const VT_D_IEDATA_REG: u64 = 0xa4;
pub const VT_D_IEADDR_REG: u64 = 0xa8;
pub const VT_D_IEUADDR_REG: u64 = 0xac;
pub const VT_D_IRTA_REG: u64 = 0xb8;
pub const VT_D_PQH_REG: u64 = 0xc0;
pub const VT_D_PQT_REG: u64 = 0xc8;
pub const VT_D_PQA_REG: u64 = 0xd0;
pub const VT_D_PRS_REG: u64 = 0xdc;
pub const VT_D_PECTL_REG: u64 = 0xe0;
pub const VT_D_MTRRCAP_REG: u64 = 0x100;
pub const VT_D_MTRRDEF_REG: u64 = 0x108;

// ---------------------------------------------------------------------------
// GCMD / GSTS — global command / status bit pairs (u32).
// ---------------------------------------------------------------------------

pub const GCMD_CFI: u32 = 1 << 23; // compatibility-format interrupt format
pub const GCMD_SIRTP: u32 = 1 << 24; // set IR table pointer
pub const GCMD_IRE: u32 = 1 << 25; // interrupt-remapping enable
pub const GCMD_QIE: u32 = 1 << 26; // queued-invalidation enable
pub const GCMD_WBF: u32 = 1 << 27; // write-buffer flush
pub const GCMD_EAFL: u32 = 1 << 28; // enable advanced fault logging
pub const GCMD_SFL: u32 = 1 << 29; // set fault-log pointer
pub const GCMD_SRTP: u32 = 1 << 30; // set root table pointer
pub const GCMD_TE: u32 = 1 << 31; // translation enable

pub const GSTS_CFIS: u32 = 1 << 23;
pub const GSTS_IRTPS: u32 = 1 << 24;
pub const GSTS_IRES: u32 = 1 << 25;
pub const GSTS_QIES: u32 = 1 << 26;
pub const GSTS_WBFS: u32 = 1 << 27;
pub const GSTS_AFLS: u32 = 1 << 28;
pub const GSTS_FLS: u32 = 1 << 29;
pub const GSTS_RTPS: u32 = 1 << 30;
pub const GSTS_TES: u32 = 1 << 31;

/// GCMD preserve mask for the spec's serialized update recipe
/// (§10.4.4): `GCMD = (GSTS & GCMD_PRESERVE_MASK) | new_bits`. Keeps
/// the enable bits GSTS mirrors back (TE, EAFL, QIE, IRE, CFI, plus
/// the reserved low field) and drops the one-shot command bits
/// (SRTP, SFL, WBF, SIRTP) that complete-and-clear in hardware.
pub const GCMD_PRESERVE_MASK: u32 = 0x96FF_FFFF;

/// Compose a GCMD write: the latched enable bits observed in `gsts`
/// carried forward, OR'd with the new command/request bits. GCMD is a
/// desired-state register — an enable bit absent from a write is a
/// request to disable that feature, so every write must carry forward
/// the latched state it does not intend to change.
pub const fn gcmd_write(gsts: u32, new_bits: u32) -> u32 {
    (gsts & GCMD_PRESERVE_MASK) | new_bits
}

// ---------------------------------------------------------------------------
// RTADDR (0x20) — root-table pointer + translation-table mode.
// ---------------------------------------------------------------------------

/// Scalable Mode Translation (spec RTM/TTS): set to make the root table use
/// the scalable (256-entry-per-bus, 32-byte context) shape. Deferred per P25-R2.
pub const RTADDR_SMT: u64 = 1 << 10;
/// Address field is bits [63:12] (4 KiB-aligned table).
pub const RTADDR_ADDR_MASK: u64 = !0xFFF;

/// RTADDR value for a 4 KiB-aligned root table; `scalable` sets SMT.
pub const fn encode_rtaddr(root_table: u64, scalable: bool) -> u64 {
    let v = root_table & RTADDR_ADDR_MASK;
    if scalable { v | RTADDR_SMT } else { v }
}

// ---------------------------------------------------------------------------
// CAP (0x08) field extraction — per-unit capability probing (DQ-25-9, 25.3).
// ---------------------------------------------------------------------------

/// ND [2:0]: number-of-domain-ids selector. Domain-id width = 4 + 2*ND.
pub const fn cap_nd(cap: u64) -> u8 {
    (cap & 0x7) as u8
}

/// Domain-id width in bits (4 + 2*ND; 16 when ND=6, as QEMU reports).
pub const fn cap_did_width(cap: u64) -> u8 {
    4 + 2 * cap_nd(cap)
}

/// Maximum encodable domain id for this unit. DID fields are 16 bits
/// in every consumer (context entry, CCMD, IOTLB), so the bound caps
/// at 0xFFFF even for a pathological ND=7 (reserved) decode.
pub const fn cap_did_max(cap: u64) -> u32 {
    let max = (1u32 << cap_did_width(cap) as u32) - 1;
    if max > 0xffff {
        0xffff
    } else {
        max
    }
}

pub const fn cap_afl(cap: u64) -> bool {
    cap & (1 << 3) != 0
}

/// RWBF: required write-buffer flush before registers update.
pub const fn cap_rwbf(cap: u64) -> bool {
    cap & (1 << 4) != 0
}

pub const fn cap_plmr(cap: u64) -> bool {
    cap & (1 << 5) != 0
}

pub const fn cap_phmr(cap: u64) -> bool {
    cap & (1 << 6) != 0
}

/// CM: caching mode — present + selective invalidations are insufficient;
/// all context entries must be invalidated on unmap when set.
pub const fn cap_cm(cap: u64) -> bool {
    cap & (1 << 7) != 0
}

/// SAGAW [12:8]: supported adjusted guest address widths, one bit per level —
/// bit 0 = 30-bit/2-level, 1 = 39/3, 2 = 48/4, 3 = 57/5, 4 = 64/6.
pub const fn cap_sagaw(cap: u64) -> u8 {
    ((cap >> 8) & 0x1f) as u8
}

/// True if the unit supports context-entry AW value `aw` (level = aw + 2).
pub const fn cap_sagaw_supports(cap: u64, aw: u8) -> bool {
    cap_sagaw(cap) & (1 << aw) != 0
}

/// MGAW [21:16]: max guest address width, encoded as (width - 1).
pub const fn cap_mgaw(cap: u64) -> u8 {
    (((cap >> 16) & 0x3f) + 1) as u8
}

/// ZLR: zero-length reads on write-only pages.
pub const fn cap_zlr(cap: u64) -> bool {
    cap & (1 << 22) != 0
}

pub const fn cap_isoch(cap: u64) -> bool {
    cap & (1 << 23) != 0
}

/// FRO [33:24]: fault-recording-register block offset = field * 16 bytes.
pub const fn cap_fro(cap: u64) -> u16 {
    ((cap >> 24) & 0x3ff) as u16
}

/// Byte offset of the first FRCD register from the unit's MMIO base.
pub const fn cap_frcd_offset(cap: u64) -> u64 {
    cap_fro(cap) as u64 * 16
}

/// Byte offset of FRCD register `index` (0..NFR) — record `n` at base + n*16.
pub const fn frcd_reg_offset(cap: u64, index: u16) -> u64 {
    cap_frcd_offset(cap) + index as u64 * 16
}

/// SPS [37:34]: super-page support — which large-page sizes are available.
pub const fn cap_sps(cap: u64) -> u8 {
    ((cap >> 34) & 0xf) as u8
}

/// PSI: page-selective IOTLB invalidation supported (P25-R4 basis).
pub const fn cap_psi(cap: u64) -> bool {
    cap & (1 << 39) != 0
}

/// NFR [47:40]: number of fault-recording registers, encoded count-1.
/// F-IOMMU-1-6 (audit-iommu-1): widened to u16 — the NFR=0xFF encoding
/// means 256 registers and a u8 cast wrapped it to 0 (the `as u8`
/// silently truncated the +1).
pub const fn cap_nfr(cap: u64) -> u16 {
    (((cap >> 40) & 0xff) + 1) as u16
}

/// MAMV [53:48]: max address-mask value for IVA.AM.
pub const fn cap_mamv(cap: u64) -> u8 {
    ((cap >> 48) & 0x3f) as u8
}

/// DWD: writes must be drained on invalidation (IOTLB.DW honored).
pub const fn cap_dwd(cap: u64) -> bool {
    cap & (1 << 54) != 0
}

/// DRD: reads must be drained on invalidation (IOTLB.DR honored).
pub const fn cap_drd(cap: u64) -> bool {
    cap & (1 << 55) != 0
}

/// FL1GP: first-level 1 GiB page support (first-stage; deferred with scalable).
pub const fn cap_fl1gp(cap: u64) -> bool {
    cap & (1 << 56) != 0
}

/// PI: posted-interrupts support.
pub const fn cap_pi(cap: u64) -> bool {
    cap & (1 << 59) != 0
}

/// FS1GP/FL5LP: first-level 5-level paging support.
pub const fn cap_fl5lp(cap: u64) -> bool {
    cap & (1 << 60) != 0
}

/// ECMDS: extended-command register present.
pub const fn cap_ecmds(cap: u64) -> bool {
    cap & (1 << 61) != 0
}

/// ESIRTPS: enhanced set-IR-table-pointer support.
pub const fn cap_esirtps(cap: u64) -> bool {
    cap & (1 << 62) != 0
}

/// ESRTPS: enhanced set-root-table-pointer support.
pub const fn cap_esrtps(cap: u64) -> bool {
    cap & (1 << 63) != 0
}

// ---------------------------------------------------------------------------
// ECAP (0x10) field extraction.
// ---------------------------------------------------------------------------

/// C: page-walk coherency — when set, walk memory reads are coherent.
pub const fn ecap_coherent(ecap: u64) -> bool {
    ecap & 1 != 0
}

/// QI: queued-invalidation interface supported.
pub const fn ecap_qi(ecap: u64) -> bool {
    ecap & (1 << 1) != 0
}

/// DT: device-TLB (ATS) support.
pub const fn ecap_dt(ecap: u64) -> bool {
    ecap & (1 << 2) != 0
}

/// IR: interrupt remapping supported (needed for step 25.8).
pub const fn ecap_ir(ecap: u64) -> bool {
    ecap & (1 << 3) != 0
}

/// EIM: extended interrupt mode (x2APIC dest_id) supported.
pub const fn ecap_eim(ecap: u64) -> bool {
    ecap & (1 << 4) != 0
}

/// PT: pass-through translation type available.
pub const fn ecap_pt(ecap: u64) -> bool {
    ecap & (1 << 6) != 0
}

/// SC: snoop control on second-level entries.
pub const fn ecap_sc(ecap: u64) -> bool {
    ecap & (1 << 7) != 0
}

/// IRO [17:8]: IOTLB register-block offset = field * 16 bytes.
pub const fn ecap_iro(ecap: u64) -> u16 {
    ((ecap >> 8) & 0x3ff) as u16
}

/// Byte offset of the IVA register (IOTLB block + 0).
pub const fn ecap_iva_reg_offset(ecap: u64) -> u64 {
    ecap_iro(ecap) as u64 * 16
}

/// Byte offset of the IOTLB invalidate register (IOTLB block + 8).
pub const fn ecap_iotlb_reg_offset(ecap: u64) -> u64 {
    ecap_iro(ecap) as u64 * 16 + 8
}

/// MHMV [23:20]: max handle-mask value for IEC invalidations.
pub const fn ecap_mhmv(ecap: u64) -> u8 {
    ((ecap >> 20) & 0xf) as u8
}

/// ECS: legacy name — extended-context (scalable) support indicator.
/// Prefer `ecap_smts` for the authoritative scalable-mode probe.
pub const fn ecap_ecs(ecap: u64) -> bool {
    ecap & (1 << 24) != 0
}

/// MTS: MTRR support.
pub const fn ecap_mts(ecap: u64) -> bool {
    ecap & (1 << 25) != 0
}

/// NEST: nested translation support.
pub const fn ecap_nest(ecap: u64) -> bool {
    ecap & (1 << 26) != 0
}

/// DIS: deferred-invalidate support.
pub const fn ecap_dis(ecap: u64) -> bool {
    ecap & (1 << 27) != 0
}

/// PRS: page-request support.
pub const fn ecap_prs(ecap: u64) -> bool {
    ecap & (1 << 29) != 0
}

/// ERS: execute-request support.
pub const fn ecap_ers(ecap: u64) -> bool {
    ecap & (1 << 30) != 0
}

/// SRS: supervisor-request support.
pub const fn ecap_srs(ecap: u64) -> bool {
    ecap & (1 << 31) != 0
}

/// NWFS: no-write-flag support.
pub const fn ecap_nwfs(ecap: u64) -> bool {
    ecap & (1 << 33) != 0
}

/// EAFS: extended-accessed-flag support.
pub const fn ecap_eafs(ecap: u64) -> bool {
    ecap & (1 << 34) != 0
}

/// PSS [38:35]: PASID-size field — max PASID width = PSS + 1.
pub const fn ecap_pss(ecap: u64) -> u8 {
    ((ecap >> 35) & 0x1f) as u8
}

/// PASID: process-address-space-id support.
pub const fn ecap_pasid(ecap: u64) -> bool {
    ecap & (1 << 40) != 0
}

/// DIT: device-TLB invalidate throttle.
pub const fn ecap_dit(ecap: u64) -> bool {
    ecap & (1 << 41) != 0
}

/// PDS: PASID-directory-size narrowing support.
pub const fn ecap_pds(ecap: u64) -> bool {
    ecap & (1 << 42) != 0
}

/// SMTS: scalable-mode translation support — the authoritative scalable
/// probe (deferred per P25-R2; required before RTADDR.SMT may be set).
pub const fn ecap_smts(ecap: u64) -> bool {
    ecap & (1 << 43) != 0
}

/// SSTS/SLTS: second-stage translation support under scalable mode.
pub const fn ecap_ssts(ecap: u64) -> bool {
    ecap & (1 << 46) != 0
}

/// FSTS/FLTS: first-stage translation support under scalable mode.
pub const fn ecap_fsts(ecap: u64) -> bool {
    ecap & (1 << 47) != 0
}

/// SMPWC: scalable-mode page-walk coherency.
pub const fn ecap_smpwc(ecap: u64) -> bool {
    ecap & (1 << 48) != 0
}

// ---------------------------------------------------------------------------
// Per-unit capability snapshot (DQ-25-9: cache decoded caps at bind time so
// invalidation paths don't re-extract on every flush).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtdCaps {
    /// Domain-id width in bits (4 + 2*CAP.ND).
    pub did_width: u8,
    /// Largest encodable domain id.
    pub did_max: u32,
    /// SAGAW field (5 bits, one per supported AGAW level).
    pub sagaw: u8,
    /// Maximum guest address width in bits.
    pub mgaw: u8,
    /// Page-selective IOTLB invalidation supported.
    pub psi: bool,
    /// Number of FRCD fault-recording registers (NFR + 1 decoded).
    /// F-IOMMU-1-6 (audit-iommu-1): u16 — the 0xFF encoding is 256
    /// registers, outside a u8's range.
    pub fault_regs: u16,
    /// Byte offset of FRCD0 from the unit MMIO base (CAP.FRO * 16).
    pub frcd_offset: u64,
    /// Byte offset of the IVA register (ECAP.IRO * 16).
    pub iva_offset: u64,
    /// Byte offset of the IOTLB invalidate register (iva_offset + 8).
    pub iotlb_offset: u64,
    /// Interrupt remapping supported (ECAP.IR).
    pub interrupt_remap: bool,
    /// Extended interrupt mode / x2APIC dest_id (ECAP.EIM).
    pub eim: bool,
    /// Scalable-mode translation supported (ECAP.SMTS; deferred per P25-R2).
    pub scalable: bool,
    /// Pass-through translation type available (ECAP.PT).
    pub passthrough: bool,
    /// Caching mode: context invalidations are not precisely scoped (CAP.CM).
    pub caching_mode: bool,
    /// IOTLB drain-read / drain-write requirements (CAP.DRD/DWD).
    pub drain_read: bool,
    pub drain_write: bool,
}

/// Decode a (CAP, ECAP) register pair into the per-unit capability snapshot.
pub const fn decode_caps(cap: u64, ecap: u64) -> VtdCaps {
    VtdCaps {
        did_width: cap_did_width(cap),
        did_max: cap_did_max(cap),
        sagaw: cap_sagaw(cap),
        mgaw: cap_mgaw(cap),
        psi: cap_psi(cap),
        fault_regs: cap_nfr(cap),
        frcd_offset: cap_frcd_offset(cap),
        iva_offset: ecap_iva_reg_offset(ecap),
        iotlb_offset: ecap_iotlb_reg_offset(ecap),
        interrupt_remap: ecap_ir(ecap),
        eim: ecap_eim(ecap),
        scalable: ecap_smts(ecap),
        passthrough: ecap_pt(ecap),
        caching_mode: cap_cm(cap),
        drain_read: cap_drd(cap),
        drain_write: cap_dwd(cap),
    }
}

// ---------------------------------------------------------------------------
// Requester source-id (BDF) and table indexing.
// ---------------------------------------------------------------------------

/// PCI source-id for a requester: bus[15:8] | dev[7:3] | fn[2:0].
pub const fn vtd_source_id(bus: u8, dev: u8, func: u8) -> u16 {
    ((bus as u16) << 8) | (((dev as u16) & 0x1f) << 3) | ((func as u16) & 0x7)
}

/// 256 root entries per root table, 16 bytes each (one 4 KiB page).
pub const VTD_ROOT_ENTRIES: usize = 256;
pub const VTD_ROOT_ENTRY_SIZE: usize = 16;
/// Byte offset of the root entry for `bus` (legacy *and* scalable — the
/// scalable root entry reuses the same 16-byte slot, split LP/UP).
pub const fn root_entry_offset(bus: u8) -> usize {
    bus as usize * VTD_ROOT_ENTRY_SIZE
}

/// 256 context entries per bus's context table (legacy 16 B each → 4 KiB;
/// scalable 32 B each → 8 KiB table).
pub const VTD_CONTEXT_ENTRIES: usize = 256;
pub const VTD_CONTEXT_ENTRY_SIZE: usize = 16;
pub const VTD_SM_CONTEXT_ENTRY_SIZE: usize = 32;
/// Byte offset of the legacy context entry for devfn (dev[4:0], fn[2:0]).
pub const fn context_entry_offset(dev: u8, func: u8) -> usize {
    (((dev as usize) & 0x1f) << 3 | ((func as usize) & 0x7)) * VTD_CONTEXT_ENTRY_SIZE
}
/// Byte offset of the scalable-mode context entry (32-byte slots).
pub const fn sm_context_entry_offset(dev: u8, func: u8) -> usize {
    (((dev as usize) & 0x1f) << 3 | ((func as usize) & 0x7)) * VTD_SM_CONTEXT_ENTRY_SIZE
}

// ---------------------------------------------------------------------------
// Root-table entries (§9.1 legacy, §9.2 scalable) — 128-bit, [lo, hi].
// ---------------------------------------------------------------------------

/// Present bit (lo bit 0 in legacy; bit 0 of each qword in scalable).
pub const VTD_ROOT_P: u64 = 1;
/// Context-table pointer field: bits [63:12] of each qword.
pub const VTD_ROOT_CTP_MASK: u64 = !0xFFF;

/// Legacy root entry: lo = CTP | P, hi = 0 (upper qword is reserved).
pub const fn encode_root_entry(context_table: u64) -> [u64; 2] {
    [(context_table & VTD_ROOT_CTP_MASK) | VTD_ROOT_P, 0]
}

/// Scalable-mode root entry: lo covers devfn 0–127 (LP | lower CTP), hi
/// covers devfn 128–255 (UP | upper CTP). `None` → that half is not present.
/// Format only — scalable mode stays deferred per P25-R2.
pub const fn encode_scalable_root_entry(lower: Option<u64>, upper: Option<u64>) -> [u64; 2] {
    let lo = match lower {
        Some(p) => (p & VTD_ROOT_CTP_MASK) | VTD_ROOT_P,
        None => 0,
    };
    let hi = match upper {
        Some(p) => (p & VTD_ROOT_CTP_MASK) | VTD_ROOT_P,
        None => 0,
    };
    [lo, hi]
}

pub const fn root_entry_present(lo: u64) -> bool {
    lo & VTD_ROOT_P != 0
}

pub const fn root_entry_ctp(lo: u64) -> u64 {
    lo & VTD_ROOT_CTP_MASK
}

// ---------------------------------------------------------------------------
// Context entries (§9.3 legacy 128-bit, §9.4 scalable 256-bit).
// ---------------------------------------------------------------------------

/// Legacy context entry, lo qword.
pub const VTD_CE_P: u64 = 1 << 0;
/// FPD: fault-processing disable for DMA translation faults.
pub const VTD_CE_FPD: u64 = 1 << 1;
/// T (translation type) field mask, bits [3:2].
pub const VTD_CE_TT_MASK: u64 = 3 << 2;
/// TT=0: untranslated requests use the second-level page table (SLPTPTR).
pub const VTD_CE_TT_MULTI_LEVEL: u64 = 0 << 2;
/// TT=1: requests-with-PASID use the second-level table (device-TLB path).
pub const VTD_CE_TT_DEV_IOTLB: u64 = 1 << 2;
/// TT=2: pass-through — requests are not translated.
pub const VTD_CE_TT_PASS_THROUGH: u64 = 2 << 2;
/// SLPTPTR: second-level page-table pointer, bits [63:12].
pub const VTD_CE_SSPTPTR_MASK: u64 = !0xFFF;
/// AVAIL field, hi bits [6:3] (software-owned).
pub const VTD_CE_AVAIL_MASK: u64 = 0xf << 3;
/// AW (adjusted guest address width), hi bits [2:0].
pub const VTD_CE_AW_MASK: u64 = 7;
/// DID, hi bits [23:8].
pub const VTD_CE_DID_SHIFT: u32 = 8;

/// AW encodings: aw → guest-address width 30 + 9*aw; level = aw + 2.
pub const VTD_AW_30BIT: u8 = 0;
pub const VTD_AW_39BIT: u8 = 1;
pub const VTD_AW_48BIT: u8 = 2;
pub const VTD_AW_57BIT: u8 = 3;
pub const VTD_AW_64BIT: u8 = 4;

/// Guest address width in bits for a context-entry AW value.
pub const fn agaw_width(aw: u8) -> u8 {
    30 + aw * 9
}

/// SLPT level count for a context-entry AW value.
pub const fn aw_to_level(aw: u8) -> u8 {
    aw + 2
}

/// AW value for an SLPT level count (2..=6). Saturates below 2.
pub const fn level_to_aw(level: u8) -> u8 {
    level.saturating_sub(2)
}

/// Legacy context entry, standard form: TT=MULTI_LEVEL, faults enabled.
/// `[slpt_root | P, (did << 8) | aw]` — matches the qemu-validated shape
/// `intel_vtd.rs` writes today (`ce_low = slpt | 1`, `ce_high = did<<8 | 2`).
pub const fn encode_context_entry(slpt_root: u64, domain_id: u16, aw: u8) -> [u64; 2] {
    [
        (slpt_root & VTD_CE_SSPTPTR_MASK) | VTD_CE_P,
        ((domain_id as u64) << VTD_CE_DID_SHIFT) | ((aw as u64) & VTD_CE_AW_MASK),
    ]
}

/// Legacy context entry, full form: `tt` is a `VTD_CE_TT_*` value.
pub const fn encode_context_entry_full(
    slpt_root: u64,
    domain_id: u16,
    aw: u8,
    fault_processing_disable: bool,
    tt: u64,
) -> [u64; 2] {
    let mut lo = (slpt_root & VTD_CE_SSPTPTR_MASK) | VTD_CE_P | (tt & VTD_CE_TT_MASK);
    if fault_processing_disable {
        lo |= VTD_CE_FPD;
    }
    [
        lo,
        ((domain_id as u64) << VTD_CE_DID_SHIFT) | ((aw as u64) & VTD_CE_AW_MASK),
    ]
}

pub const fn context_entry_did(hi: u64) -> u16 {
    ((hi >> VTD_CE_DID_SHIFT) & 0xffff) as u16
}

pub const fn context_entry_aw(hi: u64) -> u8 {
    (hi & VTD_CE_AW_MASK) as u8
}

pub const fn context_entry_slptptr(lo: u64) -> u64 {
    lo & VTD_CE_SSPTPTR_MASK
}

/// Scalable-mode context entry, val[0] fields.
pub const VTD_SMCE_P: u64 = 1 << 0;
pub const VTD_SMCE_FPD: u64 = 1 << 1;
/// DTE: device-TLB enable.
pub const VTD_SMCE_DTE: u64 = 1 << 2;
/// PASIDE: PASID enable.
pub const VTD_SMCE_PASIDE: u64 = 1 << 3;
/// PRE: page-request enable.
pub const VTD_SMCE_PRE: u64 = 1 << 4;
/// PDTS [11:9]: PASID-directory size — directory has 2^(PDTS+7) entries.
pub const VTD_SMCE_PDTS_SHIFT: u32 = 9;
pub const VTD_SMCE_PDTS_MASK: u64 = 7 << VTD_SMCE_PDTS_SHIFT;
/// PASIDDIRPTR: PASID-directory pointer, val[0] bits [63:12].
pub const VTD_SMCE_PASIDDIRPTR_MASK: u64 = !0xFFF;
/// RID_PASID: val[1] bits [19:0] — PASID used for requests-without-PASID.
/// In scalable mode the domain id lives in the PASID entry, not the CE.
pub const VTD_SMCE_RID_PASID_MASK: u64 = 0xF_FFFF;

/// Scalable-mode (256-bit) context entry: `[dir|P|flags|PDTS, rid_pasid, 0, 0]`.
/// val[2]/val[3] must be zero (reserved). Format only — deferred per P25-R2.
pub const fn encode_scalable_context_entry(
    pasid_dir: u64,
    pdts: u8,
    rid_pasid: u32,
    flags: u64,
) -> [u64; 4] {
    [
        (pasid_dir & VTD_SMCE_PASIDDIRPTR_MASK)
            | (((pdts as u64) << VTD_SMCE_PDTS_SHIFT) & VTD_SMCE_PDTS_MASK)
            | (flags & (VTD_SMCE_FPD | VTD_SMCE_DTE | VTD_SMCE_PASIDE | VTD_SMCE_PRE))
            | VTD_SMCE_P,
        (rid_pasid as u64) & VTD_SMCE_RID_PASID_MASK,
        0,
        0,
    ]
}

// ---------------------------------------------------------------------------
// Second-level page-table entries (SLPT, §9.8) — 64-bit.
// R(bit0)/W(bit1)/X(bit2); an entry is "present" when the perm mask
// R|W is nonzero — a write-only leaf (W alone) translates (F-IOM2-2).
// ---------------------------------------------------------------------------

/// Read permission — an entry with R=0,W=0,X=0 is invalid regardless
/// of other bits.
pub const SLPT_PRESENT: u64 = 1 << 0;
/// Write permission.
pub const SLPT_RW: u64 = 1 << 1;
/// Execute permission (requires ECAP.ERS to be honored by hardware).
pub const SLPT_EXECUTE: u64 = 1 << 2;
/// PS: page size — leaf is a large page at this level (1 GiB at PDPT, 2 MiB at PD).
pub const SLPT_PS: u64 = 1 << 7;
/// Address field, bits [51:12].
pub const SLPT_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
/// Largest IOVA a 4-level (48-bit) walk can translate.
pub const SLPT_48BIT_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

/// Index of `iova` at SLPT `level` (3 = PML4, 2 = PDPT, 1 = PD, 0 = PT):
/// `(iova >> (12 + 9*level)) & 0x1FF`. A-IOMMU-1-4: the shift amount is
/// bounded before the shift — an out-of-range `level` (≥6 shifts past
/// u64) yields index 0 instead of a `const`-evaluable panic/UB shift.
pub const fn slpt_index(iova: u64, level: u8) -> usize {
    let shift = 12 + 9 * level as u32;
    if shift >= 64 {
        0
    } else {
        ((iova >> shift) & 0x1FF) as usize
    }
}

/// A directory (non-leaf) entry pointing at the next-level 4 KiB table.
/// R|W so the walk is never restricted below leaf permissions.
pub const fn encode_slpt_dir_entry(next: u64) -> u64 {
    (next & SLPT_ADDR_MASK) | SLPT_PRESENT | SLPT_RW
}

/// A leaf PTE (4 KiB): hpa + R/W perms.
pub const fn encode_slpt_leaf_entry(hpa: u64, read: bool, write: bool) -> u64 {
    let mut entry = hpa & SLPT_ADDR_MASK;
    if read {
        entry |= SLPT_PRESENT;
    }
    if write {
        entry |= SLPT_RW;
    }
    entry
}

/// A large-page leaf: hpa + PS + perms. `hpa` must be aligned to the large
/// page size (1 GiB at PDPT level / 2 MiB at PD level).
pub const fn encode_slpt_large_leaf_entry(hpa: u64, read: bool, write: bool) -> u64 {
    encode_slpt_leaf_entry(hpa, read, write) | SLPT_PS
}

/// Next-level table / mapped HPA field of an SLPT entry.
pub const fn slpt_addr(entry: u64) -> u64 {
    entry & SLPT_ADDR_MASK
}

// ---------------------------------------------------------------------------
// Context-cache invalidation — CCMD register (0x28), register interface.
// ---------------------------------------------------------------------------

/// ICC: invalidate context cache — write 1 to trigger, polls to 0 on done.
pub const CCMD_ICC: u64 = 1 << 63;
/// CIRG [62:61]: requested granularity.
pub const CCMD_CIRG_MASK: u64 = 3 << 61;
pub const CCMD_GLOBAL: u64 = 1 << 61;
pub const CCMD_DOMAIN: u64 = 2 << 61;
pub const CCMD_DEVICE: u64 = 3 << 61;
/// CAIG [60:59]: read-only actual granularity applied.
pub const CCMD_CAIG_MASK: u64 = 3 << 59;
/// FM [33:32]: function mask for device-selective invalidation.
pub const CCMD_FM_SHIFT: u32 = 32;
pub const CCMD_SID_SHIFT: u32 = 16;
pub const CCMD_DID_MASK: u64 = 0xffff;

/// Global context-cache invalidation (what `intel_vtd.rs` writes today).
pub const fn encode_ccmd_global() -> u64 {
    CCMD_ICC | CCMD_GLOBAL
}

/// Domain-scoped context-cache invalidation (P25-R4 per-domain form).
pub const fn encode_ccmd_domain(did: u16) -> u64 {
    CCMD_ICC | CCMD_DOMAIN | (did as u64 & CCMD_DID_MASK)
}

/// Device-selective context-cache invalidation: SID + function mask.
/// `fm` (2 bits) selects how many low function bits of SID are masked —
/// FM=0 invalidates exactly `sid`, FM=3 sweeps all functions of the device.
pub const fn encode_ccmd_device(did: u16, sid: u16, fm: u8) -> u64 {
    CCMD_ICC
        | CCMD_DEVICE
        | (((fm as u64) & 0x3) << CCMD_FM_SHIFT)
        | ((sid as u64) << CCMD_SID_SHIFT)
        | (did as u64 & CCMD_DID_MASK)
}

/// CAIG: granularity actually applied (read CCMD after ICC clears).
pub const fn ccmd_caig(value: u64) -> u8 {
    ((value & CCMD_CAIG_MASK) >> 59) as u8
}

// ---------------------------------------------------------------------------
// IOTLB invalidation — IVA register (IOTLB block +0) and IOTLB register (+8).
// Write IVA first for page-selective, then IOTLB.IVT triggers.
// ---------------------------------------------------------------------------

/// IVT: invalidate IOTLB — write 1 to trigger, polls to 0 on done.
pub const IOTLB_IVT: u64 = 1 << 63;
/// IIRG [61:60]: requested granularity.
pub const IOTLB_IIRG_MASK: u64 = 3 << 60;
pub const IOTLB_GLOBAL: u64 = 1 << 60;
pub const IOTLB_DOMAIN: u64 = 2 << 60;
pub const IOTLB_PAGE: u64 = 3 << 60;
/// DR: drain reads (required when CAP.DRD) — IOTLB bit 49
/// (§10.4.8.1 Figure 10-50).
pub const IOTLB_DR: u64 = 1 << 49;
/// DW: drain writes (required when CAP.DWD) — IOTLB bit 48.
pub const IOTLB_DW: u64 = 1 << 48;
/// IAIG [58:57]: read-only actual granularity applied (§10.4.8.1
/// Figure 10-50; QEMU writes back the performed granularity here).
pub const IOTLB_IAIG_MASK: u64 = 3 << 57;
pub const IOTLB_DID_SHIFT: u32 = 32;
pub const IOTLB_DID_MASK: u64 = 0xffff;

/// Global IOTLB invalidation (what `intel_vtd.rs` writes today).
pub const fn encode_iotlb_global() -> u64 {
    IOTLB_IVT | IOTLB_GLOBAL
}

/// Domain-scoped IOTLB invalidation (P25-R4). Set DR/DW from the unit's
/// CAP.DRD/DWD — drains are mandatory on units that require them.
pub const fn encode_iotlb_domain(did: u16, drain_read: bool, drain_write: bool) -> u64 {
    let mut v = IOTLB_IVT | IOTLB_DOMAIN | ((did as u64 & IOTLB_DID_MASK) << IOTLB_DID_SHIFT);
    if drain_read {
        v |= IOTLB_DR;
    }
    if drain_write {
        v |= IOTLB_DW;
    }
    v
}

/// Page-selective IOTLB invalidation (P25-R4): IVA must be programmed first.
/// Only valid when CAP.PSI.
pub const fn encode_iotlb_page(did: u16, drain_read: bool, drain_write: bool) -> u64 {
    let mut v = IOTLB_IVT | IOTLB_PAGE | ((did as u64 & IOTLB_DID_MASK) << IOTLB_DID_SHIFT);
    if drain_read {
        v |= IOTLB_DR;
    }
    if drain_write {
        v |= IOTLB_DW;
    }
    v
}

/// IAIG: granularity actually applied (read IOTLB after IVT clears).
pub const fn iotlb_iaig(value: u64) -> u8 {
    ((value & IOTLB_IAIG_MASK) >> 57) as u8
}

/// IVA register fields.
pub const IVA_ADDR_MASK: u64 = !0xFFF;
/// IH: invalidation hint — when set, software asserts it has NOT
/// modified the non-leaf paging-structure entries covering ADDR/AM, so
/// hardware may preserve cached non-leaf (paging-structure-cache)
/// entries; when clear, hardware must invalidate non-leaf entries too.
pub const IVA_IH: u64 = 1 << 6;
/// AM [5:0]: address mask — flush size is 2^(AM) pages starting at ADDR.
pub const IVA_AM_MASK: u64 = 0x3f;

/// IVA value: 4 KiB-aligned `addr`, `am` pages (≤ CAP.MAMV), `ih` hint.
pub const fn encode_iva(addr: u64, am: u8, ih: bool) -> u64 {
    let mut v = (addr & IVA_ADDR_MASK) | ((am as u64) & IVA_AM_MASK);
    if ih {
        v |= IVA_IH;
    }
    v
}

// ---------------------------------------------------------------------------
// Interrupt remapping (§9.10) — needed by step 25.8.
// ---------------------------------------------------------------------------

/// IRTA register (0xB8): table address [63:12], EIME bit 11, size S [3:0].
/// S encodes table entry count as 2^(S+1) (S=10 → 2048 max).
pub const IRTA_EIME: u64 = 1 << 11;
pub const IRTA_SIZE_MASK: u64 = 0xf;
pub const IRTA_ADDR_MASK: u64 = !0xFFF;

/// IRTA value for a 4 KiB-aligned IR table with `2^(size_sel+1)` entries.
pub const fn encode_irta(table: u64, size_sel: u8, eime: bool) -> u64 {
    let mut v = (table & IRTA_ADDR_MASK) | ((size_sel as u64) & IRTA_SIZE_MASK);
    if eime {
        v |= IRTA_EIME;
    }
    v
}

/// Number of IRTE slots an IRTA size field selects.
pub const fn irta_entry_count(size_sel: u8) -> u32 {
    1u32 << ((size_sel & 0xf) + 1)
}

/// Smallest size field covering `n` entries (n ≥ 2, power of two).
pub const fn irta_size_field(n: u32) -> u8 {
    (n.trailing_zeros() as u8).saturating_sub(1)
}

/// IRTE lo qword fields.
pub const IRTE_P: u64 = 1 << 0;
pub const IRTE_FPD: u64 = 1 << 1;
/// DM: 0 = physical destination, 1 = logical.
pub const IRTE_DEST_LOGICAL: u64 = 1 << 2;
/// RH: redirection hint.
pub const IRTE_REDIR_HINT: u64 = 1 << 3;
/// TM: 0 = edge, 1 = level.
pub const IRTE_TRIGGER_LEVEL: u64 = 1 << 4;
pub const IRTE_DLM_SHIFT: u32 = 5;
pub const IRTE_DLM_MASK: u64 = 7 << 5;
/// Software-available field, bits [11:8].
pub const IRTE_AVAIL_MASK: u64 = 0xf << 8;
/// IM (IRTE mode): 0 = remappable, 1 = posted.
pub const IRTE_POSTED: u64 = 1 << 15;
pub const IRTE_VECTOR_SHIFT: u32 = 16;
pub const IRTE_VECTOR_MASK: u64 = 0xff << 16;
/// DEST_ID [63:32]: full 32-bit when EIM/x2APIC; compat mode uses [39:32].
pub const IRTE_DEST_ID_SHIFT: u32 = 32;

/// Delivery modes (APIC).
pub const IRTE_DLM_FIXED: u8 = 0;
pub const IRTE_DLM_LOWEST: u8 = 1;
pub const IRTE_DLM_SMI: u8 = 2;
pub const IRTE_DLM_NMI: u8 = 4;
pub const IRTE_DLM_INIT: u8 = 5;
pub const IRTE_DLM_EXTINT: u8 = 7;

/// IRTE hi qword fields.
pub const IRTE_SID_MASK: u64 = 0xffff;
pub const IRTE_SQ_SHIFT: u32 = 16;
/// SQ (source-id qualifier): which SID bits to ignore on validation.
pub const IRTE_SQ_FULL: u8 = 0; // verify all SID bits
pub const IRTE_SQ_IGN_3: u8 = 1; // ignore SID bit 3
pub const IRTE_SQ_IGN_2_3: u8 = 2; // ignore SID bits 3:2
pub const IRTE_SQ_IGN_1_3: u8 = 3; // ignore SID bits 3:1
pub const IRTE_SVT_SHIFT: u32 = 18;
/// SVT (source validation type).
pub const IRTE_SVT_NONE: u8 = 0;
pub const IRTE_SVT_ALL: u8 = 1; // full SID verification
pub const IRTE_SVT_BUS: u8 = 2; // bus-range validation

/// Interrupt-remapping table entry — 128-bit `[lo, hi]`.
/// `delivery_mode`/`sq`/`svt` take the `IRTE_DLM_*`/`IRTE_SQ_*`/`IRTE_SVT_*`
/// values; `posted` selects posted-interrupt format (IM).
#[allow(clippy::too_many_arguments)]
pub const fn encode_irte(
    vector: u8,
    dest_id: u32,
    delivery_mode: u8,
    trigger_level: bool,
    dest_logical: bool,
    redir_hint: bool,
    posted: bool,
    source_id: u16,
    svt: u8,
    sq: u8,
) -> [u64; 2] {
    let mut lo = IRTE_P
        | (((delivery_mode as u64) & 7) << IRTE_DLM_SHIFT)
        | ((vector as u64) << IRTE_VECTOR_SHIFT)
        | ((dest_id as u64) << IRTE_DEST_ID_SHIFT);
    if trigger_level {
        lo |= IRTE_TRIGGER_LEVEL;
    }
    if dest_logical {
        lo |= IRTE_DEST_LOGICAL;
    }
    if redir_hint {
        lo |= IRTE_REDIR_HINT;
    }
    if posted {
        lo |= IRTE_POSTED;
    }
    let hi = ((source_id as u64) & IRTE_SID_MASK)
        | (((sq as u64) & 3) << IRTE_SQ_SHIFT)
        | (((svt as u64) & 3) << IRTE_SVT_SHIFT);
    [lo, hi]
}

/// Common fixed-delivery IRTE: physical destination, edge trigger, full SID
/// verification — the shape step 25.8 needs for remappable MSI/MSI-X delivery.
pub const fn encode_irte_fixed(source_id: u16, vector: u8, dest_id: u32) -> [u64; 2] {
    encode_irte(
        vector,
        dest_id,
        IRTE_DLM_FIXED,
        false,
        false,
        false,
        false,
        source_id,
        IRTE_SVT_ALL,
        IRTE_SQ_FULL,
    )
}

/// A-36-2 (DQ-36-4(a)): the door-authored IRTE — identical delivery
/// shape to `encode_irte_fixed` (fixed mode, edge, physical dest,
/// `SVT=ALL`/`SQ=FULL` bound to the device's real source-id) but
/// written at a kernel-owned *band* index with the caller's
/// reserved-band `vector`, not at the sid-indexed parked slot.
/// Semantic alias, not a different format: keeping a named constructor
/// lets the pin suite and readers distinguish "attach park" from
/// "MSI-bind authored" at the type level.
pub const fn encode_irte_authored(source_id: u16, vector: u8, dest_id: u32) -> [u64; 2] {
    encode_irte_fixed(source_id, vector, dest_id)
}

/// Remappable MSI/MSI-X address format (spec Fig "Interrupt Address") — a
/// device programmed with this address raises an IR-indexed request.
/// `index` is the interrupt index (0..0xFFFF); `sub_valid` sets SHV.
pub const VTD_MSI_HEAD: u32 = 0xFEE << 20;
pub const fn encode_remappable_msi_address(index: u16, sub_valid: bool) -> u32 {
    let mut v = VTD_MSI_HEAD
        | ((((index >> 15) as u32) & 1) << 2)
        | (1 << 4) // interrupt-format = remappable
        | (((index as u32) & 0x7fff) << 5);
    if sub_valid {
        v |= 1 << 3;
    }
    v
}

/// When IR is enabled the MSI data field must be 0.
pub const VTD_IR_MSI_DATA: u32 = 0;

/// Decode an IRTE lo qword's present bit.
pub const fn irte_present(lo: u64) -> bool {
    lo & IRTE_P != 0
}

/// Decode an IRTE hi qword's source-id field (SID [15:0]).
pub const fn irte_source_id(hi: u64) -> u16 {
    (hi & IRTE_SID_MASK) as u16
}

/// Decode an IRTE hi qword's source-validation type (SVT [19:18]).
pub const fn irte_svt(hi: u64) -> u8 {
    ((hi >> IRTE_SVT_SHIFT) & 3) as u8
}

/// Decode an IRTE hi qword's source-id qualifier (SQ [17:16]).
pub const fn irte_sq(hi: u64) -> u8 {
    ((hi >> IRTE_SQ_SHIFT) & 3) as u8
}

// ---------------------------------------------------------------------------
// Fault recording (FRCD) + FSTS — needed by step 25.9.
// The FRCD register block is capability-located: `cap_frcd_offset(cap)`,
// NFR records of 16 bytes. (Note: the legacy `intel_vtd.rs` hardcodes
// 0x40/0x48, which collides with FEADDR/FEUADDR and disagrees with QEMU's
// advertised FRO=0x220 — adoption in 25.3 must switch to the FRO offset.)
// ---------------------------------------------------------------------------

/// FSTS (0x34) fields — sticky, write-1-to-clear.
pub const FSTS_PFO: u32 = 1 << 0; // primary fault overflow
pub const FSTS_PPF: u32 = 1 << 1; // primary pending fault
pub const FSTS_AFO: u32 = 1 << 2; // advanced fault-log overflow (advanced log unused)
pub const FSTS_APF: u32 = 1 << 3; // advanced fault-log pending
pub const FSTS_IQE: u32 = 1 << 4; // invalidation-queue error
pub const FSTS_ICE: u32 = 1 << 5; // invalidation-completion error
pub const FSTS_ITE: u32 = 1 << 6; // invalidation timeout error
pub const FSTS_FRI_MASK: u32 = 0xff << 8; // fault-record index of PPF

/// Index of the FRCD register holding the pending fault.
pub const fn fsts_fri(fsts: u32) -> u8 {
    ((fsts & FSTS_FRI_MASK) >> 8) as u8
}

/// FRCD hi-qword fields.
pub const FRCD_F: u64 = 1 << 63; // fault recorded (W1C)
pub const FRCD_T: u64 = 1 << 62; // set = read/atomic request, clear = write
pub const FRCD_AT_SHIFT: u32 = 60; // address type [61:60]
pub const FRCD_PV_SHIFT: u32 = 40; // PASID value [59:40]
pub const FRCD_FR_SHIFT: u32 = 32; // fault reason [39:32]
pub const FRCD_PP: u64 = 1 << 31; // PASID present in request
pub const FRCD_SID_MASK: u64 = 0xffff; // source-id [15:0]
/// FRCD lo: FI is bits [63:12] (page-aligned fault IOVA).
pub const FRCD_FI_MASK: u64 = !0xFFF;
/// For IR faults, lo [63:48] carries the faulting interrupt index.
pub const FRCD_IR_IDX_SHIFT: u32 = 48;

/// A decoded FRCD fault record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VtdFaultRecord {
    /// F: a fault is actually recorded (W1C the bit to release the register).
    pub present: bool,
    /// T: request was read/atomic (clear = write).
    pub read_type: bool,
    /// AT: address type of the faulting request (0 = untranslated DMA...).
    pub address_type: u8,
    /// FR: fault-reason code (`VTD_FR_*`).
    pub reason: u8,
    /// PP: the request carried a PASID.
    pub pasid_present: bool,
    /// PV: the request's PASID value.
    pub pasid: u32,
    /// SID: requester source-id (BDF).
    pub source_id: u16,
    /// FI: fault IOVA (page-aligned; spec keeps only [63:12]).
    pub fault_iova: u64,
    /// For interrupt-remapping faults: the faulting IR index (lo [63:48]).
    pub ir_index: u16,
}

/// Decode one 128-bit FRCD register (`lo`, `hi`).
pub const fn decode_frcd(lo: u64, hi: u64) -> VtdFaultRecord {
    VtdFaultRecord {
        present: hi & FRCD_F != 0,
        read_type: hi & FRCD_T != 0,
        address_type: ((hi >> FRCD_AT_SHIFT) & 3) as u8,
        reason: ((hi >> FRCD_FR_SHIFT) & 0xff) as u8,
        pasid_present: hi & FRCD_PP != 0,
        pasid: ((hi >> FRCD_PV_SHIFT) & 0xF_FFFF) as u32,
        source_id: (hi & FRCD_SID_MASK) as u16,
        fault_iova: lo & FRCD_FI_MASK,
        ir_index: (lo >> FRCD_IR_IDX_SHIFT) as u16,
    }
}

/// Hi-qword value that releases (write-1-clears) the FRCD F bit.
pub const fn encode_frcd_release() -> u64 {
    FRCD_F
}

// Fault-reason codes (QEMU VTDFaultReason / spec §7.2) — the subset the
// fault-drain path (25.9) must recognize; kept as plain constants.
pub const VTD_FR_ROOT_ENTRY_P: u8 = 1;
pub const VTD_FR_CONTEXT_ENTRY_P: u8 = 2;
pub const VTD_FR_CONTEXT_ENTRY_INV: u8 = 3;
pub const VTD_FR_ADDR_BEYOND_MGAW: u8 = 4;
pub const VTD_FR_WRITE: u8 = 5;
pub const VTD_FR_READ: u8 = 6;
pub const VTD_FR_PAGING_ENTRY_INV: u8 = 7;
pub const VTD_FR_ROOT_TABLE_INV: u8 = 8;
pub const VTD_FR_CONTEXT_TABLE_INV: u8 = 9;
pub const VTD_FR_ROOT_ENTRY_RSVD: u8 = 10;
pub const VTD_FR_CONTEXT_ENTRY_RSVD: u8 = 11;
pub const VTD_FR_PAGING_ENTRY_RSVD: u8 = 12;
pub const VTD_FR_CONTEXT_ENTRY_TT: u8 = 13;
/// Translated output address landed in the interrupt address range.
pub const VTD_FR_INTERRUPT_ADDR: u8 = 0xE;
// Interrupt-remapping faults.
pub const VTD_FR_IR_REQ_RSVD: u8 = 0x20;
pub const VTD_FR_IR_INDEX_OVER: u8 = 0x21;
pub const VTD_FR_IR_ENTRY_P: u8 = 0x22;
pub const VTD_FR_IR_ROOT_INVAL: u8 = 0x23;
pub const VTD_FR_IR_IRTE_RSVD: u8 = 0x24;
pub const VTD_FR_IR_REQ_COMPAT: u8 = 0x25;
pub const VTD_FR_IR_SID_ERR: u8 = 0x26;
/// Invalid TTM/SMT in RTADDR.
pub const VTD_FR_RTADDR_INV_TTM: u8 = 0x31;
/// Scalable-mode: PRE clear in a present context entry (SCT.8).
pub const VTD_FR_SM_PRE_ABS: u8 = 0x47;
pub const VTD_FR_PASID_DIR_ACCESS_ERR: u8 = 0x50;
pub const VTD_FR_PASID_DIR_ENTRY_P: u8 = 0x51;
pub const VTD_FR_PASID_TABLE_ACCESS_ERR: u8 = 0x58;
pub const VTD_FR_PASID_ENTRY_P: u8 = 0x59;
pub const VTD_FR_PASID_TABLE_ENTRY_INV: u8 = 0x5b;
/// Scalable-mode translated output in the interrupt address range.
pub const VTD_FR_SM_INTERRUPT_ADDR: u8 = 0x87;

// ---------------------------------------------------------------------------
// Queued-invalidation interface (§6.5.2, §10.4.7-10.4.9) — the only IEC
// invalidation path. The kernel programs a 256-entry descriptor ring
// (one 4 KiB page of 16-byte descriptors), publishes IQA, then enables
// the interface with GCMD.QIE. IQT is a byte offset into the ring
// (descriptor index << 4); hardware writes IQH as it retires entries.
// ---------------------------------------------------------------------------

/// IECTL.IM — mask the invalidation-event interrupt. Completion is read
/// off the Wait descriptor's SW status write, so the optional interrupt
/// stays masked.
pub const VTD_IECTL_IM: u32 = 1 << 31;

/// Invalidation-queue descriptor count for one 4 KiB page of 16-byte
/// descriptors (queue-size select QS = 0 encodes 256 entries, §10.4.7).
pub const QI_QUEUE_ENTRIES: usize = 256;

/// Invalidation Queue Address register (§10.4.7): bits [63:12] hold the
/// queue base (naturally 4 KiB-aligned), [2:0] the size select.
pub const fn encode_iqa(queue_base: u64, qs: u8) -> u64 {
    (queue_base & SLPT_ADDR_MASK) | ((qs as u64) & 0x7)
}

/// Interrupt Entry Cache Invalidate descriptor, type field (§6.5.2.7).
pub const QI_IEC_TYPE: u64 = 0x4;
/// IEC granularity bit: CLEAR = global IEC invalidation, SET = index-
/// selective (IIDX/IM fields apply). Linux's `qi_global_iec` likewise
/// submits a bare type word.
pub const QI_IEC_SELECTIVE: u64 = 1 << 4;
/// Invalidation Wait descriptor, type field (§6.5.2.8).
pub const QI_WAIT_TYPE: u64 = 0x5;
/// Wait-descriptor SW bit: write `status_data` to the 4-byte-aligned
/// address in qw1 on completion — the polled completion channel.
pub const QI_WAIT_SW: u64 = 1 << 5;
/// Wait-descriptor FN bit: fence — descriptors submitted after this
/// wait must not be processed until it completes.
pub const QI_WAIT_FN: u64 = 1 << 6;

/// IEC descriptor qw0 for a GLOBAL interrupt-entry-cache invalidation.
pub const fn encode_qi_iec_global() -> u64 {
    QI_IEC_TYPE
}

/// IEC descriptor qw0 for an index-selective invalidation covering
/// `2^im` IRTE slots starting at `iidx` (IIDX bits [47:32], IM bits
/// [31:27]). Single-entry invalidation is `im = 0`.
pub const fn encode_qi_iec_index(iidx: u16, im: u8) -> u64 {
    QI_IEC_TYPE
        | QI_IEC_SELECTIVE
        | (((im as u64) & 0x1f) << 27)
        | ((iidx as u64) << 32)
}

/// Wait descriptor (§6.5.2.8) for synchronous completion: qw0 carries
/// type|FN|SW and the 32-bit status data at [63:32]; qw1 is the status
/// write's physical address (must be 4-byte aligned). IF stays clear —
/// no invalidation-event interrupt is requested.
pub const fn encode_qi_wait_sw(status_phys: u64, status_data: u32) -> (u64, u64) {
    (
        QI_WAIT_TYPE | QI_WAIT_FN | QI_WAIT_SW | ((status_data as u64) << 32),
        status_phys & !0x3,
    )
}

// ---------------------------------------------------------------------------
// Context-cache + IOTLB invalidate descriptors (§6.5.2.2-3, 26.10a). Once
// GCMD.QIE is armed, the register-based interface (CCMD/IOTLB/IVA) is
// non-functional — QEMU's intel-iommu models the strict refusal and ignores
// the writes — so a QI-enabled unit must carry its context/IOTLB
// invalidations through the descriptor ring.
// ---------------------------------------------------------------------------

/// Context-cache Invalidate descriptor (cc_inv_dsc), type field.
pub const QI_CC_TYPE: u64 = 0x1;
/// cc_inv_dsc granularity [5:4]: global — DID/SID/FM ignored.
pub const QI_CC_GRAN_GLOBAL: u64 = 1 << 4;
/// cc_inv_dsc granularity [5:4]: domain-selective (DID applies).
pub const QI_CC_GRAN_DOMAIN: u64 = 2 << 4;
/// cc_inv_dsc granularity [5:4]: device-selective (DID+SID+FM apply).
pub const QI_CC_GRAN_DEVICE: u64 = 3 << 4;

/// cc_inv_dsc qw0 for a global context-cache invalidation (qw1 = 0).
pub const fn encode_qi_cc_global() -> u64 {
    QI_CC_TYPE | QI_CC_GRAN_GLOBAL
}

/// cc_inv_dsc qw0 for a domain-selective invalidation of `did` (qw1 = 0).
pub const fn encode_qi_cc_domain(did: u16) -> u64 {
    QI_CC_TYPE | QI_CC_GRAN_DOMAIN | ((did as u64) << 16)
}

/// cc_inv_dsc qw0 for a device-selective invalidation: `did` at [31:16],
/// `sid` (source-id) at [47:32], `fm` (function mask) at [49:48] — qw1 = 0.
pub const fn encode_qi_cc_device(did: u16, sid: u16, fm: u8) -> u64 {
    QI_CC_TYPE
        | QI_CC_GRAN_DEVICE
        | ((did as u64) << 16)
        | ((sid as u64) << 32)
        | (((fm as u64) & 0x3) << 48)
}

/// IOTLB Invalidate descriptor (iotlb_inv_dsc), type field.
pub const QI_IOTLB_TYPE: u64 = 0x2;
/// iotlb_inv_dsc granularity [5:4]: global — qw1 ignored.
pub const QI_IOTLB_GRAN_GLOBAL: u64 = 1 << 4;
/// iotlb_inv_dsc granularity [5:4]: domain-selective (DID applies).
pub const QI_IOTLB_GRAN_DOMAIN: u64 = 2 << 4;
/// iotlb_inv_dsc granularity [5:4]: page-selective — qw1 carries the
/// IVA-register layout (`encode_iva` output is used verbatim).
pub const QI_IOTLB_GRAN_PAGE: u64 = 3 << 4;
/// iotlb_inv_dsc qw0 bit 6: drain-write request (CAP.DWD units require it).
pub const QI_IOTLB_DW: u64 = 1 << 6;
/// iotlb_inv_dsc qw0 bit 7: drain-read request (CAP.DRD units require it).
pub const QI_IOTLB_DR: u64 = 1 << 7;

const fn qi_iotlb_qw0(gran: u64, did: u16, drain_read: bool, drain_write: bool) -> u64 {
    let mut v = QI_IOTLB_TYPE | gran | ((did as u64) << 16);
    if drain_read {
        v |= QI_IOTLB_DR;
    }
    if drain_write {
        v |= QI_IOTLB_DW;
    }
    v
}

/// iotlb_inv_dsc for a global IOTLB+context-IOTLB invalidation (qw1 = 0).
pub const fn encode_qi_iotlb_global(drain_read: bool, drain_write: bool) -> (u64, u64) {
    (qi_iotlb_qw0(QI_IOTLB_GRAN_GLOBAL, 0, drain_read, drain_write), 0)
}

/// iotlb_inv_dsc for a domain-selective IOTLB invalidation of `did` (qw1 = 0).
pub const fn encode_qi_iotlb_domain(
    did: u16,
    drain_read: bool,
    drain_write: bool,
) -> (u64, u64) {
    (qi_iotlb_qw0(QI_IOTLB_GRAN_DOMAIN, did, drain_read, drain_write), 0)
}

/// iotlb_inv_dsc for a page-selective invalidation: `iva` is the
/// `encode_iva` output — the descriptor's qw1 shares the IVA register
/// layout (AM [5:0], IH bit 6, ADDR [63:12]).
pub const fn encode_qi_iotlb_page(
    did: u16,
    drain_read: bool,
    drain_write: bool,
    iva: u64,
) -> (u64, u64) {
    (qi_iotlb_qw0(QI_IOTLB_GRAN_PAGE, did, drain_read, drain_write), iva)
}

// ---------------------------------------------------------------------------
// Ring-position helpers (§10.4.7-8). IQH/IQT are byte offsets into the
// descriptor ring — the descriptor index is the register value >> 4.
// ---------------------------------------------------------------------------

/// Descriptor index a raw IQH register read names (byte offset >> 4),
/// wrapped into the 256-entry ring.
pub const fn qi_iqh_index(iqh: u32) -> usize {
    ((iqh >> 4) as usize) & (QI_QUEUE_ENTRIES - 1)
}

/// IQT register value announcing descriptor index `tail` as the new tail
/// (byte offset = index << 4, wrapped into the ring).
pub const fn qi_iqt_tail(tail: usize) -> u32 {
    (((tail & (QI_QUEUE_ENTRIES - 1)) << 4) as u32)
}
