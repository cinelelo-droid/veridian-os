# FIX lane `fix-w25-pmm-cdt` -- F-PC-1..5

Branch `fix/w25-pmm-cdt`, cut at `wave1/integration` tip
`9f220a464cefb1eea630ecaa435ed9c26b651041` (the integrator merge
tip of the audit-pmm-cdt record lane). Closes the five OPEN
findings of `w25-audit-pmm-cdt` (`docs/tracku/AUDIT_PMM_CDT.md`,
merged PR #787; ledger rows F-PC-1..5 in
`docs/tracku/AUDIT_FINDINGS.md`, Fix cells now name this lane;
status cells stay OPEN -- the integrator flips them at merge).

Scoped grant: `kernel/src/mm/{pmm,frame}*.rs` + the
`dma_ref_count` surface (discovered: `kernel/src/cap/space.rs`)
-- `pmm.rs` + `space.rs` edited, no `frame*.rs` changes needed.
ZERO other `kernel/src` production bytes. The audit module
`r_audit_pmm_cdt.rs` is untouched -- its `defect_pc1..5` asserts
flip green on the heals; its literal-anchor pin
(`defective_sites_verbatim_at_pin`) and the pinned censuses
(`lexical_spine_recount`, `census_re_derived_at_pin_point`) go
red by construction -- expected-red, integrator re-aims.
Records-side re-aims this lane (structure pins needling the
pre-heal space.rs decrement shape, each tagged
`/* Re-aim (fix-w25-pmm-cdt, F-PC-4) */`):
`r_w25_dma_atomicity.rs` (dec-then-remove ordering),
`r_fix_w25_capspace.rs` + `r_rev_w25_fix_capspace.rs` +
`r_audit_capspace.rs` (the bare-saturating_sub census cells),
`r39_2_corr.rs` (the helper needle in its presence list).
Evidence `kernel/logs/fix-w25-pmm-cdt/`; sidecar
`kernel/logs/solo-integration/fix-w25-pmm-cdt.cmd.txt`; pin
module `kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs` (10
tests).

## F-PC-1 (M) -- uncovered-segment free bypassed every check

**Defect.** `pmm::free` gated the recorded free-list walk on the
GLOBAL `detector_disabled` flag:
`} else if self.detector_disabled && self.free_list_contains(..)`.
When `finalize_detector` partially carved (some segments get maps,
one or more stay `cover[..].2 == 0`), the flag stays false while
`cover_index` still returns None for the uncovered segment -- so
the free of a managed-but-uncovered address ran no DoubleFree
check, no order check, no free-list walk at all, then coalesced
and pushed a second copy of an already-free block. `allocate`
then double-issues the range: cross-owner aliasing.

**Fix.** The uncovered arm is keyed on COVERAGE absence, not the
global flag: `} else if self.free_list_contains(addr.as_u64()) {`
now runs the recorded free-list walk for ANY managed address that
has no coverage entry -- the same degraded check a disabled
detector runs, per-segment. A truly foreign phys still parks
(`PmmError::Parked`, counted, logged) when the detector is in the
degraded posture, or refuses `NotOwned` when it is not. The
`self.detector_disabled && self.free_list_contains` pair is gone
from the gate chain.

## F-PC-2 (m) -- membership oracle end computation wrapped

**Defect.** `range_managed` and `cover_index` evaluated
`addr >= s && addr + size <= e` with an unchecked `addr + size`.
A free near u64::MAX wrapped the end to ~0, passed the
membership oracle, and then indexed the nibble map at
`(addr - seg_start) / PAGE` -- a wild byte read via `nibble_at`
and a conditional wild write via `mark_block`/`set_nibble`, plus
a wild phys address could land on a free list.

**Fix.** Both predicates take `let Some(end) =
addr.checked_add(size) else { ... }`: overflow is no managed
range (`range_managed` -> false) and no coverage entry
(`cover_index` -> None), so the free routes to the recorded
free-list walk instead of reading the nibble space wildly.

## F-PC-3 (m) -- buddy coalescing crossed managed-segment boundaries

**Defect.** The coalesce loop merged `current_addr.min(buddy)`
whenever `remove_free` found the buddy on a free list -- never
consulting the managed oracle. A pair straddling a managed-range
boundary produced a straddler block: `cover_index` returns None
for it (unmarkable), `range_managed` refuses it (unfreeable --
permanent leak), and its frames stay nibble-0 while allocated
(detector-invisible), contradicting the documented
"can never straddle" contract.

**Fix.** Inside the merge loop the merged extent
`(merged, block_size(current_order + 1))` is verified against
`range_managed` -- the merged block must still sit inside
exactly one managed range. On a refuse the buddy is restored
via `push_free(current_order, buddy)` (same color derivation)
and merging stops; the freed block itself still completes.

## F-PC-4 (n) -- dma_ref_count imbalance masked silently

**Defect.** Every decrement was a bare
`frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);`
-- an over-decrement clamped at 0 with no record
(under-reported pin beside a stale mapping). Inc/dec sites sat
under `if let Some(frame)` guards that skipped the update
unlogged (the shared-dma install arm could commit a
`SharedDmaInstall` with no retention), and `dma_domain_unmap`
removed the mapping row BEFORE the dec, so a frame-miss Err
reported failure after the unmap had committed.

**Fix.** All four decrement sites
(`dma_domain_unmap`, `dma_release_phys_range`,
`drop_shared_dma_record`, `free_dma_domain` teardown) route
through `Self::dma_ref_dec(frame, site)`: a decrement hitting
the 0 floor is counted on `DMA_REF_FLOOR_HITS` and named in a
`[CAP] dma_ref_count floor hit` log; below the floor the count
still cannot go. The three guarded dec sites and the install
bump site now log the miss (`-- ref dec skipped` /
`-- retention skipped`) instead of skipping silently.
`dma_domain_unmap` and `drop_shared_dma_record` are
dec-then-remove -- the frame pin releases before the ledger
row retires, and a frame miss in the unmap refuses with the
row still intact (retryable).

## F-PC-5 (n) -- unmanage overflow left map pages freeable

**Defect.** `unmanage_range` splits the carved detector-map
block out of the managed oracle; on managed-list overflow (64
entries) it kept the segment whole, so the map pages stayed
"managed" -- a stray free of map memory was accepted, listed,
and its reissue self-corrupted the detector's own records.

**Fix.** `finalize_detector` records every carved map block in
the new `detector_maps` protected set
`[(u64, u64); MAX_MANAGED_RANGES]`, and `free` refuses any
extent overlapping a recorded map block via
`detector_map_overlaps` (wrap-refusing) -- the map pages are
never freeable whether or not the split could run, and even
when the coverage map itself is absent. The overflow arm's
"bitmap pages stay managed" acceptance comment is replaced by
the named-protection log.
