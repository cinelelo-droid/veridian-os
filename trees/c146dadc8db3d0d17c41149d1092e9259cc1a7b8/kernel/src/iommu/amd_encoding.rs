//! Pure AMD-Vi (IOMMU) table/command encoders — bit-exact, no MMIO, no unsafe.
//!
//! These encode exactly what the QEMU 10.x `amd-iommu` model consumes
//! (`hw/i386/amd_iommu.{c,h}`): the 256-bit Device Table Entry (DTE), the
//! 64-bit page-table entry (Next-Level walk), the 16-byte command-buffer
//! commands, and the MMIO register values. They are pure so the host harness
//! can pin each encoding bit-for-bit (golden vectors) and so the kernel MMIO
//! layer (`amd_vi.rs`) stays a thin, gated writer over these constants.
//!
//! No `unsafe`, no MMIO access: this module is intentionally part of the
//! non-programming surface (it describes formats, it never touches hardware).
//!
//! The translating-DTE encoder and the `dte_for_domain` selector are consumed
//! by the host golden tests (`kernel/tests/r01a-host`) and by future device
//! authorization; the boot path only uses the blocked/leaf encoders, so the
//! kernel build legitimately sees the rest as dead code.
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// Device Table Entry (DTE) — 256-bit, 4 little-endian u64 quads.
// ---------------------------------------------------------------------------

pub const AMD_DTE_SIZE_BYTES: usize = 32;

pub const AMD_DTE_VALID: u64 = 1 << 0;
pub const AMD_DTE_TRANSLATION_VALID: u64 = 1 << 1;
/// Mode is bits [11:9]. `4` = 4-level page table (PML4 -> PDPT -> PD -> PT),
/// matching the walk structure used by the page-table code.
pub const AMD_DTE_MODE_SHIFT: u32 = 9;
pub const AMD_DTE_MODE_4LEVEL: u64 = 4;
/// Page-table root / physical address field: bits [51:12].
pub const AMD_DTE_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
pub const AMD_DTE_PERM_READ: u64 = 1 << 61;
pub const AMD_DTE_PERM_WRITE: u64 = 1 << 62;

// ---------------------------------------------------------------------------
// Page-table entry (PTE/PDE) — 64-bit.
// ---------------------------------------------------------------------------

pub const AMD_PT_PRESENT: u64 = 1 << 0;
/// Next-Level field: bits [11:9]. 0 = leaf (4 KiB), 1..=6 = level of the
/// table this entry points to.
pub const AMD_PT_NEXT_LEVEL_SHIFT: u32 = 9;
pub const AMD_PT_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
/// Largest IOVA the 4-level walk can translate (48-bit).
pub const AMD_PT_48BIT_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
pub const AMD_PT_PERM_READ: u64 = 1 << 61;
pub const AMD_PT_PERM_WRITE: u64 = 1 << 62;

// ---------------------------------------------------------------------------
// Command-buffer commands — 16 bytes each (2 little-endian u64 words).
// Opcode is bits [63:60] of word 0.
// ---------------------------------------------------------------------------

pub const AMD_CMD_OPCODE_SHIFT: u32 = 60;
pub const AMD_CMD_COMPLETION_WAIT: u64 = 0x01;
/// INVALIDATE_DEVTAB_ENTRY (AMD 48882 §2.4.2): forces a re-fetch of the
/// named device-table entry so a just-written DTE (e.g. a detach re-point
/// to blocked) is observed by the translation pipeline. Distinct from
/// INVALIDATE_IOMMU_PAGES, which only covers cached page translations —
/// a cached DTE survives a pages-only invalidate.
pub const AMD_CMD_INVALIDATE_DEVTAB_ENTRY: u64 = 0x02;
pub const AMD_CMD_INVALIDATE_IOMMU_PAGES: u64 = 0x03;

// ---------------------------------------------------------------------------
// MMIO register offsets and control/status bits (QEMU amd_iommu.h).
// ---------------------------------------------------------------------------

pub const AMD_MMIO_DEV_TABLE_BASE: u64 = 0x0000;
pub const AMD_MMIO_CMD_BUF_BASE: u64 = 0x0008;
pub const AMD_MMIO_EVT_LOG_BASE: u64 = 0x0010;
pub const AMD_MMIO_CONTROL: u64 = 0x0018;
pub const AMD_MMIO_CMD_HEAD: u64 = 0x2000;
pub const AMD_MMIO_CMD_TAIL: u64 = 0x2008;
pub const AMD_MMIO_EVT_HEAD: u64 = 0x2010;
pub const AMD_MMIO_EVT_TAIL: u64 = 0x2018;
pub const AMD_MMIO_STATUS: u64 = 0x2020;

pub const AMD_CONTROL_IOMMU_EN: u64 = 1 << 0;
pub const AMD_CONTROL_EVT_LOG_EN: u64 = 1 << 2;
/// QEMU decodes command-buffer enable from Control bit 12 (CMDBUFLEN).
pub const AMD_CONTROL_CMDBUF_EN: u64 = 1 << 12;

pub const AMD_STATUS_EVT_OVF: u64 = 1 << 0;
pub const AMD_STATUS_EVENT_INT: u64 = 1 << 1;
pub const AMD_STATUS_COMP_INT: u64 = 1 << 2;
pub const AMD_STATUS_EVT_RUN: u64 = 1 << 3;
pub const AMD_STATUS_CMDBUF_RUN: u64 = 1 << 4;

/// Device-table size field (bits [8:0]): `(field + 1) * 128` entries.
/// `1` => 256 entries => 2 pages, enough to cover device IDs up to 0x00FB
/// (251) that q35 assigns to 00:1f.x devices.
pub const AMD_DEV_TABLE_SIZE_FIELD_256: u64 = 1;

/// Command/event buffer length field (bits [59:56] = log2(number of 16-byte
/// entries)). A 4096-byte buffer holds 256 entries => field = 8.
pub const AMD_BUF_LEN_FIELD_4K: u64 = 8;

// ---------------------------------------------------------------------------
// DTE encoders.
// ---------------------------------------------------------------------------

/// A blocked (fail-closed) DTE: V=1, TV=0. When the IOMMU is enabled, a
/// device whose DTE has TV=0 faults on DMA (never passes through).
pub const fn encode_blocked_dte() -> [u64; 4] {
    [AMD_DTE_VALID, 0, 0, 0]
}

/// A translating DTE: V=1, TV=1, Mode=4-level, page-table root + perms.
/// Only a domain with bound authority may produce a translating DTE.
pub const fn encode_translating_dte(
    root: u64,
    domain_id: u16,
    read: bool,
    write: bool,
) -> [u64; 4] {
    let mut q0 = AMD_DTE_VALID
        | AMD_DTE_TRANSLATION_VALID
        | (AMD_DTE_MODE_4LEVEL << AMD_DTE_MODE_SHIFT)
        | (root & AMD_DTE_ADDR_MASK);
    if read {
        q0 |= AMD_DTE_PERM_READ;
    }
    if write {
        q0 |= AMD_DTE_PERM_WRITE;
    }
    [q0, domain_id as u64, 0, 0]
}

/// Domain states the DTE encoder understands (mirrors `DmaDomainState` without
/// pulling the kernel domain model into this pure module).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DteDomainState {
    Blocked,
    ReadOnlyProbe,
    GuestCandidate,
}

/// Pick the DTE for a device from the domain state + authority binding.
/// Fail-closed: `Blocked`, `ReadOnlyProbe`, and authority-less `GuestCandidate`
/// all produce a BLOCKED (non-translating) DTE. Only an authority-bound
/// `GuestCandidate` may translate.
pub const fn dte_for_domain(
    state: DteDomainState,
    authority_bound: bool,
    root: u64,
    domain_id: u16,
) -> [u64; 4] {
    match state {
        DteDomainState::Blocked | DteDomainState::ReadOnlyProbe => encode_blocked_dte(),
        DteDomainState::GuestCandidate => {
            if authority_bound {
                encode_translating_dte(root, domain_id, true, true)
            } else {
                encode_blocked_dte()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Page-table entry encoders.
// ---------------------------------------------------------------------------

/// A directory (non-leaf) page-table entry pointing at `next` (physical page),
/// descending to AMD walk level `next_level` (3..=1 below the Mode-4 root;
/// the leaf is level 0). Present + RW so it never restricts leaf permissions.
pub const fn encode_page_dir_entry(next: u64, next_level: u8) -> u64 {
    (next & AMD_PT_ADDR_MASK)
        | AMD_PT_PRESENT
        | ((next_level as u64) << AMD_PT_NEXT_LEVEL_SHIFT)
        | AMD_PT_PERM_READ
        | AMD_PT_PERM_WRITE
}

/// A leaf page-table entry (4 KiB): Present, Next-Level=0, HPA, perms.
pub const fn encode_page_leaf_entry(hpa: u64, read: bool, write: bool) -> u64 {
    let mut entry = (hpa & AMD_PT_ADDR_MASK) | AMD_PT_PRESENT;
    if read {
        entry |= AMD_PT_PERM_READ;
    }
    if write {
        entry |= AMD_PT_PERM_WRITE;
    }
    entry
}

// ---------------------------------------------------------------------------
// Command-buffer encoders.
// ---------------------------------------------------------------------------

/// INVALIDATE_DEVTAB_ENTRY (opcode 0x02): word0 = opcode<<60 | DeviceID in
/// bits [15:0]; word1 reserved-zero. `device_id` is the 16-bit AMD device
/// id (bus<<8 | dev<<3 | fn — segment-independent; each unit's table is
/// per-segment). QEMU's model fetches the DTE per translation so the
/// command is observably a no-op there, but it is REQUIRED on real AMD-Vi
/// silicon (the device-table cache would otherwise serve the stale,
/// still-translating DTE) — and issuing it through the ring plus a
/// COMPLETION_WAIT gives a uniform "invalidate was processed" proof on
/// both.
pub const fn encode_invalidate_devtab_entry(device_id: u16) -> [u64; 2] {
    [
        (AMD_CMD_INVALIDATE_DEVTAB_ENTRY << AMD_CMD_OPCODE_SHIFT) | (device_id as u64),
        0,
    ]
}

/// Device-table index (AMD device id) for a PCI function, or `None` when it
/// falls outside the prepared 256-entry table. The table is a per-segment
/// structure indexed by (bus<<8 | dev<<3 | fn); with 256 entries only
/// device ids < 256 are representable — bus 0, dev 0..=31 covers all of
/// q35 (QEMU assigns 00:1f.x => device id up to 0xFB). Any BDF outside
/// that range is genuinely out of table scope and must fail closed.
pub const fn devtable_index(bus: u8, device: u8, function: u8) -> Option<u16> {
    if device > 31 || function > 7 {
        return None;
    }
    let id = ((bus as u16) << 8) | ((device as u16) << 3) | (function as u16);
    if id >= 256 {
        return None;
    }
    Some(id)
}

/// INVALIDATE_IOMMU_PAGES (opcode 0x03): invalidate the whole domain address
/// space. S=1 + address bits [51:12] all-ones => QEMU decodes "all pages".
pub const fn encode_invalidate_iommu_pages(domain_id: u16) -> [u64; 2] {
    let w0 = (AMD_CMD_INVALIDATE_IOMMU_PAGES << AMD_CMD_OPCODE_SHIFT) | ((domain_id as u64) << 32);
    let w1 = AMD_PT_ADDR_MASK | 1; // address = all pages, S = 1
    [w0, w1]
}

/// INVALIDATE_IOMMU_PAGES, ranged form (verb 68): S=0 invalidates the
/// single 4 KiB page containing `iova` within `domain_id`'s address
/// space. The command has no multi-page operand — a range invalidates
/// one command per page (the caller bounds the loop).
pub const fn encode_invalidate_iommu_pages_range(domain_id: u16, iova: u64) -> [u64; 2] {
    let w0 = (AMD_CMD_INVALIDATE_IOMMU_PAGES << AMD_CMD_OPCODE_SHIFT) | ((domain_id as u64) << 32);
    let w1 = iova & AMD_PT_ADDR_MASK; // S = 0: single page at the address
    [w0, w1]
}

/// Decode helper for one 32-byte event-log entry: `(devid, event_code)`
/// from word 0 — DeviceID in bits [15:0], the event type code in bits
/// [31:28] (48882 §2.5 event formats all share this word-0 layout).
pub const fn decode_event_word0(word0: u64) -> (u16, u8) {
    ((word0 & 0xFFFF) as u16, ((word0 >> 28) & 0xF) as u8)
}

/// COMPLETION_WAIT (opcode 0x01): store the 8-byte `data` at `store_addr`
/// (8-byte aligned). S=1 (store), I=0 (no interrupt).
pub const fn encode_completion_wait(store_addr: u64, data: u64) -> [u64; 2] {
    let w0 = (AMD_CMD_COMPLETION_WAIT << AMD_CMD_OPCODE_SHIFT)
        | (store_addr & 0x000F_FFFF_FFFF_FFF8)
        | 1; // S = 1
    [w0, data]
}

/// Control-register enable value: IommuEn | EvtLogEn | CmdBufEn.
pub const fn encode_control_enable() -> u64 {
    AMD_CONTROL_IOMMU_EN | AMD_CONTROL_EVT_LOG_EN | AMD_CONTROL_CMDBUF_EN
}
