# CORR lane: SharedFrame IOMMU nested/shadow corrective (rev-w9-iommu-nested-shadow)

Lane `corr/w9-iommu-nested-shadow`, branched off
`rev/w9-iommu-nested-shadow` (PR #113) with `wave1/integration`
@ `9d0931f7f` merged in FIRST (union convention — the
exp/cdt-revoke-cascade chain fused; unique rows kept on both sides),
PR into `wave1/integration`. Closes the two findings of
`docs/reviews/REVIEW_W9_IOMMU_NESTED_SHADOW.md` (**REVISE —
0c/1M/0m/1n**) on `kernel/src/cap/space.rs` only. The wire contract is
unchanged: both fixes are record-class bookkeeping inside served
doors — `SYS_SHAREDFRAME_DMA_WIDEN` (row 86) and the unbind door's
`cfg(test)` model arm — no dispatched shape, no error variant, no ABI
cell moved; the freeze needs no amendment row.

## What landed

- **F-W9INS-REV-1 (M)** — `sharedframe_dma_widen` rewrote
  `domain.mappings` rows to the widened word and drained + replanted
  the SL twin `if row_found` with zero `fl_` legs, leaving the
  shadowed first-level ledger stale: after `bind R; map(RW); widen
  R|W` the claim row and hardware twin carried `R|W` while
  `fl_mappings` still claimed `R` — a silent divergence on a served
  path (a capable unit would program the widened word the record
  under-reported). **Fix — drain + replant in lockstep**: an
  `#[cfg(any(feature = "iommu-program", test))] if row_found` FL leg
  now runs after the SL twin inside the same hold —
  `unmap_domain_fl(did, Gpa(old_row.iova), old_row.len)` retires the
  record at the pre-widen tuple (keyed `(gpa, len)`, never
  capability-gated — records planted under earlier capable coverage
  still retire), then `map_domain_fl(bdf, did, Gva(m.user_vaddr),
  Gpa(old_row.iova), old_row.len, perms)` re-plants under the
  `domain_fl_capable` consult through the first still-assigned member
  of the recorded device-set — the SL leg's member-discriminating
  semantics verbatim (`PermissionDenied` falls through to the next
  member, every other class breaks). `perms` derives from
  `new_row_perms`, so the shadow word matches the moved claim row.
- **F-W9INS-REV-2 (n)** — `sharedframe_dma_unbind`'s `cfg(test)` arm
  drained FL with a bare `let _ =` — absorbing every
  `unmap_domain_fl` error class while the adjacent comment disclosed
  only `DomainNotFound` — where the production arm propagates via
  `map_iommu_error`. **Fix — the typed surface, verbatim**: the arm
  now `match`es the drain result; `Ok(_)` and `Err(DomainNotFound)`
  are the absorbed classes (the absent-twin skip the production
  `Ok(None)` arm mirrors, and pins that never staged a manager domain
  take it), every other class returns `Err(map_iommu_error(err))`.
  The comment now names the single absorbed class explicitly.

## Verification

The expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w9_iommu_nested_shadow.rs` —
`defect_M_w9ins_rev1_widen_leaves_shadow_stale` and
`defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors` — flip
green with ZERO edits to the review file's defect tests: the only
byte-level edit in that file is the integrator-owned census literal
`rows, 527` → `rows, 529` (the merge convention — every corr lane
re-aims sibling bookkeeping cells in place). The corr pins at
`kernel/tests/r01a-host/src/r_corr_w9_iommu_nested_shadow.rs`
(8 tests) re-derive both closures at source AND on the host model:

- `corr_widen_drains_and_replants_shadow_record` — the defect
  fixture re-run: `bind R → program → map(RW) → widen R|W` leaves
  `fl_mappings[0].perms == {read:true, write:true}`.
- `corr_widen_fl_leg_source_shape` — the FL leg's gate, drain tuple,
  per-member replant, `new_row_perms` translation, and
  `PermissionDenied`-skip semantics pinned in the flattened door
  body, positioned in lockstep between the SL replant and the
  counter.
- `corr_unbind_test_arm_typed_error_surface` — no
  `let _ = ...unmap_domain_fl(` survives in the cfg(test) arm; the
  `match` carries `DomainNotFound` absorb + `map_iommu_error`
  propagation and the comment names the absorbed class.
- `corr_unbind_prod_arm_still_propagates` — the production arm's
  `map_iommu_error` surface is still present (parity both sides of
  the cfg).
- `corr_defect_pins_unedited_recount` — both defect pins verbatim at
  the merged tip; only the census literal re-aimed.
- `corr_tracker_census` — 529 `| ` rows (528 unioned + this lane's
  END row), impl/rev Evidence amends.
- `corr_lib_admits` — sorted MODS/ROWS inserts + END decl block.
- `corr_docs_and_sidecar` — review addendum, this lane doc, and the
  sidecar's verbatim gate tails.

## Merge

`origin/wave1/integration` @ `9d0931f7f` merged into the rev head
with the union convention: all conflict-marker lines stripped
(including nested `Temporary-merge`/`merged-common-ancestors`
variants and `|||||||` diff3 ancestor markers), unique rows unioned —
TRACK-U END rows (528 total: rev + exp chains), R0_14 §3 cluster
cells (`cap/` 17,492, `syscall/` 10,040, `iommu/` 8,979, `sched/`
7,910, `**total**` 247 files / 157,422), lib.rs `recount:kernel_loc`
list (merged-tip entry `157_422` on top — first arm wins) and END
decls (r_w9 + r_rev_w9 + r_exp_revoke unioned, corr decl appended).

Merged-tip census re-derived over the worktree (kernel/src =
247 files / 157,422 LoC / 628 `unsafe` / 141 `asm!`; cap/ 17,492;
syscall/ 10,040; iommu/ 8,979; sched/ 7,910; ipc/ 1,693; mm/ 5,982;
virtio/ 15,299; pci/ 1,294; loader/ 912; acpi/ 2,962; platform/
42,652; component/ 18,041; arch/ 17,825; space.rs 15,562; cdt.rs 514)
and swept across the host-pin suite's frozen literals —
`156_715`/`157_087` → `157_422`, `15_219` → `15_562`, `10_027` →
`10_040`, `17_149` → `17_492`, `rows, 517/526/527` → `rows, 529`,
TRACK-U `re-derived — 156,715` cells → `157,422` (×12) — each in code
position with `/* Re-aim (merge-corr-w9-iommu-nested-shadow): census
re-derived at merged tip */` (or the row-variant `unioned END rows +
corr — live recount`) prepended to the existing comment chain;
historical lane-head literals inside quoted needles stay.

Zero bytes in `ipc-model`/`loom`; ABI surface untouched — no §13
amendment row, frozen at 1.0, `bash tools/check-abi-freeze.sh` PASS.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none`

Verbatim tails in `kernel/logs/solo-integration/corr-w9-ins.cmd.txt`;
PR base `wave1/integration`.
