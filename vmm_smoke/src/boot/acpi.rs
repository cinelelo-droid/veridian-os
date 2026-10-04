//! ACPI-as-data emitters — the guest's firmware tables as pure byte
//! builders (P30-R6: the kernel holds no ACPI; the VMM domain emits
//! data). Set contents and structure per ACPI 6.5:
//!
//!   * RSDP v2 (`"RSD PTR "`) → XSDT;
//!   * XSDT (rev 1) -> {FADT, MADT, HPET} addresses;
//!   * FADT `"FACP"` rev 6.5 — **HW-reduced** (flags bit 20): no FACS,
//!     no PM1b/GPE/SMI/PM-TMR blocks, no legacy 8259 ACPI surface;
//!     the platform keeps the reduced shape (the IO-APIC timer route
//!     a non-reduced FADT's `check_timer` probes is not emulated) and
//!     advertises the PM register set an orderly S5 needs on a
//!     reduced platform (w25-acpi-poweroff): the legacy PM1a blocks
//!     (EVT 0xB000 len 4 -> PM1_STS/PM1_EN, CNT 0xB004 len 2 ->
//!     PM1_CNT) plus the V5 extended-sleep GAS pair — SLEEP_CONTROL
//!     at I/O 0xB008 and SLEEP_STATUS at 0xB00C, one byte each.
//!     `acpi_sleep_state_supported(S5)` accepts a reduced FADT
//!     exactly when both GAS addresses are nonzero and `\_S5_`
//!     resolves; `acpi_power_off` then drives
//!     `acpi_hw_extended_sleep`: WAK_STS-clear write to SLEEP_STATUS,
//!     then `(slp_typ<<2)|0x20` to SLEEP_CONTROL — the door the leg
//!     parks on; `Xdsdt` → DSDT;
//!   * MADT `"APIC"` rev 3 -- one Local-x2APIC record per vCPU id the
//!     caller lists, plus (w11) the I/O APIC record at 0xFEC0_0000 and
//!     the IRQ0->GSI2 interrupt-source override the HPET legacy-
//!     replacement route assumes; `PCAT_COMPAT=0` still -- the IO-APIC
//!     is advertised, the dual-8259 pair is not (the spec layout emits
//!     BSP 0 only -- multi-vCPU is a later-phase question, never
//!     claimed here);
//!   * HPET `"HPET"` rev 1 -- one event timer block at 0xFED0_0000,
//!     3 comparators, 64-bit counter, legacy-replacement capable
//!     (w11: the guest's hpet_enable probe finds a real device);
//!   * DSDT -- header + `Scope(\_SB_)` carrying `Device(PCI0)`, the
//!     conventional-PCI host bridge the guest's ACPI PCI init attaches:
//!     `_HID`=PNP0A03, `_UID`/`_BBN`/`_SEG` zero, `_CRS` = the PC-
//!     conventional bus/io/mem root windows (w17-userspace-bind -- no
//!     `PNP0A08` MCFG since the model has no ECAM; no `_PRT` since the
//!     virtio functions are INTx-pin-0/MSI-X-only and INTx is not wired
//!     on this VMM).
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
/// Processor Local APIC record (type 0) -- 8 bytes.
pub const MADT_LAPIC_ENTRY_LEN: usize = 8;
/// DSDT body -- `ScopeOp(\_SB_)` enclosing `Device(PCI0)` (155 bytes,
/// iasl-compiled) plus the hand-encoded root-scope `\_S5_` package
/// appended at the end (168 total): `_HID`=EisaId("PNP0A03"),
/// `_UID`/`_BBN`/`_SEG` =
/// zero, `_CRS` = WordBusNumber[0,0xFF] producer + WordIO[0,0xCF7] +
/// WordIO[0xD00,0xFFFF] + DWordMemory[0xA0000,0xBFFFF] +
/// DWordMemory[`CRS_MEM_MIN`,0x3FFFFFFF] -- the byte template carries
/// w19-rng-bind's static floor (0x40000000); `emit_dsdt` patches
/// `_MIN`/`_LEN`/`_MAX` to the plan's `ram_size` floor and the
/// pinned 0x3FFFFFFF ceiling at emit time, so the aperture the
/// guest reads is the hole ABOVE guest RAM on every boot and the
/// emitted descriptor stays self-consistent. Two lanes converged on the same root defect: the
/// [0x100000,0x3FFFFFFF] template overlapped both the e820 RAM map
/// and the w17 payload e820 reserves (kernel image + initrd), so
/// Linux's `acpi_dev_filter_resource_type` dropped the whole MEM
/// host-bridge window ("ignoring host bridge window ... conflicts
/// with Reserved") and every virtio MEM BAR failed `can't assign;
/// no space` upstream of the datapath (the "probe wedge" --
/// cfg-space reads flowed, datapath io=0).
/// w19-probe-wedge authored the per-boot floor; w19-rng-bind moved
/// the template to MMIO-only space. The emitted window is
/// [ram_size,0x3FFFFFFF] -- BAR3 commits land at 0x10003xxx.
/// w17-userspace-bind: the root-
/// bridge object the guest's `acpi_pci_root` enumeration hangs the
/// conf1 scan on; the prior empty scope left no namespace hit, so
/// `pci_acpi_init`'s return code skipped `pci_legacy_init` too and no
/// pci_dev was ever registered. PNP0A03 (not PNP0A08) matches the
/// model's no-ECAM shape; `_PRT` is absent deliberately -- the virtio
/// functions advertise INTx-pin=0 (MSI-X only), so an INTx routing
/// table would describe hardware that is not claimed.
///
/// w19-rng-bind (F-W19RB-1): the second DWordMemory was
/// [0x100000,0x3FFFFFFF] -- it overlapped the e820 System RAM map the
/// model installs, so the guest's root-bus resource walk dropped the
/// whole window (`acpi PNP0A03:00: ignoring host bridge window ...
/// conflicts with Reserved`) and every virtio MEM BAR failed
/// `can't assign; no space`. The window now spans
/// [0x40000000,0xEFFFFFFF] -- MMIO-only space above RAM and below the
/// LAPIC/IOAPIC/HPET band -- so the BARs assign.
pub const DSDT_AML: [u8; 168] = [
    0x10, 0x4A, 0x09, 0x5F, 0x53, 0x42, 0x5F, 0x5B, 0x82, 0x42, 0x09, 0x50, 0x43, 0x49, 0x30, 0x08,
    0x5F, 0x48, 0x49, 0x44, 0x0C, 0x41, 0xD0, 0x0A, 0x03, 0x08, 0x5F, 0x55, 0x49, 0x44, 0x00, 0x08,
    0x5F, 0x42, 0x42, 0x4E, 0x00, 0x08, 0x5F, 0x53, 0x45, 0x47, 0x00, 0x08, 0x5F, 0x43, 0x52, 0x53,
    0x11, 0x4A, 0x06, 0x0A, 0x66, 0x88, 0x0D, 0x00, 0x02, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0x01, 0x88, 0x0D, 0x00, 0x01, 0x0C, 0x03, 0x00, 0x00, 0x00, 0x00, 0xF7,
    0x0C, 0x00, 0x00, 0xF8, 0x0C, 0x88, 0x0D, 0x00, 0x01, 0x0C, 0x03, 0x00, 0x00, 0x00, 0x0D, 0xFF,
    0xFF, 0x00, 0x00, 0x00, 0xF3, 0x87, 0x17, 0x00, 0x00, 0x0C, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x0A, 0x00, 0xFF, 0xFF, 0x0B, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x87,
    0x17, 0x00, 0x00, 0x0C, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0xFF, 0xFF, 0xFF,
    0xEF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xB0, 0x79, 0x00,
    // w25-acpi-poweroff: `Name (\_S5_, Package (0x02) { 0x05, 0x00 })`
    // at AML root scope -- the sleep-object the guest's
    // `acpi_sleep_state_supported(ACPI_STATE_S5)` needs before it will
    // register `acpi_power_off`; `type_a = 5` is the SLP_TYP value the
    // leg's PM1a door decodes. (PkgLength 0x06 covers its own field
    // byte + NumElements + the two ByteConst elements.)
    0x08, 0x5C, 0x5F, 0x53, 0x35, 0x5F, 0x12, 0x06, 0x02, 0x0A, 0x05, 0x0A, 0x00,
];
/// Index into `DSDT_AML` of the last DWordMemory descriptor's `_MIN`
/// u32 — the window floor `emit_dsdt` rewrites per boot.
const CRS_MEM_WIN_MIN_OFF: usize = 137;
/// Index into `DSDT_AML` of that descriptor's `_LEN` u32.
const CRS_MEM_WIN_LEN_OFF: usize = 149;
/// Index into `DSDT_AML` of that descriptor's `_MAX` u32 -- the
/// template stores rng's `0xEFFFFFFF` there, but `emit_dsdt`
/// rewrites it to `CRS_MEM_WIN_MAX` so the emitted descriptor
/// agrees with itself (`_MIN + _LEN - 1 == _MAX`) for every
/// floor.
const CRS_MEM_WIN_MAX_OFF: usize = 141;
/// The emitted window's fixed ceiling -- the value `emit_dsdt`
/// writes into `_MAX` (the template's stored `_MAX` is the
/// rng-bind 0xEFFFFFFF, which can never reach a guest because
/// no path emits the template unpatched).
const CRS_MEM_WIN_MAX: u64 = 0x3FFF_FFFF;

pub const DSDT_LEN: usize = SDT_HEADER_LEN + DSDT_AML.len();

/// MADT entry type for a Processor Local APIC.
pub const MADT_TYPE_LOCAL_APIC: u8 = 0;
/// MADT entry type for a Processor Local x2APIC.
pub const MADT_TYPE_LOCAL_X2APIC: u8 = 9;
/// MADT entry type for an I/O APIC.
pub const MADT_TYPE_IO_APIC: u8 = 1;
/// MADT entry type for an Interrupt Source Override.
pub const MADT_TYPE_ISO: u8 = 2;
/// x2APIC `flags` bit 0 — the APIC is enabled.
pub const X2APIC_ENABLED: u32 = 1;
/// I/O APIC record length (type-1): id/reserved/addr/gsi_base.
pub const MADT_IOAPIC_ENTRY_LEN: usize = 12;
/// Interrupt Source Override record length (type-2):
/// bus/source/gsi/flags.
pub const MADT_ISO_ENTRY_LEN: usize = 10;
/// The modeled I/O APIC's address and APIC id -- matches
/// `ioapic_guest::IOAPIC_GPA` / the reset ID register.
pub const IOAPIC_ADDR: u32 = 0xFEC0_0000;
pub const IOAPIC_ID: u8 = 0;
/// The PC-conventional IRQ0->GSI2 override the leg's legacy
/// replacement route feeds (RTE[2] carries ISA_IRQ_VECTOR(0)).
pub const ISO_IRQ0: u8 = 0;
pub const ISO_GSI2: u32 = 2;
/// The modeled HPET's MMIO base -- matches `hpet::HPET_GPA`.
pub const HPET_ADDR: u64 = 0xFED0_0000;
/// HPET table length (ACPI HPET description table).
pub const HPET_LEN: usize = 56;
/// HPET Event Timer Block ID -- same bit story as `hpet::GEN_CAP`'s
/// low dword: vendor 0x8086, leg-rt-capable, 64-bit counter, 3
/// comparators (field = count - 1).
pub const HPET_ETBID: u32 = (0x8086 << 16) | (1 << 15) | (1 << 13) | (2 << 8);
/// HPET minimum clock tick in periodic mode (the value QEMU's HPET
/// table publishes; the field is informational on this guest).
pub const HPET_MIN_TICK: u16 = 0x80;

/// FADT `flags` bit 20 — HW_REDUCED_ACPI (ACPI 5.0+). The platform
/// keeps the reduced shape: there is no i8259 ACPI surface and the
/// IO-APIC timer route a non-reduced FADT's `check_timer` probes is
/// not emulated (clearing the flag panics the guest in
/// `setup_IO_APIC` — measured on this lane's carrier). A reduced
/// FADT still reaches S5: `acpi_sleep_state_supported` accepts it
/// once SLEEP_CONTROL and SLEEP_STATUS below carry nonzero GAS
/// addresses.
pub const FADT_HW_REDUCED: u32 = 1 << 20;
/// PM1a event block's I/O base -- the PIIX-class conventional port
/// (QEMU's piix4 pm registers live here too). ACPICA splits the
/// 4-byte block into PM1_STS at +0 and PM1_EN at +2, 16-bit each.
pub const PM1A_EVT_PORT: u32 = 0xB000;
/// PM1a event block's byte length (status + enable, 2 regs x 16 bit).
pub const PM1A_EVT_LEN: u8 = 4;
/// PM1a control block's I/O base -- the legacy SLP_TYP<<10 |
/// SLP_EN<<13 door (`acpi_hw_legacy_sleep`); the model serves it
/// though a reduced-hardware guest drives the extended door below.
pub const PM1A_CNT_PORT: u32 = 0xB004;
/// PM1a control block's byte length (one 16-bit register).
pub const PM1A_CNT_LEN: u8 = 2;
/// FADT `sleep_control_reg` GAS port (V5 extended sleep, 8-bit):
/// `acpi_hw_extended_sleep` writes `(slp_typ<<2)|SLP_EN<<5` here —
/// the door a reduced-hardware guest's orderly poweroff reaches.
pub const SLP_CTL_PORT: u32 = 0xB008;
/// FADT `sleep_status_reg` GAS port (V5, 8-bit): the guest writes
/// WAK_STS (bit0) to clear wake status before the door write.
pub const SLP_STS_PORT: u32 = 0xB00C;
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
    buf.iter()
        .fold(0u8, |a, b| a.wrapping_add(*b))
        .wrapping_neg()
}

fn put_u16(out: &mut [u8], off: usize, v: u16) {
    out[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn put_u32(out: &mut [u8], off: usize, v: u32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
/// Generic Address Structure — 12 bytes `{space_id, bit_width,
/// bit_offset, access_size, address}`; emits a SYSTEM_IO (space 1 —
/// space 0 is SYSTEM_MEMORY, which would sink the door writes into
/// guest RAM with no IO exit), 8-bit, byte-access register at `port`
/// — the exact shape the V5 sleep register pair takes
/// (w25-acpi-poweroff).
fn put_gas(out: &mut [u8], off: usize, port: u32) {
    out[off] = 1; // space_id = ACPI_ADR_SPACE_SYSTEM_IO (0 is SYSTEM_MEMORY!)
    out[off + 1] = 8; // bit_width — the V5 sleep regs are one byte
    out[off + 2] = 0; // bit_offset
    out[off + 3] = 1; // access_size = byte
    put_u64(out, off + 4, port as u64);
}
fn put_u64(out: &mut [u8], off: usize, v: u64) {
    out[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Write the common 36-byte SDT header (checksum filled last).
fn sdt_header(out: &mut [u8], sig: [u8; 4], total_len: u32, revision: u8) {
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

/// FADT rev 6.5, HW-reduced with the PM register set a reduced
/// guest's orderly S5 needs (w25-acpi-poweroff): `sci_interrupt`,
/// `ia_pc_boot_flags` (VGA absent), `flags`=HW_REDUCED, the legacy
/// PM1a event/control blocks at the PIIX-conventional bases with
/// their lengths, the V5 extended-sleep GAS pair (SLEEP_CONTROL at
/// 0xB008, SLEEP_STATUS at 0xB00C — one byte each, SYSTEM_IO), `Xdsdt`,
/// `minor_revision`. FACS/DSDT legacy pointers, PM1b/GPE/PM-TMR
/// blocks, SMI_CMD, reset GAS stay zero — absent hardware, honestly
/// absent; the legacy u32 block fields are the canonical form
/// ACPICA converts into the (zero) X_ GAS twins, so no 64-bit
/// duplicates are emitted.
pub fn emit_fadt(out: &mut [u8; FADT_LEN], dsdt_gpa: u64) {
    out.fill(0);
    sdt_header(out, *b"FACP", FADT_LEN as u32, 6);
    put_u16(out, 46, SCI_IRQ);
    put_u32(out, 56, PM1A_EVT_PORT);
    put_u32(out, 64, PM1A_CNT_PORT);
    out[88] = PM1A_EVT_LEN;
    out[89] = PM1A_CNT_LEN;
    put_u16(out, 109, IA_PC_VGA_NOT_PRESENT);
    put_u32(out, 112, FADT_HW_REDUCED);
    out[131] = 5; // minor_revision — ACPI 6.5
    put_u64(out, 140, dsdt_gpa); // Xdsdt
    // V5 sleep register pair — SYSTEM_IO GAS, 8-bit, byte access:
    // SLEEP_CONTROL is the (slp_typ<<2)|SLP_EN door, SLEEP_STATUS the
    // WAK_STS-clear target. Both addresses nonzero is what
    // `acpi_sleep_state_supported` requires on a reduced FADT.
    put_gas(out, 244, SLP_CTL_PORT);
    put_gas(out, 256, SLP_STS_PORT);
    out[9] = checksum(out);
}

/// The emitted record length for one APIC id: a type-0 Local-APIC
/// record for ids that fit the 8-bit APIC ID field -- the QEMU
/// convention -- and a type-9 Local-x2APIC record only for ids that
/// cannot appear in a type-0 (w15-exception-delivery: a type-9-only
/// table hands the guest no LAPIC record at all; with x2APIC
/// unusable under the no-IRQ-remap hypervisor shape the guest's
/// `setup_local_APIC` collapses and no tick source is ever armed).
pub fn madt_entry_len(id: u32) -> usize {
    if id <= 0xFE {
        MADT_LAPIC_ENTRY_LEN
    } else {
        X2APIC_ENTRY_LEN
    }
}

/// The whole MADT length for `x2apic_ids` -- shared by the in-place
/// emitter and `emit_all`'s slot computation.
pub fn madt_len(x2apic_ids: &[u32]) -> usize {
    MADT_FIXED_LEN
        + x2apic_ids
            .iter()
            .map(|id| madt_entry_len(*id))
            .sum::<usize>()
        + MADT_IOAPIC_ENTRY_LEN
        + MADT_ISO_ENTRY_LEN
}

/// MADT (rev 3 — first revision carrying the x2APIC subtable): LAPIC
/// address field conventional, `flags`=PCAT_COMPAT, one per-id
/// record -- type-0 Local APIC `{type 0, len 8, acpi_uid, apic_id,
/// flags=enabled}` when the id fits 8 bits, else the type-9
/// Local-x2APIC `{type 9, len 16, reserved, x2apic_id,
/// flags=enabled, acpi_uid}` -- then the w11 device records: type-1
/// I/O APIC `{IOAPIC_ID, IOAPIC_ADDR, gsi 0}` and the type-2 ISO
/// `{bus 0, IRQ0 -> GSI2, flags 0}`. `out` must hold at least
/// `madt_len(x2apic_ids)`; returns the table length.
pub fn emit_madt(out: &mut [u8], x2apic_ids: &[u32]) -> usize {
    let len = madt_len(x2apic_ids);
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
    // The I/O APIC record below is a device record, not a mode flip
    // (w11).
    let mut off = MADT_FIXED_LEN;
    for id in x2apic_ids.iter() {
        if *id <= 0xFE {
            // Type-0 Processor Local APIC `{uid, apic_id, flags}` --
            // the record `generic_processor_info` registers the BSP
            // LAPIC from; a table of only type-9s leaves the xAPIC
            // fallback with no record at all.
            t[off] = MADT_TYPE_LOCAL_APIC;
            t[off + 1] = MADT_LAPIC_ENTRY_LEN as u8;
            t[off + 2] = *id as u8; // acpi_processor_uid
            t[off + 3] = *id as u8; // apic_id
            put_u32(t, off + 4, X2APIC_ENABLED);
            off += MADT_LAPIC_ENTRY_LEN;
        } else {
            t[off] = MADT_TYPE_LOCAL_X2APIC;
            t[off + 1] = X2APIC_ENTRY_LEN as u8;
            // [off+2..off+4] reserved = 0
            put_u32(t, off + 4, *id);
            put_u32(t, off + 8, X2APIC_ENABLED);
            put_u32(t, off + 12, *id); // acpi_processor_uid = x2apic_id
            off += X2APIC_ENTRY_LEN;
        }
    }
    // w11 -- I/O APIC record {id, reserved, address, gsi_base}: the
    // part at 0xFEC0_0000 owns GSIs 0..23.
    let io = off;
    t[io] = MADT_TYPE_IO_APIC;
    t[io + 1] = MADT_IOAPIC_ENTRY_LEN as u8;
    t[io + 2] = IOAPIC_ID;
    // [io+3] reserved
    put_u32(t, io + 4, IOAPIC_ADDR);
    put_u32(t, io + 8, 0); // global system interrupt base
                           // w11 -- ISO: ISA IRQ0 rides GSI2 (the PC-conventional override
                           // the legacy-replacement HPET timer0 route targets).
    let iso = io + MADT_IOAPIC_ENTRY_LEN;
    t[iso] = MADT_TYPE_ISO;
    t[iso + 1] = MADT_ISO_ENTRY_LEN as u8;
    t[iso + 2] = 0; // bus 0 (ISA)
    t[iso + 3] = ISO_IRQ0;
    put_u32(t, iso + 4, ISO_GSI2);
    put_u16(t, iso + 8, 0); // flags -- conforming polarity/trigger
    t[9] = checksum(t);
    len
}

/// HPET description table (ACPI HPET spec): one event timer block at
/// `HPET_ADDR`, GAS memory-space descriptor, block id advertising 3
/// comparators + 64-bit counter + legacy-replacement route.
pub fn emit_hpet(out: &mut [u8; HPET_LEN]) {
    out.fill(0);
    sdt_header(out, *b"HPET", HPET_LEN as u32, 1);
    put_u32(out, 36, HPET_ETBID);
    // Generic Address Structure @40 (12 bytes): system memory, 64-bit
    // width, dword access granularity (the register file is dword-
    // oriented; the guest uses hpet_readl regardless).
    out[40] = 0; // address space: memory
    out[41] = 64; // register bit width
    out[42] = 0; // register bit offset
    out[43] = 3; // access size: dword
    put_u64(out, 44, HPET_ADDR);
    out[52] = 0; // hpet number
    put_u16(out, 53, HPET_MIN_TICK);
    out[55] = 0; // page protection: none guaranteed
    out[9] = checksum(out);
}

/// DSDT: header + the `\_SB_.PCI0` root-bridge device -- the guest's
/// ACPI PCI enumeration attaches to `PNP0A03`, claims the `_CRS`
/// windows, and scans bus 0 through the conf1 door. `crs_mem_min`
/// rewrites the last DWordMemory descriptor's floor (callers pass the
/// plan's `ram_size`): any floor below the payload's e820 reserves is
/// a lie that costs the guest the whole window. `_MAX` is rewritten
/// to `CRS_MEM_WIN_MAX` too, so the emitted descriptor is
/// self-consistent (`_MIN + _LEN - 1 == _MAX`) for every floor --
/// the template's stored 0xEFFFFFFF ceiling would otherwise
/// contradict the patched `_MIN`/`_LEN` pair (F-W19PW-REV-4).
pub fn emit_dsdt(out: &mut [u8; DSDT_LEN], crs_mem_min: u64) {
    out.fill(0);
    sdt_header(out, *b"DSDT", DSDT_LEN as u32, 2);
    out[SDT_HEADER_LEN..].copy_from_slice(&DSDT_AML);
    let body = &mut out[SDT_HEADER_LEN..];
    put_u32(body, CRS_MEM_WIN_MIN_OFF, crs_mem_min as u32);
    put_u32(
        body,
        CRS_MEM_WIN_LEN_OFF,
        (CRS_MEM_WIN_MAX + 1).saturating_sub(crs_mem_min) as u32,
    );
    put_u32(body, CRS_MEM_WIN_MAX_OFF, CRS_MEM_WIN_MAX as u32);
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
    pub hpet: u64,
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
        hpet: band_base + 0x600,
    }
}

/// Total emit: the whole table set into one image covering
/// `[0, 0x700)` of the band -- the loader copies it to `band_base`
/// verbatim. MADT is written in place so its header length/checksum
/// reflect the real record count.
pub const ACPI_IMAGE_LEN: usize = 0x700;

/// x2APIC records that fit between the MADT and DSDT slots once the
/// w11 IO-APIC/ISO records land in the same window
/// (0x500 - 0x400 = 256 B => (256 - 44 - 22) / 16 = 11 max -- one per
/// vCPU is plenty this phase).
pub const MADT_MAX_CPUS: usize = 11;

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
/// `crs_mem_min` is the guest-RAM top the PCI memory window starts at
/// (see `emit_dsdt`).
pub fn emit_all(
    image: &mut [u8; ACPI_IMAGE_LEN],
    band_base: u64,
    x2apic_ids: &[u32],
    crs_mem_min: u64,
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

    let mut xsdt = [0u8; SDT_HEADER_LEN + 24];
    let xsdt_len = emit_xsdt(&mut xsdt, &[l.fadt, l.madt, l.hpet]);
    image[0x100..0x100 + xsdt_len].copy_from_slice(&xsdt[..xsdt_len]);

    let mut fadt = [0u8; FADT_LEN];
    emit_fadt(&mut fadt, l.dsdt);
    image[0x200..0x200 + FADT_LEN].copy_from_slice(&fadt);

    // MADT in place — header length tracks `n`, not the slot.
    let madt_len = madt_len(x2apic_ids);
    emit_madt(&mut image[0x400..0x400 + madt_len], x2apic_ids);

    let mut dsdt = [0u8; DSDT_LEN];
    emit_dsdt(&mut dsdt, crs_mem_min);
    image[0x500..0x500 + DSDT_LEN].copy_from_slice(&dsdt);

    let mut hpet = [0u8; HPET_LEN];
    emit_hpet(&mut hpet);
    image[0x600..0x600 + HPET_LEN].copy_from_slice(&hpet);

    Ok(l)
}
