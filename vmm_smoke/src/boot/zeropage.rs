//! Zero-page (`struct boot_params`) builder for the 32-bit
//! protected-mode entry — the no-BIOS fork (boot.rst "32-bit Boot
//! Protocol"): the kernel's real-mode setup code never runs, so the
//! VMM authors the whole page itself.
//!
//! Field offsets per `Documentation/arch/x86/zero-page.rst` +
//! `bootparam.h` `struct boot_params`. The page starts all-zero; only
//! the fields a loader owns are written:
//!
//!   * `acpi_rsdp_addr`   (0x070) — ACPI discovery for the HW-reduced
//!     tables `boot::acpi` emits;
//!   * `e820_entries`/`e820_table` (0x1E8/0x2D0) — one RAM entry +
//!     the reserved `[0xF0000, 0x100000)` ACPI band;
//!   * `hdr` (0x1F1) — the bzImage setup-header region verbatim, then
//!     the loader fields: `type_of_loader=0xFF`,
//!     `loadflags |= CAN_USE_HEAP|KEEP_SEGMENTS`, `heap_end_ptr`,
//!     `cmd_line_ptr`, `ramdisk_image`/`ramdisk_size`;
//!   * `sentinel` (0x1EF) stays 0 — the kernel writes 0xFF itself and
//!     zeroes fields if a loader clobbered it.
//!
//! `ext_*` high halves stay 0 — every GPA in the spec layout is < 4G.

use super::bzimage::{self, BzImage};

/// `struct boot_params` is exactly one page.
pub const ZERO_PAGE_LEN: usize = 0x1000;

// ── boot_params offsets outside the setup header (zero-page.rst) ─────
pub const ACPI_RSDP_ADDR_OFF: usize = 0x0070;
pub const E820_ENTRIES_OFF: usize = 0x01E8;
pub const SENTINEL_OFF: usize = 0x01EF;
pub const HDR_OFF: usize = 0x01F1;
pub const E820_TABLE_OFF: usize = 0x02D0;
pub const E820_ENTRY_LEN: usize = 20;
pub const E820_MAX_ENTRIES_ZEROPAGE: usize = 128;
pub const E820_TABLE_END: usize = E820_TABLE_OFF + E820_ENTRY_LEN * E820_MAX_ENTRIES_ZEROPAGE;

// ── fields inside the copied hdr (same absolute offsets as the file) ─
pub const HDR_TYPE_OF_LOADER_OFF: usize = bzimage::TYPE_OF_LOADER_OFF;
pub const HDR_LOADFLAGS_OFF: usize = bzimage::LOADFLAGS_OFF;
pub const HDR_RAMDISK_IMAGE_OFF: usize = bzimage::RAMDISK_IMAGE_OFF;
pub const HDR_RAMDISK_SIZE_OFF: usize = bzimage::RAMDISK_SIZE_OFF;
pub const HDR_HEAP_END_PTR_OFF: usize = bzimage::HEAP_END_PTR_OFF;
pub const HDR_CMD_LINE_PTR_OFF: usize = bzimage::CMD_LINE_PTR_OFF;

/// `type_of_loader = 0xFF` — "undefined/special" (boot.rst loader-ID
/// table; an unassigned VMM loader uses the special code).
pub const TYPE_OF_LOADER_UNDEFINED: u8 = 0xFF;

/// `heap_end_ptr` written value — `0xE000 - 0x200`, the documented
/// bzImage/protocol ≥ 2.02 shape (boot.rst sample loader). The kernel's
/// real-mode heap never runs under the no-BIOS fork, but CAN_USE_HEAP
/// requires a valid field.
pub const HEAP_END_PTR: u16 = 0xDE00;

// e820 types (ACPI/OS-e820 convention, used by Linux).
pub const E820_TYPE_RAM: u32 = 1;
pub const E820_TYPE_RESERVED: u32 = 2;

/// The ACPI band the e820 reserves — `[0xF0000, 0x100000)`; the
/// `boot::acpi` emit lives here.
pub const ACPI_BAND_GPA: u64 = 0x000F_0000;
pub const ACPI_BAND_LEN: u64 = 0x0001_0000;

/// Builder inputs — the pieces outside the copied header.
pub struct ZeroPageInputs {
    /// Total guest RAM in bytes — the single e820 RAM entry is
    /// `[0, ram_size)`.
    pub ram_size: u64,
    /// GPA of the staged, NUL-terminated cmdline (< 4G).
    pub cmdline_gpa: u32,
    /// Cmdline length in bytes (excluding the NUL) — validated against
    /// the payload's `cmdline_size` bound.
    pub cmdline_len: u32,
    /// GPA of the staged initrd image (< 4G); `initrd_gpa +
    /// initrd_size` must not exceed `initrd_addr_max`.
    pub initrd_gpa: u32,
    pub initrd_size: u32,
    /// GPA of the emitted RSDP (`acpi::layout(base).rsdp`).
    pub acpi_rsdp_gpa: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroPageError {
    /// `cmdline_len` exceeds the payload's `cmdline_size`.
    CmdlineTooLong { len: u32, max: u32 },
    /// initrd does not fit below `initrd_addr_max`.
    InitrdOverMax { end: u64, max: u64 },
}

fn put_u16(page: &mut [u8], off: usize, v: u16) {
    page[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn put_u32(page: &mut [u8], off: usize, v: u32) {
    page[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(page: &mut [u8], off: usize, v: u64) {
    page[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// One e820 entry: `{u64 addr, u64 size, u32 type}` packed (20 bytes).
fn put_e820(page: &mut [u8], index: usize, addr: u64, size: u64, kind: u32) {
    let off = E820_TABLE_OFF + index * E820_ENTRY_LEN;
    put_u64(page, off, addr);
    put_u64(page, off + 8, size);
    put_u32(page, off + 16, kind);
}

/// Author the page. `out` must be fresh (or fully overwritten — the
/// builder zeroes it first so stale bytes can never leak through).
pub fn build(
    out: &mut [u8; ZERO_PAGE_LEN],
    bz: &BzImage,
    cfg: &ZeroPageInputs,
) -> Result<(), ZeroPageError> {
    if cfg.cmdline_len > bz.cmdline_size() {
        return Err(ZeroPageError::CmdlineTooLong {
            len: cfg.cmdline_len,
            max: bz.cmdline_size(),
        });
    }
    let initrd_end = cfg.initrd_gpa as u64 + cfg.initrd_size as u64;
    if initrd_end > bz.initrd_addr_max() as u64 {
        return Err(ZeroPageError::InitrdOverMax {
            end: initrd_end,
            max: bz.initrd_addr_max() as u64,
        });
    }

    out.fill(0);

    // ACPI discovery — the RSDP of the emitted table set.
    put_u64(out, ACPI_RSDP_ADDR_OFF, cfg.acpi_rsdp_gpa);

    // e820: one RAM entry covering all guest RAM, then the reserved
    // ACPI band overlapping it (e820 sanitize resolves the overlay —
    // reserved wins).
    put_u32(out, E820_ENTRIES_OFF, 2);
    put_e820(out, 0, 0, cfg.ram_size, E820_TYPE_RAM);
    put_e820(out, 1, ACPI_BAND_GPA, ACPI_BAND_LEN, E820_TYPE_RESERVED);

    // hdr: verbatim copy of the image's setup header, then the loader
    // fields (offsets are absolute — hdr sits at 0x1F1 in both). The
    // copy is capped at the e820 table boundary — a malformed jump byte
    // can never let the hdr region clobber the map.
    let hdr = bz.setup_header_bytes();
    let copy_len = hdr.len().min(E820_TABLE_OFF - HDR_OFF);
    out[HDR_OFF..HDR_OFF + copy_len].copy_from_slice(&hdr[..copy_len]);

    out[HDR_TYPE_OF_LOADER_OFF] = TYPE_OF_LOADER_UNDEFINED;
    out[HDR_LOADFLAGS_OFF] |= bzimage::CAN_USE_HEAP | bzimage::KEEP_SEGMENTS;
    put_u16(out, HDR_HEAP_END_PTR_OFF, HEAP_END_PTR);
    put_u32(out, HDR_CMD_LINE_PTR_OFF, cfg.cmdline_gpa);
    put_u32(out, HDR_RAMDISK_IMAGE_OFF, cfg.initrd_gpa);
    put_u32(out, HDR_RAMDISK_SIZE_OFF, cfg.initrd_size);

    Ok(())
}
