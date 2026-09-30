# REVIEW — `w9-iommu-nested-shadow` (PR #108 -> `wave1/integration`)

**Verdict: REVISE** — 0 critical / 1 major / 0 minor / 1 note.
(A second candidate — the narrow FL leg missing the SL leg's
`frame_object_at` guard — was investigated and withdrawn as
unreachable; see the verified-consistent notes.)

Reviewed at the merged head (`impl/w9-iommu-nested-shadow` @ ec103db4b
unioned with `origin/wave1/integration` @ 7243c6fd6, merge commit on the
review branch). Every claim below was re-derived from the merged source;
nothing in the PR text was trusted.

## Scope of the claim

The lane claims to close the A-D1-11 named residual "nested/shadow
programming" at the **record class**: `DmaDomain.fl_mappings` is a
bounded ledger of `FlMapping{gva, gpa, len, perms}` — the shadowed
first-level rows a nested-capable unit would program — with
`map_fl`/`unmap_fl`/`domain_fl_capable` machinery on `IommuManager`,
`map_domain_fl`/`unmap_domain_fl`/`domain_fl_capable` door consults,
and plant/drain legs across the row-84 door family
(`sharedframe_dma_program`, `sharedframe_map`, `narrow_shared_dma_claim`,
`sharedframe_dma_unbind`, `sharedframe_unmap`/`drop_shared_dma_record`,
`dma_domain_unmap`, map commit-fail). The hardware leaf-write and
context-entry nested-pointer arms are claimed honestly parked. The
claim requires the shadow leg to run for every bound device on every
path that moves the primary legs — a shadow that diverges silently is
a security bug.

## Re-derivation per axis

### 1. Semantic core — coverage on every path

Re-derived the full inventory of `DmaDomain.mappings` mutation /
destruction sites and checked each for its `fl_mappings` twin:

- `sharedframe_dma_program` (both cfg arms): per-install FL plant,
  `domain_fl_capable`-gated, member-discriminating guard verbatim —
  **consistent**.
- `sharedframe_map` commit leg: FL plant through the recorded
  device-set, `PermissionDenied`->next-member discrimination, unwind
  drains both twins — **consistent**.
- `sharedframe_map` claim-push failure + FL-plant refusal: both twins
  drain — **consistent**.
- `sharedframe_dma_unbind` production arm: unconditional per-install
  FL drain inside the loop, `Err -> map_iommu_error` propagation —
  **consistent** (cfg(test) arm diverges — F-W9INS-REV-2).
- `sharedframe_unmap` -> `drop_shared_dma_record`, `dma_domain_unmap`,
  `revoke_domain_mappings`: drain-by-record + `fl_mappings.clear()` —
  **consistent**.
- `narrow_shared_dma_claim`: drain + capable-gated re-plant at the
  narrowed word — **consistent** (see the withdrawn-guard note under
  Ordering).
- **`sharedframe_dma_widen` (row 86, unioned in by the integration
  merge): claim-row perms rewrite + SL drain/replant `if row_found`,
  and ZERO `fl_` calls — F-W9INS-REV-1.**

`unmap_fl` mirrors `unmap_iova`: `validate_unmap_range` bounds gate,
state gate (`Blocked -> PermissionDenied`,
`ReadOnlyProbe -> UnsupportedMapping`), then position-match on
`(gpa, len)` — drain-by-record never consults capability or authority,
matching F-IOMMU-1-13 verbatim.

`map_fl`'s ladder re-derived against `map_iova` line by line: bounds ->
state -> `domain_fl_capable` (fail-closed) -> bound-authority over
`(gpa, len)` -> gva-overlap `AlreadyMapped` (gpa aliasing legal, the
nesting shape) -> capacity-first `push`. Verbatim.

### 2. Ordering + holds

- `domain_fl_capable(&self, &DmaDomain)` iterates `self.assignments`
  and requires EVERY live assignment's bdf to resolve an IntelVtd unit
  whose `ECAP.NEST && ECAP.ECS` set — empty set -> false, unresolved
  cover -> false, non-Intel -> false, partial coverage -> false.
  Fail-closed; the PR's "every covering unit" claim is real.
- Door-side free consults re-check `assignment_domain(bdf) == domain`
  inside the `SMOKE_MANAGER` hold (the m-35-2 stale-stamp guard
  verbatim) — consult-last discipline preserved.
- Lock order: cap-space self-hold, then `SMOKE_MANAGER` — identical to
  the SL legs; no new acquisition order introduced, no deadlock vs
  program/unbind.
- Every handle dereferenced is `slot_matches_handle` /
  `frame_object_at` generation-exact on the shared legs. The narrow FL
  leg omits the `frame_object_at` consult its SL twin applies —
  investigated and WITHDRAWN as a finding: `sharedframe_protect`
  classifies installs before narrow runs, sweeping dead-backed
  installs into `stale_installs` (`remove_install_exact`) so no dead
  frame can reach `narrow_shared_dma_claim` — the liveness check is
  the upstream generation-exact `slot_matches_handle`. The SL guard
  additionally exists to resolve `f.phys_base()` for the hardware
  write; the FL record keys on `dma.mapping.iova` and needs no
  backing consult. Re-executed on the model: dead-backed install +
  protect -> the install is swept, the ledger stays consistent.
- `DmaDomainId(u16)` is non-generational — pre-existing convention, not
  introduced here.

### 3. Contract surface

- `docs/ring0/ABI-FREEZE-1.0.md` §13 row verified verbatim vs the
  implementation: "record class" named, "replant on map/commit and
  bind-perms/protect narrows, drain on unmap/unbind/destroy and
  map-commit failure" — every listed leg exists; the parked arm is
  named verbatim ("the shadow-FLPT leaf write and the context-entry
  nested pointer arm are honestly parked — no hardware this rig
  exposes can execute them"). Dispatch census
  (`arms = 85`, `members = 85`, `SYS_* = 94`) recounted — unchanged.
- §8 class honest: kernel-internal coverage widening, zero wire-shape
  change; no new error variants (the `IommuError` alphabet is
  unchanged).
- `R0_E1` Deferred cell re-scoped honestly — true L2 nested gmem +
  EPT/NPT-side shadow sharing remain deferred.
- Manifest rebake present and ordered per §13 doc order.
- The §13 row does not list `sharedframe_dma_widen` — correct for the
  impl's own files (the widen door did not exist at impl base); the
  divergence is a merge artifact and is filed as F-W9INS-REV-1.

### 4. Evidence honesty

- The parked leg is named verbatim in the lane doc, the §13 row, and
  the sidecar — no implied hardware evidence.
- Lane-side gate log re-read: 7,278 pass / 295 frozen-literal fails
  (census-class), 179/179 behavioral-green, abi-freeze PASS, cargo
  check PASS x2. The claims match what the harness can show.
- Re-run on this branch (merged tip): 7,352 pass / 309 fail /
  19 ignored. Identical run at the base tip (7243c6fd6) is fully
  green, so every failure is merge-drift or this lane's own reds:
  236 frozen census/bookkeeping literals (integrator-owned —
  classified, not re-aimed, incl. the impl pin's `rows, 517`), 71
  PoisonError cascades downstream of the first literal panic, and the
  2 `defect_*` pins. Zero behavioral assertion failures.

### 5. Interactions with prior findings

- F-W6DP-REV (generation-blind sweep): the FL program/drain legs key
  on `(gpa, len)` records and the member discrimination — not
  generation-blind on the ledger itself. The narrow leg's missing
  `frame_object_at` consult was candidate-adjacent but withdrawn:
  F-W6DP-REV-4's stale-install classification is exactly what keeps a
  dead frame from reaching `narrow_shared_dma_claim`.
- F-W7IMD-REV-1..4 (multi-device): `domain_fl_capable`'s
  EVERY-assignment conjunct and the member-discriminating
  `PermissionDenied -> continue / else -> break` loops respect the
  multi-device semantics — verified on the mixed-coverage matrix.
- F-W7DU-REV (unbind drain): production unbind drains FL
  per-install unconditionally and propagates — consistent.
- F-W8DBW-REV (widen replant-count): the widen door replants the SL
  twin with the row_found-gated count — but has no FL leg at all.
  F-W9INS-REV-1.

### 6. Grammar

- `docs/tracku/W9_IOMMU_NESTED_SHADOW.md`, sidecar, pin file, `pub mod`
  at lib.rs END + sorted MODS/ROWS, TRACK-U END row, markers outside
  quoted literals — all present and convention-clean; US-ASCII
  throughout.

## Findings

### F-W9INS-REV-1 (M) — widen leaves the shadow ledger stale

`sharedframe_dma_widen` (space.rs, the row-86 door unioned in by the
integration merge) rewrites `domain.mappings` rows to the widened word
and drains + replants the SL twin `if row_found` — and never touches
`fl_mappings`. After `bind R; map(RW install); widen R|W` the claim row
and hardware twin carry `R|W` while the shadow record still claims `R`:
the ledger under-reports the grant a capable unit would program — a
silent divergence on a served path. Fix: drain + re-plant the FL row in
the widen leg with the same `row_found`/member/frame-gate semantics the
narrow leg carries (or update the record in place at the widened word).
Expected-red pin: `defect_M_w9ins_rev1_widen_leaves_shadow_stale`.

### F-W9INS-REV-2 (n) — unbind's model arm absorbs every drain error

`sharedframe_dma_unbind`'s production arm propagates `unmap_domain_fl`
errors via `map_iommu_error` mid-sweep; the `cfg(test)` arm drains with
`let _ =` — absorbing every error class while the adjacent comment
discloses only the `DomainNotFound` absorb. Mirror-honesty nit: the
model under-reports a propagation the production door observes; a pin
cannot detect drain-failure behavior through the model.
Expected-red source-shape pin:
`defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors`.

## Pins

`kernel/tests/r01a-host/src/r_rev_w9_iommu_nested_shadow.rs` —
13 tests: re-executed verified legs (gate ladder + consult-last,
capability fail-closed matrix, program/map plant + idempotent
re-program, drain inventory, narrow replant + dead-backing
unreachability, non-capable byte-identical path), source-shape anchors,
dispatch/contract anchors, 2 `defect_*` pins under `catch_unwind` (red
at this head, green on the corr fix with zero assertion edits), TRACK-U
census + bookkeeping.

## Corrective addendum — `corr/w9-iommu-nested-shadow`

Per-finding closure on this corrective head (`corr/w9-iommu-nested-shadow`
branches off `rev/w9-iommu-nested-shadow` and carries
`wave1/integration` merged in FIRST — twice, since the tip moved
under this lane (the `corr-ipc-fase1` chain fused in by union
arbitration); the census figures in the original findings are the
rev head's — the corr re-derives at the merged head: kernel/src
**158,670** LoC in **248** files / **633** `unsafe` / **141** `asm!`,
`cap/` **17,898**, `syscall/` **10,567**, `iommu/` **8,979**,
`sched/` **7,941**, `ipc/` **1,956**, `arch/` **17,846**,
`space.rs` **15,968**, TRACK-U `| ` rows **532**):

| Finding | Closure |
|---|---|
| F-W9INS-REV-1 (M) | **Closed — the widen door moves the shadow record in lockstep.** `sharedframe_dma_widen` now carries an `#[cfg(any(feature = "iommu-program", test))] if row_found` FL leg after the SL twin's drain/replant: `unmap_domain_fl(did, Gpa(old_row.iova), old_row.len)` drains the record at the pre-widen tuple, then `map_domain_fl(bdf, did, Gva(m.user_vaddr), Gpa(old_row.iova), old_row.len, widened perms)` re-plants per programmed member under `domain_fl_capable` — the SL leg's member-discriminating semantics verbatim (`PermissionDenied` falls through to the next member, every other class breaks the sweep). After `bind R; map(RW); widen R|W` the `fl_mappings` row reads `R|W` — the defect pin's own re-execution is now green: the claim row, the SL twin, and the shadow ledger all carry the widened word. |
| F-W9INS-REV-2 (n) | **Closed — the model arm propagates like production.** `sharedframe_dma_unbind`'s `cfg(test)` arm drops the bare `let _ =` drain for a `match` on `unmap_domain_fl`'s result: `Ok(_)` and `Err(DomainNotFound)` absorb (the documented classes — the absent-twin skip production's `Ok(None)` arm mirrors, and pins that never staged a manager domain take it), and every other class returns `Err(map_iommu_error(err))` — the production arm's typed surface verbatim. The disclosing comment now names `DomainNotFound` as the only absorbed class. |

Both expected-red `defect_*` pins flip green with ZERO edits to
`r_rev_w9_iommu_nested_shadow.rs` — the fixes land in the tree. Its
`rows, 527` census literal drifts to 532 at this head and is
integrator-re-aimed in place under `Re-aim
(merge-corr-w9-iommu-nested-shadow)` — the lone exception to the
zero-edit rule, same convention as every corr lane before this one.

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w9_iommu_nested_shadow.rs` (8 tests —
widen FL drain/replant runtime recount + source-shape leg, unbind
test-arm typed surface + production-arm parity, defect-green
re-derivation, TRACK-U 532/END-row + impl/rev Evidence amends, lib.rs
admits, review-addendum + sidecar/lane-doc needles); `pub mod
r_corr_w9_iommu_nested_shadow;` at lib.rs END; sorted MODS/ROWS
inserts; TRACK-U END row `| corr-w9-iommu-nested-shadow |` (rows
531→532) + impl/rev Evidence cells amended; corr lane doc at
`docs/tracku/CORR_W9_IOMMU_NESTED_SHADOW.md`; sidecar at
`kernel/logs/solo-integration/corr-w9-ins.cmd.txt` (verbatim gate
tails). Verdict: **CLOSED** — both findings fixed at the merged head;
gates green where the lane's own cells are read.
