# AUDIT_PMM_CDT -- w25-audit-pmm-cdt

Record-only deep static audit of physical-frame accounting + untyped retype +
capability derivation tree / revocation (`kernel/src/mm/{pmm,frame}.rs`,
`kernel/src/cap/{untyped,cdt,cnode,capability,space}.rs` -- buddy allocator,
allocated-frame detector, frame lifecycle single-ownership, untyped watermark
carving, CDT derive/revoke/generation machinery, dma_ref_count pairing,
destruction ordering, allocation-failure atomicity) and its call-graph doors --
at `wave1/integration` tip `991a48ce96780c3d9373b77f09bb03fe4ffc5b13`.

Lane: `w25-audit-pmm-cdt` -- branch `lane/w25-audit-pmm-cdt`.
Pin module: `kernel/tests/r01a-host/src/r_audit_pmm_cdt.rs`.
Method: static source review only -- no hypothesis-as-bug; every finding names
file:line on the current tip, a concrete step-by-step failure sequence, an
honestly conditioned impact, a proposed correction, and a confidence.
Zero `kernel/src` production bytes.

**VERDICT: 0c / 1M / 2m / 2n -- five findings F-PC-1..F-PC-5, all OPEN.**

Census: scope spine 9 files, 31,532 lines. Deep-walked end-to-end (4 files,
2,316): mm/pmm.rs 1,379, cap/cdt.rs 532, cap/untyped.rs 255, mm/frame.rs
150. Targeted interiors (5 files, 29,216): cap/capability.rs 685,
cap/cnode.rs 248, platform/ownership.rs 924, syscall/mod.rs 9,639, and
cap/space.rs 17,720 (retype_into_slot 3161+, validate_retype_request 2850+,
retype_alloc/abort_retype 3340-3640, insert_cap_slot/derive_cdt_node/
ensure_root_cdt_node/cap_edge_valid 2484-2680, alloc_object generation bump
2326-2352, copy/mint doors 3853-3990, dma_domain_map/unmap inc-dec
6052-6163, dma_retain/release_phys_range 6172-6267, shared-dma install/drop
9150-9183/11340-11400, teardown dec 17500-17545, revoke_cap_in_slot
12744-12915 + note_swept_cap/release_swept_handoff_latch 12898-12953,
destroy_cspace/reclaim_pass 15357-15700, free_untyped_object/
free_frame_object/unmap_frame_translations 16277-16460, reclaim_pins
16680-16720, has_live_child_with_parent 17130-17142, bootstrap untyped
minting 2930-3140), cap/capability.rs (Capability shape + for_object/mint
generation stamps 383-529), cap/cnode.rs (insert/remove/get slot
semantics 185-215), platform/ownership.rs (CLAIM_TABLES leaf lock,
bindings_of/bind_cap/unbind_cap/claim_binding_keys 820-924),
syscall/mod.rs (SYS_CNODE_REVOKE door 3810-3850, SYS_RETYPE door arm).
Host-side census at pin point: TRACK-U `| ` rows 1,198; lib.rs `pub mod `
decls 1,411; `fn defect_` literal sites 1,336 + this file's own literals;
kernel/src dir_loc 171,585 (252 files, 2 unterminated).

Prior-lane boundaries honored: F-VS-1..10 (vspace-memory: detector sharding,
recorded-order frees, hop-bounded list walks -- merged PR #782; this audit
re-reads the healed shape), F-UR-1..7 / F-UR-REV-1..2 (untyped retype:
scrub, quota, slot-20/21 overlap guards -- merged), F-CNODE-1-1..6,
F-CS-1..3 (cap-space/CDT hardening + saturating inc contract), F-EXP-REV-1
(phantom-ancestor collapse), F-CAP-1-6 / F-CAP-REV-1-2 (PMM-free-before-
slot-clear ordering), F-CLASS-2-3 (checked window arithmetic),
F-DMA-4 (drain-before-record-retire), F-24.8a-* (device binding).

Severity legend (per sibling audits): `c` critical / `M` major / `m` minor /
`n` nit-record.

---

## F-PC-1 -- M: frees into a managed-but-UNCOVERED segment bypass every
check when the detector is partially carved

**Sites:** `kernel/src/mm/pmm.rs:1136`
(`} else if self.detector_disabled && self.free_list_contains(addr.as_u64()) {`),
`pmm.rs:934-958` (`finalize_detector` per-segment carve skip + `carved == 0`
as the sole `detector_disabled` trigger), `pmm.rs:1080-1117` (the `free()`
gate chain), comments `pmm.rs:916-918` / `pmm.rs:1114-1117` (state the
uncovered-segment fallback contract).

**Failure sequence.**
1. `finalize_detector` carves a per-segment nibble map for each managed
   segment. A segment whose map needs `ord >= MAX_ORDER` (contiguous span
   over ~32 GiB) or whose `self.allocate(ord)` is refused mid-finalize hits
   `continue` at :940 -- `cover[seg]` stays `(0,0,0)` -- while at least one
   other segment carved (`carved > 0`), so `detector_disabled` stays false.
2. A caller frees a block inside the uncovered segment. `range_managed`
   (:777-781) returns true -- the segment IS managed -- so the free passes
   the `NotOwned`/`Parked` gate at :1095-1117.
3. `cover_index` (:786-790) finds no matching cover entry (the `(0,0,0)`
   slot can never satisfy `addr >= s && addr + size <= e`) and returns
   `None`.
4. The chain falls to `else if self.detector_disabled && self
   .free_list_contains(...)` at :1136 -- `detector_disabled` is false, so
   NO check runs: no `frames_marked_allocated` DoubleFree oracle, no
   `recorded_order` OrderMismatch check, and not even the degraded-mode
   `free_list_contains` walk.
5. `free` proceeds to coalesce + `push_free`. A second free of the same
   block takes the identical path -- again unchecked -- and the block lands
   on the free list twice.
6. `allocate()` pops the duplicated entry and hands the same physical range
   to two owners. The PMM's core non-aliasing invariant fails silently --
   cross-owner writes, no diagnostic.

The comment contract at :916-918 / :1114-1117 says uncovered segments "fall
back to the recorded free-list walk, the same degraded mode a disabled
detector uses" -- the code implements that walk only under the global
`detector_disabled` flag, so the stated fallback never runs for a
partial-carve machine. This is strictly worse than degraded mode: an
uncovered segment gets ZERO checks, while the fully-disabled mode gets at
least the structural `free_list_contains` refusal.

**Conditioned impact.** Requires a partial carve: any machine with a
managed segment too large to carve (map order >= MAX_ORDER -- a ~32+ GiB
contiguous managed span, realistic on real hardware) or carve-time
fragmentation/OOM at finalize. On such a machine every free in every
uncovered segment is unchecked for the kernel's whole uptime -- double-frees
accepted, double-issue follows.

**Proposed correction.** Make the degraded check per-coverage, not global:
when `cover_index` returns `None` for a range that IS managed, run the
`free_list_contains` walk (or `Parked` refusal) regardless of
`detector_disabled`; alternatively set a per-segment uncovered marker and
refuse `DoubleFree`-unchecked pushes from it. Also reconcile the comments
with the implemented contract.

**Confidence:** high on the mechanism (line-verified gate chain);
conditioned on the partial-carve trigger.

---

## F-PC-2 -- m: the `NotOwned`/`cover_index` membership oracle uses
unchecked `addr + size` -- a wrapped end admits out-of-space frees

**Sites:** `kernel/src/mm/pmm.rs:780`
(`.any(|&(s, e)| addr >= s && addr + size <= e)`), `pmm.rs:789`
(`.position(|&(s, e, _)| addr >= s && addr + size <= e)`).

**Failure sequence.**
1. A `free` (or `mark_block`) is called with `addr` near `u64::MAX`, e.g.
   `0xFFFF_FFFF_FFFF_F000`, `order = 0` (`size = 0x1000`).
2. `addr + size` wraps to 0. The predicate `addr >= s && 0 <= e` holds for
   the first low segment -- `range_managed` and `cover_index` both claim
   membership.
3. `nibble_at(ci, f)` computes `f = (addr - seg_start) / PAGE_SIZE` -- an
   astronomically large index -- and reads `phys_to_ptr::<u8>(map).add(f/2)`:
   an out-of-bounds byte read of arbitrary kernel memory (returned as a
   nibble).
4. If the garbage nibble is nonzero the free refuses DoubleFree (lucky). If
   it reads `0xF` (`ORDER_UNKNOWN_NIBBLE`) the recorded-order check is
   skipped; `free` proceeds to `remove_free`/`push_free`/`mark_block` --
   `mark_block` then WRITES `set_nibble` at the same wild offset (arbitrary
   kernel-address write) and a wild phys lands on a free list, later issued
   to an owner.
5. The same unchecked `addr + size` is used by `mark_block` at :830, so
   the wild write is reachable through the free path alone.

**Conditioned impact.** Registry-driven callers (`free_untyped_object`,
`free_frame_object`) pass validated bases and cannot produce a top-of-u64
address today; the reachable trigger is a corrupt record or a future
caller. The oracle's contract is structural -- the wrap is a two-line
hardening gap in the very function whose job is refusing foreign frees
(the same defect class F-CLASS-2-3 healed in `is_address_in_usable_ram`).

**Proposed correction.** `checked_add` the end in both predicates
(`let Some(end) = addr.checked_add(size)` -> false/None on wrap), mirroring
`is_address_in_usable_ram` at space.rs:15189-15220.

**Confidence:** high on the mechanism; conditioned on a caller producing a
wrapped window.

---

## F-PC-3 -- m: buddy coalescing merges across managed-segment boundaries --
straddler blocks are detector-invisible and permanently unfreeable

**Sites:** `kernel/src/mm/pmm.rs:1144-1157` (the coalesce loop:
`remove_free(current_order, buddy)` + `current_addr.min(buddy)` +
`push_free`), `pmm.rs:774-776` (the `range_managed` contract comment: "a
real buddy block can never straddle two segments or a hole" -- the merge
loop manufactures exactly that), `pmm.rs:830-835` (`mark_block` silent
return when `cover_index` is `None`).

**Failure sequence.**
1. Two managed segments abut at boundary `B` (adjacent Usable boot-map
   descriptors; reservation-clipped segments are separated by the hole, so
   adjacency needs genuinely touching entries). Let `B mod 0x2000 ==
   0x1000` -- i.e. the boundary sits at an odd 4 KiB multiple, a coin-flip
   on real maps.
2. The last order-0 page of segment A, `[B-0x1000, B)`, is freed. Its buddy
   `addr XOR 0x1000` is `B` -- the first page of segment B -- which happens
   to be free. `remove_free(0, B)` succeeds: the merge loop consults ONLY
   the free lists, never the segment map.
3. `push_free` installs `[B-0x1000, B+0x1000)` as an order-1 block.
4. `allocate()` hands the straddler out; `mark_block(straddler, 1, true)`
   hits `cover_index` -> `None` (no single segment contains it) -> silent
   return: the block is allocated while its frames still read FREE in both
   segments' nibble maps.
5. Freeing the straddler: `range_managed` fails -> `Err(NotOwned)` -- the
   owner's range is lost permanently (a `frames_pinned`-class leak with no
   `parked_frees` accounting since the gate precedes the park arm). Freeing
   either half: `frames_marked_allocated` reads nibble 0 -> `DoubleFree`
   refusal. Either way the range never comes back, and the detector's
   picture diverges (allocated frames recorded free).
6. While the straddler sits on the free list, later coalescing can grow it
   (its buddy can merge it upward at order >= 1), compounding the
   invisible block.

**Conditioned impact.** Needs physically adjacent managed segments at a
non-`2*block`-aligned junction -- map-dependent (UEFI maps do emit adjacent
Usable entries). Each incident is a permanent loss of the block plus a
diverged detector record; it cannot corrupt other owners directly because
the block is never marked allocated, but it silently shrinks free memory
and wedges the owner that tried to free it.

**Proposed correction.** Confine coalescing to the freed block's own
segment: check `cover_index(current_addr, size) ==
cover_index(buddy_addr, size)` (or `range_managed` on the merged extent)
before merging; or keep per-segment free lists so a buddy lookup cannot
cross.

**Confidence:** high on the mechanism; conditioned on map adjacency.

---

## F-PC-4 -- n: `dma_ref_count` updates mask real imbalance -- saturating
floor + silent-skip guards + remove-before-dec ordering

**Sites:** `kernel/src/cap/space.rs:6161` (`dma_domain_unmap` dec),
`space.rs:6156-6161` (record removed before the dec + frame-miss `Err`),
`space.rs:6258` (`dma_release_phys_range` dec), `space.rs:11397`
(shared-dma drop dec), `space.rs:17540` (domain teardown dec),
`space.rs:9183` (shared-dma install inc under `if let Some(frame)`),
`space.rs:6067/6227` (inc sites -- the `saturating_add` contract is
documented F-CS-3, the dec side is not).

**Failure sequence.**
1. Every decrement is `saturating_sub(1)`: an over-decrement (double drop,
   release-without-retain, dec on a torn record) clamps silently at 0 --
   the count under-reports with no diagnostic, no counter, no log.
   Under-reporting is the fail-open direction: a frame can reach
   `dma_ref_count == 0` while a stale domain mapping record still names
   it, so `free_frame_object` frees a frame a device still translates --
   DMA writes into a reissued page -> silent corruption.
2. The inc/dec sites are wrapped in `if let Some(frame) =
   self.frame_object_mut(...)` guards (:9183, :11397, :17540): a frame
   miss skips the update with no record. On the dec arms the count died
   with the object (harmless in isolation); at :9183 the *install*
   succeeds with the retention skipped -- the `SharedDmaInstall` is
   returned and committed while no pin exists. Under the CAP_SPACE hold
   the frame cannot die between resolve and inc, so this is a defensive
   arm -- but if it ever fires, an un-pinned live DMA record results,
   unlogged.
3. `dma_domain_unmap` removes `domain.mappings[idx]` at :6156 BEFORE the
   frame dec at :6161: a `frame_object_mut` miss returns `Err("Frame
   object missing")` after the record is already dropped and the hardware
   drain already ran -- the caller is told failure while the unmap
   committed, and a retry finds "no exact mapping". Inconsistent signal on
   the defensive arm.

**Conditioned impact.** The masked cases need a record-level pairing bug
or a torn `frame_ref` to matter; the defect is that the mechanism converts
such a bug from diagnosable to silent. The inc-side saturation is
documented (F-CS-3, never-wrap-in-one-step); the dec floor and the
guarded skips are the un-acknowledged half.

**Proposed correction.** Checked decrement with a floor diagnostic
(`if count == 0 { pinned_mask_count += 1; serial log }`), mirroring
`parked_frees`' bounded-observability posture; log the `if let Some`
misses; order the dec before the record removal where the count is the pin.

**Confidence:** medium -- the arithmetic is deliberate for inc; the dec
floor masking is real but only observable through a second bug.

---

## F-PC-5 -- n: `unmanage_range` overflow keeps detector-map pages managed --
a stray free of map memory is accepted and self-corrupts the detector

**Sites:** `kernel/src/mm/pmm.rs:862-884` (`unmanage_range`; the
`managed_count == MAX_MANAGED_RANGES` else-arm at :875-879 keeps the
segment whole and only prints a note).

**Failure sequence.**
1. `finalize_detector` carves a segment map, then `unmanage_range(map,
   block_size)` splits the managed segment to exclude the map pages.
2. If the managed list is already at `MAX_MANAGED_RANGES` (64 clipped
   segments -- a heavily fragmented boot map) the split arm is skipped:
   "the bitmap pages stay `managed` with bits set -- a stray free is then
   accepted once (documented residual)".
3. A stray/buggy `free(map_page, ord)` then passes `range_managed`, finds
   the cover entry, reads a nonzero recorded nibble -- wait: the nibble
   for the map pages reads `order+1` (they were marked at carve) so
   `frames_marked_allocated` holds and `recorded_order` matches -- the
   free is ACCEPTED, `mark_block` clears the nibbles, `push_free` lists
   the pages.
4. `allocate()` reissues the map pages to an owner; owner writes land
   inside the live nibble array -> the detector's records for the whole
   segment corrupt -> subsequent frees mis-check (DoubleFree missed, or
   spurious refusal). The "accepted once" comment understates it: the
   acceptance is single, but the corruption is persistent.

**Conditioned impact.** Needs managed-list overflow (>64 clipped entries
from a fragmented map) AND a kernel-side free naming detector-map memory
(no current caller produces one -- the untyped/frame frees use recorded
bases). A defense-depth gap in the detector's own hygiene, acknowledged as
a residual but recorded here because the consequence is self-corruption of
the checker, not merely a leaked page.

**Proposed correction.** On managed-list-full, mark the segment's frees
uncoverable (per-segment disabled posture or `Parked`) rather than leaving
the map inside the oracle; or keep a dedicated always-managed refusal for
map ranges.

**Confidence:** medium-high on the mechanism; conditioned on overflow +
a stray free.

---

## Coverage / limitations

| Surface | Coverage | Notes |
|---------|----------|-------|
| `kernel/src/mm/pmm.rs` (1,379) | deep-walked | allocate/split/free/coalesce/mark/unmanage/finalize/carve/nibbles |
| `kernel/src/cap/untyped.rs` (255) | deep-walked | watermark arithmetic, provenance, size(), retype bounds |
| `kernel/src/cap/cdt.rs` (532) | deep-walked | derive/revoke/is_valid_at/alloc_node/free_node/depth; bounded worklists |
| `kernel/src/mm/frame.rs` (150) | deep-walked | PhysFrame/PhysFrameRange + allocator traits |
| `kernel/src/cap/cnode.rs` (248) | deep-walked | pool slots; remove = take (no shift) verified |
| `kernel/src/cap/capability.rs` (685) | targeted | Capability stamp fields + for_object/mint gen rules |
| `kernel/src/cap/space.rs` (17,720) | targeted interiors | retype/mint/copy/revoke/destroy/reclaim/dma-ref paths listed in Census |
| `kernel/src/platform/ownership.rs` (924) | targeted | CLAIM_TABLES leaf-lock shape + bind/unbind/bindings_of |
| `kernel/src/syscall/mod.rs` | doors only | SYS_RETYPE / SYS_CNODE_REVOKE arms |
| virtio handoff latch | signature-level | `release_swept_handoff_latch` -> `release_handed_off` treated as leaf; not traced |
| `any_ipc_buffer_binding` / scheduler locks | consulted | CAP_SPACE -> THREADS consult under `reclaim_pins`; THREADS -> CAP_SPACE ordering not exhaustively traced (off-spine) |
| iommu hardware legs | cfg-gated | `iommu`/`iommu-program` arms read structurally, not hardware-verified |
| Map-shape conditioning | stated per finding | F-PC-1 needs partial carve; F-PC-3 needs adjacent segments; F-PC-2/5 need corrupt/kernel-side inputs |

Limitations: static-only (no runtime repro); triggers for F-PC-1/F-PC-3 are
boot-map dependent; the `THREADS`-under-`CAP_SPACE` consult inside
`reclaim_pins` was read for the pin class, not fully traced for the
inverse order.

## Recommended fix order

1. **F-PC-1** -- per-coverage degraded check in `free()` (uncovered managed
   segment -> `free_list_contains` walk or `Parked`). One-arm fix, kills
   the accepted double-free.
2. **F-PC-3** -- segment-confined coalescing (`cover_index`/`range_managed`
   equality gate on the merge). Kills the straddler class.
3. **F-PC-2** -- `checked_add` in `range_managed`/`cover_index` (two lines,
   mirrors F-CLASS-2-3).
4. **F-PC-5** -- refuse/park frees of detector-map memory when unmanage
   cannot split.
5. **F-PC-4** -- dec-floor diagnostic + log guarded skips + dec-before-
   remove ordering in `dma_domain_unmap`.

## Honest negatives (checked and held)

- **Untyped watermark**: `checked_mul` total (:177-179), `checked_add` end
  (:183-187), page-aligned base gate (:171-173), `size()` via `checked_shl`
  (:110-112). `count == 1` enforced for EVERY object type at
  `validate_retype_request` (:2850+) -- no phantom multi-carve; watermark
  is monotone so intra-untyped sibling overlap is impossible; `reset()` is
  `self_test`-only -- no user re-retype door.
- **Registry generations**: `alloc_object` bumps `slot.generation` via
  `checked_add` at REUSE (:2334-2349); `checked_add` overflow lands on
  `GEN_RETIRED` (slot permanently retired -- bounded capacity loss, never a
  wrap-reuse). `clear_registry_object` leaves the generation, and
  `cap_names_live_object`/`slot_matches_handle` require
  `object.is_some() && generation ==` -- inert while empty, inert after
  re-mint. `mint()` preserves `object_gen` (capability.rs:527) -- the child
  names the same object, correct.
- **CDT machinery**: `is_valid_at` generation-exact; `revoke` iterative
  post-order over `[u16; MAX_CDT_NODES]` worklists with logged truncation
  (F-CNODE-1-6); phantom-ancestor collapse (F-EXP-REV-1); `alloc_node`
  retired-gen park; `free_node` keeps the retired ghost counted;
  `insert_cap_slot` revokes a minted root edge on a refused install;
  `mint_cap_to_cnode_slot` rebinds device bindings to the child edge and
  unbinds+revokes symmetrically on failure; `abort_retype` restores the
  watermark, clears the registry object, and revokes the derived edge --
  atomic.
- **Lock order**: CAP_SPACE -> CDT -> CLAIM_TABLES; CLAIM_TABLES is a
  documented leaf lock ("callable under CAP_SPACE (leaf lock)"; its
  callers drop it before taking CDT). `free_untyped_object` /
  `free_frame_object` take `PMM.lock()` under CAP_SPACE
  (CAP_SPACE -> PMM); no PMM -> CAP_SPACE path observed. The
  `revoke_cap_in_slot` guard comment documents CAP_SPACE -> CDT /
  CAP_SPACE -> latch explicitly.
- **Frame lifecycle**: `unmap_frame_translations` is fail-closed
  (unproven/failed unmap retains; DESTROYED-tombstone-proven VSpace
  records dropped); `free_untyped_object`/`free_frame_object` run the PMM
  free BEFORE the slot clears -- a failed free retains visibly
  (F-CAP-1-6 / F-CAP-REV-1-2); `dma_ref_count > 0` +
  `any_ipc_buffer_binding` pin gates both the reclaim sweep and
  `reclaim_pins`.
- **Destruction ordering**: `reclaim_pass` refuses destroy while the tree
  owns a TCB ("A3 ordering"); dead-object caps are generation-inert
  (resolve to nothing, never the recycled occupant); DmaDomain teardown
  preflights `Quiesced`/`containment_confirmed`.
- **Allocation-failure atomicity**: every post-carve fallible arm in
  `retype_into_slot` routes `abort_retype` (watermark restored, registry
  object cleared, edge revoked); quota/capacity/dest-slot preflights all
  run before the watermark moves.
- **`is_address_in_usable_ram`** (space.rs:15189): whole-range check with
  `checked_add` on both the window and the region ends (F-CLASS-2-3) --
  no partial-range or wrap admission.
- **`free()` gates**: NotInitialised / OrderOutOfRange / DetectorOffline
  precede mutation; covered-segment frees check `frames_marked_allocated`
  + `recorded_order` (interior/wrong-order refusal, F-VS-4);
  ORDER_UNKNOWN applies only to pre-finalize allocs (documented).
- **IoMem retype arm**: requires `!in_usable` AND declared-device
  ownership under live claim generation AND covered-set binding capacity
  preflight (space.rs:3210-3259) -- undeclared foreign ranges stay legal
  per contract (INV-DD-12); covered-vec overflow (>8 devices) refuses.
- **Revoke sweep**: `CNode::remove` is a pool-indexed `take` -- no slot
  shifting, so the `for i in 0..slots` sweep misses nothing; the 256-cap
  candidate truncation and 512-cap worklist overflow call
  `mark_orphan_work` and count `retained` -- bounded, never silent.
- **SYS_CNODE_REVOKE door** (syscall/mod.rs:3816): returns
  `SYS_ERR_RECLAIM_RETAINED` informationally; dead IRQ bindings are reaped
  post-revoke with real IOAPIC masking.
- **Foreign untyped disjointness**: PMM-owned untypeds come from
  `pmm.allocate` (exclusive); slot-20/slot-21 foreign untypeds are
  fb/kernel-MMIO/reserved-guarded at mint (F-UR-4/F-UR-6/F-UR-REV-1) --
  two untypeds can never cover the same phys page, so `phys -> frame
  object` resolves uniquely (the `dma_retain_phys_range` stability
  assumption holds).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_pmm_cdt` -- own
  pins run; defect_* pins assert healed shapes and are red by design
  until the fix lane (record/census pins green).
- `bash tools/check-abi-freeze.sh` -- no production bytes, PASS expected.
- `rustfmt --edition 2021` on `r_audit_pmm_cdt.rs`; authored files
  US-ASCII.
- Verbatim tails: `kernel/logs/solo-integration/audit-pmm-cdt.cmd.txt`;
  evidence: `kernel/logs/audit-pmm-cdt/` (sites.txt + census.txt +
  suite.log).
