# REVIEW-W10-DDENV-EFFECTIVE-SCOPE — hostile independent review of lane `w10-ddenv-effective-scope`

Date: 2026-09-30. Branch `rev/w10-ddenv-effective-scope` off
`impl/w10-ddenv-effective-scope` (head `f6f2d72bf`, merge-base with
`wave1/integration` = `7da66885f`). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w10-ddenv-effective-scope` (PR #120) — the
A-M38-2 named row-13 residual consumed: `inventory_fill`'s
`has_dma_scope` publication now carries the EFFECTIVE verdict —
declared ∧ covered — through the new single-sourced predicate
`platform::iommu_wiring::dma_scope_installable`, which the claim
mint's `dma_covered` now consults instead of its own inline match.
The DDENV slot program (`device_window_len`/`corroborate`) is
untouched code-wise and therefore now counts and names exactly the
slots the mint installs: an uncovered-scope PCI record publishes
`has_dma_scope=0`, `dma_authority_slot=DDENV_SLOT_NONE`, and
`handle_slot` at the handle's real slot (was: `has_dma_scope=1`
over-declaring an authority the mint never installed, with
`handle_slot` naming an empty tail). A-M38-2's deferred record is
kept as history with the consumption recorded; §13 ABI-FREEZE
record row appended (contract-internal semantics narrowing, zero
wire-shape change); `r_m38_2` re-aimed to the truthful shape.

Verdict: **SOUND** — `0c/0M/0m/2n` (0 critical / 0 major / 0 minor /
2 notes).

Every claim was independently re-derived from the production diff
and re-executed on the host model — nothing in the lane doc, the
amendment, the sidecar, or the PR description was trusted. The
mechanism is correct: `dma_scope_installable` is **identical** to
the old inline mint verdict on every `DeviceId` variant at every
reachable call-site input (the one divergent cell —
`(Platform, tree=None)` — is provably unreachable at the mint: the
Device arm's `ok_or(ClaimError::Unknown)?` on
`tree.and_then(|t| t.device(&id))` returns before `dma_covered` is
evaluated); the Platform gate is not merely equivalent but
*necessary* (no firmware-derived unit scope can name a platform id —
`scope_to_platform` emits only `PciBus`/`Exact(Pci)` — so resolving
platform ids would deadlock every platform DMA claim); every
`has_dma_scope`/`dma_authority_slot`/`window_len` consumer
(`resolve`'s window_len, `corroborate`'s slot program, init's
SlotSpan, the e1000/tcg/vmm-smoke/virtio-blk readers) is consistent
with the effective verdict; the wire is byte-verbatim
(`INVENTORY_VERSION=2`, `DDENV_VERSION=3`, `DDENV_SLOT_NONE=0xFFFF`,
all frozen layouts — shared diffs are doc-comment-only, freeze gate
PASS); and `r_m38_2`'s re-aims recompute truthful (asserted literals
match an independent recomputation on a distinct fixture, and the
`Re-aim` markers accumulate: 7 `m38-2` + 8 `w10-ddenv` — the
deferred provenance kept).

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W10D-REV-1 | note | `kernel/tests/r01a-host/src/lib.rs` ~12136 + `kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt` ~32 | The recount annotations' per-file split is misattributed: both sites claim `+28 (iommu_wiring +19, space.rs +2, inventory_fill +7)` where the merge-base numstat nets `+19/+1/+8` (gross 9i8d / 9i1d / 19i0d — `space.rs` is +9−8=+1, `inventory_fill` +9−1=+8). The total +28 and the recount cell `158_698` re-measure truthful at this head (every drifting sibling pin's live left-hand side agrees: `(248, 158698, 633, 141)`); only the per-file attribution text is wrong. | Correction: rewrite both annotations to `space.rs +1, inventory_fill +8`. Expected-red pin `defect_n_w10d_rev1_recount_split_attribution`. |
| F-W10D-REV-2 | note | `kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt` EXPECTED-RED | The disclosure enumerates the census-literal classes and the re-aimed `r_m38_2` set but never names `r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold` — a *semantic* code-site pin freezing the deferred cell's old verbatim fill line (`entry.has_dma_scope = device.resources().dma_scope().is_some() as u8`). The consumption flips it red at lane head by design (verified: it panics on exactly that needle), and it is the integrator's one remaining NON-census re-aim — a code-shape pin outside every disclosed literal class. | Correction: name the pin (and its re-aim class) in the sidecar's EXPECTED-RED. Expected-red pin `defect_n_w10d_rev2_sidecar_names_disposition_pin`. |

## Axis dispositions (verified, not findings)

1. **Verdict equivalence — exhaustive on `DeviceId`.** `DeviceId`
   has exactly two variants. The lifted old verdict (`Pci →
   tree.map(resolve_protection)==Covered`; `Platform → true`) and
   the new mint shape (`tree.map(dma_scope_installable).unwrap_or(
   false)`) were compared cell-by-cell on an independently authored
   tree (ids distinct from the lane fixture's): covered PCI →
   true/true, uncovered PCI → false/false, unregistered PCI →
   false/false (resolve gates on `self.device(id)?`), declared-scope
   platform → true/true, scope-less platform → true/true (the
   bit's declared conjunct lives caller-side in both), namespace-0
   platform → true/true. `tree=None` + PCI: false/false. The ONLY
   divergent cell is `(Platform, None)` — old `true`, new `false` —
   unreachable at the mint because the `Unknown` early-return
   precedes the consult; `rev_lifted_verdict_equivalence` anchors
   the ordering in source and asserts the divergence only on the
   unreachable cell. `unwrap_or(false)` is a dead fail-closed arm —
   harmless, and safer than the old unconditional-true if the site
   ever reorders.
2. **Platform-id gate — sound and necessary.** `materialize_iommu_
   units`/`scope_to_platform` construct only `PciBus{segment,bus}`
   and `Exact(DeviceId::Pci)` scopes — firmware can never name a
   `PlatformNamespace` scope, so `resolve_protection` on any
   platform id is `Blocked` by construction (re-executed on the
   review tree: Blocked for declared, bare, and ns-0 platform ids).
   Had the mint gated platform claims on coverage, every platform
   DMA claim would deadlock. The unconditional `true` preserves the
   declaration-gated semantics verbatim.
3. **Consumers — all consistent with the effective bit.** No
   userland reads `has_dma_scope` directly: `resolve()` feeds it to
   `device_window_len`, `corroborate` gates `dma_authority_slot`
   and `handle_slot` on it; init's loader consumes the resolved
   `window_len` for `SlotSpan`; the e1000 stub requires
   `dma_authority_slot != NONE` (its fixture is DRHD-covered →
   unaffected), tcg_driver expects NONE for scope-less platform
   (unchanged), virtio-blk/vmm_smoke read the slots truthfully. A
   record that previously over-declared would have minted nothing
   but described an authority slot — the exact divergence this lane
   closes.
4. **Zero wire drift.** `shared/src/inventory.rs` and
   `shared/src/ddenv.rs` diffs are doc-comment-only; versions,
   sentinels, and all frozen layouts re-asserted at run time
   (`Ddenv` 1632 B, `DdenvDevice` 136 B, `InventoryPage`
   24+16·88+8·16, `InvDevice` 88 B). `device_window_len` semantics
   unchanged (irq+dma+handle+chunks — re-derived 3 vs 2). Freeze
   gate PASS on this head (26+1 drifted manifest rows all
   amendment-covered; frozen surface identical). The §13 record row
   correctly classifies the change as contract-internal semantics
   narrowing.
5. **`r_m38_2` re-aims truthful.** The uncovered cell's new literals
   (`has_dma_scope=0`, `window_len=2`, `dma_authority_slot=NONE`,
   `handle_slot=5`) recompute identically on the review fixture;
   census needles match current source text (predicate consult +
   assign-side `resolve_protection` survivors); provenance markers
   accumulate (7+8) rather than rewriting history. Verified green
   at lane head.
6. **Single-source claim.** `dma_scope_installable` is defined once
   (iommu_wiring) and consulted at exactly the mint (space.rs) and
   the fill (inventory_fill.rs); `resolve_protection` call sites in
   space.rs survive only at the two assign-side coverage consults —
   correctly *not* switched (assignment covers an already-claimed
   device on its own axis).
7. **Suite delta classified.** Tip measures 7422/322/19 vs
   merge-base 7733/0: all 322 reds are the expected-red census
   class (frozen TRACK-U/LoC/R0_14/recount literals drifting on
   +1-row/+28-LoC truth, integrator-owned re-aims), plus
   `PoisonError` cascades off mid-lock census panics (each verified
   non-behavioral — victims pass in isolation modulo the literal
   cells), plus the wave4 disposition pin of F-W10D-REV-2. The
   lane's own pin is 11/11 green; the lane's evidence numbers
   reproduce exactly. The PR's merge conflict against
   `wave1/integration` is TRACK-U/lib.rs census rows —
   integrator-owned per the lane's disclosed merge order.

## Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` — 7422 pass / 322 fail / 19 ignored at impl head (all
  classified; this lane adds +12 green `rev_*` and +2 expected-red
  `defect_*` pins, plus the +1-row census drift on sibling
  literals).
- `bash tools/check-abi-freeze.sh` — PASS (amendment-backed drift,
  frozen surface identical).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  PASS default and `--features iommu-program,virtio,r02b-i1-logical-topology`.
