# CORR-W25-ACFIX-REV -- corrective heals for rev-w25-fix-acpi-firmware

Lane `corr-w25-acfix-rev`, branched off `origin/wave1/integration`
tip `bcea25d85` (the merge of the review lane's own PR #768). Base
branch `wave1/integration`. Host pin
`kernel/tests/r01a-host/src/r_corr_w25_acfix_rev.rs`; review doc
`docs/tracku/reviews/w25-fix-acpi-firmware.md` carries the
append-only `## Corrective addendum (corr-w25-acfix-rev)`.

The rev lane's seven defect fns
(`defect_m_w25acfix_rev1`..`defect_m_w25acfix_rev5`,
`defect_n_w25acfix_rev6`, `defect_n_w25acfix_rev7` in
`kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs`)
assert the healed literals and are expected-green on this lane;
the rev pin file is unedited.

## F-ACFIX-REV-1 (M) -- Intel map_domain_page writes ungated leaves

**Heal.** `kernel/src/iommu/intel_vtd.rs` `map_domain_page` loads
`crate::BOOT_INFO` (absent => `IommuError::AddressOverflow`, fail
closed) and consults
`crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, hpa.0, PAGE_SIZE)`
before `slpt_leaf` -- the identical consult the amd_vi twin's
`map_domain_page` carries. The `slpt_leaf(manager, root, iova.0, aw)?`,
`encode_slpt_leaf_entry(hpa.0, perms.read, perms.write)` and
`write_volatile(leaf, entry)` literals are preserved verbatim.

## F-ACFIX-REV-2 (M) -- SDT class gate covers only entry headers

**Heal.** Two doors closed in `kernel/src/acpi/sdt.rs`:
(a) `enumerate_root` gates the root table phys -- firmware-controlled
`rsdp.xsdt_address`/`rsdt_address`, no XSDT entry -- through
`phys_window_is_acpi_data` over `phys`+`SDT_HEADER_LEN` before
`read_descriptor(phys)`; refusal is `Err(InvalidSdt)` (the XSDT leg
then falls back to RSDT in `discover_tables`);
(b) `read_descriptor` gates the declared-length body extent
`phys`+`length` (post `length <= MAX_SDT_LEN` bounds) before
`phys_slice`, so a header parked at a region's tail can no longer
run the read window into a device aperture. `BOOT_INFO` absent =>
false => refuse (fail closed).

## F-ACFIX-REV-3 (m) -- Reserved class nondisjoint

**Heal.** `kernel/src/mm/mod.rs` `phys_window_is_acpi_data` drops
`MemoryRegionKind::Reserved` from its cover set (admission now
requires `AcpiReclaimable`/`AcpiNvs`). `Reserved` belongs solely to
the device-mmio class -- documented as the device-side carve-out on
`phys_window_is_device_mmio` (real firmware reports chipset
apertures as EfiReservedMemoryType; the bootloader maps every
unenumerated UEFI type to Reserved). The classifiers are disjoint:
a phys window is ACPI data OR device mmio OR neither, never both.
Host mirror `kernel/tests/r01a-host/src/lib.rs` `pub mod
mm::phys_window_is_acpi_data` updated rule-identically.

## F-ACFIX-REV-4 (m) -- find_table first-match gameable

**Heal.** `kernel/src/acpi/mod.rs` `find_table` returns
`Result<Option<SdtDescriptor>, AcpiError>`; a duplicate of a
fence-carrying signature (DMAR or IVRS -- the signatures whose
parsed output authors deny windows) returns
`Err(AcpiError::InvalidSdt)` and sinks the whole probe.
Descriptive signatures keep the serial-warn + first-match
precedence unchanged; the
`.find(|entry| entry.signature == signature)` literal and the
`duplicate signature {} phys={:#x} shadowed by first match` warn
are preserved verbatim.

## F-ACFIX-REV-5 (m) -- MADT reserved-byte sweep asymmetric

**Heal.** `kernel/src/acpi/madt.rs` checks the three remaining
reserved fields with the same `MadtError::ReservedByteNonzero { kind }`
refusal the neighboring fields already carry:
TYPE_LAPIC_ADDRESS_OVERRIDE `entry[2..4]` (u16),
TYPE_LOCAL_X2APIC `entry[2..4]` (u16),
TYPE_LOCAL_X2APIC_NMI `entry[9..12]`.

## F-ACFIX-REV-6 (n) -- xAPIC 0xFF sentinel accepted

**Heal.** TYPE_LOCAL_APIC refuses `entry[3] == 0xFF` via
`MadtError::ReservedApicId { apic_id: 0xFF }` before the `cpus`
push -- same defect class as the x2APIC `u32::MAX` arm.

## F-ACFIX-REV-7 (n) -- recorded policy drift

**Heal.** `docs/tracku/FIX_W25_ACPI_FIRMWARE.md` F-ACPI-3
paragraph re-recorded: the outer `structures`/`blocks` list cap
refuses the whole table BEFORE record classification;
warn+under-claim describes only the inner descriptive
(`drhds`/`ivhds`) lists. F-ACPI-2/F-ACPI-4 paragraphs updated for
the F-3/F-4 heals they now contradict.
`kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt` drops
the nonexistent `dd_enable` deltadump claim and re-records the
corrected scope lines.

## Re-aims and expected-red

Tagged `/* Re-aim (corr-w25-acfix-rev): ... */` edits in
`kernel/tests/r01a-host/src/r_fix_w25_acpi_firmware.rs`:
`fix_acpi2_sdt_entry_class_gated` drops the `Reserved` needle on
the acpi-data helper window (asserted on the device gate by
fix_acpi1) and retargets the per-entry gate occurrence (the first
`phys_window_is_acpi_data` in `enumerate_root` now names the
F-ACFIX-REV-2 root gate).

Tagged `/* Re-aim (corr-w25-acfix-rev): ... */` in
`docs/verification/interrupt_projection.py`: the projection
extracts `map_domain_page` verbatim into a stub crate, so the
healed Intel consult needs a matching stub model -- root-level
`mod mm` (`MemoryMap` + `phys_window_is_device_mmio` admitting
nothing), `BootInfo`/`static BOOT_INFO`, `PAGE_SIZE` in
`mod native_mapper`, and the `IommuError::AddressOverflow`
variant. The stub gate admits every hpa, so the extracted encode
behaviour is unchanged and all `r_w25_iommu2_fixes` +
`r_ext_iommu_dma` products pins stay green.

Expected-red collateral (pin-name classification, not counted as
regressions): the rev pin's `rev_census_cells_rederived` family
(ROWS/DECLS/DEFECT_SITES/KERNEL_LOC constants re-derived at the
frozen merge point) and any sibling scope/census pins pinned at
pre-heal literals.

## Bookkeeping

- `TRACK-U-NATIVE-USERLAND.md` +1 END row `| corr-w25-acfix-rev |`
- `kernel/tests/r01a-host/src/lib.rs`: sorted MODS seat, ROWS seat
  pair-adjacent to the review row, END decl `pub mod
  r_corr_w25_acfix_rev;`
- `.gitignore`: `!kernel/logs/corr-w25-acfix-rev/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/corr-w25-acfix-rev.cmd.txt`
- Sidecar `kernel/logs/solo-integration/corr-w25-acfix-rev.cmd.txt`;
  evidence `kernel/logs/corr-w25-acfix-rev/`
- US-ASCII authored files; `bash tools/check-abi-freeze.sh` PASS
