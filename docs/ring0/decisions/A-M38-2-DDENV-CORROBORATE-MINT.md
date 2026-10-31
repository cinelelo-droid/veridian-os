# A-M38-2: DDENV corroborate-vs-mint precondition divergence (m-38-2 — the first 1.x amendment)

- **Date:** 2026-09-26
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Every wire
  stays byte-verbatim: `DDENV_VERSION=2`, `INVENTORY_VERSION=2`, both
  frozen layouts, and all §7 verdicts unchanged. The only
  frozen-surface drift is additive — three new `pub` items in
  `shared/src/ddenv.rs` (one const, two fns) named in *Surface
  touched*. One divergent cell (the DMA-coverage install set) is
  recorded and deferred: its honest fix re-publishes a frozen field's
  semantics, so the code stays untouched for it. The deferred cell
  was consumed at `impl/w10-ddenv-effective-scope` — `inventory_fill`
  now publishes `has_dma_scope` as *declared ∧ covered* through the
  single-sourced `dma_scope_installable`; every other cell stands as
  recorded.

## Context

A device claim has two independent precondition evaluations over the
same device record:

- **corroborate side** — init resolves each spawn spec's
  `(namespace, record_id, class, class_tag)` against the published
  `InventoryPage` (`InventoryPage::resolve`,
  `shared/src/inventory.rs:226`), preflights the returned
  `window_len` against the spec's `claim_span`
  (`init/src/loader/claim_span.rs:160`), issues `SYS_DEVICE_CLAIM`,
  then writes the DDENV entry via `Ddenv::corroborate`
  (`shared/src/ddenv.rs`).
- **mint side** — `CapabilitySpace::device_claim`
  (`kernel/src/cap/space.rs:2979`) decodes the packed target,
  resolves the live `DeviceTree`, and builds the §2.2 install plan.

The page is only a *serialization* of the tree
(`kernel/src/loader/inventory_fill.rs`) — each side re-derives
"is this claimable" over a different representation, so the two
precondition sets can drift. This amendment enumerates them
verbatim, fixes today's truth, and converges the cells that admit a
pure-shared-code single source.

## Divergence table — check × side

| # | Check | Corroborate (resolve / corroborate / claim_span) | Mint (`device_claim`, cap/space.rs) | Verdict |
|---|-------|--------------------------------------------------|------------------------------------|---------|
| 1 | Record identity `(namespace, device_id)` present | `position(\|d\| d.namespace == namespace && d.device_id == record_id)` — inventory.rs:258 | `tree.device(&id).ok_or(ClaimError::Unknown)` — space.rs:3013 | consistent |
| 2 | Page-truncation honesty `dropped_devices != 0` / `dropped_authorities != 0` | refuses None — inventory.rs:252, :237 | n/a — mint reads the authoritative tree | corroborate-only, by design |
| 3 | Record overflow bits `rec.overflow != 0` (`INV_DEV_MMIO/IRQ_TRUNCATED`) | refuses None — inventory.rs:260 | n/a | corroborate-only, by design |
| 4 | `(class, class_tag)` match | refuses None — inventory.rs:263–264 (:245–249 authority arm) | n/a — the wire carries no class; spec-side honesty gate | corroborate-only, by design |
| 5 | Claim-target decode: `ns ∈ {0,1,2}`, bits 55:48 zero, PCI-BDF non-contract bits | n/a — init packs `(ns<<56)\|record_id` | `decode_claim_target` — space.rs:1227–1257 | mint-only plumbing, by design |
| 6 | Caller root profile = SystemManager | n/a | `root_profile(...) != Some(SystemManager)` → Invalid — space.rs:3000 | mint-only, by design |
| 7 | Ownership lifecycle (Live→Claimed, Indeterminate, Failed) | n/a | `ownership::claim_state` — space.rs:3044–3049 | mint-only, by design |
| 8 | Target CNode resolves, usable, registered root | n/a — init's `claim_span`/`stage_span` bound the spec instead | `resolve_dest_cnode`/`cap_usable`/`root_profile` — space.rs:3053–3072 | mint-only, by design |
| 9 | Window mintability: `len != 0`, `phys % 4096 == 0`, `len % 4096 == 0`, `phys + len` no wrap | **was absent** — resolve trusted the page | `window.phys() % 4096 != 0 \|\| len % 4096 != 0` → Failed — space.rs:3109 (also `MmioWindow::new` — device_tree.rs:122) | **divergent — converged by `window_mintable`** |
| 10 | Chunk-mint budget ≤ 192 | **was absent** — `device_window_len` counted slots unbounded | `mmio_mints > MAX_CLAIM_IOMEM_MINTS` → Failed — space.rs:3124 | **divergent — converged by `CLAIM_IOMEM_MINT_BUDGET` inside `mint_precondition`** |
| 11 | Declared counts inside published bounds (`mmio_count ≤ 4`, `irq_count ≤ 2`) | **clamped** — `min(INVENTORY_MAX_MMIO)` slice inventory.rs:269; `min(DDENV_MAX_*)` ddenv.rs:329–334 | structural — `register_device` refuses past capacity | **divergent (clamp vs bound) — converged: `mint_precondition` refuses** |
| 12 | IRQ caps only for `LegacyIsaLine` sources | trusts `irq_lines` (fill publishes ISA-only) — ddenv.rs:355–367 | `if let InterruptSource::LegacyIsaLine` — space.rs:3139 | consistent by fill construction |
| 13 | DMA-authority install | `has_dma_scope != 0` → publishes `dma_authority_slot` — ddenv.rs:368; counts it in `window_len` — ddenv.rs:126 | `resources.dma_scope().is_some() && dma_covered` → `Authority(DeviceDma)` — space.rs:3149; `dma_covered` = `resolve_protection` Covered for PCI, true for Platform — space.rs:3022–3028 | **was DIVERGENT — deferred; CONSUMED at `impl/w10-ddenv-effective-scope` (see below)** |
| 14 | Slot-run publication shape | saturating `u16` program — ddenv.rs:345, :353, :366, :370 (`u16::MAX` aliases `DDENV_SLOT_NONE` "not installed", never wraps into a live slot) | installs real caps at `base_slot + i` — space.rs:3287+ | consistent (saturate ≢ alias) |
| 15 | Frame-registry capacity ≥ chunk count | n/a | `free_frames < mmio_count` → CapPlumbing — space.rs:3215–3228 | mint-only, by design |
| 16 | Authority-record path (ns 2) | `dropped_authorities` + `record_id` + `grant_class` tag — inventory.rs:237–249 | `tree.authority_record` + `grant_class()` — space.rs:3033–3035 | consistent |

## Hazard — the divergent window

Two cells let a record corroborate a claim the mint does not execute
as described:

1. **Corroborate-admits, mint-refuses (rows 9–11, fixed here).** A
   record carrying an over-budget MMIO set (`window_chunk_count`
   total > 192) resolved `Some(window_len)` — init published a claim
   window and a DDENV slot program for a claim that always fails
   `ClaimError::Failed` partway through the plan, after earlier
   chunks minted nothing reachable. Likewise a corrupt page record
   (misaligned window, `mmio_count` past the array) corroborated on
   trust the mint never extends. Pre-amendment, a crafted/legacy
   inventory page could advertise a wider claim than the kernel
   would ever install.

2. **Mint-installs-less, corroborate-describes-more (row 13 —
   deferred).** A PCI endpoint whose record declares a
   `DeviceScope` but whose DRHD scope does not cover it (or no
   covering unit exists) mints *no* `Authority(DeviceDma)` cap —
   `resolve_protection` yields `Blocked`, not `Covered`. The page's
   `has_dma_scope` is a *declared-only* bit
   (`inventory_fill.rs:85` — no coverage join), so
   `device_window_len` still counts the authority slot and
   `corroborate` publishes `dma_authority_slot = <slot>` naming the
   slot the *handle* actually occupies, then `handle_slot =
   <slot+1>` naming a permanently empty slot — a wrong-slot-run
   mislabel: a driver reading DDENV fetches a `VirtioDevice` handle
   from `dma_authority_slot` and an empty slot from `handle_slot`.
   The exploit question is not "a wider cap" (the mint never mints
   it) but "DDENV describes a cap that is not there" — the
   corroborated environment mis-describes the minted window.

The reverse direction (mints a cap corroborate never validated) is
closed by rows 2–4, 6–8, 15: every mint-only gate is lifecycle or
capability plumbing corroborate structurally cannot evaluate, and
the overflow/dropped/class gates are corroborate-only honesty
checks on a page the mint never reads.

## Decision

**Converged now — pure shared code, additive, zero wire drift:**

- `ddenv::CLAIM_IOMEM_MINT_BUDGET = 192` is the single source for the
  chunk-mint budget; `cap/space.rs`'s `MAX_CLAIM_IOMEM_MINTS`
  aliases it (identical value, literal-equal).
- `ddenv::window_mintable(phys, len)` is the per-window mint shape;
  the plan loop's belt now calls it (a literal superset of the two
  clauses it replaces — `len != 0` and the `checked_add` wrap are
  already `MmioWindow`-construction guarantees, so no reachable
  behavior changes).
- `ddenv::mint_precondition(mmio, mmio_count, irq_count)` folds the
  count bounds, `window_mintable`, and the cumulative budget;
  `InventoryPage::resolve` consults it before returning
  `ResolvedClaim::Device` — corroborate now refuses exactly the
  record shapes the mint plan refuses.

Fixed invariant (today's truth, pinned by `r_m38_2`): **every record
`resolve` admits satisfies `mint_precondition`, and `resolve`'s
refusal set includes every shape the mint plan structurally
refuses** — corroborate ⊆ mint for the structural gates.

**Deferred — recorded, code untouched (row 13):** closing the
`has_dma_scope`/`dma_covered` gap needs the published page to carry
the *effective* verdict. The cheapest consumption path —
`inventory_fill` publishing `has_dma_scope` as *declared ∧ covered*
(the join runs before the fill, so `resolve_protection` is
evaluable) — is a semantic narrowing of a frozen wire field, not a
pure-shared-code change; the alternative, a distinct published
field, is an `INVENTORY_VERSION` v3 wire-shape change
(ABI-2.0-class). Both sit behind a phase that opens the
contract-internal wire's semantic gate; until then the DDENV
author's contract stands: `has_dma_scope` means *declares a scope*,
and a driver of an uncovered-scope PCI record reads a
mislabeled slot pair.

**Consumed — `impl/w10-ddenv-effective-scope`:** the deferred cell
is closed by the cheapest path named above. `inventory_fill` now
publishes `has_dma_scope` as *declared ∧ covered* — the coverage
join is evaluable because the fill runs on the same frozen tree the
claim consults — and the join is single-sourced:
`kernel/src/platform/iommu_wiring.rs::dma_scope_installable` is the
one predicate both the mint's `dma_covered` and the page's
`has_dma_scope` evaluate. DDENV code is untouched: the same
`device_window_len`/`corroborate` program now counts and names
exactly the slots the mint installs — a semantic narrowing of the
contract-internal `has_dma_scope` bit, not a wire-shape change
(`INVENTORY_VERSION` stays 2; every field and sentinel is
byte-verbatim, and `resolve_protection`/`dma_covered` semantics are
unchanged — `dma_scope_installable` is the join lifted verbatim to
a shared name). An uncovered-scope PCI record now publishes
`has_dma_scope = 0`, `dma_authority_slot = DDENV_SLOT_NONE`, and
`handle_slot` naming the handle's real slot — the DDENV window
describes the minted run verbatim.

## Surface touched

`shared/src/ddenv.rs` — `[consts shared/src/ddenv.rs]` and
`[fns shared/src/ddenv.rs]`:

- `CLAIM_IOMEM_MINT_BUDGET: u64 = 192`
- `window_mintable` — `pub const fn(phys: u64, len: u64) -> bool`
- `mint_precondition` — `pub const fn(&[InvMmio], u8, u8) -> bool`

Call sites (no decl rows): `shared/src/inventory.rs` `resolve`
consults `mint_precondition`; `kernel/src/cap/space.rs` aliases
`MAX_CLAIM_IOMEM_MINTS` and belts `window_mintable` at the plan
loop. Plus the contract `// ── A-M38-2 ──` comment block —
`DDENV_VERSION`, `INVENTORY_VERSION`, layouts, and every wire
value are byte-verbatim.

## Consequences

- A spec whose record fails the mint's structural gates now refuses
  at resolve — the journal logs the resolve failure before any
  spawn side effect, and no DDENV entry is authored for a claim
  that could never complete.
- Existing authored inventories are unaffected: every honest
  record already satisfies `mint_precondition` (fill only publishes
  construction-validated windows, in-bounds counts, in-budget
  chunk totals — the `ptgpu` program sized the bound).
- The row-13 residual is pinned, not silent: a future phase that
  consumes it (fill-side effective-scope publication, or an
  inventory v3 field) must re-aim the `r_m38_2` pins asserting
  today's divergent shape. Consumed at
  `impl/w10-ddenv-effective-scope` by the fill-side publication —
  the `r_m38_2` pins asserting the divergent shape were re-aimed to
  the truthful window and the consumption is pinned by
  `r_w10_ddenv_effective_scope`.
- `tools/freeze_manifest.py` regenerated
  `conformance/abi-freeze-1.0.manifest.txt`; the only drift rows
  are the three named `ddenv.rs` items.
