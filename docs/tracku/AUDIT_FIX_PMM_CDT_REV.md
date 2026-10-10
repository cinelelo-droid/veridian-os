# AUDIT_FIX_PMM_CDT_REV -- hostile review of fix-w25-pmm-cdt (PR #791)

Lane: `rev-w25-fix-pmm-cdt` (record-only). Reviewed merge
`886bf0321` onto `wave1/integration` (parents `8c70f7109`
integration-side, `240fd3b03` lane tip; fix lane base
`9f220a464`; audit base `991a48ce9` /
docs/tracku/AUDIT_PMM_CDT.md). Scope: `kernel/src/mm/pmm.rs` +
`kernel/src/cap/space.rs` dma_ref dec sites as merged at tip.
Review pin `r_rev_fix_pmm_cdt`; sidecar
`kernel/logs/solo-integration/rev-fix-pmm-cdt.cmd.txt`;
evidence `kernel/logs/rev-fix-pmm-cdt/`.

## VERDICT: REVISE -- 0c/0M/1m/1n (+6 honest negatives)

All five F-PC-1..5 heals are present verbatim at merged tip
and each closes the documented failure class. Two findings
survive the heal boundary: one medium in the degraded free
path (the fallback oracle is strictly weaker than the nibble
oracle it replaces) and one noted pre-existing ordering in
`dma_domain_map` outside the dec-cluster the fix touched.

## Per-finding verification

### F-PC-1 -- uncovered-segment free fallback: HEALED

`free()` (:1165-1185) keys the degraded path on coverage
absence, not the global flag: inside `if let Some(ci) =
self.cover_index(addr, size)` the `cover[ci].2 == 0` arm and
the outer `else` arm both run `self.free_list_contains(addr)`
and return `PmmError::DoubleFree` on a hit. The walk is real:
`free_list_contains` (:669-688) iterates every color+order
list, follows `(*phys_to_ptr::<FreeBlock>(head)).next` per hop,
bounds hops at `free_frames + 1`, and tests containment
`phys >= head && phys < head + size` -- a second free of the
same base (or any page inside a listed free block) refuses.
Verified: not a stub, runs for both uncovered arm kinds,
bounded, actually detects the F-PC-1 double-free.

### F-PC-2 -- membership oracle end arithmetic: HEALED

`range_managed` (:788) does `let Some(end) =
addr.checked_add(size) else { return false; }` then
`addr >= s && end <= e`; `cover_index` (:806) does the same
checked_add and returns `None` on wrap;
`detector_map_overlaps` (:916) checked_adds and returns `true`
(fail-closed: wrap counts as overlap). A `free` near u64::MAX
can no longer satisfy any oracle -- it refuses `NotOwned` at
`range_managed` before any nibble index is computed. Remaining
unchecked `addr +`/`base + size` arithmetic in pmm.rs is
either init-time-only or behind proven-invariants (see honest
negatives) -- none is reachable from the free door with a
managed input.

### F-PC-3 -- buddy coalesce segment confinement: HEALED

The coalesce loop (:1200+) merges only when
`remove_free(current_order, buddy)` succeeds AND
`range_managed(merged, Self::block_size(current_order + 1))`
holds; on failure it `push_free(current_order, buddy)`
(restores the buddy it just popped) and `break`s. A buddy in
a different managed segment makes the merged extent straddle
a segment boundary -> `range_managed` (wholly-inside-one-
segment) refuses -> buddy restored, loop stops: no partial
merge, no straddler can be produced even transiently.
`current_order < MAX_ORDER - 1` bounds the loop so
`block_size(current_order + 1)` never overflows.

### F-PC-4 -- dma_ref dec ordering + floor: HEALED

`dma_ref_dec` (:6090) is one helper: floor arm
`frame.dma_ref_count == 0` -> `DMA_REF_FLOOR_HITS.fetch_add(1)`
+ named serial diagnostic -> early `return`; else
`frame.dma_ref_count -= 1`. The dec can never wrap (guard
before `-= 1`), and every over-dec is loud and counted.
`dma_domain_unmap` (:6103-6195) drains IOMMU first, then
`dma_ref_dec(frame, "dma_domain_unmap")` BEFORE
`domain.mappings.remove(idx)` -- a frame-miss returns Err
with the row still present and the count untouched, so the
unmap is re-driveable and the owed dec cannot be skipped by
an early return. `dma_release_phys_range` (:6277) and
`drop_shared_dma_record` (:11362) route through the same
helper; the `:9219` install arm saturates on `Some(frame)`
and logs "retention skipped" on `None`, so a committed
install without retention is named, never silent.

### F-PC-5 -- detector_maps never-freeable table: HEALED

`finalize_detector` (:941+) registers each carved map extent
in `detector_maps[count]` bounded by `detector_maps_count <
MAX_MANAGED_RANGES` (:996-999) -- capacity bound on the only
write site; `unmanage_range`'s full-table arm (:904) keeps
the segment whole AND the map extent is still recorded, so
the overflow path cannot leak a map into freeable space.
`free` consults `detector_map_overlaps` (:1192) before the
coalesce loop and refuses `NotOwned` on any overlap -- a
double-free inside a detector_map extent hits the
never-freeable gate regardless of nibble state. Double-free
inside the extent: the first free is refused `NotOwned`, so
there is no second-free ambiguity at all.

## Findings

### F-PC-REV-1 (m) -- uncovered/degraded fallback oracle is base-page-only

**Sites:** `kernel/src/mm/pmm.rs:1173` (`cover[ci].2 == 0`
degraded arm), :1178-1184 (`cover_index` -> `None` arm), the
point oracle itself `free_list_contains` :669-688; the silent
mark skip `mark_block` :853-858.

**Defect.** The F-PC-1 heal restores the free-list walk, but
the walk is a single-point query: `free_list_contains(addr)`
tests only whether the freed block's BASE page sits inside a
listed free block. The covered nibble arm refuses three
classes -- extent-not-marked (`frames_marked_allocated`,
all-frames), wrong-order (`recorded_order == order + 1`), and
implicitly interior-page frees (the interior page carries the
recorded order+1, so the same order check disagrees). The
degraded arm keeps only the first, and only at the base: it
can refuse what the free list itself disproves (base inside a
free block), nothing more.

**Failure sequence.** A managed segment whose coverage is
degraded (carve refused: span map order >= MAX_ORDER, or
finalize-time managed-list full) -- or a free whose extent
straddles two coverage entries of one managed segment, which
also makes `cover_index` return `None`. Then any of:

- `free(p, 0)` where `p` is an INTERIOR page of a live
  allocated block: `p` is not inside any free block -> the
  arm falls through -> `free` pushes `[p, p+PAGE)` onto a free
  list overlapping the live allocation -> `allocate()`
  reissues `p` while its owner still holds it: cross-owner
  aliasing (the F-PC-1 consequence class).
- `free(a, wrong_order)` at a live block's base: accepted,
  pushed with the wrong size -> overlapping issue.
- `free(a, order)` straddling a coverage boundary inside one
  managed segment: `cover_index` returns `None`, same
  base-only check, the straddler is pushed; `mark_block`
  skips it silently (:853-858, `cover_index` -> `None` ->
  return). A straddler later merges only under
  `range_managed`, but the damage is the issue of an extent
  part of which was never proven free.

The covered arm refuses all three before anything is pushed.

**Impact.** Cross-owner physical-frame aliasing /
double-issue on a machine with any degraded or straddled
coverage segment -- the same consequence class F-PC-1 healed
for literal double-frees, surviving for the non-double-free
misuse classes through the weaker oracle.

**Fix.** Make the degraded arms extent-wide: refuse unless
`free_list_contains_extent(addr, size)` (every page of the
freed extent inside listed free blocks, checked at the
extent's own order) -- or equivalently walk the extent
page-by-page. Queue `corr-w25-fix-pmm-cdt-rev`.

**Confidence.** High -- the arm structure and point-query
semantics read directly off the merged source; the failure
needs only the partial-carve conditioning the surrounding
comments already name.

### F-PC-REV-2 (n) -- dma_domain_map commits the row before the fallible retain

**Sites:** `kernel/src/cap/space.rs:6049` (`domain.mappings
.push(mapping)`), :6058-6060 (`frame_object_mut(..).ok_or(..)
?` retain) -- ordering within `dma_domain_map`.

**Defect.** The mapping row commits before the fallible frame
retain: if `frame_object_mut` misses, `?` returns
`DmaDomainError::CapSpace` leaving the pushed row with zero
retention. The domain's IOVA range is now occupied (later
maps to it hit "IOVA overlap" -> wedged), and a later
`dma_domain_unmap`/teardown decs the never-retained frame ->
spurious `DMA_REF_FLOOR_HITS` diagnostic against count 0.
The F-PC-4 heal covered the dec-side ordering (unmap, drop,
teardown, install) but not this map-side commit order.

**Failure sequence.** `dma_domain_map` under CAP_SPACE hold:
`frame_cap` resolves, overlap/is_full gates pass, row pushes,
then `frame_object_mut` misses (frame object torn -- requires
a kernel invariant violation under the hold, so reachable
only on a defensive arm) -> Err propagates with the phantom
row committed.

**Impact.** Wedged domain IOVA space + a false floor
diagnostic + a bookkeeping row owed a dec that never had an
inc. Leak-not-free direction on the frame itself; the wedge
is the live symptom.

**Fix.** Resolve + retain before the push (move the
`frame_object_mut`/`saturating_add` above `mappings.push`),
or remove the row on the Err arm.

**Confidence.** Medium-high -- ordering reads directly off
the source; severity n because the arm requires the frame
object to be missing under a hold that already resolved its
cap.

## Attack surfaces tried (no additional findings)

- Free straddling segment|map|uncovered combos: the
  `range_managed` gate refuses cross-managed-segment extents
  (`NotOwned`); coverage-boundary and map-straddling cases
  are absorbed into F-PC-REV-1 (accepted) and F-PC-5's
  verified `NotOwned` gate (refused) respectively.
- Double-free inside a detector_map extent: refused on the
  first free (`detector_map_overlaps` -> `NotOwned`) --
  verified.
- Dec ordering under concurrent unmap: all dec sites run
  under the CAP_SPACE hold (serialization); the
  frame-miss mid-path leaves the row present and the count
  untouched -> retryable, idempotent (dec has not run, so a
  re-drive decs exactly once).
- `.expect`/unwrap reachable from a door: the only new-ish
  `.expect` on the scanned surface is the init-time
  `checked_add(size).expect("...refusing to boot")` at
  :591 -- boot-only, fail-closed, never post-init.
- Dec floor overflow: `dma_ref_dec` guards `== 0` before
  `-= 1`; incs saturate; no wrap path.
- New free path added by the fix bypassing checks: none --
  the heal adds gates (`detector_map_overlaps`,
  `free_list_contains` arms, merge `range_managed`), no new
  acceptance path.

## Honest negatives (checked, closed without a finding)

1. `unmanage_range` :886 `let end = base + size;` unchecked --
   all callers pass `map` + `block_size(ord)` on managed phys
   (< 2^48 real memory); cannot wrap.
2. `detector_maps` :998 `map + Self::block_size(ord)` -- same
   bound; cannot wrap.
3. `free_list_contains` :680 `head + size` and the
   `phys_to_ptr(head)` next-pointer deref can walk wild on an
   already-corrupt list -- bounded by the `free_frames + 1`
   hop cap, but the list's own integrity is the diagnostic's
   precondition (`verify_reservations` reports corrupt
   lists); not a new door.
4. `verify_reservations` :644 `frame + size > *res_start` --
   same already-corrupt-list conditioning; boot diagnostic.
5. `allocate` :1082 `addr + Self::block_size(found_order)`
   buddy split -- addr is a popped list member inside managed
   phys; cannot wrap absent corruption.
6. `mark_block` :853-858 silent skip on `cover_index`/`None`
   or zero map is deliberate degraded-mode behavior (nothing
   to mark); the free-side oracle gap it leaves is the
   F-PC-REV-1 finding, not this skip itself.
7. `total_frames - free_frames`-style accounting inversions
   and `phys + DIRECT_MAP_OFFSET` are unreachable on managed
   paths absent pre-existing corruption.
8. The :9219 install-arm `saturating_add`/`retention skipped`
   pair keeps the count honest; a commit without retention
   is now named -- F-PC-4's residual arm verified honest.

## Corrective addendum (corr-w25-fix-pmm-cdt-rev)

Lane `corr-w25-fix-pmm-cdt-rev` (branch `corr/w25-fix-pmm-cdt-rev`,
off `wave1/integration` tip `a4c1304d5`) closed both findings. The
defect asserts `defect_m_pc_rev1_uncovered_walk_is_base_only` and
`defect_n_pc_rev2_map_row_before_retain` read green at the lane head.

| Finding | Status | Heal |
| --- | --- | --- |
| F-PC-REV-1 | CLOSED | the degraded `free()` arms now run an extent-wide + order-proving oracle: `free_list_contains_extent` (whole extent inside ONE listed free block) and `free_list_overlaps` (partial overlap -> `DoubleFree`) plus the bounded `degraded_orders` record consulted by `degraded_free_gate` -- recorded base+order accepts, disagreement is `OrderMismatch`, unproven extents park (`Parked`, counted). Option (a) alone could never see live allocations in free lists; the recorded order is the smallest mechanism that lets the degraded arm disagree like `recorded_order` does. |
| F-PC-REV-2 | CLOSED | `dma_domain_map` retains the frame (`frame_object_mut` + `dma_ref_count` saturating_add) BEFORE `mappings.push` -- domain checks run under a first borrow, the retain under the frame borrow, the commit under a re-acquired borrow; post-retain Err arms unwind via `Self::dma_ref_dec`. No committed row without retention. |

Pin: `kernel/tests/r01a-host/src/r_corr_w25_fix_pmm_cdt_rev.rs`;
sidecar `kernel/logs/solo-integration/corr-fix-pmm-cdt-rev.cmd.txt`;
evidence `kernel/logs/corr-fix-pmm-cdt-rev/`; corr doc
`docs/tracku/CORR_W25_FIX_PMM_CDT_REV.md`.
