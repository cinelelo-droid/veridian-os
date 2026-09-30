//! ACPI-as-data emitters — the guest's firmware tables as pure byte
//! builders (P30-R6: the kernel holds no ACPI; the VMM domain emits
//! data). Set contents and structure per ACPI 6.5:
//!
//!   * RSDP v2 (`"RSD PTR "`) → XSDT;
//!   * XSDT (rev 1) → {FADT, MADT} addresses;
//!   * FADT `"FACP"` rev 6.5 — **HW-reduced** (flags bit 20): no FACS,
//!     no PM1/GPE/SMI blocks, no legacy 8259/PIT state — the guest has
//!     no platform PM hardware; `Xdsdt` → DSDT;
//!   * MADT `"APIC"` rev 3 — x2APIC-only: no IOAPIC, no source
//!     overrides, `PCAT_COMPAT=0`; one Local-x2APIC record per vCPU id
//!     the caller lists (the spec layout emits BSP 0 only — multi-vCPU
//!     is a later-phase question, never claimed here);
//!   * DSDT-minimal — header + `Scope(\_SB_) {}` (an empty scope is a
//!     complete AML termlist).
//!
//! Every table's checksum field makes its byte-sum ≡ 0 (mod 256);
//! RSDP additionally carries the extended checksum over all 36 bytes.
//! Layout pins: all tables sit 16-byte-aligned inside the e820 reserved
//! `[0xF0000, 0x100000)` band.

/// SDT header length — every table starts with it.
pub const SDT_HEADER_LEN: usize = 36;
/// RSDP v2 (ACPI 2.0+) is 36 bytes: the 20-byte v1 prefix + length,
/// XSDT pointer, extended checksum, 3 reserved.
pub const RSDP_LEN: usize = 36;
/// FADT (fac1) through `hypervisor_id` — ACPI 6.x length.
pub const FADT_LEN: usize = 276;
/// MADT fixed part: header + `lapic_addr` + `flags`.
pub const MADT_FIXED_LEN: usize = 44;
/// Processor Local x2APIC record (type 9) — 16 bytes.
pub const X2APIC_ENTRY_LEN: usize = 16;
/// DSDT body — `ScopeOp PkgLength \_SB_` (empty scope): 7 bytes.
pub const DSDT_AML: [u8; 7] = [0x10, 0x06, 0x5C, 0x5F, 0x53, 0x42, 0x5F];
pub const DSDT_LEN: usize = SDT_HEADER_LEN + DSDT_AML.len();

/// MADT entry type for a Processor Local x2APIC.
pub const MADT_TYPE_LOCAL_X2APIC: u8 = 9;
/// x2APIC `flags` bit 0 — the APIC is enabled.
pub const X2APIC_ENABLED: u32 = 1;

/// FADT `flags` bit 20 — HW_REDUCED_ACPI (ACPI 5.0+).
pub const FADT_HW_REDUCED: u32 = 1 << 20;
/// FADT `ia_pc_boot_flags` bit 2 — VGA not present (serial-only VM).
pub const IA_PC_VGA_NOT_PRESENT: u16 = 1 << 2;
/// Conventional SCI interrupt number.
pub const SCI_IRQ: u16 = 9;
/// Architecturally conventional LAPIC MMIO base — reported in the MADT
/// header even in x2APIC mode (the field is informational; x2APIC
/// guests never MMIO it).
pub const LAPIC_ADDR: u32 = 0xFEE0_0000;

const OEM_ID: [u8; 6] = *b"VERIDN";
const OEM_TABLE_ID: [u8; 8] = *b"VRDNBOOT";
const OEM_REVISION: u32 = 1;
const CREATOR_ID: u32 = u32::from_le_bytes(*b"VRDN");
const CREATOR_REVISION: u32 = 1;

/// 8-bit checksum so the region sums to 0 mod 256.
fn checksum(buf: &[u8]) -> u8 {
    buf.iter().fold(0u8, |a, b| a.wrapping_add(*b)).wrapping_neg()
}

fn put_u16(out: &mut [u8], off: usize, v: u16) {
    out[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut [u8], off: usize, v: u32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(out: &mut [u8], off: usize, v: u64) {
    out[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Write the common 36-byte SDT header (checksum filled last).
fn sdt_header(
    out: &mut [u8],
    sig: [u8; 4],
    total_len: u32,
    revision: u8,
) {
    out[0..4].copy_from_slice(&sig);
    put_u32(out, 4, total_len);
    out[8] = revision;
    out[9] = 0; // checksum — computed over the finished table
    out[10..16].copy_from_slice(&OEM_ID);
    out[16..24].copy_from_slice(&OEM_TABLE_ID);
    put_u32(out, 24, OEM_REVISION);
    put_u32(out, 28, CREATOR_ID);
    put_u32(out, 32, CREATOR_REVISION);
}

/// RSDP → `xsdt_gpa`. Revision 2 + XSDT pointer (never RSDT) + both
/// checksums.
pub fn emit_rsdp(out: &mut [u8; RSDP_LEN], xsdt_gpa: u64) {
    out.fill(0);
    out[0..8].copy_from_slice(b"RSD PTR ");
    out[9..15].copy_from_slice(&OEM_ID);
    out[15] = 2; // revision — v2 structure present
    // [16..20] rsdt_address = 0 — this guest has no RSDT.
    put_u32(out, 20, RSDP_LEN as u32);
    put_u64(out, 24, xsdt_gpa);
    out[8] = checksum(&out[..20]); // ACPI 1.0 checksum covers [0..20)
    out[32] = checksum(&out[..]); // extended checksum covers all 36
}

/// XSDT (rev 1) with `entries` 64-bit SDT addresses — the spec set is
/// `{fadt_gpa, madt_gpa}`. `out` must be exactly `SDT_HEADER_LEN +
/// 8 * entries.len()`; returns the table length.
pub fn emit_xsdt(out: &mut [u8], entries: &[u64]) -> usize {
    let len = SDT_HEADER_LEN + 8 * entries.len();
    let t = &mut out[..len];
    t.fill(0);
    sdt_header(t, *b"XSDT", len as u32, 1);
    for (i, e) in entries.iter().enumerate() {
        put_u64(t, SDT_HEADER_LEN + 8 * i, *e);
    }
    t[9] = checksum(t);
    len
}

/// FADT rev 6.5, HW-reduced: only the fields a reduced-ACPI guest
/// reads are non-zero — `sci_interrupt`, `ia_pc_boot_flags` (VGA
/// absent), `flags`, `Xdsdt`, `minor_revision`. Everything else
/// (FACS/DSDT legacy pointers, PM1/GPE/PM-TMR blocks, SMI_CMD, sleep
/// registers, reset GAS) stays zero — absent hardware, honestly absent.
pub fn emit_fadt(out: &mut [u8; FADT_LEN], dsdt_gpa: u64) {
    out.fill(0);
    sdt_header(out, *b"FACP", FADT_LEN as u32, 6);
    put_u16(out, 46, SCI_IRQ);
    put_u16(out, 109, IA_PC_VGA_NOT_PRESENT);
    put_u32(out, 112, FADT_HW_REDUCED);
    out[131] = 5; // minor_revision — ACPI 6.5
    put_u64(out, 140, dsdt_gpa); // Xdsdt
    out[9] = checksum(out);
}

/// MADT (rev 3 — first revision carrying the x2APIC subtable): LAPIC
/// address field conventional, `flags`=0 (no PCAT dual-8259), then one
/// Local-x2APIC record per id in `x2apic_ids` (`{type 9, len 16,
/// reserved, x2apic_id, flags=enabled, acpi_uid}`). `out` must hold at
/// least `MADT_FIXED_LEN + X2APIC_ENTRY_LEN * ids.len()`; returns the
/// table length.
pub fn emit_madt(out: &mut [u8], x2apic_ids: &[u32]) -> usize {
    let len = MADT_FIXED_LEN + X2APIC_ENTRY_LEN * x2apic_ids.len();
    let t = &mut out[..len];
    t.fill(0);
    sdt_header(t, *b"APIC", len as u32, 3);
    put_u32(t, 36, LAPIC_ADDR);
    put_u32(t, 40, 1);
    // [40..44] flags = PCAT_COMPAT — the i8254/i8259 pair IS
    // emulated (ch0 periodic → IRQ0 vector 0x30, ch2 countdown for
    // TSC calibration). w10-guest-tick: the flag drives the guest's
    // has_legacy_pic() — without it `pit_timer_init` and
    // `pit_calibrate_tsc` both skip the hardware, no tick source is
    // ever armed, and jiffies never advances (calibrate_delay park).
    for (i, id) in x2apic_ids.iter().enumerate() {
        let off = MADT_FIXED_LEN + i * X2APIC_ENTRY_LEN;
        t[off] = MADT_TYPE_LOCAL_X2APIC;
        t[off + 1] = X2APIC_ENTRY_LEN as u8;
        // [off+2..off+4] reserved = 0
        put_u32(t, off + 4, *id);
        put_u32(t, off + 8, X2APIC_ENABLED);
        put_u32(t, off + 12, *id); // acpi_processor_uid = x2apic_id
    }
    t[9] = checksum(t);
    len
}

/// DSDT-minimal: header + the empty `\_SB_` scope. Enough AML for the
/// namespace to exist; no devices are claimed.
pub fn emit_dsdt(out: &mut [u8; DSDT_LEN]) {
    out.fill(0);
    sdt_header(out, *b"DSDT", DSDT_LEN as u32, 2);
    out[SDT_HEADER_LEN..].copy_from_slice(&DSDT_AML);
    out[9] = checksum(out);
}

/// The five-table set's in-band layout — 16-byte-aligned offsets from
/// the ACPI band base (`boot::ACPI_GPA` = 0xF0000).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcpiLayout {
    pub rsdp: u64,
    pub xsdt: u64,
    pub fadt: u64,
    pub madt: u64,
    pub dsdt: u64,
}

/// Fixed offsets inside the band — each table 16-byte aligned, no
/// overlap, all below `ACPI_BAND_END`.
pub const fn layout(band_base: u64) -> AcpiLayout {
    AcpiLayout {
        rsdp: band_base,
        xsdt: band_base + 0x100,
        fadt: band_base + 0x200,
        madt: band_base + 0x400,
        dsdt: band_base + 0x500,
    }
}

/// Total emit: the whole table set into one image covering
/// `[0, 0x600)` of the band — the loader copies it to `band_base`
/// verbatim. MADT is written in place so its header length/checksum
/// reflect the real record count.
pub const ACPI_IMAGE_LEN: usize = 0x600;

/// x2APIC records that fit between the MADT and DSDT slots
/// (0x500 − 0x400 = 256 B ⇒ 13 max — one per vCPU is plenty this phase).
pub const MADT_MAX_CPUS: usize = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiError {
    /// Band base not 16-byte aligned — RSDP/tables would land unaligned.
    BaseUnaligned(u64),
    /// More x2APIC records than the layout slot can hold.
    TooManyCpus(usize),
}

/// Emit RSDP/XSDT/FADT/MADT/DSDT at the `layout(band_base)` offsets of
/// `image`; returns the layout so the caller can wire
/// `boot_params.acpi_rsdp_addr` and the e820 band consistently.
pub fn emit_all(
    image: &mut [u8; ACPI_IMAGE_LEN],
    band_base: u64,
    x2apic_ids: &[u32],
) -> Result<AcpiLayout, AcpiError> {
    if band_base & 0xF != 0 {
        return Err(AcpiError::BaseUnaligned(band_base));
    }
    let n = x2apic_ids.len();
    if n > MADT_MAX_CPUS {
        return Err(AcpiError::TooManyCpus(n));
    }
    let l = layout(band_base);
    image.fill(0);

    let mut rsdp = [0u8; RSDP_LEN];
    emit_rsdp(&mut rsdp, l.xsdt);
    image[0..RSDP_LEN].copy_from_slice(&rsdp);

    let mut xsdt = [0u8; SDT_HEADER_LEN + 16];
    let xsdt_len = emit_xsdt(&mut xsdt, &[l.fadt, l.madt]);
    image[0x100..0x100 + xsdt_len].copy_from_slice(&xsdt[..xsdt_len]);

    let mut fadt = [0u8; FADT_LEN];
    emit_fadt(&mut fadt, l.dsdt);
    image[0x200..0x200 + FADT_LEN].copy_from_slice(&fadt);

    // MADT in place — header length tracks `n`, not the slot.
    let madt_len = MADT_FIXED_LEN + X2APIC_ENTRY_LEN * n;
    emit_madt(&mut image[0x400..0x400 + madt_len], x2apic_ids);

    let mut dsdt = [0u8; DSDT_LEN];
    emit_dsdt(&mut dsdt);
    image[0x500..0x500 + DSDT_LEN].copy_from_slice(&dsdt);

    Ok(l)
}
