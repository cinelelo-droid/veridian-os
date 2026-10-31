# PLAT-WIRE-1 — F-PLAT-1-2 leg (a) + plat-rev-1 residuals

Lane: `plat-wire-1` · branch `corr/plat-wire-1` · cut from
`hoplite/parion-f1e092d0` tip `c42c6547` (the merge that landed
pci-r1-corr). Anchors re-derived at that tip.

Convention: one commit `corr plat-wire-1: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses existing `PlatformError`/`MsiBindError` arms; no enum
extends). Host pins in `r_plat_wire1.rs` (wired at the END of
lib.rs); TCG-only evidence; nothing here claims hardware.

The architect's scope amendment folded both plat-rev-1 residuals
(REVISE 0c/0M/0m/2n) into this lane — same surface, same invariant:
**`SYS_INTERRUPT_MSI_BIND` mints a route only on real PCI capability
evidence.**

## Dispositions

| finding | verdict | pre anchor | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-PLAT-1-2 leg (a) | **FIXED** (the deferred production-wire leg — record layer) | `enumerate_pci_semantics` test-only; `PciDevice` carried NO capability fields, so MSI evidence was synthetic-marked rather than real; `join_iommu_inventory` fabricated `PciMsi{bdf,0}` unconditionally | `PciDevice::capability_evidence` populated by `ecam::read_device`'s bounded standard-list walk; `EndpointMsiProbe`/`author_endpoint_msi` sibling join pass; `declares_msi` consumes `msi_evidence_covers` on both arms | **Census (per the work order):** `enumerate_pci_semantics` remains zero-caller in `kernel/src` — its production wiring needs a live `PciConfigAccess` + `PlatformGraph` fragment composition into the claim inventory, the wholesale leg this lane does not take. What the lane DOES wire is the enumeration RECORD layer it was deferred for: `ecam::read_device` now walks each enumerated function's standard capability list (Status.CapList gate, `0x34` head, dword-aligned links in `0x40..=0xFC`, bounded hops — reusing `capchain::{status_declares_cap_list, standard_cap_link_valid, CAP_PTR_OFFSET, MAX_STANDARD_CAP_HOPS}`, never reimplementing) and records first-seen MSI (`0x05`)/MSI-X (`0x11`) cap-header offsets on `PciDevice::capability_evidence` (`PciCapabilityEvidence { msi_offset, msix_offset, list_malformed }`). `collect_endpoint_msi_probes` carries the raw offsets across the unsafe boundary as `EndpointMsiProbe`s (platform modules are `forbid(unsafe_code)`); `install_from_madt` rides the pinned sibling-call shape — `author_endpoint_msi` journals `ENDPOINT_MSI_VERDICTS` → `[P-WIRE-MSI]` markers. Per endpoint: observed offsets ⇒ `author_msi_interrupt_source` graduates the record's synthetic placeholder to a real primary (MSI preferred for kind continuity, MSI-X when only MSI-X proved; a dual-capability function declares the second kind via `author_msi_irq_source`); `Unprobed`/`MalformedList`/`CapabilityAbsent` keep the synthetic marker — honest degrade, never fabricate. The door: `declares_msi` now requires `!synthetic` AND `msi_evidence_covers(source, record.msi_capability)` on BOTH the primary and `irq_sources` arms — a route mints only where the record's evidence names the declared kind. |
| F-PLAT-REV-1-1 | **FIXED** | two fabricated `InterruptSource::PciMsi{_,0}` primaries in `virtio/boot_selftest.rs` authored via `PlatformDevice::new` (synthetic defaulted FALSE) | `.with_synthetic_interrupt_source()` on both sites | Marked synthetic — the honest minimum: selftest manifests never feed `claim_inventory_tree` so the half-mint was latent, but an unmarked fabricated primary is the F-PLAT-1-2 class and the class now dies by construction. `PlatformDevice::new` is NOT auto-marked (broker_delivery paths need real `PciMsi` primaries) — the witness stays explicit at fabrication sites. |
| F-PLAT-REV-1-2 | **FIXED** | synthetic marker was opt-in on a non-closed surface: `resolve_interrupt_source` stripped the flag (bare `Option<InterruptSource>`), `push_irq_source` accepted `PciMsi`/`PciMsiX` unvalidated — `declares_msi`'s second arm minted on ANY authored entry | `DeclaredInterruptSource { source, synthetic }` on every `irq_sources` entry; `resolve_interrupt_source` returns it (witness can't strip silently); `push_irq_source` marks authored MSI-class entries synthetic; `push_evidence_irq_source` is the only non-synthetic entry path (kind must be named by evidence); `merge_msi_capability` unions proven offsets, conflicts refuse `InvalidProperty` | The witness is by construction, not opt-in. Consumers updated honestly: `declares_msi`'s entry arm requires `!entry.synthetic()` + covering evidence; the claim plan's `LegacyIsaLine` pattern now reads `entry.source()`; `inventory_fill`'s published `non_isa_irq_count` counts only real declarations (synthetic placeholders don't inflate it). Every future authored `PciMsi`/`PciMsiX` without cap evidence carries the synthetic witness automatically — `push_irq_source` marks it; no code path can silently mint on it. |

## Censuses (post-fix)

MSI-bind-evidence census: `declares_msi` mints a route only where a
non-synthetic declaration is covered by `msi_capability` evidence —
primary arm `!interrupt_source_synthetic() && msi_evidence_covers`
and entry arm `!entry.synthetic() && msi_evidence_covers`, ×1 each.
Synthetic-witness-by-construction census: `push_irq_source`
auto-marks MSI/MSI-X entries ×1; `push_evidence_irq_source` is the
only non-synthetic entry path; `resolve_interrupt_source` returns
`Option<DeclaredInterruptSource>` (the pair — no bare-source strip);
`DeclaredInterruptSource` accessors `source()`/`synthetic()` ×1 each.
Honest-degrade census: `EndpointMsiVerdict` ×8 — `Authored`,
`AlreadyReal`, `PartialCapacity` author evidence; `Unprobed`,
`MalformedList`, `CapabilityAbsent`, `Conflict`, `RecordAbsent`
leave the marker in place or refuse. `[P-WIRE-MSI]` journal prints
×3 (probe, topology-fail, author verdicts). `as u16` in `pci/` = 21
(+4 masked extractions/const casts — the walk's byte fields, same
fielded classes). `enumerate_pci_semantics(` ×0 in `kernel/src` —
the zero-caller bound still holds.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (pci-r1-corr merged) | after |
| --- | ---: | ---: |
| `.rs` files | 246 | 246 |
| LoC | 146,670 | **147,380** (+710) |
| lexical unsafe | 570 | 570 (±0) |
| `asm!` (lines containing) | 135 | 135 (±0) |

Delta: `platform/device_tree.rs` +503 (`PciMsiCapabilityEvidence`,
`DeclaredInterruptSource`, `msi_evidence_covers`, the author/merge/
accessor surface); `main.rs` +100 (the pci + pci-less
`collect_endpoint_msi_probes` twins, hints wiring, `P-WIRE-MSI`
journal); `pci/` +74 (`ecam::read_capability_evidence` walk,
`PciCapabilityEvidence`, capchain const visibility);
`virtio/boot_selftest.rs` +13 (F-PLAT-REV-1-1's two synthetic
markings + docs); `cap/space.rs` +13 (evidence-consuming
`declares_msi`, claim-plan entry accessor); `loader/inventory_fill.rs`
+7 (the synthetic filter on `non_isa_irq_count`). All safe Rust —
platform/ roots are `#![forbid(unsafe_code)]`, no `unsafe`, no
`asm!`. Recount cells re-aimed to 147,380 across the pin corpus and
the three doc refresh rows (UNSAFE_INVENTORY /
RING0_COMPONENT_INVENTORY / KERNEL_INVARIANTS) + R0_14
headline/cluster/total/PCI-ECAM cells.

## Gates (recorded verbatim in `kernel/logs/solo-integration/plat-wire-1.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (suite + 8 `r_plat_wire1` pins + the re-aimed cells; `| plat-` family whitelisted → zero unexpected fallout).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; no pub-const/pub-struct surface moved).
- `cargo check -p veridian-kernel` — PASS (warnings only, baseline classes unchanged).
- `cargo check -p veridian-kernel --features pci-program` — PASS.

## TCG leg — honest status

No fix path is TCG-executable from this tree: the MSI evidence walk
runs inside `ecam::read_device`/`install_from_madt` enumeration that
no guest exercise reaches differently (the DMAR-join surface is
identical), and `SYS_INTERRUPT_MSI_BIND` needs a claim-minted
`PciMsi` kind the guest path cannot author (IRQ mint is
`LegacyIsaLine`-only by design). The fixes are compile-verified
(both `cargo check` arms) and pin-anchored, not TCG-executed.
Documented honestly rather than claimed.

## Re-aims applied (equal-or-greater strength, `Re-aim (plat-wire-1)` markers)

- `r36_5` — claim-plan `irq_config` needle re-aimed to the
  `entry.source()` accessor shape.
- `r_cnode_audit1`, `r_cnode_rev1` — `cap/space.rs` LoC cells
  10,764 → 10,777.
- `r_lo_audit1` — `loader/inventory_fill.rs` cell 143 → 150.
- `r42_2` — per-cluster table cells (loader +7, cap +13, pci +74,
  platform +503, virtio +13, top-level +100 → 147,380 total).
- `r_pci_audit1`, `r_pci_rev1` (axis5 + axis6) — `PciDevice`
  fieldless note/carry-state anchors re-aimed to the populated
  `capability_evidence` shape (the deferred premise is resolved);
  `as u16` census 17 → 21 with the `& 0xff`/`CAP_PTR_OFFSET` classes
  added to the legit whitelist.
- 23 recount cells (assert cells + chain comments) renumbered
  146,670 → 147,380; 6 lib.rs `SUCCESSORS` whitelists + `r_plat_wire1`;
  7 ledger `FAMILIES` whitelists + `| plat-`; doc rows +
  R0_14 cells as above.
