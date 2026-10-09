# FIX lane `w25-fix-acpi-firmware` -- F-ACPI-1..8

Branch `lane/w25-fix-acpi-firmware`, cut at
`origin/wave1-integration` tip
`88370ea46c05dcbcba2ef31a384f4bd24218de9f` (integrator merge
tip two merges past the w25-audit-acpi-firmware record lane;
the lane was originally cut at `7c714b46e` and union-resolved
chronologically onto this tip). Heals
the eight findings of `w25-audit-acpi-firmware`
(`docs/tracku/AUDIT_ACPI_FIRMWARE_W1.md`, merged PR #760;
ledger rows F-ACPI-1..8 in `docs/tracku/AUDIT_FINDINGS.md` --
rows left OPEN for the integrator to flip).

Scoped grant: `kernel/src/acpi/*` + the MMIO install paths
`kernel/src/mm/mod.rs`, `kernel/src/pci/ecam.rs`,
`kernel/src/iommu/{intel_vtd,amd_vi}.rs`. ZERO other
`kernel/src` production bytes; zero audit-pin re-aims (the
audit module's defect needles flip red on the heals where
their anchors overlap the heal -- flip map below). Evidence
`kernel/logs/fix-w25-acpi-firmware/`; sidecar
`kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt`;
pin module
`kernel/tests/r01a-host/src/r_fix_w25_acpi_firmware.rs` (14
tests).

## F-ACPI-1 (m) -- firmware MMIO bases map WRITABLE with no memory-map gate

**Defect.** HPET GAS, MCFG base, DMAR DRHD `register_base`,
IVRS IVHD `iommu_base`, and the FADT SystemMemory PM-TMR
address each reached a WRITABLE direct-map leaf with only
alignment checks. `phys_slice` bounds the table READ extent;
nothing bounds what a malicious or buggy firmware may name --
a base over kernel RAM, the initrd, or the framebuffer is a
write-what-where through the kernel's own NC|WT|W alias.

**Heal.** One shared gate, `mm::phys_window_is_device_mmio`
(`kernel/src/mm/mod.rs`), consulted at every install path:

* `map_hpet_mmio_pages` -- covers the HPET GAS base AND the
  FADT SystemMemory PM-TMR leg (which rides `map_pm_mmio` ->
  `map_hpet_mmio_pages`).
* `map_ecam_page` -- the MCFG-declared ECAM base, refused as
  `PciError::EcamOverflow` (permanent firmware malformedness,
  not the retryable `EcamTransient`).
* `VtdRegs::extend_window` -- the DRHD `register_base` window,
  refused as `IommuError::InvalidAcpiTable` before the page
  loop.
* `AmdRegs::map` -- the IVHD `iommu_base` 4-page window,
  refused as `IommuError::InvalidAcpiTable`; this path had no
  RAM-overlap or map-region check at all (VT-d carried
  `is_address_in_usable_ram`, AMD-Vi carried nothing).
* `map_domain_page` (amd_vi) -- defense in depth on the
  second-level door: a domain leaf must not translate an
  IOVA onto a device aperture.

The gate's rule: (1) any overlap with a RAM-class
`memory_map` region -- Usable, BootloaderReclaimable,
KernelAndModules, AcpiReclaimable, AcpiNvs, Framebuffer --
refuses unconditionally (bootloader `reserved_ranges`, the
kernel image, stack, and initrd all sit inside those
classes); (2) otherwise a single Mmio or Reserved region
must contain the whole window, OR the window must sit inside
a well-known architectural device hole --
`0xB000_0000..0xC000_0000` (i440fx ECAM) or
`0xE000_0000..0x1_0000_0000` (the q35-class hole carrying
ECAM/LAPIC/IOAPIC/HPET/VT-d/AMD-Vi windows, which firmware
maps do not always enumerate). Unlisted whitespace refuses;
`BOOT_INFO` absent refuses. QEMU/OVMF place every real
device aperture inside Reserved regions or the listed holes,
so conformant firmware passes.

## F-ACPI-2 (n) -- SDT entry phys extent-only bounded

**Defect.** `enumerate_root` bound each entry phys only by
`direct_map_phys_extent` (~4 GiB): an entry pointing into
the LAPIC/IOAPIC/HPET/ECAM hole read real device registers
while header-hunting, and a hostile XSDT could park a
checksum-valid fake table in Usable RAM.

**Heal.** `mm::phys_window_is_acpi_data` requires the
SDT-header window to be contained in one
AcpiReclaimable/AcpiNvs region (corr-w25-acfix-rev,
F-ACFIX-REV-3: `Reserved` moved out of this class -- the
bootloader maps every unenumerated UEFI type to Reserved,
which covers chipset apertures on real firmware; the class
now stays disjoint from the device-mmio class, which keeps
Reserved as its documented carve-out); the gate sits
between the `table_phys == 0` skip and `read_descriptor`
inside `enumerate_root`. A refused phys skips its entry
(serial-noted) -- one bogus pointer cannot sink the walk;
`BOOT_INFO` absent skips all entries (fail closed).
Corr addendum: F-ACFIX-REV-2 gates the root table phys
(the firmware-controlled rsdp address) before
`read_descriptor`, and gates the declared-length body
extent `phys`+`length` inside `read_descriptor` so a
tail-parked header cannot read across a region boundary.

## F-ACPI-3 (n) -- cap truncation drops denial-carrying records

**Defect.** DMAR `structures` >32 and IVRS `blocks` >32 broke
the walk with a serial warn: a tail RMRR/IVMD would never
register its deny window while the device it fenced stayed
claimed by an earlier include-all unit.

**Heal.** Denial-carrying caps refuse: the DMAR structures
list and `rmrrs` list return `Err(AcpiError::InvalidDmar)`
on overflow; the IVRS `blocks` list and `ivmds` list return
`Err(AcpiError::InvalidIvrs)`.
Corr addendum (F-ACFIX-REV-7): the outer `structures`/
`blocks` list cap is itself denial-carrying and refuses the
whole table BEFORE record classification -- the
warn+under-claim boundary applies only to the inner
descriptive (`drhds`/`ivhds`) lists, which keep
warn+under-claim: dropping a discovered unit under-claims
coverage, which is already fail-closed. The MCFG entries
and device-scope caps were enumerated as under-claim-only
and are unchanged.

## F-ACPI-4 (n) -- find_table first-match collapses duplicates

**Defect.** Duplicate same-signature entries (dup
FACP/HPET/MCFG segment) silently collapsed to the first
match with no record.

**Heal.** `find_table` scans for same-signature entries and
serial-warns every shadowed duplicate with its phys, then
returns the first match unchanged -- detection and
disclosure without altering precedence semantics any caller
relies on.
Corr addendum (F-ACFIX-REV-4): first-match precedence is
gameable for a signature carrying deny windows -- a shadow
DMAR/IVRS placed first by the XSDT writer wins while the
real table's RMRR/IVMD fences never register. A duplicate
of a fence-carrying signature (DMAR or IVRS) now refuses
the whole probe (`Err(AcpiError::InvalidSdt)`); descriptive
signatures keep warn + first-match. `find_table` returns
`Result<Option<SdtDescriptor>, AcpiError>`.

## F-ACPI-5 (n) -- x2APIC reserved APIC id accepted

**Defect.** A TYPE_LOCAL_X2APIC record with APIC id
`0xFFFF_FFFF` (the spec's not-present sentinel) parsed
verbatim and, with Enabled set, minted a boot candidate the
INIT-SIPI sequence would target.

**Heal.** The arm refuses `u32::MAX` with a new
`MadtError::ReservedApicId { apic_id }` arm, before the
`cpus` push; the verbatim field-read line is preserved.

## F-ACPI-6 (n) -- IVMD memory window unvalidated

**Defect.** `parse_ivmd` read `memory_base`/`memory_length`
with no validation (zero-length, wrap, and misaligned all
parsed) while the DMAR RMRR parser at least refuses
base > limit; the consumer registers each IVMD as a
deny-list candidate, so a bad window authors a wrong DMA
fence.

**Heal.** `parse_ivmd` mirrors the RMRR gates: nonzero
length, `checked_add` limit, page alignment on both ends
(`memory_base % PAGE_SIZE == 0` and the derived limit
page-aligned). Violations return `Err(AcpiError::InvalidIvrs)`.

## F-ACPI-7 (n) -- reserved bytes checked asymmetrically

**Defect.** The DMAR parser refused nonzero scope reserved
bytes but never examined the fixed header's own 10 reserved
bytes; the IO_APIC entry's reserved byte `entry[3]` was
unchecked.

**Heal.** `dmar::parse` sweeps
`bytes[SDT_HEADER_LEN + 2..DMAR_HEADER_LEN]` and refuses
nonzero with `InvalidDmar`; the TYPE_IO_APIC arm refuses
`entry[3] != 0` with a new
`MadtError::ReservedByteNonzero { kind }` arm before the
push.

## F-ACPI-8 (n) -- pm_tmr_len == 0 with a present block

**Defect.** `pm_tmr_len != 0 && pm_tmr_len != 4` accepted a
zero declared width while PM_TMR_BLK could still be present
-- an inconsistent descriptor frozen verbatim.

**Heal.** The accept-0 leg is deleted: `pm_tmr_len != 4`
refuses with `FadtError::InvalidPmTmrLen`, so a present
block with a zero declared length can no longer parse. The
short-table default of 4 (pre-PM_TMR_LEN FADTs) is
preserved.

## Flip map (expected-red)

Verified against `kernel/logs/fix-w25-acpi-firmware/
audit-flip-tail.log` at the rebased lane head.

* `r_audit_acpi_firmware::defective_sites_verbatim_at_pin`
  -- flips red: the pinned `pm_tmr_len != 0 && pm_tmr_len
  != 4` literal is gone by design (F-ACPI-8). Every other
  pinned literal (signatures, alignment checks, cap-push
  expressions, `.find(|entry| entry.signature ==
  signature)`, `if table_phys == 0`, the x2APIC field
  line) is preserved verbatim inside the same pin.
* `r_audit_acpi_firmware::lexical_spine_recount` +
  `census_re_derived_at_pin_point` -- flip on the added
  heal lines and rows/decl (pre-fix censuses by design).
* `r_pci_audit1` A-5 -- asserts the healed
  `pm_tmr_len!=0&&pm_tmr_len!=4` literal (that audit
  recorded the tolerance as conformant); flips red,
  integrator re-aims.
* TIP-CARRIED, not this lane's flip: `r_audit_acpi_firmware
  ::lane_records_admitted` -- the `"r_audit_acpi_firmware"`
  MODS seat is present at `7c714b46e` but absent on
  `88370ea46` (dropped inside the corr/vmexit merge
  window, upstream of this lane). Disclosed, not healed
  here: re-adding an audit lane's MODS admit is a foreign
  record edit outside this lane's grant -- integrator
  junction duty.
* `defect_acpi1..8_at_pin` stay GREEN by design -- the
  defect-window needles are anchors on the sites, and
  every anchor is preserved (the heal adds code next to
  them, not over them).

## Gates

* `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib r_fix_w25_acpi_firmware` -- 14 tests green.
* `cargo check -p veridian-kernel --target
  x86_64-unknown-none` (default features).
* `cargo check -p veridian-kernel --target
  x86_64-unknown-none --features
  pci-program,r02b-i3af0-hpet,r02b-i3af0w-pm-timer` -- the
  cfg'd heal sites (map_hpet_mmio_pages, extend_window,
  AmdRegs::map, map_domain_page) are invisible to the bare
  check, so the feature leg is authoritative for them.
* `bash tools/check-abi-freeze.sh`.
* `rustfmt --edition 2021` on the pin file.
* US-ASCII on every authored file.
