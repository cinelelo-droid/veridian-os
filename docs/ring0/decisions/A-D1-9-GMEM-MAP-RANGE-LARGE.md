# A-D1-9: SYS_GMEM_MAP_RANGE large-frame commit path (w6-gmem-large-map)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment: a
  previously-refused input class gains defined semantics on a served
  row. `SYS_GMEM_MAP_RANGE`'s window walk admits a head slot holding a
  2 MiB or 1 GiB `Frame` cap — that single slot IS the whole commit:
  one leaf interval (512 / 262144 pages), `Ok(run_pages)` returned in
  RDX like the 4 KiB path. No register layout changed: same seven
  scalar args, same RAX/RDX contract; every pre-amendment input that
  was legal is interpreted identically, and every input still refused
  refuses in a class that pre-existed.

## Context

A-D1-5 landed the SharedFrame gigantic install leg and disclosed its
backing gate as **production-latent** (verbatim): "no served door
today commits the >4 KiB non-UC interval the resolve consult would
need, so the gate can be minted but not yet landed behind a leaf" —
the same staged shape A-D1-2's 2 MiB leg carried. Row 73's window
walk refused every visited non-4 KiB `Frame` slot with
`InvalidMapping("window frame is not 4KiB")`, so a 2 MiB / 1 GiB
frame could be minted, deposited in a window CNode, and never
committed through a served door.

This amendment defines that previously-refused head-slot input on the
same door rather than spending a reserved row: the window slot
alphabet is the door's own arg surface, and "previously-refused input
becoming defined" is the same class as A-D1-2/A-D1-5's flag-value
extensions (and the A-19-5 precedent shape those cite).

## Semantics

- Arm select: the head slot's granularity is read **before** the
  `page_count > window_slots − slot_base` span bound. A leaf commit
  reads exactly the head slot — the covered interior window indexes
  are don't-care under the unchanged page-indexed convention — so the
  span bound applies to the per-4 KiB walk only and a 262144-page
  commit is never bounded by a CNode's 4096-slot ceiling
  (`MAX_CNODE_RADIX_BITS = 12`). A head slot that does not resolve to
  a live large `Frame` (4 KiB head, non-Frame head, empty slot, stale
  cap) takes the 4 KiB arm and refuses in the walk's own per-slot
  order.
- Head 2 MiB frame → ONE granule-21 interval (`run_pages = 512`);
  head 1 GiB frame → ONE granule-30 interval (`run_pages = 262144`).
  `Ok(run_pages)` in RDX is the committed page count on both arms —
  the caller's re-issue discipline `slot_base += ret`,
  `gpa_base += ret·4096` composes leaves and 4 KiB runs uniformly.
- The leaf arm runs the walk's per-slot gate battery verbatim on
  exactly the head slot: Frame cap + WRITE, valid CDT, live object,
  foreign-owner-must-carry-REVOKE — same checks, same refusal classes,
  same order.
- Leaf-shaped gates, all before any commit: `page_count` must cover
  the head frame's whole leaf (an undersized request promises
  coverage the leaf cannot give — `InvalidArgument`); `gpa_base`
  must be leaf-size aligned (`InvalidGpa`, the `map_iomem` alignment
  class; hpa alignment is enforced again inside
  `GuestMemoryObject::map_leaf`).
- A large frame at any **non-head** visited position keeps the walk's
  verbatim refusal `InvalidMapping("window frame is not 4KiB")` —
  never silently skipped, never silently committed.
- `vm::gpa_range_within_limit(gpa_base, run_pages · 4096)` applies
  identically on both arms.
- The commit calls `GuestMemoryObject::map_leaf(gpa, hpa, size_bits,
  perms)` — a `pub` wrapper over `map_range_typed` with
  `granule_bits = size_bits` and `uc = false` — so the tracker records
  the interval's own leaf shape: the backend installs ONE PS leaf
  atomically (present-entry refusal inside the VMM, same as
  `map_iomem` chunks), `unmap` consults the leaf wholesale, and
  same-granule coalescing stays leaf-honest. A WB leaf only — UC
  coverage stays `map_iomem`'s.
- `unmap_range_reverse` (the mid-map failure unwind) gained a
  `granule_bits` arg: the sweep unit is the commit's own leaf
  granularity — a 262144-page leaf failure is one `unmap_leaf` call,
  not a 262144-call `unmap_4k` sweep.
- Composition: a door-committed granule-21/30 WB interval satisfies
  the SharedFrame huge/gigantic resolution consult verbatim — the
  consult is granularity-blind (interval `covers_gpa` →
  `hpa_base + (gpa − gpa_base)`), and the leaf-base `hpa ==
  frame.phys_base` backing requirement holds by PMM-aligned carving —
  so `SYS_SHAREDFRAME_MAP`'s A-D1-2/A-D1-5 leaf legs become
  installable through production doors and the A-D1-5
  'production-latent' residual closes.
- Refusal-ordering disclosure: the head-slot peek runs before the
  span bound, so an input that is head-large AND `page_count` beyond
  the window's remaining slots answered the bounds refusal before and
  now answers the leaf arm's own gates first (e.g. a foreign head
  without REVOKE answers the share-rule refusal rather than bounds).
  Refused → refused only; every accept and every refusal class is
  pre-existing.
- PMM disjointness needs no new checks: the committed interval's hpa
  still comes from a live `FrameObject`'s `phys_base` — the same
  authority the 4 KiB arm holds.

## Surface touched

- `shared/src/syscall_abi.rs` — `SYS_GMEM_MAP_RANGE` doc row re-aimed:
  the leaf arm, the leaf-arm refusal rows (undersized `page_count`,
  non-leaf-aligned `gpa_base`), and the mid-map unwind wording.
  (doc drift only.)
- `kernel/src/syscall/abi.rs` — `SYS_GMEM_MAP_RANGE` doc row re-aimed
  twin. (doc drift only.)
- `kernel/src/syscall/mod.rs` — comment-only re-aim inside the
  row-73 arm: `body SYS_GMEM_MAP_RANGE` sha256 stable (bodies hash
  normalized, comments normalize out); the arm's call shape is
  unchanged — the leaf arm lives inside `gmem_map_range`.
- `kernel/src/cap/space.rs` — `gmem_map_range` gains the leaf arm:
  the head-granule peek, the span-bound split, the per-slot gate
  battery evaluated verbatim on the head slot, the two leaf gates,
  and the `map_leaf` commit dispatch. (Not a manifest row —
  kernel-internal.)
- `kernel/src/vm.rs` — `GuestMemoryObject::map_leaf` (granule
  alphabet {21,30}, both-ends leaf-alignment `InvalidGpa` —
  `map_iomem`'s verbatim shape, `uc = false`);
  `unmap_range_reverse`'s leaf-unit sweep. (Not a manifest row —
  kernel-internal.)
- `docs/ring0/ABI-FREEZE-1.0.md` — §13 amendment row for this record
  (`ABI-FREEZE-1.0.md` §13 drift).
- `docs/ring0/decisions/A-D1-9-GMEM-MAP-RANGE-LARGE.md` — this file
  (content sha256 row).
- Host-model (non-watched): `kernel/tests/r01a-host/src/
  r_w6_gmem_large_map.rs` + `lib.rs` MODS/ROWS/END decls.

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 73 `SYS_GMEM_MAP_RANGE` | window-slot alphabet | **extended** — a head slot holding a 2 MiB / 1 GiB `Frame` cap previously refused `InvalidMapping("window frame is not 4KiB")`; now commits one leaf interval |
| 73 `SYS_GMEM_MAP_RANGE` | registers / returns / refusal classes | **unchanged** — same seven scalars, RDX = pages committed, same refusal alphabet; the ordering swap inside the refused set is disclosed above |
| `arms = 82`, `members = 84`, `match-sites = 1` | dispatch census | **unchanged** — an input-class extension inside an existing arm, not a new dispatch member |
| every other row | arg / out / error / authority | **unchanged** |

## Out of scope (named honestly)

- Interior window indexes covered by a committed leaf are don't-care —
  the walk never reads them; the caller's next call starts at
  `slot_base += ret`.
- Mixed-granule prefix runs — a leaf-arm commit is always the single
  head slot; composing leaves and 4 KiB runs over one window is one
  call per interval, as today.
- UC/IoMem leaves via row 73 — `map_iomem` (row 74) stays the only UC
  commit path; the leaf arm commits WB only.
- A `page_count` beyond the head leaf's pages commits exactly the leaf
  (`run_pages` capped at the leaf's pages, same shape as a prefix run
  that stops early on the 4 KiB arm).
- A first-slot 2 MiB frame followed by adjacent window slots is not a
  run extension — the leaf arm never walks further slots.

## Disposition

§8 field-value amendment: a previously-refused input class (a head
window slot holding a non-4 KiB `Frame` cap) gains defined semantics
on served row 73 — the same class as A-D1-2/A-D1-5's flag-value
extensions (previously-refused input becoming defined), with all
pre-amendment wire shapes interpreted identically. Reserved rows
untouched; dispatch census unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
