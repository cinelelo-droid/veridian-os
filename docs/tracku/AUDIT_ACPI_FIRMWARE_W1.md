# AUDIT: ACPI / firmware-table ingestion (w25-audit-acpi-firmware)

- Lane: `w25-audit-acpi-firmware` (`lane/w25-audit-acpi-firmware`)
- Base: `wave1/integration` @ `f290658c5` (pin SHA `f290658c5`)
- Scope: `kernel/src/acpi/*` (9 files) plus every consumer spine that
  turns table fields into MMIO addresses, IRQ routes, or CPU/APIC
  identities -- 21 files / 18,157 lines deep-walked; adjacent adapter
  and arch modules enumerated only (~42,700 lines).
- Method: static read-only. No hypothesis-as-bug: every finding cites
  a file:line on the pinned tip and walks a concrete mechanism chain.
- Input reality: every byte examined is supplied by firmware before
  any attestation exists; a compromised or buggy firmware is a real
  adversary on this class of OS. Findings are marked explicitly where
  they are conditional on hostile/buggy firmware versus real-hardware
  behavior that cannot be observed from source.
- Verdict: `0C / 0M / 1m / 7n`

| Sev | Meaning |
|-----|---------|
| C   | exploitable under normal operation |
| M   | exploitable under plausible conditions / a security gate that does not gate |
| m   | latent defect: hostile- or buggy-input conditional |
| n   | nit / record-level |

## F-ACPI-1 -- m: firmware-declared MMIO bases reach WRITABLE direct-map leaves with no memory-map or ownership gate

**Site:** five legs share one missing check.
`kernel/src/acpi/hpet.rs:159-178` (GAS `physical_address` -- format-only
bounds) -> `kernel/src/arch/x86_64/pre_if_hpet.rs:691` `map_hpet_mmio` ->
`kernel/src/mm/mod.rs:318` `map_hpet_mmio_pages` (installs
PRESENT|WRITABLE|NO_CACHE|WRITE_THROUGH|NO_EXECUTE at
`DIRECT_MAP_OFFSET + phys`); `hpet_temp_enable` then performs volatile
WRITES (CFG_ENABLE_CNF) through that alias.
`kernel/src/acpi/mcfg.rs:59-68,101` (`base_address` -- no zero check, no
region check) -> `kernel/src/pci/ecam.rs:288` `config_phys` ->
`map_ecam_page` (`ecam.rs:328-355`, same WRITABLE flag set); writes flow
through `write_config_u32` and `door_cfg_write_command` (PCI_COMMAND
RMW).
`kernel/src/acpi/dmar.rs:160-163,220` (DRHD `register_base`) ->
`kernel/src/iommu/intel_vtd.rs:62` (alignment-only) ->
`VtdRegs::map`/`extend_window` (`intel_vtd.rs:1790-1844`) volatile
r32/w32/w64 incl. GCMD writes.
`kernel/src/acpi/ivrs.rs:176-187` (IVHD `iommu_base`) ->
`kernel/src/iommu/amd_vi.rs:50-56` (alignment-only) ->
`AmdViRegs::map` (`amd_vi.rs:571-590`, WRITABLE).
`kernel/src/acpi/fadt.rs` X_PM_TMR_BLK SystemMemory `address` ->
`kernel/src/arch/x86_64/pre_if_pm_timer.rs:421-448` `map_pm_mmio` ->
`map_hpet_mmio_pages` (read-only use, but the shared primitive already
installs the writable leaf).

**Mechanism chain:** table bytes pass signature + length + checksum
gates (all present and correct); the extracted phys address then goes
through alignment / 52-bit / nonzero representability checks only --
nowhere on the path does anything ask whether the phys span is device
aperture per the boot memory map. `phys_slice` bounds the *table read*
against `direct_map_phys_extent()` (F-BOOT-1-11), but nothing bounds
the *register windows those tables name*. The deny-list machinery that
already exists for device-authored BAR windows (`register_phys_deny`,
F-PCI-3) is never consulted on the firmware->map path.

**Failure sequence:** (hostile or buggy firmware) ship an HPET whose
GAS `physical_address` equals the kernel image's phys range -> parse
succeeds -> `map_hpet_mmio` installs a cache-disabled writable alias of
kernel text -> `hpet_temp_enable` performs a volatile
`config | CFG_ENABLE_CNF` write at the base -> kernel memory
corruption under the kernel's own mapping. Equivalent chains: an MCFG
`base_address` over kernel RAM makes endpoint enumeration read kernel
bytes as "config space" and makes every `write_config_u32` a
kernel-memory write; a DRHD `register_base` over RAM makes the VT-d
bring-up's GCMD/status writes land on kernel memory; a FADT
SystemMemory PM-TMR block over RAM reads kernel bytes as a timer.
A firmware-supplied MMIO base inside kernel memory or over a device the
kernel already owns is a write-what-where.

**Conditional-on-input note:** conditional on hostile or buggy firmware
-- explicitly inside this audit's adversary model. On real hardware
today every observed base is a legitimate MMIO-hole address, so the
gap is latent, not live; nothing real-hardware-visible is wrong.

**Fix direction:** one shared gate, e.g.
`acpi::phys_window_is_device(phys, len)` (or mm-side
`assert_device_window`), consulting the boot memory map: accept spans
inside `Mmio`/`Reserved` (or a small whitelist of well-known LAPIC/
IOAPIC/HPET/ECAM-hole spans) and refuse `Usable`, kernel image/stack,
initrd, ACPI reclaim/NVS, framebuffer overlaps. Call it in the map
paths (`map_hpet_mmio_pages`, `map_ecam_page`, `VtdRegs::map`,
`AmdViRegs::map`) or freeze descriptors through it once in `probe()`.
This is the kernel-side complement of OPEN `F-UR-REV-1` (the slot-20
foreign-untyped admission residual) -- same root cause, distinct
mechanism, both need the map-side check.

## F-ACPI-2 -- n: XSDT/RSDT entry phys bounded only by the direct-map extent, not by region class

**Site:** `kernel/src/acpi/mod.rs` `phys_slice` (the F-BOOT-1-11 extent
bound) + `kernel/src/acpi/sdt.rs` `enumerate_root` per-entry
`read_descriptor`.

**Mechanism chain:** an SDT entry phys survives iff `phys+len <=
direct_map_phys_extent()`. The extent is `calculate_total_physical`
rounded up to whole GiB, so on hosts with >= ~4 GiB of RAM the
direct-map extent covers the low PCI hole -- LAPIC 0xFEE00000, IOAPIC
0xFEC00000, HPET 0xFED00000, ECAM windows. A table phys naming the hole
makes the kernel issue real device-register reads through the direct
map while header-hunting; reads are mostly benign but clear-on-read /
status-affecting registers exist on real hardware. Separately -- and
this is the hostile-firmware leg -- an XSDT can park checksum-valid
fake descriptors inside `Usable` RAM (the checksum covers attacker-
written bytes, so signature+length+checksum all pass) and feed crafted
table contents into F-ACPI-1's map path.

**Failure sequence:** XSDT entry -> phys inside a Usable-RAM page the
firmware controls -> `read_descriptor` validates the fake table's own
checksum (passes, the firmware computed it) -> downstream consumers
trust fabricated fields.

**Conditional-on-input note:** the fake-table leg requires hostile
firmware; the MMIO-hole leg requires only a large-RAM host plus a
buggy table pointer (plausible firmware bug, not just malice).

**Fix direction:** bound SDT entry phys to regions whose memory-map
kind is ACPI data (AcpiReclaimable/AcpiNvs/Reserved) -- same helper as
F-ACPI-1, applied at `enumerate_root` entry time.

## F-ACPI-3 -- n: capacity truncation is silent, and in DMAR/IVRS it drops denial-carrying records

**Site:** `kernel/src/acpi/dmar.rs:148-153` (`structures` cap 32 ->
`break` abandons the entire tail), `kernel/src/acpi/ivrs.rs:112-117`
(`blocks` cap 32 -> `break`), `kernel/src/acpi/mcfg.rs:95-99`
(`entries` cap 8 -> `break`), plus DRHD scopes > 16 and IVHD device
entries > 32 breaks (`dmar.rs:329,357` `ivrs.rs:275`).

**Mechanism chain:** every cap break is a serial-line warn plus
silent truncation. For MCFG/scopes/entries the direction is
under-claim -- buses or scopes beyond the cap resolve as absent, and
absent resolves fail-closed (MissingMcfg / no scope). But RMRR and
IVMD records carry *denials*: each RMRR is registered as a deny-list
window for device assignment (`intel_vtd.rs:124-131`), each IVMD is
preserved as a deny-list candidate (`amd_vi.rs:122-129`). A DRHD/IVHD
record count that pushes an RMRR/IVMD past the cap means the denial
is never registered while the device it covered is still claimed by
an earlier include-all unit -- the device gets normal translation
instead of the required legacy-window handling. The one place the
truncation direction can open rather than close.

**Failure sequence:** firmware table with >32 DMAR structures, last
being an RMRR for device X -> walk breaks at 32 -> X is claimed by an
earlier include-all DRHD -> X joins a normal DMA domain with no
record of the reserved window it needed.

**Conditional-on-input note:** conditional on firmware emitting
over-capacity tables -- a malformed/oversized-firmware condition,
latent on real hardware.

**Fix direction:** refuse the table (typed error) when a
denial-carrying record (RMRR/IVMD) would be truncated; keep
under-claim semantics for purely descriptive records, or fail the
whole table on any cap exceed for uniformity.

## F-ACPI-4 -- n: `find_table` is first-match; duplicate signature entries silently collapse

**Site:** `kernel/src/acpi/mod.rs` `find_table` (first signature match
wins) over `discover_tables`' enumerated list.

**Mechanism chain:** XSDT enumeration validates each entry
independently; two entries bearing the same signature (a duplicated
FACP, a second HPET, a second MCFG describing a different segment
group) both parse and both enter the table list. `find_table` returns
the first; the second is dropped without a duplicate record, a warn,
or an error. Two different-content same-signature tables are
spec-legal only for a couple of signature types; for FACP/APIC/HPET a
duplicate indicates buggy firmware, and which copy wins is silently
position-dependent.

**Failure sequence:** firmware emits FACP twice (or XSDT lists the
same phys twice) -> first wins, second silently ignored -> no record
the duplication ever happened; content differences (e.g. a second
MCFG's extra segment) vanish.

**Conditional-on-input note:** buggy-firmware conditional; record-level
since first-match is deterministic.

**Fix direction:** detect duplicates in `discover_tables` (or at
`find_table` use sites): warn with both phys values, or refuse same-
signature pairs that differ in content hash.

## F-ACPI-5 -- n: x2APIC reserved ID 0xFFFFFFFF accepted as a boot candidate

**Site:** `kernel/src/acpi/madt.rs:281-293` (TYPE_LOCAL_X2APIC record:
`apic_id` taken verbatim, no reserved-sentinel check), consumed by
`normalize` (`madt.rs:322-414`) where `Enabled` records become boot
candidates.

**Mechanism chain:** the ACPI spec marks x2APIC ID 0xFFFFFFFF reserved;
the record is accepted into `cpus`, uniqueness-checks pass (it is
unique), and if the firmware sets its Enabled flag the deterministic
selection can pick it as a secondary CPU -> INIT-SIPI aimed at the
reserved/broadcast-space APIC id. The xAPIC path's u8 id 0xFF is
broadcast-adjacent too but weaker (0xFF is a legal id on some
hardware).

**Failure sequence:** buggy firmware emits an Enabled x2APIC record
with id 0xFFFFFFFF -> selected as an AP -> SIPI sequence targets an
unroutable/broadcast destination -> AP bring-up failure or errant IPI
delivery.

**Conditional-on-input note:** buggy-firmware conditional; real
firmware does not emit the sentinel.

**Fix direction:** refuse `apic_id == u32::MAX` (and, if desired,
`u8::MAX` on the xAPIC path) at parse; a `Reserved`-class MadtError
arm keeps it typed.

## F-ACPI-6 -- n: IVMD base/length fields are unvalidated

**Site:** `kernel/src/acpi/ivrs.rs:195-213` (`memory_base` and
`memory_length` read verbatim, no zero-length, no alignment, no
wrap check); compare `dmar.rs` RMRR which at least refuses
`base > limit` (`dmar.rs:247-255`).

**Mechanism chain:** a wrapping `base + length` or a zero-length IVMD
still parses; the consumer preserves each IVMD as a deny-list
candidate (`amd_vi.rs:122-129`), so a bad window authors a wrong
denial -- either under-denying (device DMA reaches what the firmware
meant to fence off) or over-denying (functional). `capability_offset`
on IVHD is likewise carried unchecked (unused by consumers today --
latent).

**Failure sequence:** firmware IVMD with `memory_base = 0xFFFF...F000`,
`memory_length = 0x2000` (wraps to 0) -> parses -> deny candidate
registers a nonsensical window -> wrong DMA fence.

**Conditional-on-input note:** hostile/buggy-firmware conditional; the
deny-list consumption makes the wrongness real, not just cosmetic.

**Fix direction:** mirror the RMRR gates on IVMD: `base <= limit`
with `limit = base + length` computed via `checked_add`, non-zero
length, page alignment on both ends.

## F-ACPI-7 -- n: reserved/flag bytes are checked asymmetrically across the table set

**Site:** DMAR device-scope reserved bytes are refused non-zero
(`dmar.rs` scope parse) while the DMAR fixed header's own reserved
field is never examined (`dmar.rs:104-150` walks structures without
validating the header reserved bytes); IO_APIC entry's reserved byte
`entry[3]` is unchecked (`madt.rs:232-243`); MADT flags
(PCAT_COMPAT) and the DMAR header flags byte are carried but never
consumed.

**Mechanism chain:** reserved-byte checks exist where a prior fix
lane demanded them (F-PCI-1-5-era scope hardening) but the same
strictness was never applied uniformly -- the same table file refuses
scope-reserved garbage yet accepts header-reserved garbage. No
integrity consequence (checksum already covers the bytes); the record
is consistency-only.

**Failure sequence:** none beyond asymmetry drift -- a future reader
can reasonably assume header-reserved bytes were vetted when they
were not.

**Conditional-on-input note:** record-level; no conditional hazard.

**Fix direction:** either validate reserved==0 uniformly (matching
the scope check) or document the bytes as intentionally-unexamined at
each site.

## F-ACPI-8 -- n: FADT accepts `pm_tmr_len == 0` alongside a present PM_TMR_BLK

**Site:** `kernel/src/acpi/fadt.rs:140-149` (`pm_tmr_len != 0 &&
pm_tmr_len != 4` refuses only values other than 0/4, then stores
whatever was read) -> `kernel/src/arch/x86_64/pre_if_pm_timer.rs`
consumes the descriptor verbatim.

**Mechanism chain:** a descriptor carrying a nonzero PM_TMR_BLK but
`PM_TMR_LEN == 0` is internally inconsistent -- a declared register
block with a declared zero width. The parser ships the inconsistency
into the frozen descriptor instead of normalizing (0 -> 4 per the
spec's fixed-width register) or refusing. Consumers downstream read
`pm_tmr_len` as documentation; the mismatch survives into the final
record.

**Failure sequence:** firmware FADT with PM_TMR_BLK set, PM_TMR_LEN=0
-> descriptor frozen with length 0 + address nonzero -> any future
consumer that trusts `pm_tmr_len` as the block's true width
under-sizes the register footprint.

**Conditional-on-input note:** buggy-firmware conditional, cosmetic
today (no consumer treats the field as a bound).

**Fix direction:** normalize `pm_tmr_len == 0 && PM_TMR_BLK != 0` to
4 (spec-fixed register width) or refuse the pair as inconsistent.

## Coverage / limitations

| File | Lines | Walk |
|------|-------|------|
| kernel/src/acpi/rsdp.rs | 89 | deep |
| kernel/src/acpi/sdt.rs | 152 | deep |
| kernel/src/acpi/mod.rs | 255 | deep |
| kernel/src/acpi/fadt.rs | 337 | deep |
| kernel/src/acpi/hpet.rs | 246 | deep |
| kernel/src/acpi/mcfg.rs | 109 | deep |
| kernel/src/acpi/madt.rs | 1138 | deep |
| kernel/src/acpi/dmar.rs | 362 | deep |
| kernel/src/acpi/ivrs.rs | 284 | deep |
| kernel/src/main.rs (ACPI consumers) | 1391 | deep (probe + phase-11a + r02a1/r02bi1 spines) |
| kernel/src/pci/ecam.rs | 518 | deep (map/door/probe paths) |
| kernel/src/mm/mod.rs + mm/vmm.rs | ~700 (map paths) | deep (map_hpet_mmio_pages, direct_map_phys_extent, map_mmio_region) |
| kernel/src/arch/x86_64/pre_if_hpet.rs | (map + geometry) | deep |
| kernel/src/arch/x86_64/hpet_temp_enable.rs | 818 | deep (write paths) |
| kernel/src/arch/x86_64/pre_if_pm_timer.rs | 679 | deep (GAS -> port/MMIO access) |
| kernel/src/iommu/intel_vtd.rs | (discover + regs map) | deep |
| kernel/src/iommu/amd_vi.rs | (discover + regs map + IVMD use) | deep |
| kernel/src/platform/{wiring,interrupt,device_tree}.rs | ~3800 | deep (topology/device-tree consumption, phys_deny) |
| kernel/src/platform/adapters/*.rs | ~38000 | enumerated only |
| kernel/src/arch/x86_64/{smp,timer,idt,ioapic}.rs + iommu_wiring.rs | ~4650 | enumerated only |

Limitations: static read-only; no QEMU/OVMF differential run, no
real-hardware observation. Read-side MMIO hazards (F-ACPI-2) are
hardware-behavior claims inferred from the mapping path, not measured.
AML/DSDT method interpretation is out of scope -- the kernel reads
DSDT bytes only as a blob. Firmware is modeled as adversarial per the
lane brief, so "conditional on hostile firmware" findings are in-scope
defects, not noise.

## Honest negatives

Verified-good surface (not findings):

- RSDP: V1 + V2 checksums, XSDT length bound `36..=4096`, full-table
  checksum before the XSDT pointer is read (`rsdp.rs`).
- SDT: signature + declared-length + checksum all precede field
  consumption; `payload_len % entry_size == 0`; `table_phys == 0`
  skipped; every entry re-validated by `read_descriptor`; hard cap
  `MAX_SDT_TABLES = 48`.
- `phys_slice`: `checked_add` + `direct_map_phys_extent()` bound on
  every table read (F-BOOT-1-11 healed).
- FADT: `pm_tmr_len` domain, `TMR_VAL_EXT` width gate, GAS
  space/offset/width/access bounds, legacy+X_PM_TMR_BLK
  `compatible_blocks` cross-check, finalize access-width vs
  timer-width refusal.
- HPET: min length 56, revision != 0, hw_rev/vendor != 0, GAS
  SystemMemory-only, access-size bound, 52-bit + 8-aligned address,
  `mmio_end` `checked_add`, page count <= 2.
- MCFG: `payload % 16 == 0`, `start_bus <= end_bus`, `checked_add` on
  `ecam_size`, same-segment bus-overlap refusal (F-PCI-1-3), cap 8.
- MADT: per-entry `end <= length` bounds + per-type `require_len`,
  zero-length entry refusal, caps 64/16/32/32/32, lapic-override
  nonzero + all-agree, ISO polarity/trigger/GSI bounds, APIC-ID/UID/
  interface uniqueness, Inconsistent-flag rejection, conflicting
  lapic/interrupt-override refusal, BSP-required, deterministic
  selection capped at `MAX_SELECTED_CPUS = 4`.
- DMAR: structure bounds, DRHD flags bit0-only, scope path hops
  device <= 31 / function <= 7 (F-PCI-1-5), scope reserved bytes == 0,
  even scope length, RMRR reserved != 0 + `base <= limit`
  (F-IOMMU-1-14), hop-domain gate (F-PCI-REV-1-1).
- IVRS: block bounds, IVHD variable-stride device-entry walk
  (F-IOMMU-1-12), exact-end `offset != bytes.len()` refusal.
- Consumers: `config_phys` bounds offset <= 0xFFC + device < 32 /
  function < 8 (F-PCI-8) + bus-range check; `door_msix_cap_offset`
  bounded capability-chain walk; PM timer read-only use with port
  <= 0xFFFF; `acpi::probe` re-run on the r02a1 path is idempotent
  (pure parsers; DOOR_MCFG re-installs the same table).

## Recommended fix order

1. F-ACPI-1 -- the MMIO-base region gate; it is the only finding whose
   fix mechanically bounds all five legs at once.
2. F-ACPI-2 -- same helper, applied to `enumerate_root`; pairs with
   F-ACPI-1 (one PR can carry both).
3. F-ACPI-3 -- refusal on denial-record truncation (RMRR/IVMD).
4. F-ACPI-5 -- x2APIC sentinel refusal (one-line gate).
5. F-ACPI-6 -- IVMD window validation (mirror the RMRR gates).
6. F-ACPI-4 -- duplicate-signature detection.
7. F-ACPI-7 -- reserved-byte consistency.
8. F-ACPI-8 -- pm_tmr_len normalization.

## Gates

Module suite, full `--lib` suite, `tools/check-abi-freeze.sh`,
`rustfmt --edition 2021` on the pin file, US-ASCII scan on authored
files. Verbatim tails in the sidecar
`kernel/logs/solo-integration/audit-acpi-firmware.cmd.txt`.
