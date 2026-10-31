# W10 lane: DDENV effective DMA scope (A-M38-2 row-13 residual — "row 13" in the amendment's census table)

Lane `impl/w10-ddenv-effective-scope`, base `wave1/integration`.

## What landed

The A-M38-2 named row-13 residual — the DDENV/corroborate
`has_dma_scope` cell that published the *declared* bit while the
claim mint installed `Authority(DeviceDma)` only on the *covered*
verdict — is consumed by the cheapest path the amendment named:
`inventory_fill` now publishes `has_dma_scope` as **declared ∧
covered**, a semantic narrowing of the contract-internal bit with
zero wire-shape change.

- **The single source** — `kernel/src/platform/iommu_wiring.rs`
  gains `dma_scope_installable(tree, id)`: a PCI endpoint's
  declared scope installs iff a registered unit's declared scope
  resolves it (`resolve_protection` → `DeviceProtection::Covered`,
  scope-exactness verbatim); `DeviceId::Platform` ids gate on their
  declaration alone (DMAR scopes never name them). This is the one
  predicate both sides of the join evaluate.
- **The mint** — `cap/space.rs`'s `dma_covered` now calls
  `dma_scope_installable` instead of its inline `match id` —
  identical verdict, identical coverage semantics
  (`resolve_protection`/`dma_covered` themselves are unchanged —
  the join is lifted verbatim to a shared name).
- **The fill** — `inventory_fill` publishes
  `has_dma_scope = declared ∧ dma_scope_installable(tree, id)`: the
  coverage join is evaluable because the fill runs on the same
  frozen `PHASE2_STATE.device_tree` the claim consults, after the
  units register.
- **DDENV untouched** — `device_window_len`/`corroborate` are
  byte-verbatim code: the same slot program now counts and names
  exactly the slots the mint installs. An IOMMU-uncovered PCI
  record publishes `has_dma_scope = 0`, `dma_authority_slot =
  DDENV_SLOT_NONE`, and `handle_slot` at the handle's real slot —
  the mislabeled alias + empty tail is gone. Covered PCI and
  declared-platform records publish 1 as before (their verdicts
  were already truthful).
- **The amendment record** —
  `docs/ring0/decisions/A-M38-2-DDENV-CORROBORATE-MINT.md` row-13
  verdict re-aimed to CONSUMED, with a consumption paragraph
  naming the landed path; the deferred paragraph survives as
  history (every `amendment_doc_names_every_cell` needle kept).
- **Re-aimed sibling pins** — `r_m38_2`'s
  `uncovered_scope_ddenv_slot_program_pinned` now asserts the
  truthful window (`has_dma_scope` 1→0, `window_len` 3→2,
  `dma_authority_slot` 5→`DDENV_SLOT_NONE`, `handle_slot` 6→5);
  `divergence_census_enumerated` re-aims the fill/mint needles and
  censuses the new predicate site; `re_aims_equal_or_greater`
  counts both marker generations. `Re-aim (m38-2)` markers remain
  as provenance beside the new `Re-aim (w10-ddenv-effective-scope)`
  markers.

## Out of scope (named honestly)

- The `INVENTORY_VERSION` v3 alternative (a distinct published
  effective-scope field alongside the declared bit) — ABI-2.0-class
  wire-shape change; the amendment names it as the other path and
  this lane deliberately takes the semantic-narrowing arm.
- DMAR/unit coverage *authoring* — `resolve_protection`, unit
  registration, and scope specificity are all untouched; the
  residual was publication semantics, not coverage discovery.
- Wire-shape or version drift — `INVENTORY_VERSION=2`,
  `DDENV_VERSION=3`, layouts, sentinels, and every §7 verdict are
  byte-verbatim.

## Pins

`kernel/tests/r01a-host/src/r_w10_ddenv_effective_scope.rs` —
`tracker_census` (533 END rows); `dma_scope_installable_battery`
(covered PCI → installable, uncovered PCI → not, platform →
declaration-gated, unregistered → not); `effective_scope_publication_pinned`
(the page's bit per record class: covered PCI 1, uncovered PCI 0,
platform-declared 1, platform-bare 0); `covered_scope_ddenv_mint_agreement`,
`uncovered_scope_ddenv_mint_agreement`,
`platform_scope_ddenv_mint_agreement` (e2e on the same tree: the
minted slot run, the page bit, `window_len`, `dma_authority_slot`,
and `handle_slot` all agree — authority at its real slot where
installed, `DDENV_SLOT_NONE` where not);
`single_source_census` (one definition, one mint consult, one fill
consult, the old inline `resolve_protection(tree,&id)` site gone);
`amendment_consumption_recorded`; `frozen_wire_verbatim`;
`bookkeeping`; `anchored_reads`.

## Evidence

Sidecar `kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt`
carries the verbatim gate tails: host r01a suite,
`bash tools/check-abi-freeze.sh`,
`cargo check -p veridian-kernel --target x86_64-unknown-none`
(default and `--features iommu-program,virtio,r02b-i1-logical-topology`).
