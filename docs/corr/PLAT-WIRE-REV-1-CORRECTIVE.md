# REV-PLAT-WIRE-1 Corrective — plat-wire-rev-1 findings discharge

Lane: `plat-wire-r1-corr` · branch `corr/plat-wire-r1` · cut from
`hoplite/parion-f1e092d0` tip `da3d696e` (the plat-wire-rev-1 review
merge — `corr/plat-wire-r1` branches from the merge's tip verbatim).
All four findings of `docs/reviews/REV-PLAT-WIRE-1.md` (verdict REVISE
0c/0M/1m/3n) are discharged here. Zero wire-shape changes — `shared/`
byte-identical (`tools/check-abi-freeze.sh` PASS); every refusal reuses
an existing typed arm (`PlatformError::InvalidProperty` /
`NodeNotFound`, `EndpointMsiVerdict::{MalformedList,RecordAbsent,Conflict}`,
`MsiBindError::KindAbsent`); no new error variants.

## Dispositions

| finding | verdict | pre anchor | post anchor | what landed |
| --- | --- | --- | --- | --- |
| F-PLAT-WIRE-REV-1-1 (minor) | **FIXED** | `author_msi_one` honoured `MalformedList` only under the both-offsets-None conjunction — a `list_malformed` probe that observed an offset before the break graduated `Authored`/`AlreadyReal`, and `PciMsiCapabilityEvidence` (device_tree.rs:171) carried no malformed bit so the record stamp could not express "absence unproven" | `PciMsiCapabilityEvidence` gains `pub list_malformed: bool` (device_tree.rs:180 — the sanctioned additive field, named to mirror `PciCapabilityEvidence.list_malformed` on pci/device.rs:63); the `author_msi_one` malformed arm now runs BEFORE the absent gate (iommu_wiring.rs:1110-1120) — it stamps the pre-break offsets through the new merge-only `author_msi_capability` door (device_tree.rs:1648) and returns `EndpointMsiVerdict::MalformedList` regardless of what was observed | The sanctioned shape verbatim, graduation-refuses-malformed-wholesale closure: `msi_evidence_covers` kind arms unchanged; `push_evidence_irq_source` (device_tree.rs:387 `|| evidence.list_malformed`), both author doors (device_tree.rs:1686, :1742), and both `declares_msi` evidence arms (cap/space.rs:3587, :3603 `!ev.list_malformed`) refuse `list_malformed` evidence — a broken walk's covered offset is still stamped (visible on the record, honest degrade), it just never covers a declaration. The named alternative — per-offset coverage where a broken walk still satisfies the observed kind — was declined: it would let a declaration ride evidence whose kind-absent claim is unproven, exactly the split the review flagged as a fidelity gap. `merge_msi_capability` unions the bit sticky (`existing || evidence`, device_tree.rs:429) — a stamp once built on a broken walk never becomes proven by re-stamping; the `&&` upgrade-on-clean alternative was declined since a clean re-stamp would silently erase the recorded unprovenness. |
| F-PLAT-WIRE-REV-1-2 (nit, latent) | **FIXED** | `author_msi_interrupt_source` arm-2 wrote `interrupt_source = source` + `interrupt_source_synthetic = false` BEFORE the fallible `merge_msi_capability(evidence)?` (device_tree.rs:~1652), and `author_msi_irq_source` unmarked `existing.synthetic = false` before its merge (~:1693) — an `Err` left a half-graduated record | arm-2 now runs `merge_msi_capability(evidence)?` before `interrupt_source = source`, the unmark, and the capabilities write (device_tree.rs:1713-1721); `author_msi_irq_source`'s upgrade arm merges before `irq_sources[index].synthetic = false` (device_tree.rs:1760-1768) | The sanctioned compute/merge-then-mutate shape: every fallible merge precedes every mutation, so `Err` exits with zero state change. The entry arm's `existing` borrow was replaced by `position()` + indexed writes so the merge could legally move first (the borrow blocked reordering under `&mut` rules). Census of the two fns: `author_msi_interrupt_source`'s identical-source arm and `author_msi_irq_source`'s new-entry path already merged first (`push_evidence_irq_source` itself merges before it pushes); arm-2 and the upgrade arm were the only offenders — the ordering class is closed, not narrowed. |
| F-PLAT-WIRE-REV-1-3 (nit) | **FIXED** | `msi_evidence_covers` was kind+presence only — `PciMsi` needed any `msi_offset`, `PciMsiX` any `msix_offset`, ISA never; no BDF/index binding, and neither author door compared `source`'s `bdf` to the record's `DeviceId::Pci` | `msi_evidence_covers` takes the record's `DeviceId` as its first parameter and refuses when `record.as_pci() != Some(source_bdf)` (device_tree.rs:229-246) — the source's `bdf` must name the record's own PCI slot; `LegacyIsaLine` returns false at the extraction arm | The sanctioned inside-the-shared-helper point: every caller enforces the binding at equal strength — `push_evidence_irq_source` (device_tree.rs:387), `author_msi_interrupt_source` (:1686), `author_msi_irq_source` (:1742), and both `declares_msi` arms (cap/space.rs:3588, :3604 `record.id()`). A device cannot graduate on evidence observed on a different slot. The door-level alternative (gating inside each author fn) was declined: it covers only the two current callers while the helper covers all five — the binding belongs where the coverage claim is evaluated. Kernel-wide census: `msi_evidence_covers(` = 6 (1 def + 5 call sites). |
| F-PLAT-WIRE-REV-1-4 (nit) | **FIXED** | `r_plat_rev1::axis2_unmarked_fabricated_primary_residual` asserted `!st.contains("interrupt_source_synthetic")` — vacuous post-fix: the selftest marker is `with_synthetic_interrupt_source`, so the needle's word order could never match | the pin is re-aimed at the sanctioned-writer census and marked `RESOLVED (plat-wire-r1-corr / F-PLAT-WIRE-REV-1-4)` (r_plat_rev1.rs:310-356) | Both sanctioned re-aims applied: the frozen finding flips RESOLVED inside the pin's doc narrative, AND the pin now asserts the censuses on live truth — `interrupt_source_synthetic = ` = 3 in device_tree.rs (the true-only setter + the two evidence-graduation unmarks — re-verified on merged truth, still 3 after F-2's rewrite since the indexed unmark is on `irq_sources[index].synthetic`, not the primary flag), `.with_synthetic_interrupt_source()` = 2 in boot_selftest (both fabricated `PciMsi` primaries marked), `.deliver_irq(` = 0 production callers. The vacuous needle is removed entirely per convention (the corr pin asserts its absence). |

## Pin re-aims (equal-or-greater strength, all `Re-aim`/`RESOLVED` marked)

- `r_plat_wire_rev1::f1_malformed_partial_graduation_frozen` —
  flipped to `RESOLVED (plat-wire-r1-corr)`: asserts the malformed
  arm precedes the absent arm, stamps via `author_msi_capability`,
  returns `MalformedList`; asserts `pub list_malformed: bool` on the
  evidence struct, the sticky `||` union, and the stamp door's
  snapshot→merge→diff ordering (stronger than the removed
  absence-of-carrier assert).
- `r_plat_wire_rev1::f2_unmark_before_fallible_merge_frozen` —
  flipped RESOLVED: asserts `merge < mutation` ordering on both
  bodies and the indexed-unmark shape (stronger than the removed
  mutate-first presence asserts — the fixed ordering itself is
  pinned positionally, and the stale orderings are asserted absent).
- `r_plat_wire_rev1::f3_covers_kind_presence_frozen` — flipped
  RESOLVED: asserts `record.as_pci() != Some(source_bdf)` inside
  covers, the record-naming call shape at all three device_tree
  callers + both `declares_msi` arms, and the kernel-wide
  def+callers census = 6 (stronger than the removed `!contains("bdf")`
  assert).
- `r_plat_wire_rev1::f4_stale_residual_pin_frozen` — flipped
  RESOLVED: asserts the r_plat_rev1 pin carries the RESOLVED marker
  + the positive censuses, and the vacuous needle is gone.
- `r_plat_wire_rev1::own_mod_at_lib_end` — SUCCESSORS whitelist
  `[&str; 0] → [&str; 1]` shape adopted, `pub mod
  r_plat_wire_r1_corr;` admitted (`Re-aim` marked).
- `r_plat_rev1::axis2_unmarked_fabricated_primary_residual` — the
  F-4 re-aim itself (see Dispositions).
- `r_plat_rev1` covers needle → `msi_evidence_covers(record, source,
  evidence)` (:376-380); recount cell → `147_471` (:723);
  SUCCESSORS `[&str;3→4]` + `r_plat_wire_r1_corr`.
- `r_plat_wire1` — declares_msi needles → `!ev.list_malformed` +
  `record.id()` shapes; door needles → the `|| evidence.list_malformed`
  gates; recount cell → `147_471`.
- Collateral recount renumber `147_380 → 147_471` across 24 prior
  lane pin sites: `r42_2` (`EXPECT_LOC`), `r42_6` (`RECOUNT_CELL` +
  `DOC_CELL`), `r_boot_rev1` (×2), `r_cnode_audit1`, `r_comp_rev1`
  (×2), `r_iommu_audit1`, `r_iommu_corr`, `r_iommu_r1_corr`,
  `r_iommu_rev1`, `r_lo_audit1`, `r_lo_corr`, `r_lo_rev1`,
  `r_mem_rev1`, `r_pci_audit1`, `r_pci_corr`, `r_pci_rev1` (+ its
  doc chain at :484), `r_pci_rev1_corr`, `r_plat_audit1`,
  `r_plat_corr`, `r_urt_audit1`, `r_urt_corr`, `r_urt_r1_corr`,
  `r_urt_rev1` — all `Re-aim (plat-wire-r1-corr)` marked, prior
  `Re-aim` chains preserved. Per-file cells: `r_cnode_audit1` +
  `r_cnode_rev1` space.rs 10,777 → 10,788.
- Successor-whitelist `pub mod r_plat_wire_r1_corr;` admitted in
  the six prior last-mod pins: `r_iommu_r1_corr`, `r_lo_rev1`,
  `r_pci_rev1`, `r_pci_rev1_corr`, `r_urt_r1_corr`, `r_urt_rev1`
  (and `r_plat_wire_rev1` above).
- Fixture carries: `r36_3` / `r36_8` `MSI_EVIDENCE` consts gained
  `list_malformed: false` (clean walks — semantics unchanged).

## Recount

Mechanical recount at this lane's tree (re-executed, not copied):
**246 .rs / 147,471 LoC / 570 lexical unsafe / 135 `asm!`** — +91 LoC
net, +0 unsafe, +0 `asm!` over the plat-wire-1 merged figure
(147,380): `platform/device_tree` +67 (F-1's `list_malformed` carrier
+ the sticky merge union + the merge-only `author_msi_capability`
door; F-2's merge-before-mutate reorder; F-3's record-bdf binding),
`platform/iommu_wiring` +13 (the malformed arm's stamp-and-refuse leg
+ the `author_endpoint_msi` doc), `cap/space` +11 (the
`list_malformed` refusals + record-bdf call sites). All
`forbid(unsafe_code)`-rooted safe code. Waterfall landed: R0_14 hop
(xxxv) + §2 headline + §3 cells (`platform/` 42,517 → 42,597, `cap/`
12,586 → 12,597, total 147,380 → 147,471); the three inventory doc
tails (`UNSAFE_INVENTORY`, `RING0_COMPONENT_INVENTORY`,
`KERNEL_INVARIANTS`) each gained a `plat-wire-r1-corr recount row`.

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
246; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 147,471;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/plat-wire-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 7 `r_plat_wire_r1_corr` pins + the re-aimed residual/recount cells; `| plat-` family already whitelisted by the review merge → zero expected ledger fallout).
- `tools/check-abi-freeze.sh` — PASS byte-identical (`shared/` untouched; no pub-const/pub-struct surface moved).
- `cargo check -p veridian-kernel` — PASS (warnings only, pre-existing baseline).
- `cargo check -p veridian-kernel --features pci-program` — PASS (warnings only, pre-existing baseline).

## TCG leg — honest status

All four fixes are inside TCG-unreachable territory by the review's
own determination (QEMU 6.2 intel-iommu lacks dma-translation; the
malformed-walk and cross-slot-evidence classes are host-side
properties of the ecam probe feed): compile-verified (`cargo check`
both feature legs) and pin-anchored (ordering + refusal sites +
censuses), not TCG-executed. TCG-only evidence, never hardware.
