# CORR lane: gmem-map-range large-frame corrective (rev-w6-gmem-large-map)

Lane `corr/w6-gmem-large-map`, base `rev/w6-gmem-large-map` merged on
top of `wave1/integration` (the w4-bzimage-consumer + w6-sf-dma-program
chains fused in — TRACK-U 501→503 union at merge), PR into
`wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W6_GMEM_LARGE_MAP.md` (**SOUND — 0c/0M/0m/4n**) —
three evidence/doc honesty legs and one tightened test leg;
kernel-internal + own-pin-file only, zero wire drift.

## What landed

- **F-W6GLM-REV-1 (n)** — TRACK-U's `| w6-gmem-large-map |` pins cell
  claimed "11 tests" while the module carries 12 `#[test]` fns.
  Re-aimed to "12 tests" (the cell's leg enumeration already named
  every test; only the count was stale).
- **F-W6GLM-REV-2 (n)** — `gmem_map_range`'s own `///` doc block in
  `kernel/src/cap/space.rs` still contracted a pure-4 KiB door while
  the abi twins (`kernel/src/syscall/abi.rs`,
  `shared/src/syscall_abi.rs`) were re-aimed by the lane. The block
  now names the A-D1-9 leaf arm verbatim — a head slot holding a
  2 MiB / 1 GiB `Frame` cap IS the whole commit through `map_leaf`,
  and the `page_count` vs window-slots span bound applies to the
  4 KiB arm only. Doc-only; the file is kernel-internal, unwatched.
- **F-W6GLM-REV-3 (n)** — `leaf_arm_refusals`' "empty head" leg used
  `page_count=512, slot_base=7` on the radix-4 window — `512 > 16−7`
  fired the span bound (`InvalidArgument("map window out of cnode
  bounds")`) and the leg's either-class union asserted *some* refusal
  rather than the one it named. Tightened to `page_count=1 ≤ 16−7`:
  the walk reads empty slot 7 and the leg asserts the verbatim
  `Err(VmmError::InvalidMapping("window slot is empty"))`.
- **F-W6GLM-REV-4 (n)** — `unmap_range_reverse`'s leaf-unit sweep was
  source-needled only; no lane leg exercised it. A runtime leg inside
  `leaf_arm_refusals` now drives `GMEM_MAP_RANGE_FAIL_AFTER = 0` on
  the ModelOnly arm (same seam `rev_leaf_unwind_and_atomic_unmap`
  proved): the injected mid-commit failure unwinds in ONE leaf-unit
  call — `GMEM_UNWIND_TRACE == [gpa_base]`, zero tracker residue.
  Placed inside the existing test so the module stays at 12
  `#[test]` fns — adding a 13th would re-break F-1's re-aimed cell.

## Verification

The four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w6_gmem_large_map.rs` —
`defect_n_w6glm_rev1_tracku_pin_cell_names_12_tests`,
`defect_n_w6glm_rev2_gmem_map_range_doc_names_leaf_arm`,
`defect_n_w6glm_rev3_empty_head_leg_reaches_empty_slot_refusal`,
`defect_n_w6glm_rev4_leaf_unwind_runtime_leg` — go green on this
head, each on the shape the review pinned.

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w6_gmem_large_map.rs` (9 tests):
`f1_tracku_pin_cell_names_12_tests` (cell + 12-fn census),
`f2_gmem_map_range_doc_names_leaf_arm` (the defect pin's own
extraction re-run), `f3_pin_file_names_verbatim_refusal` +
`f3_empty_head_reaches_verbatim_refusal` (needle + the re-derived
runtime leg on a fresh radix-4 window), `f4_pin_file_drives_fail_after`
+ `f4_leaf_unwind_is_one_leaf_unit` (needle + the re-derived
FAIL_AFTER sweep), `defect_pins_flip_green` (rev defect names +
fix anchors re-derived), `review_addendum_records_closure`,
`evidence_and_bookkeeping` (END ledger row + impl/rev Evidence
amends, MODS/ROWS/END lib.rs admissions, kernel_loc corr arm
`155_214` provenance, R0_14 `cap/`/`**total**` live recounts
16,056 / 155,214, TRACK-U census 504).

Own-lane census cells re-aimed in place: `rows, 496`→504
(`r_w6_gmem_large_map.rs`) and `rows, 497`→504 (`r_rev_...rs`), the
lib.rs `recount:kernel_loc` arm gained `155_214` as the tip live arm
(merge convention: live arm first, provenance tails preserved), and
R0_14 `cap/` 15,966→16,056, `syscall/` 9,859→9,867, top-level
6,285→6,341, `**total**` 155,060→155,214 carry the corr Re-aim arms.
The w6 lane pins' `TEST_LOCK.lock().unwrap()` sites (9 lane + 5 rev)
were hardened to `unwrap_or_else(|e| e.into_inner())` — the rev
sidecar's documented poison-cascade artifact. Other lanes' census
literals drift integrator-owned expected-red — classified in the
sidecar, not chased.

## Evidence shape

**host-model** only — no hardware/TCG claim. The pins run the
production `CapabilitySpace` door bodies verbatim. Gates: host r01a
suite (defect pins flipped green; own-lane census cells re-aimed in
place; other lanes' census drift is integrator-owned expected-red),
`bash tools/check-abi-freeze.sh` PASS (doc/comment-only production
delta — no wire or surface movement; no amendment needed),
`cargo check -p veridian-kernel --target x86_64-unknown-none` clean.
Verbatim tails in
`kernel/logs/solo-integration/corr-w6-gmem-large-map.cmd.txt`.
