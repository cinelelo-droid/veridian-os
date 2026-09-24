# REV-CNODE-1 Corrective — cnode-rev-1 findings discharge

Lane: `cnode-r1-corr` · branch `corr/cnode-r1` · cut from
`hoplite/parion-f1e092d0` tip `ca15fa87` (the audit-iommu-1 merge-fix).
The single finding of `docs/reviews/REV-CNODE-1.md` (verdict REVISE
0c/0M/0m/1n) is discharged here — comment-only, zero code delta;
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS).

## Dispositions

| finding | verdict | stale/missing cell | discharged cell | what landed |
| --- | --- | --- | --- | --- |
| F-CNODE-REV-1-1 (nit) | **FIXED** | the `F-CNODE-1-5: documented-dead arm` comment landed only at `cdt.rs:334-337`; the `space.rs` registry twins kept the same dead arm undocumented | all four dead arms documented: `cdt.rs` `alloc_node` :334-337 (pre-existing) + `space.rs` `alloc_object` :1286-1290, `alloc_dma_domain` :1399-1403, `test_materialize_object::place` :7639-7647 | The review's "either comment the twins or narrow the doc's claim" discharged on the comment side: each twin's arm verified provably dead before documenting, with the marker placed as the first line inside each `checked_add` else — and the two pins that asserted (or froze) the gap re-aimed to content, closing the suite-invisible channel the review named. |

## Per-site deadness proofs (verified, not assumed)

`GEN_RETIRED == u32::MAX` (`space.rs:98`); a `checked_add(1)` else-arm
fires iff `generation == u32::MAX` at entry.

- **`alloc_object` (:1285)** — DEAD by construction, the cdt.rs proof
  verbatim: the loop's own guard `:1282` skips
  `slot.object.is_some() || slot.generation == GEN_RETIRED`, so no
  `u32::MAX` slot reaches the arm; generations only ever climb
  (`RegistrySlot` doc `:118-119` — bumped on allocate, never on free).
- **`alloc_dma_domain` (:1393→:1398)** — DEAD by the same
  construction: identical guard at `:1390→:1395` on the
  `dma_domains` loop.
- **`test_materialize_object::place` (:7628→:7638)** — DEAD by
  state, NOT by the filter proof — `place()` skips only
  `object.is_some()` and would fire the arm on an already-retired
  empty slot if one existed. None can exist in the three tables
  place() visits (`endpoints`/`notifications`/`frames` — the match
  at :7659-7685): `GEN_RETIRED` is minted only inside the overflow
  arms themselves (`:1291`/`:1404`/`:7648` — a fixpoint that can't
  start), by the `#[cfg(test)]` `test_set_dma_domain_generation`
  seeder (`:7943`, `dma_domains`-scoped — a table place() never
  visits), or by a legitimate climb to `u32::MAX` inside
  `alloc_object`, which lands the slot *occupied* (place()
  early-returns on `object.is_some()`); only a ~4-billion-alloc
  climb-then-free could leave an empty retired slot — the corner
  case the arm retires. Disposition stands as documented-dead,
  with the comment naming the real proof rather than the twins'.

## Pin re-aims (content, not ordering — the gap is now suite-visible)

- `r_cnode_audit1::f_cnode_1_5_dead_checked_add_arm` — was
  ordering-only (`tomb < add`). Kept the ordering assert; added the
  content needles: `checked_add(1) else {\n<indent>// F-CNODE-1-5:
  documented-dead arm` present ×1 in `alloc_node` (12-space comment)
  and ×3 in space.rs (16-space comments — the marker must be the
  first line inside each else).
- `r_cnode_rev1::nits_verified_and_f5_residual_frozen` — the frozen
  residual cell flipped to the closed truth: flat needle
  `checked_add(1)else{//F-CNODE-1-5:documented-deadarm` ×1 cdt +
  ×3 space.rs, and the retirement bodies `slot.generation=GEN_RETIRED;`
  still ×3. A twin losing its marker — or a fourth undocumented twin
  appearing — now trips the pin.
- `r_cnode_audit1` + `r_cnode_rev1` space.rs LoC cells 10,721 →
  10,740 (+19 comment lines).
- `r_iommu_audit1`'s ledger-END successor-whitelist gained
  `| cnode-` — the cnode-rev-1 family propagation (40 sites)
  missed this one; the lane row would otherwise trip it.

## Recount

Mechanical recount at this lane's tree (r42_6 convention — re-executed,
not copied): **248 .rs / 145,847 LoC / 564 lexical unsafe / 133
`asm!`** — the delta is entirely `cap/space` +19 comment lines
(zero code delta; `cap/` cluster 12,530 → 12,549, `space.rs`
10,721 → 10,740; `CDT.lock()` 27, `debug_assert!` 3, unsafe/asm
unchanged). Waterfall landed: R0_14 hop (xxviii) + §2/§3 cells +
the three inventory doc tails (`UNSAFE_INVENTORY`,
`RING0_COMPONENT_INVENTORY`, `KERNEL_INVARIANTS`) each gained a
`cnode-r1-corr` recount row; recount cells re-aimed 145,828 →
145,847 in `r42_2` (`EXPECT_LOC` + publish needle), `r42_6`
(`RECOUNT_CELL`/`DOC_CELL`), `r_comp_rev1`, `r_boot_rev1`,
`r_iommu_audit1` — all `Re-aim (cnode-r1-corr)` marked.

## Gates (recorded verbatim in `kernel/logs/solo-integration/cnode-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS byte-identical (comment-only).
- `cargo check -p veridian-kernel` — clean (warnings pre-existing baseline).

TCG-only evidence, never hardware.
