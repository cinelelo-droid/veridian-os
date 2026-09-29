# W6 lane: SYS_GMEM_MAP_RANGE large-frame commit path (A-D1-9)

Lane `impl/w6-gmem-large-map`, base `wave1/integration`. This is a
served-door + host-pin lane, not a K-leg — the pins drive the
PRODUCTION `cap::space::gmem_map_range` +
`vm::GuestMemoryObject::map_leaf` through the
`GmemBackendState::ModelOnly` seam; real EPT/NPT PS-leaf writes are
TCG/K-class.

## Problem

A-D1-5 (SharedFrame gigantic installs) disclosed its backing gate as
**production-latent** verbatim: "no served door today commits the >4 KiB
non-UC interval the resolve consult would need, so the gate can be
minted but not yet landed behind a leaf" — the same staged shape
A-D1-2's 2 MiB leg carries. `SYS_GMEM_MAP_RANGE`'s window walk refused
every visited non-4 KiB `Frame` slot with
`InvalidMapping("window frame is not 4KiB")`, so a 2 MiB / 1 GiB frame
could be minted (`SYS_RETYPE` admits `size_bits` 12/21/30 since
A-D1-5), deposited in a window CNode, and never committed through a
served door. This lane closes that residual.

## Design choice

**One door, one new arm, input-class extension** — row 73's window-slot
alphabet gains the large-frame head case as a §8 field-value
amendment (previously-refused input becoming defined — the same class
as A-D1-2/A-D1-5's flag-value extensions). No new row, no register or
return change, no new refusal class:

- **Head-granule peek** — `gmem_map_range` reads the head slot's
  granularity BEFORE the `page_count > window_slots − slot_base`
  span bound. A leaf commit reads exactly the head slot — the covered
  interior window indexes are don't-care under the unchanged
  page-indexed convention — so a 262144-page commit is never bounded
  by `MAX_CNODE_RADIX_BITS = 12`'s 4096-slot ceiling. A head that is
  not a live large `Frame` (4 KiB, non-Frame, empty, stale) falls
  into the per-4 KiB walk unchanged — its refusal order is
  byte-identical.
- **Leaf arm** — a head slot holding a live 2 MiB `Frame` commits ONE
  granule-21 interval (`run_pages = 512`); a 1 GiB `Frame` commits
  ONE granule-30 interval (`run_pages = 262144`). `Ok(run_pages)` in
  RDX is the committed page count on both arms — the caller's
  `slot_base += ret`, `gpa_base += ret·4096` re-issue composes leaves
  and 4 KiB runs uniformly (one interval per call, DQ-30-5(a)).
- **Same gate battery, verbatim** — the leaf arm evaluates the walk's
  per-slot checks on exactly the head slot: Frame cap + WRITE, valid
  CDT, live object, foreign-owner-must-carry-REVOKE — same checks,
  same classes, same order. The two leaf-shaped gates (also pre-commit):
  `page_count < leaf pages` → `InvalidArgument` (an undersized request
  promises coverage the leaf cannot give); `gpa_base` not leaf-aligned
  → `InvalidGpa` (the `map_iomem` alignment class — hpa alignment
  re-checked inside `map_leaf`).
- **`GuestMemoryObject::map_leaf`** — a `pub` wrapper over
  `map_range_typed` with `granule_bits = size_bits`, `uc = false`,
  alphabet {21,30}: the tracker records the interval's own leaf shape
  (backend PS leaf atomic install, `unmap` consults wholesale,
  same-granule coalescing stays leaf-honest) instead of exploding the
  leaf into per-4 KiB granule-12 records.
- **`unmap_range_reverse` leaf-unit sweep** — the mid-map failure
  unwind takes `granule_bits` and sweeps in units of the commit's own
  leaf granularity: a 262144-page leaf failure is one `unmap_leaf`
  call, not a 262144-call `unmap_4k` sweep.
- **Composition** — a door-committed granule-21/30 WB interval
  satisfies the SharedFrame huge/gigantic resolution consult verbatim
  (granularity-blind: interval `covers_gpa` →
  `hpa_base + (gpa − gpa_base)`; the leaf-base `hpa ==
  frame.phys_base` backing requirement holds by PMM-aligned carving),
  so `SYS_SHAREDFRAME_MAP`'s leaf legs become installable through
  production doors and the A-D1-5 residual closes.

Refusal-ordering disclosure (recorded in A-D1-9): the head-slot peek
runs before the span bound, so an input that is head-large AND has
`page_count` beyond the window's remaining slots answered the bounds
refusal before and now answers the leaf arm's own gates first —
refused → refused only, every accept and every refusal class
pre-existing. `gpa_range_within_limit` applies identically on both
arms. PMM disjointness needs no new checks (the hpa still comes from a
live `FrameObject`'s `phys_base`). A large frame at a non-head visited
position keeps the verbatim `InvalidMapping("window frame is not
4KiB")` refusal — never silently skipped, never silently committed.

## What landed

- `kernel/src/cap/space.rs` — `gmem_map_range`'s leaf arm:
  head-granule peek, span-bound split (4 KiB arm only), per-slot gate
  battery verbatim on the head slot, undersized-`page_count` +
  non-leaf-aligned-`gpa_base` gates, `map_leaf` dispatch on
  `granule_bits != FRAME_OBJECT_SIZE_BITS_4K`. (Kernel-internal —
  not a manifest row.)
- `kernel/src/vm.rs` — `GuestMemoryObject::map_leaf` (alphabet
  {21,30}, both-ends leaf-alignment `InvalidGpa`, `uc = false`);
  `unmap_range_reverse` leaf-unit sweep. (Kernel-internal.)
- `kernel/src/syscall/mod.rs` — row-73 arm comment re-aimed only
  (`body SYS_GMEM_MAP_RANGE` sha256 stable).
- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — row-73
  doc rows re-aimed (leaf arm + its refusal rows + leaf-aligned gpa
  + leaf-unit unwind wording). Doc drift only — zero const/arm diff.
- `docs/ring0/decisions/A-D1-9-GMEM-MAP-RANGE-LARGE.md` — the §8
  amendment record; §13 row in ABI-FREEZE-1.0.md; manifest baked via
  `tools/freeze_manifest.py --amend`.
- Host pins `kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs` +
  lib.rs MODS/ROWS/END decls.

## Before/after pins

| Shape | Before (refused / latent) | After |
|---|---|---|
| head slot holds a 2 MiB `Frame` cap | `InvalidMapping("window frame is not 4KiB")` | one 512-page granule-21 WB interval, `Ok(512)` |
| head slot holds a 1 GiB `Frame` cap | `InvalidMapping("window frame is not 4KiB")` | one 262144-page granule-30 WB interval, `Ok(262144)` |
| `page_count > window_slots − slot_base` bound on a leaf commit | bounds refusal | bound applies to the 4 KiB arm only; the leaf commits on its own gates |
| `page_count <` head leaf pages | n/a (4 KiB walk) | `InvalidArgument` pre-commit |
| `gpa_base` not leaf-aligned | n/a (4 KiB walk) | `InvalidGpa` pre-commit |
| large frame at a non-head visited position | `InvalidMapping("window frame is not 4KiB")` | verbatim — unchanged |
| empty head slot / stale cap / missing WRITE / foreign no-REVOKE | walk's per-slot refusal | verbatim on the head slot — unchanged classes |
| `SYS_SHAREDFRAME_MAP` HUGE/1G over a door-committed leaf | 'production-latent' (no served commit path) | installs — residual closed |

## Evidence class

Served-door + host-pin lane (not a K-leg): the pins call the
production `cap::space::gmem_map_range` and
`vm::GuestMemoryObject::map_leaf` directly inside the
`GmemBackendState::ModelOnly` host harness — the same evidence class
every SharedFrame lane carries for its space.rs paths. Real
EPT/NPT PS-leaf writes stay TCG/K-class (`map_leaf`'s backend legs
are the legs `map_iomem` has exercised since A-38-1). No QEMU/KVM
evidence is claimed.

## Out of scope

- Interior window indexes covered by a committed leaf are don't-care
  — the walk never reads them; the next call starts at
  `slot_base += ret`.
- Mixed-granule prefix runs — a leaf-arm commit is always the single
  head slot; leaves and 4 KiB runs compose one call per interval.
- UC/IoMem leaves via row 73 — `map_iomem` stays the only UC commit
  path; the leaf arm is WB only.
- `page_count` beyond the head leaf's pages commits exactly the leaf
  (run_pages capped — the same shape as a prefix run that stops
  early on the 4 KiB arm).
