# rev-w25-fix-acpi-firmware -- hostile re-verification of the F-ACPI-1..8 heals

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation; every
claim recomputed against the live sources at reviewed tip
`eb4d5a78e` -- no runtime evidence claimed; this lane's claims are
git-level and source-level invariants, ledger bookkeeping, and a
paired suite run)
RUNNER:    this review -- `git` (rev-parse / diff --name-only /
           show) + full-file source reads + `cargo test
           --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
           <module>` at base `eb4d5a78e` (this lane's fork point,
           the reviewed merged tip) vs branch head.
BASE:      reviewed at merged tip `eb4d5a78e` on
           `wave1-integration` -- the fix merge `eb4d5a78e` (PR
           #764; parents `3e5ba6917` integration / `ab305f940`
           lane) is itself the integration tip; no heal commits
           sit on top.
BRANCH:    rev/w25-fix-acpi-firmware
PR:        rev-w25-fix-acpi-firmware (base wave1/integration)
VERDICT:   REVISE -- 0C / 2M / 3m / 2n (F-ACFIX-REV-1..7).
           Every named literal re-derives clean and the four
           verbatim guards are where the lane claimed; the
           findings are one Intel-side half-heal of the leaf door,
           one root/body-window gap on the SDT class gate, one
           nondisjoint `Reserved` admission that cuts both class
           rules, one order-gameable first-match precedence on
           denial-carrying signatures, one incomplete reserved-byte
           sweep inside the same MADT parser, and two minor
           residuals (sibling sentinel, recorded-policy drift).

HOSTILE METHOD: nothing trusted from the lane's own docs. The
merge's parents were re-derived (`git rev-parse eb4d5a78e^1
eb4d5a78e^2` = `3e5ba6917` / `ab305f940`), the lane window
diffed name-only, every healed site re-read in the live text,
every install-path claim re-grepped, and the reviewer's own
grenades thrown at the new code: caller census of every gated
function, unchecked-trust patterns across `kernel/src/acpi/`,
ordering under mid-registration refusal, arithmetic overflow on
each added bound, bypass doors to the same surfaces, and a live
re-derivation of `r_fix_w25_acpi_firmware`'s own census cells.
The audit defect pins (`r_audit_acpi_firmware::defect_acpi1..8`)
were read for what each anchors.

## VERIFIED (clean)

- F-ACPI-8: fadt.rs:150-152 carries verbatim
  `if pm_tmr_len != 4 {` / `return
  Err(FadtError::InvalidPmTmrLen);` -- the accept-0 leg is gone.
  PM1/GPE sibling length fields have zero consumers kernel-wide
  (grep: no `pm1`/`gpe` field reads outside fadt.rs), so the
  same-class check has no sibling to heal.
- F-ACPI-5: madt.rs TYPE_LOCAL_X2APIC arm refuses
  `read_u32(entry, 4).unwrap() == u32::MAX` via
  `MadtError::ReservedApicId` before the cpus push (:295+);
  `apic_id: read_u32(entry, 4).unwrap(),` preserved verbatim.
- F-ACPI-6: `parse_ivmd` validates nonzero length,
  `checked_add` limit, page alignment on both ends; callers bind
  `parse_ivmd(slice)?` so a bad IVMD refuses the whole IVRS
  table (fail-closed). Overlapping/duplicate IVMDs need no
  further handling: the only consumer (amd_vi.rs:123-129) logs
  each as a deny-list candidate -- deny is union-monotone, a
  repeat is inert.
- F-ACPI-3: DMAR `structures`/:157 and `rmrrs`/:190 pushes and
  IVRS `blocks`/:113 and `ivmds`/:147 pushes now `return Err`
  with the typed table error; descriptive `drhds`/`ivhds` keep
  warn+under-claim. Refusal aborts the parse, so no partially
  claimed unit list escapes.
- F-ACPI-1 named sites: `map_hpet_mmio_pages` (mm/mod.rs:338,
  also covers map_pm_mmio's PM-TMR leg at
  pre_if_pm_timer.rs:433), `map_ecam_page` (ecam.rs:338),
  `VtdRegs::extend_window` (intel_vtd.rs:1799 -- `end` is a
  byte-length semantic per its doc contract, so the
  `[base, base+end)` gate is arithmetically correct, plus the
  pre-existing `is_address_in_usable_ram` leg remains),
  `AmdRegs::map` (amd_vi.rs:583). IOAPIC/LAPIC install paths
  need no gate: the kernel dereferences the architectural
  constants (`IOAPIC_PHYS = 0xFEC0_0000`,
  `0xFEE0_0000 + DIRECT_MAP_OFFSET`), never the MADT-declared
  fields.
- F-ACPI-2 entry gate: sdt.rs:142-152 consults
  `phys_window_is_acpi_data` between the `table_phys == 0`
  skip and `read_descriptor(table_phys)`, BOOT_INFO absent ->
  false -> skip (fail closed).
- Ordering: refusal sites fire before any leaf install; AMD
  `map_domain_range` unwinds the mapped prefix on error
  (amd_vi.rs:370-403) matching the Intel unwind; MADT/DMAR/
  IVRS/FADT refusals drop the whole table struct (atomic).
- Arithmetic: every added bound is checked (`checked_mul` on
  the hpet window, `checked_add` inside both classifiers and
  in `parse_ivmd`); `phys_window_is_device_mmio` fails closed
  on `len == 0` and on `checked_add` overflow.
- `enumerate_root` still aborts the whole walk on
  `AcpiError::TableListFull` (pre-existing, fail-closed).

## FINDINGS

### F-ACFIX-REV-1 (M) -- the Intel `map_domain_page` leaf door never got the gate

The lane's own rule, verbatim: "a domain leaf must not
translate an IOVA onto a device aperture". The gate landed on
`amd_vi.rs:324` (`map_domain_page` refuses
`phys_window_is_device_mmio(hpa, PAGE_SIZE)` at :338) but the
Intel twin `kernel/src/iommu/intel_vtd.rs:801-819`
`map_domain_page` writes `slpt_leaf` entries with zero
memory-map consultation -- the only `phys_window_is_device_mmio`
in intel_vtd.rs is the `extend_window` call at :1799. Every
second-level map dispatched through `IommuManager::map_iova`
(`iommu/mod.rs:508` intel, `:518` amd) inherits the gap on the
Intel path -- which is also the only path QEMU's intel_iommu
emulation ever exercises (AMD-Vi has no IVRS on the rig). An
IOVA->device-aperture leaf still programs a device to DMA into
MMIO space. Half-heal of F-ACPI-1's leaf-door leg.
FIXED STATE: `map_domain_page` in intel_vtd.rs consults the
same classifier (or an equivalent gate) before `slpt_leaf`.

### F-ACFIX-REV-2 (M) -- the SDT class gate covers 36 bytes of each entry; the root table and every declared-length body ride ungated

`enumerate_root` gates the entry's `SDT_HEADER_LEN` window
only. Two adjacent doors stay open:
(a) the ROOT table phys -- `let root = read_descriptor(phys)?`
at sdt.rs:110 where `phys` is the firmware-controlled
`rsdp.xsdt_address`/`rsdp.rsdt_address` (rsdp.rs:44-45 reads
the fields from the RSDP body; parse_at itself is ungated) --
never passes `phys_window_is_acpi_data`; a hostile RSDP
pointing the XSDT into the device hole reaches `phys_slice`
reads during the root header-hunt, and
(b) the declared-length body -- `read_descriptor` re-reads
`phys_slice(phys, length)` (sdt.rs:88, `length <=
MAX_SDT_LEN` = 1 MiB) and `table_bytes` dereferences
`desc.length` bytes (sdt.rs:103) bounded only by
`direct_map_phys_extent` (mod.rs:240-254). A table header
parked at the end of a legit AcpiNvs/AcpiReclaimable region
passes the 36-byte gate while its declared length runs the
read window across the boundary into whatever follows,
including a device aperture. The F-ACPI-2 mechanism (extent-
only bounding) survives at both levels.
FIXED STATE: the class gate covers the root descriptor phys
and the full `desc.length` body window, not just the header.

### F-ACFIX-REV-3 (m) -- `Reserved` is nondisjoint: it admits device reads for acpi_data AND reserved-RAM writes for device_mmio

`phys_window_is_acpi_data` admits any window covered by a
`MemoryRegionKind::Reserved` region (mm/mod.rs:465-467), but
the bootloader maps every unenumerated UEFI type to `Reserved`
(bootloader/src/main.rs:357 `_ =>`), which on real firmware
covers chipset apertures -- an SDT phys inside a
Reserved-covered device window still passes the gate and the
header-hunt reads registers (F-ACPI-2's named mechanism,
conditional on map layout). Symmetrically,
`phys_window_is_device_mmio` treats every `Reserved` byte as
device aperture (mm/mod.rs:434 `Mmio | Reserved` cover):
EfiReservedMemoryType spans that are private firmware RAM
(SMRAM-class reserved regions are emitted as `Reserved`, not
`Mmio`, since they are not MemoryType::MMIO) pass the F-ACPI-1
gate and get a writable direct-map leaf -- the write-what-where
class the finding named, re-opened for the reserved-RAM
subclass. A `Reserved` region is ambiguous between "device
hole" and "sensitive reserved memory" and the classifier uses
it both ways.
FIXED STATE: `Reserved` cover admits neither class by itself
(disjoin: acpi_data requires AcpiReclaimable/AcpiNvs; device
windows require Mmio or an explicit well-known hole), or the
map records the distinction.

### F-ACFIX-REV-4 (m) -- F-ACPI-4 keeps first-copy-wins precedence on firmware-controlled order; warn-only for denial-carrying signatures

`find_table` (mod.rs:195-214) warns on duplicates then returns
the first match by enumeration order. Entry order is the XSDT
writer's order: a shadow DMAR/IVRS placed first still wins, and
for signatures that carry deny windows a chosen-first copy is
exactly the F-ACPI-3 mechanism (the silent truncation the lane
itself refused elsewhere). Warn-and-continue is also
inconsistent with the strictness the same merge applied to
reserved bytes (F-ACPI-7) -- a duplicate signature is at least
as malformed. Detection is now logged (the finding's literal
"no dup record" is discharged); the precedence remains
gameable.
FIXED STATE: a duplicate of a fence-carrying signature refuses
(or the policy carve-out is documented per signature class).

### F-ACFIX-REV-5 (m) -- the reserved-byte sweep stops inside the same parser it symmetricized

F-ACPI-7's mandate was symmetric strictness on reserved fields;
the heal checked the DMAR fixed header (dmar.rs:113-118) and
IO_APIC `entry[3]` (madt.rs:243-248) but left every other MADT
reserved field unchecked in the same `match`: TYPE_LAPIC_
ADDRESS_OVERRIDE's reserved u16 `entry[2..4]` (madt.rs:287-293,
only `address == 0` refused), TYPE_LOCAL_X2APIC's reserved u16
`entry[2..4]` (madt.rs:295+ -- the very record the F-ACPI-5 heal
edited), and TYPE_LOCAL_X2APIC_NMI's reserved bytes
`entry[9..12]` (madt.rs:316-325). The asymmetry the finding
named persists inside the same function.
FIXED STATE: each remaining MADT reserved field refuses nonzero
(or is enumerated as intentionally-carried in the parser).

### F-ACFIX-REV-6 (n) -- sibling sentinel unchecked: the xAPIC (8-bit) arm accepts `0xFF`

The u32::MAX guard covers TYPE_LOCAL_X2APIC only; the
TYPE_LOCAL_APIC arm pushes `apic_id: entry[3] as u32`
(madt.rs:233) with no sentinel check -- `0xFF` is the per-spec
not-usable APIC id for the xAPIC id space, and a record naming
it mints a boot candidate the INIT-SIPI sequence targets, the
same defect class on the sibling arm.
FIXED STATE: TYPE_LOCAL_APIC refuses apic_id `0xFF` (or the
spec carve-out is documented).

### F-ACFIX-REV-7 (n) -- recorded policy drifts from the code on two points

(a) FIX doc/sidecar claim "Descriptive caps (`drhds`/`ivhds`)
keep warn+under-claim", but the outer `structures`/`blocks`
list refuses BEFORE record classification (dmar.rs:157-164,
ivrs.rs:113-120): a DRHD/IVHD arriving as the 33rd outer entry
refuses the whole table. The behavior is correctly fail-closed;
the recorded boundary is wrong.
(b) the fix sidecar claims "dd_enable keeps the deltadump
exemption by design" (F-ACPI-2 scope line) -- no `dd_enable` or
deltadump machinery exists anywhere in the tree (zero grep hits
across kernel/src, bootloader/, shared/, tools/); the exemption
is unverifiable as recorded.
FIXED STATE: the records describe the actual refusal boundary
and drop the nonexistent exemption.

## GATE TAILS

Recorded verbatim in
`kernel/logs/solo-integration/rev-w25-fix-acpi-firmware.cmd.txt`
(GATES section) + `kernel/logs/rev-w25-fix-acpi-firmware/`:
own module `cargo test --lib r_rev_w25_fix_acpi_firmware` tail,
the paired base/head suite logs + failed lists + comm diffs,
and `bash tools/check-abi-freeze.sh`.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs`
carries `defect_m_w25acfix_rev1..rev5` + `defect_n_w25acfix_rev6`
+ `defect_n_w25acfix_rev7` asserting the FIXED states above
(expected-red until a corr leg / integrator heal lands), plus
green re-derivation pins for the verified claims (merge
identity, per-heal shape + ordering, coverage census of the
gated install paths, atomicity/unwind literals, census cells,
bookkeeping).

## Corrective addendum (corr-w25-acfix-rev)

Heal lane `corr-w25-acfix-rev` (off `wave1/integration` tip
`bcea25d85`, the merge of the rev lane's own PR #768) closed all
seven OPEN findings. This addendum is append-only; the findings
text above is unchanged.

| id | status | closure |
|----|--------|---------|
| F-ACFIX-REV-1 | CLOSED | `kernel/src/iommu/intel_vtd.rs` `map_domain_page` consults `crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, hpa.0, PAGE_SIZE)` before `slpt_leaf` -- verbatim the amd_vi twin's gate; `BOOT_INFO` absent refuses `IommuError::AddressOverflow` (fail closed). |
| F-ACFIX-REV-2 | CLOSED | `kernel/src/acpi/sdt.rs` `enumerate_root` gates the firmware-controlled root table phys (`phys`+`SDT_HEADER_LEN`) through `phys_window_is_acpi_data` before `read_descriptor(phys)`; `read_descriptor` gates the declared-length body extent `phys`+`length` before `phys_slice`, so a tail-parked header cannot read across a region boundary. |
| F-ACFIX-REV-3 | CLOSED | `kernel/src/mm/mod.rs` `phys_window_is_acpi_data` drops `Reserved` from its cover set; Reserved now admits the device-mmio class only -- the two classifiers are disjoint, with the device-side carve-out documented on `phys_window_is_device_mmio`. |
| F-ACFIX-REV-4 | CLOSED | `kernel/src/acpi/mod.rs` `find_table` returns `Result<Option<SdtDescriptor>, AcpiError>`; a duplicate of a fence-carrying signature (DMAR or IVRS) returns `Err(AcpiError::InvalidSdt)` while descriptive signatures keep warn + first-match. |
| F-ACFIX-REV-5 | CLOSED | `kernel/src/acpi/madt.rs` reserved-byte sweep completed symmetric: TYPE_LAPIC_ADDRESS_OVERRIDE `entry[2..4]`, TYPE_LOCAL_X2APIC `entry[2..4]`, and TYPE_LOCAL_X2APIC_NMI `entry[9..12]` each refuse nonzero via `MadtError::ReservedByteNonzero { kind }`. |
| F-ACFIX-REV-6 | CLOSED | TYPE_LOCAL_APIC refuses `entry[3] == 0xFF` via `MadtError::ReservedApicId { apic_id: 0xFF }` before the `cpus` push -- the xAPIC not-usable sentinel can no longer mint a boot candidate. |
| F-ACFIX-REV-7 | CLOSED | `docs/tracku/FIX_W25_ACPI_FIRMWARE.md` F-ACPI-3 paragraph re-recorded: the outer `structures`/`blocks` list cap refuses the whole table BEFORE record classification; warn+under-claim describes the inner descriptive (`drhds`/`ivhds`) lists only. `kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt` drops the nonexistent `dd_enable`/deltadump claim and re-records the corrected scope. |

Defect pins: `defect_m_w25acfix_rev1_intel_leaf_gate_missing`,
`defect_m_w25acfix_rev2_root_and_body_ungated`,
`defect_m_w25acfix_rev3_reserved_nondisjoint`,
`defect_m_w25acfix_rev4_dup_first_match_gamed`,
`defect_m_w25acfix_rev5_madt_reserved_fields_open`,
`defect_n_w25acfix_rev6_xapic_ff_sentinel`,
`defect_n_w25acfix_rev7_recorded_policy_drift` in
`kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs`
(frozen, unedited) assert the healed literals and flip green on
this lane. The corr pin
`kernel/tests/r01a-host/src/r_corr_w25_acfix_rev.rs` re-derives
every healed literal verbatim plus the bookkeeping admits.
