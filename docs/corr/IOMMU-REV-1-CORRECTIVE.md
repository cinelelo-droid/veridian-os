# REV-IOMMU-1 Corrective — iommu-rev-1 findings discharge

Lane: `iommu-r1-corr` · branch `corr/iommu-r1` · cut from
`hoplite/parion-f1e092d0` tip `262666b4` (the iommu-rev-1 review merge —
`corr/iommu-r1` branches from the merge's tip verbatim). All three
findings of `docs/reviews/REV-IOMMU-1.md` (verdict REVISE 0c/0M/1m/2n —
all 16 a-iommu-corr claims verified, these are the escapees) are
discharged here. Zero wire-shape changes — `shared/` byte-identical
(`tools/check-abi-freeze.sh` PASS); every residue reuses existing
`IommuError`/`PmmError` types; no new error variants.

## Dispositions

| finding | verdict | pre anchor | post anchor | what landed |
| --- | --- | --- | --- | --- |
| F-IOMMU-REV-1-1 (minor) | **FIXED** | `unwind_attached_device` (iommu/mod.rs:2146-2179) ran `unprogram_device_context` first; its internal `unprogram_device_irte` (intel_vtd.rs:1488) cleared slot+`forget_sid` unconditionally BEFORE the lease consult at :2178 — `GateIrteLease` dead code on the dominant arms | the lease provenance reaches the context leg: `unwind_attached_device` derives `let preserve_irte = lease.map_or(false, GateIrteLease::slot_preexisted)` (mod.rs) and passes it through `unprogram_device_context(manager, domain, bdf, preserve_irte)`; the context leg's own IRTE teardown runs only under `if !preserve_irte` (intel_vtd.rs:1497-1499) | The review's option (a) — the lease consult now reaches the dominant arm, so "a sid slot that pre-dated the call is preserved byte-identical" is TRUE on every arm the lease reaches: the `attach_device` Err arm tears down via `unprogram_irte_under_lease` (unchanged — sole teardown there), the `ensure_domain_root`/`program_device_context` Err arms carry `preserve_irte` through the context leg itself, and the trailing consult stays as the belt for a partial teardown (an IEC invalidate refusal inside the context leg leaves the sid recorded — the consult retries the clear). The detach tail passes `false` — a real detach is not lease-protected and always drops the IRTE. The doc at the context leg names which callers preserve vs clear and why (`UNLESS preserve_irte`); the attach comment names the mechanism per-arm instead of asserting the claim bare. An IRTE preserved-for-lease is never cleared by a leg that bypasses the consult. |
| F-IOMMU-REV-1-2 (nit) | **FIXED** | `f_1_8` pin sliced `fn_body(&modrs, "fn unwind_attached_device(")` — the column-0 free fn over-extended to EOF; `unprogram_device_irte` 0× in the real body, matching only via `attach_gate_program_irte`/:2261 + `unprogram_irte_for_attach`/:2289 | f_1_8 binds `top_fn_body(&modrs, "fn unwind_attached_device(")` (the real `\n}` close); the asserted needles (`preserve_irte`, `GateIrteLease::slot_preexisted`, `unprogram_device_context`, `set_blocked_domain`, `unprogram_irte_under_lease`) all live inside the real body; `!unwind.contains("unprogram_device_irte")` now asserts the truth — the IRTE teardown rides inside the gated context leg | The fn_body over-extension class, same fix the a-iommu-corr lane used twice: `top_fn_body` for column-0 free fns, `fn_body`/`nth_fn_body` kept for indent-4 impl methods. Sibling census closed: every column-0 free-fn slice in `r_iommu_corr.rs` (13 sites — `map_domain_range` ×2, `flush_domain`, `unmap_domain_range` ×2, `attach_and_program_device`, `unwind_attached_device`, `qi_submit_sync`, `parse_ivhd_device_entries`, `ivhd_entry_len`, `parse_rmrr`, `parse_drhd`, `quiesce_msi_route`, `slpt_index`, `run_roundtrip`) now binds at top_fn_body; presence needles verified in-body, absence needles still hold (the slice only narrows). The same conversion applied where this lane touched `r_iommu_rev1` (`map_domain_range`/`unmap_domain_range`/`*_existing`/`ivhd_entry_len`/`parse_rmrr`/`parse_drhd`/`unprogram_device_context`/`qi_submit_sync`/`program_msi_irte`). |
| F-IOMMU-REV-1-3 (nit) | **FIXED** | `if let Ok(aw)` :479 in the `!recorded` belt (aw-Err → SLPT prefix clear skipped unlogged) + `let _ = PMM.lock().free(phys, order)` :838 + `let _ = self.table_pages.push(page)` :844 — added while claiming "every `let _ =` swallow dead / every residue serial-logged" | the aw resolve is a `match` with the Err leg logging `map_iova unwind residue: aw resolve` (same residue family the other belt arms use); the buddy-free arm logs `alloc-block unwind residue: buddy free {:?}` and the record-push arm logs `alloc-block residue: record push full` — `allocate_table_block` carries no `let _ =` | The arms stayed unreachable-but-honest (the capacity pre-check under the same hold still makes them dead in practice) — the review's "log/handle honestly" disposition, not deletion: a broken capacity invariant now surfaces typed serial residue instead of a silent swallow. |

## Per-arm teardown semantics (which arms preserve vs clear, and why)

- **`attach_device` Err arm** — sole teardown = `unprogram_irte_under_lease`:
  `slot_preexisted` → preserve byte-identical; gate-created → drop.
- **`ensure_domain_root` / `program_device_context` Err arms** — the
  dominant arm the review filed: `preserve_irte` is derived from the
  same lease and gates the context leg's internal IRTE drop; the
  trailing consult remains as retry belt for partial teardown.
- **`detach_and_deprogram`** — `preserve_irte=false`: detach drops the
  IRTE unconditionally (no lease on this arm — a provisioned slot is
  the caller's own detach responsibility).
- **The gate's own paths** (`attach_gate_program_irte` refuse arm,
  `unprogram_irte_for_attach`) — unchanged: provenance-gated,
  `IRTE preserved` serial marker on the preserve arm.

## Pin re-aims (equal-or-greater strength, all `Re-aim`/`FIXED` marked)

- `r_iommu_corr::f_1_8` — the vacuous slice converted (above); needles
  strengthened: `preserve_irte` < `unprogram_device_context` <
  `set_blocked_domain` < `unprogram_irte_under_lease` ordering +
  `GateIrteLease::slot_preexisted` + `!unwind.contains("unprogram_device_irte")`.
- `r_iommu_rev1::map_iova_consult_and_belt_verified` — the frozen
  `if let Ok(aw)` assert flipped: `match self.domain_intel_aw` +
  `map_iova unwind residue: aw resolve` present, `if let Ok(aw)` absent.
- `r_iommu_rev1::table_block_and_flush_did_verified` — the two `let _ =`
  asserts flipped: `alloc-block` residue logs present, `let _ =` absent.
- `r_iommu_rev1::attach_lease_shape_and_rev1_1_frozen` — the frozen
  bypass flipped to the gated shape: `preserve_irte` derived before the
  context leg; `unprogram_device_context` carries the param and
  `if !preserve_irte` gates `unprogram_device_irte`; detach passes
  `false`; the bypass comment asserts gone.
- `r_iommu_rev1::evasion_census_cells` — F-REV-1-2 cell flipped:
  `top_fn_body` binding asserted, `= fn_body(` absence (the honest
  non-substring form) asserted.
- `r_iommu_rev1` column-0 `fn_body` call sites converted to
  `top_fn_body` throughout (the same class — the file's presence
  needles all verified inside real bodies).
- `r27_7::detach` — the `unprogram_device_context(&mut *self, domain,
  bdf)` needle re-aimed to carry `, false` (the explicit opt-out).
- `r_iommu_audit1::f_iommu_1_8` + `r_iommu_rev1::attach_…` — both keep
  their `program_device_irte` < `attach_device` ordering; the attach
  comment's new arm-name ("the post-IRTE assign Err arm") avoids the
  `attach_device` token so the needle still binds the call site.

## Recount

Mechanical recount at this lane's tree (r42_6 convention — re-executed,
not copied): **248 .rs / 146,488 LoC / 570 lexical unsafe / 135 `asm!`**
— +66 LoC net, +0 unsafe, +0 `asm!` over the REV-IOMMU-1 merge figure
(146,422): `iommu/mod` +55 (the typed `aw resolve` belt arm, the two
`alloc-block` residue logs, the `preserve_irte` unwind plumbing and the
doc scope) and `iommu/intel_vtd` +11 (the parameter, the gate, the doc
note). Waterfall landed: R0_14 hop (xxxi) + §2/§3 cells (`iommu/`
8,377 → 8,443); the three inventory doc tails (`UNSAFE_INVENTORY`,
`RING0_COMPONENT_INVENTORY`, `KERNEL_INVARIANTS`) each gained an
`iommu-r1-corr recount row`; recount cells re-aimed 146,422 → 146,488
in `r42_2` (`EXPECT_LOC` + publish needle), `r42_6`
(`RECOUNT_CELL`/`DOC_CELL`), `r_boot_rev1`, `r_cnode_audit1`,
`r_comp_rev1`, `r_iommu_audit1` (+ its INTEL_VTD 1940→1951 / MODRS
2643→2698 per-file cells), `r_iommu_corr` (+ its audit cross-pin
`146_422`→`146_488`), `r_iommu_rev1`, `r_mem_rev1`, `r_sys_rev1`
(cross-pin), `r_urt_audit1`, `lib.rs` banner comments — all
`Re-aim (iommu-r1-corr)` marked.

## Gates (recorded verbatim in `kernel/logs/solo-integration/iommu-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS byte-identical.
- `cargo check -p veridian-kernel` — clean (warnings pre-existing baseline); the `iommu-program` feature arm also verified via `cargo check -p veridian-kernel --features iommu-program` (text-verified pins cover it per lane convention).

TCG-only evidence, never hardware.
