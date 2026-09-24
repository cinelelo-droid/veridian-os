# REV-PCI-1 Corrective — pci-rev-1 findings discharge

Lane: `pci-r1-corr` · branch `corr/pci-rev-1` · cut from
`hoplite/parion-f1e092d0` tip `ee7bb8f1` (the pci-rev-1 review merge —
`corr/pci-rev-1` branches from the merge's tip verbatim). Both
findings of `docs/reviews/REV-PCI-1.md` (verdict REVISE 0c/0M/0m/2n —
the critical verified closed; these are the two latent nits) are
discharged here. Zero wire-shape changes — `shared/` byte-identical
(`tools/check-abi-freeze.sh` PASS); every refusal reuses an existing
typed arm (`AcpiError::InvalidDmar`, `EndpointMmioVerdict::BarUnsized`);
no new error variants.

## Dispositions

| finding | verdict | pre anchor | post anchor | what landed |
| --- | --- | --- | --- | --- |
| F-PCI-REV-1-1 (nit) | **FIXED** | `parse_device_scopes` (acpi/dmar.rs:303-320) applied the dev>31/fn>7 hop-domain gate UNIFORMLY across scope types — both richer adapters (acpi_pci_dma.rs:1591, acpi_pci_device_routing.rs match arm) gate that domain only inside PCI scope-type arms ("do not interpret path" for unknown types); a future-valid non-PCI scope would refuse the whole DMAR → deny-all | the hop-pair loop now sits INSIDE `if matches!(scope_type, DMAR_SCOPE_TYPE_ENDPOINT \| DMAR_SCOPE_TYPE_BRIDGE)` (dmar.rs:311-340) — only PCI scope records declare a {dev,fn} path to gate; unknown/future scope types keep the record with an empty, untruncated `path` and skip path interpretation | The review's sanctioned fix verbatim: the gate moved inside the PCI scope-type arm, matching both richer adapters' semantics — unknown scope types are never refused. The uniform refuses stay uniform: reserved bytes `bytes[offset + 2] != 0 \|\| bytes[offset + 3] != 0` and the `length % 2 != 0` odd half-pair check remain ABOVE the arm (they apply to every scope record regardless of type, exactly as the dma adapter's uniform `% 2` does). Downstream consumers (`wiring::dmar_scope_to_firmware`/`dmar_endpoint_bdfs`, `intel_vtd`, `main`) all match `scope_type` before touching `device`/`function`/`path`, so an uninterpreted path is safe: non-PCI scopes now survive `parse_device_scopes` instead of failing the whole table. |
| F-PCI-REV-1-2 (nit) | **FIXED** | `bar_extent` (platform/iommu_wiring.rs:630-633) decoded the 64-bit pair `(u64::from(masks[i + 1]) << 32) \| u64::from(lo & 0xFFFF_FFF0)` unconditionally — on a split arm (`masks[i] = 0` or `masks[i + 1] = 0`) it folded the OTHER slot's readback into a fabricated extent instead of `BarUnsized` | the 64-bit arm now requires BOTH dwords probed: `lo == 0 \|\| masks[i + 1] == 0` returns `None` (iommu_wiring.rs:636-640) before the combine; `None` is journaled `BarUnsized` by `author_bar_window`'s `let Some(len) = extent else` arm | The review's sanctioned fix: pair-level armed verdict over fabricated extent. `masks[i] = 0` is the per-slot arm's unarmed record (the F-PCI-1-4 contract — the low dword of an implemented 64-bit BAR always reads back nonzero: its type flags are nonzero); a zero HIGH slot either marks the unarmed half or names a non-expressible ~2^64 extent — in both cases folding the other slot's readback fabricates a claimable window. `None` → `BarUnsized` is the typed honest refusal. The 32-bit arm's single-dword complement (`(!(lo & 0xFFFF_FFF0)).wrapping_add(1)`) is unchanged — a 32-bit BAR's mask is one slot, `lo == 0` already fails-closed on `size == 0`. Doubly-latent before (arm writes fail all-or-nothing on `config_phys` today) — the parent class is now closed, not just narrowed. |

## Scope-type semantics after the arm (which records interpret paths)

- **ENDPOINT (1) / BRIDGE (2)** — PCI scopes: every declared hop pair
  is gated `device <= 31, function <= 7` (`PciBdf`'s domain); a
  bad hop refuses the whole DMAR (`InvalidDmar`) — the strictest
  downstream posture, as before.
- **IOAPIC (3) / HPET (4) / NAMESPACE (5)** — defined types whose
  {dev,fn} encoding is open; they keep the record, `path` stays
  empty, `path_truncated` stays false — never refused by a PCI-domain
  gate that doesn't name their encoding.
- **Unknown/future (6+)** — same: record kept, path uninterpreted
  ("do not interpret path") — the adapters' defer-not-refuse posture
  now holds at the envelope too. A future-valid scope can no longer
  deny-all the DMAR.

## Pin re-aims (equal-or-greater strength, all `Re-aim`/`RESOLVED` marked)

- `r_pci_rev1::axis7_residuals_frozen_at_merged_tip` — both frozen
  residuals flipped to the fixed truth: F-PCI-REV-1-1 now asserts the
  ordering `reserved-check < matches!(ENDPOINT|BRIDGE) arm < hop loop <
  dev/fn gate` on the flat body (stronger than the removed
  absence-of-type-scoping assert — the arm itself is pinned
  positional); F-PCI-REV-1-2 now asserts `64-bit arm < pair-level
  refusal < combine` ordering plus the `None` → `BarUnsized` journal
  channel (stronger than the removed absence-of-armed assert — the
  verdict site itself is pinned). Both findings marked
  `RESOLVED (pci-r1-corr)` in the doc block.
- `r_pci_rev1::recount_cells_merged_truth` — recount cell re-aimed
  `146_573 → 146_596` (`Re-aim (pci-r1-corr)` marked).
- `r_pci_rev1::lib_rs_last_mod` — SUCCESSORS whitelist
  `[&str; 1] → [&str; 2]`, `pub mod r_pci_rev1_corr;` admitted
  (`Re-aim (pci-r1-corr)` marked).
- Collateral recount renumber `146_573 → 146_596` across the 20 prior
  lane pin files: `r42_2` (`EXPECT_LOC`), `r42_6` (`RECOUNT_CELL` +
  `DOC_CELL`), `r_boot_rev1` (×2), `r_cnode_audit1`, `r_comp_rev1` (×2),
  `r_iommu_audit1` (+ its DMAR per-file cell 350→362), `r_iommu_corr`,
  `r_iommu_rev1`, `r_iommu_r1_corr`, `r_lo_audit1`, `r_lo_corr`,
  `r_lo_rev1`, `r_mem_rev1`, `r_pci_audit1`, `r_pci_corr`,
  `r_plat_audit1`, `r_urt_audit1`, `r_urt_corr`, `r_urt_r1_corr`,
  `r_urt_rev1` — all `Re-aim (pci-r1-corr)` marked, prior `Re-aim`
  chains preserved.
- Successor-whitelist `pub mod r_pci_rev1_corr;` admitted in the four
  last-mod pins that enumerate mods below them: `r_iommu_r1_corr`,
  `r_lo_rev1`, `r_urt_r1_corr`, `r_urt_rev1` (and `r_pci_rev1` above).

## Recount

Mechanical recount at this lane's tree (re-executed, not copied):
**246 .rs / 146,596 LoC / 570 lexical unsafe / 135 `asm!`** — +23 LoC
net, +0 unsafe, +0 `asm!` over the pci-rev-1 merge figure (146,573):
`acpi/dmar` +12 (F-PCI-REV-1-1's scope-type arm — the
`matches!(scope_type, ENDPOINT | BRIDGE)` wrapper + doc) and
`platform/iommu_wiring` +11 (F-PCI-REV-1-2's pair-level refusal +
doc). All `forbid(unsafe_code)`-rooted safe code. Waterfall landed:
R0_14 hop (xxxiv) + §2/§3 cells (`acpi/` 2,950 → 2,962, `platform/`
41,934 → 41,945, total 146,573 → 146,596); the three inventory doc
tails (`UNSAFE_INVENTORY`, `RING0_COMPONENT_INVENTORY`,
`KERNEL_INVARIANTS`) each gained a `pci-r1-corr recount row`.

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
246; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146,596;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/pci-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 5 `r_pci_rev1_corr` pins + the re-aimed residual/recount cells; `| pci-` family already whitelisted by the review merge → zero expected fallout).
- `tools/check-abi-freeze.sh` — PASS byte-identical (`shared/` untouched; no pub-const/pub-struct surface moved).
- `cargo check -p veridian-kernel` — PASS (warnings only, pre-existing baseline).

## TCG leg — honest status

Both fixes are inside TCG-unreachable territory by the review's own
determination (QEMU emits endpoint scopes only; the 64-bit split-arm
config-write class is all-or-nothing today): compile-verified
(`cargo check`) and pin-anchored (ordering + refusal site), not
TCG-executed. TCG-only evidence, never hardware.
