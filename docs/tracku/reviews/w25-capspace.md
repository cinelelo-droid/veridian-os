# w25-audit-capspace -- capability-core hostile audit

Lane `w25-audit-capspace` on branch `lane/w25-audit-capspace`; audited tree
`4acb0718e20672b964463d0233716eebbb403807` (tip of `wave1/integration` at
dispatch). RECORD-ONLY: this commit range adds no `kernel/src/cap` production
bytes.

## Scope

The capability-core surface: derivation/mint (generation bump + source-id
validation + partial-failure rollback), revoke/cascade (CDT `mark_deleted` +
drain + cascade to children; phantom children; drain ordering vs lock holds),
sharedframe/dma-domain bookkeeping under revoke, error-path atomicity, and
lock-order / generation-check discipline on wake/commit paths (the F-SYS2-5
class). Enumerate, no sampling.

| set | files | lines | note |
|-----|-------|-------|------|
| capability model | `capability.rs` | 685 | CapType (19 variants), CapRights, `mint()`, interrupt-authored decode |
| CDT | `cdt.rs` | 514 | CdtEntry arena (6144), create_root/derive/revoke/mark_deleted, u16 worklists, `NODE_GEN_RETIRED` |
| CNode pool | `cnode.rs` | 248 | 65536 static slots + 512 SlotBlocks, bounds-checked ops, Drop->free_slots |
| untyped | `untyped.rs` | 263 | retype watermark/provenance/reset |
| module glue | `mod.rs` | 178 | `cap::init`->CDT init; `destination_cnode_allows_insert` |
| transfer policy | `transfer_policy.rs` | 9 | constants |
| ipc fault-injection tests | `ipc_test.rs` | 33 | R0.1B.3 arm points |
| **cap space** | `space.rs` | **17189** | 11 registries, mint/copy/move/revoke, destroy+reclaim, sharedframe family, dma-domain doors, IPC deposit legs, signal legs |
| total | 8 | **19119** | |

## Method

Line-by-line read of the cap lifecycle core: `cdt.rs`, `cnode.rs`,
`capability.rs`, `untyped.rs`, `mod.rs`, `transfer_policy.rs`, `ipc_test.rs` in
full; `space.rs` in full at the lifecycle-relevant regions -- registry infra +
`alloc_object`, `insert_cap_slot` funnel + its gates, `lookup_slot_cap` walk +
`cap_usable`/`cap_names_live_object`/`cap_edge_valid`, `retype_into_slot` +
`abort_retype` + `retype_alloc` + covered-device arm, `resolve_source_grantable`
+ `delegation_binding_gate` + `dest_cnode_root_packed` + `cspace_reaches_cnode`,
`copy_cap_to_cnode_slot`/`mint_cap_to_cnode_slot`/`move_cap_between_slots`,
`revoke_cap_in_slot` + `note_swept_cap` + `resolve_swept_claims` +
`kill_claim_edges`, `destroy_cspace_with` + `reclaim_pass` + residual-free arms,
the drain protocol (`claim_drain_entry`/`complete_drain_entry`/
`enqueue_pending_reclaim`/`purge_pending_reclaim`/`drain_pending_reclaim`/
`orphan_sweep`/`mark_orphan_work`), `signal_notification_*`/`signal_deliver_legs`
/`consume_bound_notification_word`, `sharedframe_derive`/`dma_domain_map`/
`dma_domain_unmap`/`sharedframe_dma_unbind`/`free_sharedframe`, plus a lexical
census of the remainder. Every fallible-mutation ordering claim was resolved
against the source before classification.

Carried-findings disclaimer: F-CAP-1..3, F-IPC-1, F-SYS2-*, F-DMA-*,
F-VMM-*, F-PU-*, F-MG2-*, F-VD-* are closed or in-flight and are NOT
re-reported here. F-MG2-REV-2 records that mega2's TEST-SCOPE misapplication
skipped semantic review of the cap/space dma-domain + sharedframe functions --
this lane covers that genuinely unreviewed surface.

## Lexical totals (whole 8-file set)

`unsafe {` 27 | `.unwrap()` 10 | `.expect(` 11 | `panic!` 0 | `unreachable!` 3 |
`checked_add` 20 | `checked_sub` 1 | `checked_mul` 2 | `wrapping_` 2 |
`saturating_` 7 | `as u32` 11 | `as u16` 24 | `as u64` 54 | `as usize` 76 |
`as u8` 22 | `mark_deleted` 3 | `is_valid_at` 30 | `mark_orphan_work` 34 |
`CDT.lock` 38 | `without_interrupts` 7 | `debug_assert` 4 | `heapless` 120 |
`spin::Mutex` 6 | `fetch_` 11 | `compare_exchange` 5 | `unblock_thread` 4 |
wake sites 19 | `generation` 391 | `.push(` 65 | `.pop(` 5.

## Findings

| id | severity | claim | evidence | verdict |
|----|----------|-------|----------|---------|
| F-CS-1 | n (P3) | `CapDerivationTree::alloc_node` consumes a free-list node whose `generation == NODE_GEN_RETIRED`, stamps it `allocated`+`count += 1`, then returns `None` -- one *spurious* allocation failure while free nodes still queue behind it (the caller sees exhaustion, retries, succeeds). Also permanently parks that index (`free_node` on a retired node never re-pushes `free_head`), which is the intended retire mechanics; the defect is only the spurious `None` arm, not the retirement itself. | `kernel/src/cap/cdt.rs:413-433` -- `self.free_head = self.nodes[idx].next_sibling` advances past the node BEFORE the retired check at :417-421, and the check returns `None` outright instead of walking to the next free node. Reachability requires a node generation to reach `u32::MAX` -- unreachable in practice under the climb-only model -- but the arm is a genuine mis-report once reached. | CONFIRMED (mechanism read; practically unreachable) |
| F-CS-2 | n | Two latent ordering notes on funnel-adjacent paths whose Err arms are unreachable today: (a) `insert_cap_slot` mints a fresh CDT root edge via `ensure_root_cdt_node` *before* `cnode.insert` -- an `insert` error would leak the allocated root edge forever (unreferenced, allocated+valid); (b) `move_cap_between_slots` `remove`s the source slot then `?`s on `dest_cnode.insert` -- an error would drop a live cap. Both Err arms are made unreachable by the immediately preceding slot-range/empty checks, so nothing is lost today -- but any future gate added between the pre-check and the insert inherits a silent leak/loss path. | `kernel/src/cap/space.rs:2530-2533` (edge mint before insert), `:2491-2497` (the checks that make insert infallible); `:12163-12178` (remove-then-`?` at :12176). | CONFIRMED (latent) |
| F-CS-3 | n | `FrameObject::dma_ref_count` saturates at `u32::MAX` (`checked_add(1).unwrap_or(u32::MAX)`); a saturated count can never honestly reach 0 under `saturating_sub`, so a frame pinned by ~2^32 maps is retained forever. Fail-closed direction (retention, never a double-free) and unreachable in practice -- recorded so the asymmetry is on file. | `kernel/src/cap/space.rs:5659` (add), `:5753` (saturating_sub on unmap). | SUSPECT (mechanism verified; reachability requires ~4e9 maps on one frame) |

## Checked-and-clean surfaces (honest negatives -- each verified)

| surface | verification | verdict |
|---------|--------------|---------|
| Derive/mint parent-edge validation | `derive_cdt_node` checks `is_valid_at(parent, parent_gen)` generation-exact before deriving (space.rs:2369-2377); `resolve_source_grantable` rejects Null, Authority (unconditional -- rights-independent, :3370), no-GRANT, and `cdt_node == NONE` sources (:3355-3379). Copy/mint stamp the derived edge on the child BEFORE install and `CDT.revoke` it on any later failure (space.rs:3579-3598, 3624-3641). | CLEAN |
| Partial-failure rollback in retype | Every fallible arm after watermark consumption routes through `abort_retype` (restore `pre_watermark`, clear minted registry object). The covered-device arm additionally unwinds slot + bindings + edge on `bind_cap`/`insert` failure (space.rs:3078-3202, 3222-3240). `create_root_cspace` rolls back the freshly-allocated slot rather than the generation on profile-registration failure (:2792-2795). | CLEAN |
| Revoke atomicity vs concurrent derive | `revoke_cap_in_slot` holds ONE CDT guard across `is_valid_at` + `revoke` + the whole dead-edge sweep (space.rs:12249-12323) -- the exact hazard its comment names (a lock gap would let a freed node id alias a new derivation) is structurally closed, not by convention. | CLEAN |
| Phantom children | `free_residual_object` arms use `mark_deleted` (delete-not-revoke) when `has_live_children`, keeping the tombstone as parent anchor; `cdt::revoke` walks `ancestor` collapsing dead childless ancestors; `is_valid_at` is generation-exact so a recycled id cannot be hit by a stale cap (cdt.rs:295-345, space.rs:15652-15662). | CLEAN |
| Sweep bounding | Revoke candidates vec capped at 256, destroy worklist at 512; overflow truncates to `retained`/`omitted` + `mark_orphan_work()` -- never vetoes authority removal (space.rs:12265-12322, R-19-3 Sec 3.3). | CLEAN |
| Destroy traversal | `destroy_cspace_with` Phase 1 walks only `cap_usable` CNode caps and refuses to descend foreign live roots (carried F-CAP-1/2 gates); Phase 2b's revoke+sweep runs under one CDT guard; A3 TCB preflight + vCPU park gate precede all mutation. | CLEAN |
| Drain protocol ordering | `claim_drain_entry` under CAP_SPACE -> `kernel_quiesce_dma_domain_unlocked` (no CAP_SPACE signature -- order enforced compile-time) -> `complete_drain_entry` revalidates `slot_matches_handle` generation-exact before free; claimed-but-incomplete entries live in CLAIMED_RECLAIM and re-enqueue on `Retain`/`DomainNotEligible` (space.rs:6018-6143). `purge_pending_reclaim` deliberately never takes RECLAIM_WORK (CAP_SPACE->RECLAIM_WORK edge forbidden). | CLEAN |
| Orphan sweep | Cursor-bounded (256 slots), `mark_orphan_work` CAS `(state|1).wrapping_add(2)` never wraps the epoch to a prior value, the drain-tail clear is epoch-conditional CAS so a concurrent mark survives. | CLEAN |
| Wake/commit generation checks (F-SYS2-5 class) | `signal_deliver_legs` threads `(idx, generation)` through `SignalConsume::BoundWaiter`/`QueueWaiter` and re-consults the bound pairing before the destructive unlink (space.rs:14153-14230); `ipc_deposit_commit_leg` revalidates `tcb.generation == peer_generation` inside the commit hold; endpoint drain wakes `wake_with_object_destroyed(peer.idx, peer.generation)` -- generation-exact everywhere (space.rs:15703-15718). | CLEAN |
| `signal_reclaim_thread` index-only wake | `unblock_thread(idx)` on `RECLAIM_THREAD_IDX` -- the reclaim thread is a boot-spawned permanent kernel thread whose TCB slot is never recycled, so the F-SYS2-5 index-only race cannot apply. Verified the slot is published once before sched start and never freed. | CLEAN (honest negative -- verified against the F-SYS2-5 class) |
| CDT worklist widths | `u16` to_visit/post_order worklists in `cdt::revoke` are sound -- `MAX_CDT_NODES = 6144 <= 65536` is a compile-time `assert!` (cdt.rs:302-309); subtree size is bounded by `count`. | CLEAN |
| `cspace_reaches_cnode` bound | Does not re-check the naming cap's edge liveness -- documented as deliberately over-conservative (carried bound F-CAP-1-8); DFS is registry-sized with a visited bitmap, cycles terminate. | CLEAN (carried bound, not re-reported) |
| Registry generation discipline | `alloc_object` bumps `next_generation` skipping `GEN_RETIRED` at allocate; `slot_matches_handle`/`cap_names_live_object`/`cap_usable` are generation-exact; `insert_cap_slot` refuses a stale `object_gen` stamp in release builds (:2485-2506). | CLEAN |
| Rights attenuation | `mint()` gates GRANT, rejects Authority delegation unconditionally, checks badge sub-range containment for IoPort/Interrupt; `insert_cap_slot` funnel bans EXECUTE on Vm-family/DmaDomain/SharedFrame and over-wide rights on Authority (:2508-2528). | CLEAN |
| IPC deposit atomicity | `ipc_deposit_commit_leg`: peer TCB generation revalidation -> `plan` -> window resolution -> transactional deposit -> `commit` in one CAP_SPACE hold; `resolve_ipc_window` + `deposit_ipc_caps_transactional` arm the R0.1B.3 fault points (ipc_test.rs) proving the deposit never half-installs. | CLEAN |
| Sharedframe lifecycle | `sharedframe_derive` generation-exact parent-window revalidation + per-page coverage walk before the edge is stamped; `free_sharedframe` sweeps installs then evicts narrowed-bound records keyed generation-exact so a future window in the slot cannot inherit the dead one's demotions (:11147-11172). | CLEAN |
| DmaDomain map/unmap | Map: lifecycle gate + IOMMU-bound bookkeeping refusal + IOVA overlap + table capacity before any mutation, `mark_claim_active` only after commit (:5531-5664). Unmap: hardware drain failure propagates keeping record + refcount (fail-closed) (:5700-5760). | CLEAN |
| `free_space()`/watermark | `untyped.watermark` only advances through `retype` (bounded by `size`) and rewinds through `reset`/`abort_retype`; `size() - watermark` cannot underflow. | CLEAN |
| `unblock_thread` audit | All 4 call sites checked: 3 are generation-carrying wakes of queued IPC peers + the reclaim-thread index-only case above -- no F-SYS2-5 instance on the cap surface. | CLEAN |

## Self-audit (20 random verdicts re-checked after writing)

Re-resolved 20 sampled claims against source: F-CS-1 pop-before-retired-check
ordering (cdt.rs:415-421) -- holds; F-CS-2 both Err arms guarded by the
pre-checks at :2491/:12155 -- holds (latent); the three `?`-after-mutation
sites audited (retype covered arm, copy/mint insert, move insert) all unwind
or are unreachable -- holds; `signal_reclaim_thread` index-only -- verified the
reclaim thread slot is permanent -- holds; revoke guard span -- verified the
single `CDT.lock()` covers validate+revoke+sweep -- holds; dma_ref_count
saturating asymmetry -- verified add vs saturating_sub sites -- holds;
mark_deleted-vs-revoke split in free_residual -- holds; destroy domain-boundary
+ cap_usable gates -- holds (carried F-CAP-1/2 mechanics, not re-reported);
cap_edge_valid NONE<=>GEN_NONE pairing -- holds; `covered` capacity preflight
before watermark consumption -- holds; IPC peer-generation revalidation inside
commit hold -- holds; `complete_drain_entry` generation revalidation -- holds;
orphan CAS epoch bump -- holds; MAX_CDT_NODES/u16 bound -- holds; the remainder
of the sample (assertion arms, dedup triple, slot_bounds checks in
cnode.rs:110-160) -- all hold. No claim downgraded by the self-audit pass.

## Records

- This document: `docs/tracku/reviews/w25-capspace.md`
- Pin module: `kernel/tests/r01a-host/src/r_audit_capspace.rs`
  (doc-existence + pinned-SHA, lexical recount vs the census above,
  findings-row presence, self-audit section, defect-state pins asserting the
  audited state for the corr leg to flip, `merge_base..LANE_HEAD` records-only
  window diff, bookkeeping admits)
- Sidecar: `kernel/logs/solo-integration/w25-audit-capspace.cmd.txt`
- Bookkeeping: `lib.rs` x3 (sorted MODS, sorted ROWS `| w25-audit-capspace |`,
  END decl + lane comment), `.gitignore` log negations (+ unbraced twins),
  TRACK-U END row.
- Production diff: ZERO bytes -- `kernel/src/cap/*` untouched.
