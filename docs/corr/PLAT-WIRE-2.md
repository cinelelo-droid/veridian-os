# PLAT-WIRE-2 — the plat-wire-1 boundary's wholesale MSI-evidence leg

Lane: `plat-wire-2` · branch `corr/plat-wire-2` · cut from
`hoplite/parion-f1e092d0` tip `9a1363cc` (the `corr
plat-wire-r1-corr` merge tip). Closes the boundary
`docs/corr/PLAT-WIRE-1.md` recorded verbatim: *"MSI evidence coverage
is DMAR-scope-only — every other enumerated PCI device keeps the
synthetic marker forever, and `enumerate_pci_semantics`
(`platform/adapters/pci_enumeration.rs:476`) stays a zero-caller
surface."* Zero wire-shape changes — `shared/` byte-identical
(`tools/check-abi-freeze.sh` PASS); every refusal reuses an existing
typed arm (`PlatformError::{InvalidProperty,NodeNotFound,
DeviceCapacityExceeded}`); no new error variants.

## Design

Two legs, one journal.

**Leg 1 — wholesale probes** (`collect_endpoint_msi_probes`,
`kernel/src/main.rs`, cfg `all(r02b-i1-logical-topology, pci)`): the
collector keeps its DMAR-scope walk verbatim — every type-1 endpoint
scope whose BDF enumerates contributes its probe FIRST, in scope
order (the join consumes probes in order; ordering documents
provenance). A second leg then iterates `topology.devices` raw:
every enumerated `PciDevice` — endpoint or bridge — contributes an
`EndpointMsiProbe` carrying its `capability_evidence` verbatim
(`msi_offset`/`msix_offset`/`list_malformed` as the ECAM walk
observed them). The same `PciBdf::new` validity gate applies: an
invalid BDF contributes no probe — honest skip, journal-logged as
`[P-WIRE-MSI] skip … invalid-bdf`. Dedupe is by BDF: a device that
is both DMAR-scope and topology-enumerated appears exactly once, at
its DMAR position. `MAX_MSI_PROBES` bounds the merged list: a
topology outgrowing the budget refuses bounded — the checked push
logs `[P-WIRE-MSI] probe budget exhausted n=<unexamined tail>` and
keeps the collected prefix (partial coverage is honest: every
covered device is correctly evaluated, uncovered ones keep the
synthetic marker — this degrade class is named verbatim here and in
the journal). Both legs tag their probe lines `scope=dmar` /
`scope=wholesale` so the journal names provenance per probe.

**Leg 2 — the evaluated-set union** (`msi_author_bdfs`,
`platform/wiring.rs`): `install_from_madt`'s MSI leg now evaluates
`dmar_endpoint_bdfs(dmar)` ∪ probe BDFs — DMAR scope order verbatim
first (an unprobed scope keeps its `Unprobed` journal row in
position), then every wholesale-only probe BDF in probe order,
deduplicated. `author_endpoint_msi` keeps its pinned call shape
`(tree, endpoints, probes, verdicts)` — the endpoints argument is
the union slice. `MAX_MSI_VERDICTS` re-bounds from
`MAX_MSI_PROBES` to `MAX_MSI_PROBES + MAX_IRQ_PROBES` so the union
(DMAR scopes ≤ `MAX_IRQ_PROBES`, probes ≤ `MAX_MSI_PROBES`) can
never drop a verdict row — the journal's capacity is sufficient by
construction.

**Journal surface** (`main.rs`): per-evaluated-BDF
`[P-WIRE-MSI] author bdf … verdict={:?}` rows are unchanged, then a
summary line `[P-WIRE-MSI] probes=N graduated=M degraded=K` —
graduated counts `Authored`/`PartialCapacity`/`AlreadyReal`, degraded
counts every marker-keeping verdict. Seven emission sites total.

## Anchors

- `kernel/src/main.rs` — `collect_endpoint_msi_probes` DMAR leg +
  wholesale leg (`scope=dmar`/`scope=wholesale` tags, `invalid-bdf`
  skip line, `probe budget exhausted n=` checked-push arm); the
  `probes=N graduated=M degraded=K` summary after the verdict loop
  (`ENDPOINT_MSI_VERDICTS` read under one lock).
- `kernel/src/platform/wiring.rs` — `pub fn msi_author_bdfs(dmar,
  probes) -> Vec<PciBdf, MAX_MSI_VERDICTS>`; the `author_endpoint_msi`
  call consumes `msi_author_bdfs(dmar, &hints.endpoint_msi)`;
  `BootResourceHints::endpoint_msi` and `ENDPOINT_MSI_VERDICTS` docs
  name the union.
- `kernel/src/platform/iommu_wiring.rs` — `MAX_MSI_VERDICTS =
  MAX_MSI_PROBES + MAX_IRQ_PROBES`; `EndpointMsiProbe` /
  `author_endpoint_msi` docs name wholesale coverage and the
  `RecordAbsent` honest bound.
- `kernel/tests/r01a-host/src/r_plat_wire2.rs` — the pin pack (12 tests)
  (`pub mod r_plat_wire2;` at lib.rs END): wholesale census +
  DMAR-first ordering + dedupe (live, over the real ECAM shadow
  enumeration), budget-boundary cells (source shape + the union-bound
  live fill + the `MAX_PCI_DEVICES < MAX_MSI_PROBES` bound
  relationship), degrade-class coverage live (`Authored`,
  `CapabilityAbsent`, `Unprobed`, `RecordAbsent`, `MalformedList`,
  `AlreadyReal` on the idempotent re-pass), the r1 invariants
  verbatim, lane artifacts, merged recount cells.

## Honest bounds

- **`RecordAbsent` is the wholesale verdict class**: records are
  still authored only for DMAR-scope endpoints
  (`join_iommu_inventory`'s "PCI-enumeration-driven records are a
  later lane's input" stands). A probed non-scope device carrying
  evidence verdicts `RecordAbsent` — the evidence is journaled, the
  stamp/graduate path was never entered, nothing fabricates a
  marker. Graduation for enumeration-driven records is the later
  lane the join doc already names.
- **`enumerate_pci_semantics` stays zero-caller** — the work order's
  honest minimum was chosen: the wholesale leg rides the raw
  `topology.devices` path the DMAR leg already enumerates; wiring
  the adapter would need a live `PciConfigAccess` over ECAM plus a
  graph-composition consumer (`PlatformGraph`), which is a different
  mechanism than evidence carrying. Zero kernel/src call sites —
  pinned verbatim (`enumerate_pci_semantics(` = 0).
- **The budget arm is forward-honest**: `MAX_PCI_DEVICES` (64) <
  `MAX_MSI_PROBES` (128), so `[P-WIRE-MSI] probe budget exhausted` is
  unreachable on today's enumeration bounds — pinned at the code
  shape plus the bound relationship, not at a runtime hit.
- **All plat-wire-1 + r1-corr invariants hold verbatim**: malformed
  walks never graduate (the `list_malformed` stamp arm precedes the
  `CapabilityAbsent` gate and routes through the merge-only
  `author_msi_capability` door); `msi_evidence_covers` still binds
  `record.as_pci() != Some(source_bdf)` on every author path;
  `push_evidence_irq_source` stays the sole non-synthetic
  `irq_sources` path; merge-before-mutate on both author doors; the
  DMAR-scope walk is NOT removed — it leads the probe list by
  construction.
- The pci-less twin (`not(feature = "pci")`) still returns an empty
  probe list; with no probes the union is the DMAR list verbatim —
  today's verdicts reproduce exactly under `r02b-i1-logical-topology`
  without `pci`.
- TCG-only evidence, never hardware — QEMU 6.2 intel-iommu lacks
  DMA-remap translation; the lane's evidence is compile-verified +
  pin-anchored (host suite) as the convention records.

## Recount

Re-derived under the stated convention at the lane tree:
**246 .rs / 147,624 LoC / 570 lexical unsafe / 135 `asm!`** — +153
LoC net, +0 unsafe, +0 `asm!` over the plat-wire-r1-corr merged
figure (147,471). `kernel/src/main` +98 (the wholesale leg + the
summary line), `platform/wiring` +41 (the union helper + docs),
`platform/iommu_wiring` +14 (the verdict bound + docs) — all
`forbid(unsafe_code)`-rooted or plain-iterator safe code. R0_14
carries the hop (xxxvi) + §3 cells (`platform/` 42,652, top-level
5,604, `cap/` 12,597 unchanged, total 147,624); the three inventory
doc tails carry the `plat-wire-2 recount row`.

## Gates (recorded verbatim in `kernel/logs/solo-integration/plat-wire-2.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — the full host suite,
  including the new `r_plat_wire2` cells.
- `tools/check-abi-freeze.sh` — PASS (`shared/` byte-identical; no
  wire-shape changes).
- `cargo check -p veridian-kernel` — clean at the 532-warning
  baseline.
- `cargo check -p veridian-kernel --features pci-program` — clean at
  the 1014-warning baseline.

## Pin re-aims (equal-or-greater strength, all `Re-aim` marked)

- `r_plat_wire1` + `r_plat_wire_rev1` `[P-WIRE-MSI]` census 3 → 7
  (the wholesale leg's probe line + skip + budget + summary, all
  `Re-aim (plat-wire-2)` marked).
- `r_plat_wire_r1_corr::rev1_pins_re_aimed_and_lib_last_mod` — the
  END pin admits the successor `pub mod r_plat_wire2;` as the only
  permitted follower (exact-name whitelist).
- Eight prior-lane `SUCCESSORS` whitelists admit
  `pub mod r_plat_wire2;`: `r_iommu_r1_corr` (17→18), `r_lo_rev1`
  (10→11), `r_pci_rev1` (8→9), `r_pci_rev1_corr` (5→6), `r_plat_rev1`
  (4→5), `r_plat_wire_rev1` (1→2), `r_urt_r1_corr` (11→12),
  `r_urt_rev1` (13→14).
- Recount cells `147,471 → 147,624` re-aimed across the 27 prior
  pin sites carrying the merged figure (chains extended
  `147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624` where present), plus
  `r_pci_rev1_corr`'s R0_14 platform/ needle `42,597 → 42,652` and
  `r_plat_wire_r1_corr`'s R0_14 doc/R0_14 needles.
- `| plat-wire-2 |` lands inside the whitelisted `| plat-` family —
  the `r_plat_wire_r1_corr` ledger-END census passes unchanged.
