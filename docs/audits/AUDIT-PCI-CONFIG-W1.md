# AUDIT-PCI-CONFIG-W1 -- PCI enumeration + config-space machinery audit

Lane `w25-audit-pci-config` (`lane/w25-audit-pci-config`), RECORD-ONLY.
Pinned audit point: `7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf`
(`origin/wave1-integration` tip; the lane branches off the pinned
point itself so every line number below was re-derived live at that
tree, not carried from a sibling audit).

Findings F-PCI-1..13 in `docs/tracku/reviews/w25-pci-config.md`; lane
card `docs/tracku/AUDIT_PCI_CONFIG_W1.md`; pin module
`kernel/tests/r01a-host/src/r_audit_pci_config.rs`.

## The machinery (re-derived model)

PCI config space is reached two ways at the pin point:

- **ECAM mapping**: `pci/ecam.rs` `enumerate_segment` walks each MCFG
  entry's bus range (`mcfg.rs` parse refuses same-segment overlap,
  start>end, and size overflow). `config_phys` computes
  `base + (bus<<20 | dev<<15 | fn<<12 | off)` and bounds
  `off <= 0xFFC` aligned; `map_ecam_page` maps each page under
  `PAGE_TABLE_EDIT_LOCK` with shootdown + rollback, returning
  `EcamTransient` on timeout/OOM (retryable -- mod.rs:20-24).
- **Door path**: `install_door_mcfg` + `door_entry_for_bdf` resolve the
  segment-0 MCFG entry for a claimed BDF; `door_cfg_read`,
  `door_cfg_write_command` (RMW masked, status half preserved),
  `door_msix_cap_offset`, `door_cfg_write_msix_mc` give the claim owner
  bounded config access through `cap/space.rs::device_cfg`.

Enumeration (`enumerate_segment` -> `read_device`) records
`PciDevice{bdf, vendor, class, header_type, bars[6], secondary_bus,
subordinate_bus, evidence}` into `PciTopology` (cap 64, `push_device`
silent-drop + one log line). Post-authoring probes in `main.rs`
re-enumerate independently per collector:
`collect_endpoint_irq_probes` (INTX routes), `collect_endpoint_bar_probes`
(BAR size masks), `collect_endpoint_chain_probes` (upstream chains),
`collect_endpoint_msi_probes` (MSI evidence) -- each builds its OWN
topology snapshot via `enumerate_into`, so a mid-boot flap can diverge
the three evidence sets (recorded limitation, fail-closed direction).

## Capability-chain walking -- every walker, classified

The audit's first leg: config capability lists are linked lists built
from DEVICE bytes, so termination and per-hop bounds must live in the
walker.

| walker | site | bound | per-hop check | verdict |
|---|---|---|---|---|
| standard evidence walk | ecam.rs:151-191 | `hops >= 48` -> `list_malformed` | `standard_cap_link_valid` 0x40..=0xFC aligned; no visited-set (cycle burns the 48-hop bound, recorded evidence only) | BOUNDED |
| standard typed walk | capchain.rs:217-238 | `hops >= 48` -> `Malformed` | same link rule | BOUNDED |
| extended walk | capchain.rs:287-347 | `hops >= 64` + visited bitmap `[EXT_CAP_VISITED_LEN]` | 0x100..=0xFFC dword-aligned; raw==0/all-ones -> None; pointer+4/+8 body reads bounded by `config_phys` | BOUNDED (full visited-set) |
| door MSI-X walk | ecam.rs:500-530 | `hops >= 48` -> None; `next == ptr` self-loop -> None | same link rule | BOUNDED |
| virtio vendor-cap walk | transport.rs:158-233 | `hops < 48`; `next == cap_ptr` break | in-dump range ONLY (no 0x40..=0xFC / alignment gate) -> F-PCI-11 | BOUNDED, divergent rule |
| upstream chain | capchain.rs:449-571 | `MAX_CHAIN_HOPS = 8` | secondary-bus match on enumerated records; device-influenced bytes -> F-PCI-5 | BOUNDED |

No unbounded or unguarded walk exists at the pin point. The residual
cycle posture: a self-looping standard list burns exactly 48 hops and
stamps `list_malformed` (kind-absence unproven, never graduates) --
DoS bounded, evidence honest.

## BAR probing / sizing

`collect_endpoint_bar_probes` (main.rs:898-1064) is the sole size-probe
leg:

1. `read_bar_dwords` snapshots six dwords + ROM BAR (unwrap_or(0)).
2. COMMAND read -> write `command & !MSE_BME` (required `.is_ok()`).
3. Per-slot `armed[i] = write 0xFFFF_FFFF .is_ok()`; ROM armed with
   `ROM_BAR_ARM_VALUE` (0xFFFF_FFFE).
4. Mask reads only where armed; 64-bit BARs consume two slots via
   `decode_bar`/`bar_extent` (iommu_wiring.rs; both dwords nonzero --
   F-PCI-REV-1-2 heal intact).
5. **Restore**: `let _ =` on every write -- ROM, six BARs, COMMAND.
   Failure is silent -> F-PCI-1. COMMAND+STATUS dword RMW clears RW1C
   status bits -> F-PCI-4.
6. Arm loop is header-blind (six slots regardless of `header_type`,
   which `read_bars`/`bar_count` honors at enumeration) -> F-PCI-2.

Authored windows (`author_bar_window` -> `tree.author_mmio_window`)
conflict only against declared `mmio[]` windows -- never the physical
map -> F-PCI-3.

## ECAM bounds + source-ids

- `config_phys` bounds offset only; `device < 32`/`function < 8` is a
  caller contract -- every live caller enforces it (`PciBdf::new`
  platform/interrupt.rs:19-32, DMAR scope path {dev<=31,fn<=7} pairs in
  dmar.rs, enumerated values, `unpack_dma_device_bdf` mask) -> F-PCI-8
  latent note.
- `config_base_for_bus` bounds bus within the MCFG entry + checked_add.
- IOMMU source-ids are pure BDF encodes (`vtd_source_id`,
  `amd_vi.rs::device_id_to_bdf` u16 decode) -- NOT device-reported
  bytes: the isolation KEY is clean; the isolation COVERAGE is not
  (DMAR bridge-scope `first..=last` and `walk_upstream` parent picks
  read device-programmed secondary/subordinate + devtype/ACS) ->
  F-PCI-5.
- Claim namespace (`decode_claim_target`) hardcodes segment 0 ->
  F-PCI-9.

## MSI/MSI-X parse + bind

- Evidence walk records `msi_offset`/`msix_offset`/`list_malformed`
  (ecam.rs:151-191); `declares_msi` requires non-synthetic
  PciMsi/PciMsiX + `!list_malformed` + `msi_evidence_covers` (record's
  own BDF + kind offset, device_tree.rs:180-299) -- a malformed list
  can never cover a declaration.
- `interrupt_msi_bind` bounds `table_index <= 0x7FF` and dedupes
  (claim,index) through `BOUND_INTERRUPTS`; `msi_bind_route` allocates
  stamped `irte_band` (16-vector) and programs the IRTE. The function's
  declared table size is never read -> F-PCI-6.
- Kernel never parses MSI-X table BIR/offset: door path only toggles
  MC Enable/FuncMask; table programming is the claim owner's through
  its BAR grant (grant-bounded).
- Door walk->write re-walks at write time -> F-PCI-7 TOCTOU note.

## Enumeration trust

- Same-BDF-twice: scan structure (per-bus slots x functions within
  non-overlapping MCFG bus ranges) cannot produce duplicates after the
  F-PCI-1-3 refuse; `push_device` itself doesn't dedupe (latent ->
  F-PCI-12).
- `register_device` doesn't dedupe either -> F-PCI-10.
- Enumerate/bind flap: topology is a boot snapshot; claim/door paths
  re-read live config -- an absent function reads all-ones (standard
  absent answer) and writes drop in hardware. Recorded limitation, not
  a defect.
- 64-device topology bound truncates with a single log line; dropped
  bridges degrade to ChainBreak/Unprobed (fail-closed) -> F-PCI-12.

## Partial-consume (half-claimed device)

- `VirtioHandoffEntry.iommu_domain: Option` -- `dma_map_and_record`
  refuses when None (`clear_iommu_domain_for_bdf` documents the
  contract); `disarm_queue_for_bdf` cuts queue_armed + domain stamp in
  one table-lock hold; the claim cap's `DmaDomainObject` stamp is
  deliberately not shared (detach leaves it; the door reads the
  entry's stamp).
- `interrupt_msi_bind` gates on claim liveness + owner + evidence +
  vector allocation before programming; unwind arms exist on the
  IOMMU attach legs.
- Conclusion: the half-claimed posture is fail-closed at the map and
  bind doors.

## Coverage table -- read-whole census set

| set | files | lines |
|---|---|---|
| `kernel/src/pci/{ecam,capchain,device,topology,mod}.rs` | 5 | 1,298 |
| `kernel/src/acpi/{mcfg,dmar,ivrs}.rs` | 3 | 755 |
| `kernel/src/iommu/scope.rs` | 1 | 187 |
| `kernel/src/virtio/{transport,handoff}.rs` | 2 | 1,160 |
| `kernel/src/platform/interrupt.rs` | 1 | 299 |
| **total** | **12** | **3,699** |

Consumer regions read (anchored, not in the census): `main.rs`
:810-1364 + door-install legs; `cap/space.rs` :2122-2155, :4295-4427,
:4774-5095 + DMA-domain doors; `iommu/{mod,intel_vtd,amd_vi,
intel_encoding}.rs` route/attach/claim legs; `platform/{iommu_wiring,
device_tree}.rs` authoring legs.

## Verified-clean legs (no finding)

- MCFG parse: signature/length-multiple-16/start<=end/size-overflow/
  same-segment overlap all refused (mcfg.rs; F-PCI-1-3 heal intact).
- DMAR scope parse: len>=8, bounds, reserved-zero, path pairs
  dev<=31/fn<=7 refused (dmar.rs; F-PCI-1-5 heal intact).
- Scope resolution ranks Scoped>Bus>Wild; ties -> Conflicting; none ->
  Uncovered: fail-closed (iommu/scope.rs).
- `enumerate_segment` bus loop `wrapping_add` + `break at end_bus`
  (MCFG guarantees start<=end): bounded.
- `read_device` vendor 0xFFFF -> None before evidence/BAR reads.
- `door_cfg_write_command` preserves STATUS (high16 written 0):
  RW1C-safe where the probe leg is not (F-PCI-4 contrast).
- MSI-X write mask `MSIX_MSG_CTRL_DOOR_MASK` (Enable|FuncMask only);
  write offset must equal the live-walked cap base.
- `msi_evidence_covers` pins evidence to the record's own BDF + kind
  offset; synthetic markers never graduate on malformed lists.
- `walk_extended_caps` visited bitmap + all-ones refusal: no
  offset->offset aliasing loop possible.
- `bar_extent` requires both 64-bit dwords nonzero and rounds to page;
  `decode_bar` routes Io before Memory.
- `parse_capabilities` rejects cap_len<16, offset+length wrap, and
  out-of-dump caps; `checked_mmio_addr` grant-bounds the BAR window.

## Limitations (honest bounds of this audit)

- Static, pinned at `7a7fc467e`; no runtime re-verification (this lane
  authors zero production bytes and no boot harness).
- The four independent `enumerate_into` snapshots (probe, chain, MSI,
  door install) can diverge under device flap; convergence is not
  re-checked anywhere -- recorded as a limitation, not a defect
  (postures fail closed).
- DMAR/MCFG firmware tables are treated as malformed-capable but not
  malicious-in-origin; F-PCI-5's device-byte trust residual assumes a
  malicious emulated device or compromised bridge -- flagged
  conditional-on-malicious-emulated-device where the mechanism needs
  it (F-PCI-2/-5/-7 heads; F-PCI-1/-3 need only kernel-transient or
  firmware placement).
- Claim/mint surfaces beyond the cited doors (CDT revocation epoch,
  IRQ teardown) were read for the consumed-BDF paths only.

## Recommended fix order

1. **F-PCI-3** -- check authored `MmioWindow`s against the physical
   memory map (kernel image, firmware, ECAM/physmap) at authoring;
   reject-and-record rather than grant RAM through a BAR channel.
2. **F-PCI-1** -- make the BAR-probe restore a journaled sequence
   (record restore-incomplete on the probe; refuse to graduate masks
   when a restore write fails; optionally retry `EcamTransient`).
3. **F-PCI-2** -- gate the arm loop on `header_type` (six slots on
   type-0 only; two on type-1; zero otherwise) before arming.
4. **F-PCI-4** -- write the probe COMMAND with the status half zeroed
   (door's own convention) or read-modify-write status-agnostic.
5. **F-PCI-5** -- cross-check claimed bus ranges against the
   enumerated parent chain (or at minimum require the bridge's own
   primary bus to match the hop's bus) before widening a unit claim.
6. **F-PCI-6** -- collect the MSI/MSI-X declared vector count into
   evidence and bound `table_index` by it.
7. **F-PCI-7..12** (n) -- `config_phys` device/function bound,
   claim-target segment field, register/entry BDF dedupe, vendor-walk
   link rule alignment, push_device dedupe + truncation posture:
   hardening notes for the integrator queue. (F-PCI-13 was drafted as
   an R0_14 cell drift and WITHDRAWN on self-audit -- the 167,338 cell
   is live-true under the merge26 wc_loc convention.)
