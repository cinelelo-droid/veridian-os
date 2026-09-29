# REVIEW-W6-GMEM-LARGE-MAP — hostile independent review of lane `w6-gmem-large-map`

Date: 2026-09-29. Branch `rev/w6-gmem-large-map` off
`impl/w6-gmem-large-map` (head `de32bf9d`, merge-base with
`wave1/integration` = `dd5710e3`). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w6-gmem-large-map` (PR #82) — the A-D1-9
`SYS_GMEM_MAP_RANGE` leaf arm (row 73): a head window slot holding a
live 2 MiB / 1 GiB `Frame` cap IS the whole commit — one 512- /
262144-page WB leaf interval via `GuestMemoryObject::map_leaf`,
`Ok(run_pages)` in RDX, the `page_count > window_slots − slot_base`
span bound confined to the 4 KiB arm — closing the A-D1-5
'production-latent' backing gate so door-committed leaves compose
into SharedFrame huge/gigantic installs. Plus `unmap_range_reverse`'s
leaf-unit sweep, the abi-twin doc rows, the §8 amendment record, the
manifest row, the TRACK-U/R0_14 census re-aims, and a 12-test host
pin module.

Verdict: **SOUND** — `0c/0M/0m/4n` (0 critical / 0 major / 0 minor /
4 notes).

Every claim was independently re-derived from the production diff and
the ledger cells were independently recounted — nothing in the lane
doc, A-D1-9, the sidecar, or the PR description was trusted. The
mechanism is correct, the gates report verbatim what I reproduced,
and the wire disclosure is honest (the one wire-observable change —
a refused→refused error-class swap — is named in A-D1-9 with an
example naming both classes). The lane's sins are one stale doc
comment, one pin leg whose name overclaims what it exercises, one
off-by-one bookkeeping count, and one coverage gap.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W6GLM-REV-1 | note | `TRACK-U-NATIVE-USERLAND.md` lane row `\| w6-gmem-large-map \|` (pins cell) vs `kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs` | The cell claims "11 tests"; the module defines **12** `#[test]` fns, the scoped run reports `12 passed`, and the lane's own sidecar calls it "this lane's 12-test pin" and lists all 12 by name. Same class as F-W2-VCPU_SREGS_72-3. | Re-aim the cell to 12 tests. Expected-red pin `defect_n_w6glm_rev1_tracku_pin_cell_names_12_tests`. |
| F-W6GLM-REV-2 | note | `kernel/src/cap/space.rs:8766` (`gmem_map_range` doc block) | The function's own `///` contract still documents the pure-4 KiB door — "Every slot in the requested window range must hold a live 4 KiB `Frame` cap … commits the maximal contiguous-phys PREFIX run … `Npt::map_range_4k`" — with no mention of the leaf arm the body now heads. The ABI twins (`kernel/src/syscall/abi.rs`, `shared/src/syscall_abi.rs`) WERE re-aimed with the leaf arm, so the in-code contract contradicts the public doc rows a few frames up the dispatch. Kernel-internal doc drift — unwatched, but the next reader of this function reads a contract its body no longer keeps. | Re-aim the `gmem_map_range` doc block to name the leaf arm (as the twins already do). Expected-red pin `defect_n_w6glm_rev2_gmem_map_range_doc_names_leaf_arm`. |
| F-W6GLM-REV-3 | note | `kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs` `leaf_arm_refusals` — "Empty head slot" leg (~:419) | The leg issues `slot_base = 7`, `page_count = 512` into a radix-4 (16-slot) window whose slot 7 is empty: the head peek yields `head_leaf_pages = 0` → the 4 KiB arm → the span bound `512 > 16 − 7` answers `InvalidArgument` **before the walk reads the empty slot**. The named refusal — `InvalidMapping("window slot is empty")` — is never exercised by this leg, and the `InvalidMapping \| InvalidArgument` union assert cannot distinguish which fired. (The real empty-slot refusal still exists — it is re-executed first-hand in this review's `rev_gate_order_and_refusal_shapes` leg with `page_count = 1`, which does reach the walk.) | Tighten the leg: a `page_count ≤ window_slots − slot_base` empty-head call reaching `InvalidMapping("window slot is empty")` verbatim — or rename the case to what it pins (the empty-head → 4 KiB-arm → span-bound path). Expected-red pin `defect_n_w6glm_rev3_empty_head_leg_reaches_empty_slot_refusal`. |
| F-W6GLM-REV-4 | note | `kernel/src/vm.rs:1095–1153` (`unmap_range_reverse` leaf-unit sweep) vs `kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs` | The new leaf-unit sweep (`unit_pages = 1 << (granule_bits − 12)`, the `ept.unmap_leaf`/`npt.unmap_leaf` residue legs) is source-needled only — no runtime pin in the lane file exercises a leaf commit's mid-map backend failure. The seam reaches it: `GMEM_MAP_RANGE_FAIL_AFTER` compares `< len_bytes / 4096`, so any store `< 512` fails a 2 MiB ModelOnly commit, and `GMEM_UNWIND_TRACE` then records exactly `[gpa_base]` — one `unmap_leaf`-unit call, not a 512-entry page sweep. This review re-executes that leg (`rev_leaf_unwind_and_atomic_unmap`) and the behavior is correct — the gap is that the lane's own pin file never asks the question. | Add a leaf-arm failure-unwind leg to the lane pin file (FAIL_AFTER injection + one-entry trace + empty tracker). Expected-red pin `defect_n_w6glm_rev4_leaf_unwind_runtime_leg`. |

## Axis dispositions (verified, not findings)

1. **Arm select + gate battery — verbatim, fail-closed.** The bounds
   split `page_count == 0 || slot_base ≥ window_slots` runs first
   (space.rs ~8813); the head-granule peek
   `window.get(slot_base).filter(Frame).and_then(frame_object)` maps
   `size_bits` → 512 / 262144 / 0; only `head_leaf_pages == 0` takes
   the span bound. The leaf arm then runs the 4 KiB arm's per-slot
   battery on the head slot in identical order — slot-present →
   `Frame`+`WRITE` → `require_valid_cdt` → `cap_names_live_object`
   (generation-exact — `frame_object`/`get_object` are
   generation-blind but the live check masks the peek's recycled-id
   reads; a stale cap naming a recycled large frame still refuses
   stale, never commits a resurrected object) — then the leaf gates
   `page_count < head_leaf_pages` → `InvalidArgument`, `gpa_base`
   not leaf-aligned → `InvalidGpa`, all pre-commit. Non-head large
   frames keep `InvalidMapping("window frame is not 4KiB")`
   verbatim (re-executed).
2. **The disclosed ordering swap is a wire-class change — disclosed
   honestly.** For inputs failing BOTH the 4 KiB span bound AND a
   head-slot cap gate (foreign cap without `REVOKE`, non-WRITE cap,
   non-Frame slot), the old door answered `InvalidArgument` →
   `SYS_ERR_VM_INVALID`; the new door answers the cap-gate refusal →
   `SYS_ERR_VM_DENIED`. A-D1-9 names it with an example ("a foreign
   head without REVOKE answers the share-rule refusal rather than
   bounds"); the refused input set is unchanged and both classes are
   pre-existing on this door. Re-executed: foreign-no-REVOKE +
   overspan → `CapSpace` (DENIED class) on this head.
3. **Commit shape — one interval, leaf-honest.** `map_leaf`
   (vm.rs:789) is the `{21,30}` alphabet with both-ends leaf
   alignment → `map_range_typed(gpa, hpa, 1<<(bits−12), …,
   size_bits)`: 4 KiB-alignment, `pages ≤ u32::MAX`, `checked_add`
   overflow, `GUEST_PHYS_LIMIT` (2^48), perms, overlap refusal,
   granule-keyed coalescing (`iv.granule_bits == granule_bits` +
   `merged_len ≤ u32::MAX` — a leaf never fuses with a 4 KiB
   interval), capacity preflight — all before the backend call. The
   4096-slot CNode ceiling never bounds a leaf commit
   (`MAX_CNODE_RADIX_BITS = 12`, space.rs:166). Re-executed: 2 MiB →
   `Ok(512)` granule-21, 1 GiB → `Ok(262144)` granule-30, interior
   resolve `hpa_base + (gpa − gpa_base)` verified, exclusive end not
   covered, second page-indexed leaf (slot 512) fuses to one
   1024-page granule-21 interval.
4. **Unwind + unmap — leaf-atomic end-to-end.** `unmap_range_reverse`
   sweeps `(0..pages/unit_pages).rev()` at the commit's own granule
   with per-backend `unmap_leaf`/`unmap_4k` arms keyed on
   `unit_pages`; residue counting unchanged. `unmap_4k` removes the
   whole leaf covering `gpa` (leaf mask), head/tail shrink or
   leaf-aligned split for fused intervals, interior-on-full preflight
   before the backend walk. `unmap_frame_translations`
   (space.rs:12266) iterates leaves already. Re-executed:
   FAIL_AFTER=0 on a 2 MiB commit → `InvalidMapping` +
   `GMEM_UNWIND_TRACE == [gpa_base]` (one call) + empty tracker;
   `gmem_unmap` at a leaf interior removes the whole leaf interval;
   on the fused interval it splits at the leaf boundary.
5. **Backend legs — pre-existing shapes.** `map_ps_leaf`/`map_leaf`/
   `unmap_leaf` on `vmx.rs:601`/`svm.rs` are the legs `map_iomem`
   has exercised since A-38-1: leaf alignment + `GUEST_PHYS_LIMIT` +
   free-entry checks (1 GiB refuses a covered-pdpte with R|W|X;
   2 MiB refuses a PS-leaf pdpte, walks the PD pointer otherwise).
   ModelOnly is the honest host evidence class — the PS-leaf write
   legs remain TCG/K-class, which the lane doc + sidecar both state.
6. **Composition — end-to-end.** A door-committed leaf satisfies
   `sharedframe_map`'s committed-coverage + per-page
   `(hpa, uc)`-resolution + `size_bits`-identity consults:
   `sharedframe_derive` → `sharedframe_map` HUGE at the leaf base and
   1G at the gigantic base install and return the frame's phys base;
   the 262143-resolve interior walk composes. Re-executed on
   ModelOnly.
7. **Census + bookkeeping — independently recounted, all exact.**
   `kernel/src` = 154,022 (Δ+149 = space.rs +85 → 13,526, vm.rs +56
   → 3,195, abi twins +8 → 9,808); `cap/` = 15,365, top-level =
   6,225 — R0_14's four cells match. TRACK-U `| ` rows = 496 with
   the lane's END row last. vmx cfg sites 24→25, svm 27→28, sum
   59→61 (the two leaf-unit arms) — r41_1 literals match. The §13
   row + manifest row name the real touched set; `syscall/mod.rs`'s
   hunk is comment-only (the "body sha256 stable" claim holds);
   lib.rs MODS/ROWS inserts are sorted + the END decl carries the
   `successor_admits` note. The one exception is F-W6GLM-REV-1's
   pins-cell undercount.
8. **Suite split — honest.** `7267 passed; 82 failed; 19 ignored` —
   reproduced byte-for-byte against the sidecar tail. All 82 are
   sibling census literals re-aimed by this lane's own bookkeeping
   (74× TRACK-U `496` vs `495`; 8× kernel/src LoC recount-class
   `154_022` vs `153_873`/`"154_022"` vs `"153_873"`), i.e.
   integrator-owned expected-red as the brief classifies them. Zero
   behavioral failures; the lane's own 12 tests + re-aimed
   r30_2/r41_1/r42_*/r_vmm_* needles are green.
9. **abi-freeze + kernel check — clean.** `bash
   tools/check-abi-freeze.sh` → all PASS ("frozen surface identical
   to committed manifest"); `cargo check -p veridian-kernel
   --target x86_64-unknown-none` → Finished (warnings only,
   pre-existing classes — the E0133 dma_domain report is a
   pre-existing future-incompat warning, not this lane).

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/w6glr \
  cargo test --manifest-path /tmp/w6glr/kernel/tests/r01a-host/Cargo.toml --lib
  → FAILED. 7267 passed; 82 failed; 19 ignored  (all 82 =
    integrator-owned census literals; zero behavioral)

bash tools/check-abi-freeze.sh
  → PASS: frozen surface identical to committed manifest (regen
    provenance verified)

cargo check -p veridian-kernel --target x86_64-unknown-none
  → Finished `dev` profile (warnings only)
```

## Corrective addendum — `corr/w6-gmem-large-map`

Per-finding closure on this corrective head (`rev/w6-gmem-large-map`
merged on top of `wave1/integration` carrying the
w4-bzimage-consumer + w6-sf-dma-program chains; the 154,022/496
census figures in the original findings are the rev head's — the
corr re-derives at the merged head: kernel/src **155,214**, `cap/`
**16,056**, TRACK-U `| ` rows **504**):

| Finding | Closure |
|---|---|
| F-W6GLM-REV-1 (n) | **Closed — cell re-aimed.** TRACK-U's `| w6-gmem-large-map |` pins cell now reads "12 tests", matching the module's 12 `#[test]` fns. Expected-red pin `defect_n_w6glm_rev1_tracku_pin_cell_names_12_tests` greens. |
| F-W6GLM-REV-2 (n) | **Closed — doc block re-aimed.** `gmem_map_range`'s `///` block in `kernel/src/cap/space.rs` now names the A-D1-9 leaf arm verbatim: a head slot holding a 2 MiB / 1 GiB `Frame` cap IS the whole commit — one 512- / 262144-page leaf interval through `map_leaf`, the `page_count` vs window-slots span bound applying to the 4 KiB arm only. Same shape the abi twins already carry. Expected-red pin `defect_n_w6glm_rev2_gmem_map_range_doc_names_leaf_arm` greens. |
| F-W6GLM-REV-3 (n) | **Closed — leg tightened.** `leaf_arm_refusals`' empty-head leg now passes `page_count=1` (≤ `16 − 7`, so the span bound stays silent and the walk reads empty slot 7) and asserts the verbatim `Err(VmmError::InvalidMapping("window slot is empty"))` — the either-class union is gone. Expected-red pin `defect_n_w6glm_rev3_empty_head_leg_reaches_empty_slot_refusal` greens on the needle `"window slot is empty"`. |
| F-W6GLM-REV-4 (n) | **Closed — runtime leg added.** `leaf_arm_refusals` now drives `GMEM_MAP_RANGE_FAIL_AFTER = 0` on the ModelOnly arm mid-test: the injected leaf-commit failure returns `Err(VmmError::InvalidMapping(_))`, `GMEM_UNWIND_TRACE` records `[gpa_base]` — one leaf-unit sweep, not a 512-page unmap — and no tracker interval lands. The leg lives inside the existing test so the module stays at 12 `#[test]` fns (F-1 stays closed). Expected-red pin `defect_n_w6glm_rev4_leaf_unwind_runtime_leg` greens on the `GMEM_MAP_RANGE_FAIL_AFTER` needle. |

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w6_gmem_large_map.rs` (9 tests);
`pub mod r_corr_w6_gmem_large_map;` at lib.rs END; sorted
MODS/ROWS inserts; TRACK-U END row `| corr-w6-gmem-large-map |`
(census 503→504) + impl/rev Evidence cells amended; sidecar
`kernel/logs/solo-integration/corr-w6-gmem-large-map.cmd.txt`; lane
doc `docs/tracku/CORR_W6_GMEM_LARGE_MAP.md`. Production-side edits
are doc/comment-only (`gmem_map_range`'s `///` block — kernel-internal,
unwatched, zero wire drift; `tools/check-abi-freeze.sh` PASS — no
amendment needed); the remaining fixes land inside the lane's own pin
file. Own-lane census cells re-aimed in place (`rows, 496`/`497` →
504; R0_14 `cap/` 15,966→16,056, `syscall/` 9,859→9,867, top-level
6,285→6,341, `**total**` 155,060→155,214 at the merged+corr live
recount; lib.rs `recount:kernel_loc` arm `155_214` first per merge
convention) carrying `Re-aim (corr-w6-gmem-large-map)` /
`Re-aim (merge-w6-gmem-large-map)` markers; the w6 lane pins'
`.lock().unwrap()` sites hardened to `unwrap_or_else(into_inner)`
against the documented TEST_LOCK poison-cascade artifact; other
lanes' census literals stay integrator-owned expected-red.
