# AUDIT_CAP2 -- w25-audit-cap2 (second-pass hostile audit of kernel/src/cap record machinery)

Lane `w25-audit-cap2` (`audit/w25-cap2`) -- second-pass hostile deep static audit of
`kernel/src/cap/`'s allocation / graph / transfer / retype record machinery at fused
`wave1-integration` tip `feb8f9ce8bfcc39df772abf5f4e8aeb8f960e984` (fork == audit base).
RECORD-ONLY: zero `kernel/src` production bytes in the lane window.

## Scope

The first cap pass (`w25-audit-cap-lifecycle`, AUDIT_CAP_LIFECYCLE.md, healed + reviewed)
covered the lifecycle paths: insert/lookup/mint/copy/move/revoke/retype/destroy/reclaim/
orphan/IPC-deposit/TCB-binding interiors (F-CL-1..6) plus the door-facing interiors of
`w25-audit-space-doors` (F-SD-1..6) and the `w25-audit-capspace`/F-CAP-1-* census. This
pass cold-read the record/book-keeping machinery those passes did not own:

| File | loc | What this pass read |
|------|-----|---------------------|
| `kernel/src/cap/cdt.rs` | 532 | full -- revoke post-order worklists, phantom collapse, retired-node parking, generation-preserving init, `is_valid_at`, `depth` |
| `kernel/src/cap/space.rs` | 18_717 | registry alloc/`RegistrySlot`/generation machinery, root profiles, claim + virtio-bind install/unwind, `insert_derived_cap`, reclaim queues (`PENDING`/`CLAIMED`/`RECLAIM_WORK`/`ORPHAN_STATE`), claim-drain/complete-drain/reclaim-thread triplet, `DmaDomainClaim` snapshot, quiesce legs, dma retain/release phys ranges, `cap_owns_phys`, dma fault processing, narrowed-bound ledger + `sharedframe_protect`/`sharedframe_effective_bound`, install/sweep/pending records, IPC window doors (`peek -> window consult -> op`), `ipc_skip_refused_senders`, notification bind/deliver legs, `resolve_ipc_send_caps`, destroy fixpoint + cascade sweep, free_sharedframe narrowed eviction, `gmem_map_range` walk, `process_exit_shared_sibling_gate`, `bind_virtio_to_cnode_slot`, `rollback_bootstrap_chain`, `register_kernel_mmio_from_acpi` |
| `kernel/src/cap/untyped.rs` | 255 | full -- `size()`, retype checked arithmetic, watermark, `reset` |
| `kernel/src/cap/transfer_policy.rs` | 9 | full -- `destination_cnode_allows_insert` |
| `kernel/src/cap/capability.rs` | 685 | full -- mint intersection, family masks, badge sub-range, authored interrupt record |
| `kernel/src/cap/mod.rs` | 179 | full -- init + self-test |
| `kernel/src/cap/cnode.rs` | 248 | full -- pool allocator + coalescing free (adjacent, read for census completeness) |

Spine (the six dispatched files): **20_377** lines. Cap subtree dir_loc: **20_658**.

Prior boundaries honored (not re-reported): F-UR-*/F-UR-REV-*, F-PC-1..5, F-CNODE-1-*,
F-CS-1..3, F-CFX-REV-*, F-CAP-1-*, F-EXP-REV-1, F-TCB-1-4, F-SCH-*, F-MEM-REV-1-1,
F-CL-1..6 (cap-lifecycle), F-SD-1..6 (space-doors), F-VMM-1-*, F-W5RN-REV-1,
w25-audit-pmm-cdt certification.

## Verdict

**0c / 1M / 0m / 1n** -- two findings.

| ID | Sev | Finding | Site | Fix lane | Status |
|----|-----|---------|------|----------|--------|
| F-CAP2-1 | M | narrowed-bound ledger is page-keyed while the demotion it persists is leaf-scoped -- a re-install inside the demoted extent at any other page escapes the recorded bound; the door's "demotion can never be re-widened through unmap+map" is falsified, ancestor bounds included | `space.rs:627-634,11306-11322,11360-11364,11518-11520,11600-11606` | fix lane pending | OPEN |
| F-CAP2-2 | n | `cap_owns_phys` untyped arm uses wrap-unsafe end compare `p < base + untyped.size()`; an untyped whose range crosses u64::MAX reports all pages unowned (fail-open vs the file's own `wrapping_sub` convention at :6444) | `space.rs:6589-6597` | fix lane pending | OPEN |

## F-CAP2-1 (M): narrowed-bound record page-scope vs demotion leaf-scope

`sharedframe_protect` (space.rs:11414) demotes every install whose leaf covers the named
page -- the W5 leaf-granular selection at :11518-11520:

```rust
if (m.gpa == gpa_base
    || (m.gpa < gpa_base
        && gpa_base - m.gpa < m.leaf_pages as u64 * 4096))
    && pending.push(*m).is_err()
```

A `SHAREDFRAME_MAP_HUGE` install matches any interior page and demotes WHOLESALE (the
PDE/PDPT leaf is unsplittable by construction) -- 512 or 262_144 pages. The persisted
ceiling the door writes records-first is one `SharedNarrowBound` at the NAMED page only
(:11600-11606):

```rust
let recorded =
    self.narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags);
```

`SharedNarrowBound` is `{owner, gpa, flags}` (:627-634) -- one page, no extent. The
re-install consult `sharedframe_effective_bound` (:11337-11368) only intersects bounds
keyed inside the NEW install's own leaf extent:

```rust
if let Some(b) = self.narrowed_bound_for(h, gpa) { bound &= b; }
for b in self.shared_narrowed.iter().flatten() {
    if b.owner == h && b.gpa > gpa && b.gpa - gpa < leaf_pages * 4096 {
        bound &= b.flags;
    }
}
```

So a bound recorded at page P constrains a later install iff the new leaf covers P.
Reproducer: window [X, X+2MiB); huge-leaf install R|W; `PROTECT(gpa_base = X+0x1000)`
demotes the whole leaf to R (PTE + install records rewritten for all 512 pages) and
records `{X+0x1000, R}`. `UNMAP` the leaf; `MAP` a 4 KiB install at `X+0x2000` with
`FRAME_MAP_WRITE`: the consult's exact probe misses (no bound at X+0x2000) and the
interior scan requires `b.gpa > gpa` -- `{X+0x1000}` does not intersect
`[X+0x2000, X+0x3000)` -- the install commits with W. The demoted leaf's other 511
pages re-widen piecewise; only the one named page persists its demotion. The door's own
invariant is named at :11396-11399: "the demotion can never be re-widened through
unmap+map or a narrower mint" -- falsified. The same hole opens on the ancestor chain:
the A-D1-8 arm demotes descendants' installs to `map_flags & new_flags` but "they never
write bounds of their own" (:11497), so the parent's single-page record is the only
persistence -- a child window re-installing inside the demoted extent escapes the parent
bound identically.

F-W5RN-REV-1 already healed the consult to covering-leaf granularity ("a bound recorded
at an interior page of a huge/1 GiB extent constrains the leaf wholesale") -- but that
heal only covers installs whose leaf CONTAINS the bound page. The record side stayed
page-keyed: nothing persists the demoted leaf's extent, so the wholesale semantics the
consult assumes cannot be recovered for sub-extent re-installs.

Heal: the persisted bound must name the demoted leaf's extent, not one page -- either
record a `SharedNarrowBound` per covered page of each demoted leaf (ledger capacity check
already refuses honestly), or carry a span on the bound (`{owner, gpa, leaf_pages, flags}`
/ `{owner, gpa, end_gpa, flags}`) and intersect it as an overlap test in
`sharedframe_effective_bound` (bound applies iff the recorded extent overlaps the
install's leaf extent). Both shapes keep the demote-only `&=` discipline and the
generation-exact owner keys.

## F-CAP2-2 (n): `cap_owns_phys` untyped arm wraps at u64::MAX

```rust
for slot in self.untypeds.iter() {
    if let Some(untyped) = slot.object.as_ref() {
        let base = untyped.base.as_u64();
        let p = phys.as_u64();
        if p >= base && p < base + untyped.size() {
            return true;
        }
    }
}
```

`base + untyped.size()` is a wrapping-unsafe end compare: an untyped whose
`[base, base + 2^size_bits)` crosses u64::MAX wraps the end term below `base`, so every
page `p >= base` fails the upper bound and reports unowned. The vmm callers
(`vmm.rs:2942,2965,2999,3210,3226,3251` via `cap_owns_phys`) treat unowned phys as
available -- the ownership gate fails open exactly where it must fail closed. The file's
own covering predicate `frame_id_covering_phys` (:6442-6446) already carries the
wrap-safe form (`phys.wrapping_sub(frame.phys_base.as_u64()) < (1u64 << size_bits)`).
Reachable only for a range spanning the u64 wrap (improbable under real firmware), so
severity n -- an arithmetic-form defect, not a reachable escalation today.

Heal: `p.wrapping_sub(base) < untyped.size()` (size already saturates to 0 for
size_bits >= 64, matching the sibling's `size_bits < 64` guard semantics).

## Honest negatives (verified against the blob -- NOT reported)

1. **Registry alloc** (`alloc_object`/`alloc_dma_domain` :2332-2480): generation-exact
   handles; `GEN_RETIRED` slots skipped; `checked_add(1)`; the `GEN_RETIRED` mint arm is
   the documented-dead F-CNODE-1-5 witness; dma domain pre-computes the slot epoch into
   the broker token.
2. **CDT** (cdt.rs, full read): post-order u16 worklists (`MAX_CDT_NODES <= 65536`
   const-asserted), phantom collapse, `mark_deleted` tombstones, `is_valid_at`
   generation gates, retired-node parking (F-CS-1), generation-preserving `init`
   (F-CNODE-1-2), `depth` bounded by acyclic construction.
3. **Root profiles** (:4174-4201): <= 1 record per id, table bound == cnode bound,
   generation-exact consult, id-reuse eviction; the "table full" arm is unreachable
   (256 ids == 256 slots, at most one record per id).
4. **Untyped retype** (untyped.rs, full read): `checked_mul`/`checked_shl`,
   page-aligned base gate (F-CNODE-1-4), aligned monotonic watermark; `reset`
   self-test only.
5. **Reclaim queues** (:1200-1530, :1625-1880): `ORPHAN_STATE` epoch-conditional CAS
   clear (NEW-3); `PENDING_RECLAIM` id-keyed generation-replace with `CLAIMED_RECLAIM`
   membership check; capacity refusal marks orphan work (never silent); `RECLAIM_WORK`
   zero-lock-edge by construction; `hand_claims_to_thread` unclaims refused pushes;
   `claim -> unlocked quiesce -> complete` triple revalidates generation-exactly and
   commits post-lifecycle only when the live lifecycle still reads `pre`
   (m-35-3 live_pre gate); a failed quiesce commits the byte-identical
   quarantined-unconfirmed terminal and retains.
6. **Drain batching** (:1625-1721): `DRAINING` swap guard, batch capacity == queue
   capacity (drop arm is a bound-violation witness), bounded orphan sweep with
   revolution + epoch snapshot re-arms.
7. **DMA fault path** (:7042-7316): bounded first-fault log, saturating `fault_count`,
   lifecycle table (Faulted -> quarantine at budget -> Quarantined), monotonic
   `containment_confirmed |=`, generation-exact BoundWaiter/QueueWaiter wake.
8. **dma retain/release** (:6438-6539): per-object dedup by consecutive id (contiguous
   ranges make non-adjacent same-id reuse impossible), symmetric walks, partial-failure
   rollback, `dma_ref_dec` floor-hit masked + logged, saturating_add parity (F-CS-3).
9. **IPC window doors** (:14480-14769): `peek_recv_candidate -> recv_window_fits -> op`
   atomic under CAP_SPACE; refused head never reordered; `ipc_skip_refused_senders`
   bounded by MAX_THREADS (each sender dequeued once); `resolve_ipc_send_caps` requires
   GRANT + non-null per transferred cap (Authority non-delegable via family mask).
10. **Claim / virtio-bind** (:2100-2288, :4092-4346): packed-target decode fail-closed
    on every non-contract bit; SystemManager profile gate on both doors; ownership
    exclusivity before mint; `insert_derived_cap` F-CL-2 edge-revoke on insert refusal;
    fresh-IoMem-frame direct clear complete (no mappings/parent/dma refs minted yet);
    unwind drops only what the door installed (cap slot, own CDT node, binding, grant);
    swept-claim resolution is generation-exact (`resolve_swept_claims`,
    `kill_claim_edges`, `claim_containment_confirmed`, `recheck_indeterminate_claim`).
11. **Bootstrap rollback** (`rollback_bootstrap_chain` :3277-3293): armed slots revoked
    in reverse, owned untypeds return to PMM (generations stay burned), root slot clears
    last -- CAP_SPACE -> PMM order respected.
12. **Destroy fixpoint** (:16700-16993): ranked worklists, generation-authoritative
    candidates, referenced/pinned retention counted + orphan-flagged, `drained`/`more`
    vectors bounded with retained bookkeeping on every push failure, sweep-exempt root
    honored, incarnation-exact sibling delete in `process_exit_shared_sibling_gate`.
13. **`SharedNarrowBound` machinery apart from F-CAP2-1**: generation-exact owner keys,
    demote-only `&=` intersection, full-ledger refusal (never silent), free-time
    eviction by owner id, chain-minimum consult with dead-ancestor break.
14. **packed_devices program record** (:10188, :10391-10397): both push loops preceded
    by `device_set.len()`/`devices_in_iommu_domain().count()` capacity checks against
    `MAX_DMA_PROGRAMMED_DEVICES` (4; `MAX_VIRTIO_DEVICES <= 4` const-asserted) --
    discards are capacity-proof dead arms.
15. **`KERNEL_PROGRAMMED_MMIO`** (:212-258): bound 48 provably >= 33 worst-case sources
    (MAX_DMAR_DRHDS 8 + MAX_MCFG_ENTRIES 8 + HPET 1 + MAX_IVHD_BLOCKS 8 +
    MAX_IVMD_BLOCKS 8 -- every parser collection is itself bounded); push discard is a
    dead arm.
16. **`signal_deliver_legs` / consume** (:15360-15911): BoundWaiter re-consults the
    (idx, gen, ep) triple inside the hold before splice; `word == 0` after take is the
    dead defensive arm (word was OR'ed in under the same hold); generation-exact
    notification bindings throughout.
17. **`sharedframe_map` bound consult ordering** (:8947-8952): the narrowed-rights
    refusal runs records-first, before gmem liveness/hpa/program -- demote-only
    discipline mirrored door-side.
18. **`transfer_policy`**: `destination_cnode_allows_insert` (CNode + WRITE) consulted
    by the transfer doors; claim/bind minted inserts bypass it deliberately
    (SystemManager profile is the authority).
19. **`mint()`** (capability.rs, full read): rights intersect-only, GRANT gate,
    Authority reject, IoPort/Interrupt badge sub-range containment + ordering, authored
    interrupt record masked into object_ref upper dword, `cdt_node: CDT_NODE_NONE` on
    the mint result (caller derives).
20. **`let _ =` sweep**: every catalogued discard verified capacity-proof (bounded vec
    with an upstream capacity check / table-bound proof), generation-safe
    (compare_exchange on a slot-keyed designation), or a documented drift witness
    (dead-by-construction arm kept for grep parity).

## Census at pin point (this fork)

- TRACK-U `| ` rows: **1_280** (+1 this lane's END row -> 1_281)
- lib.rs `pub mod ` decls: **1_494** (+1 END decl -> 1_495)
- `fn defect_` sites under `kernel/tests/r01a-host/src/`: **1_683** (+2 self-authored
  armed defect fns -> 1_685; the needle is `concat!("fn ", "defect_")`, zero self-hits)
- `kernel/src` dir_loc: **175_826** (records-only window -- unchanged)
- `kernel/src/cap` dir_loc: **20_658**; dispatched spine (6 files): **20_377**
- audit base: `feb8f9ce8bfcc39df772abf5f4e8aeb8f960e984` (`wave1-integration` tip at fork)

## Evidence

`kernel/logs/w25-audit-cap2/` -- `census.txt` (live recounts above), `sites.txt`
(every verified site + verdict), `suite.log` (gate receipts). Sidecar
`kernel/logs/solo-integration/w25-audit-cap2.cmd.txt`. Pins
`kernel/tests/r01a-host/src/r_audit_cap2.rs` (greens + 2 armed `defect_cap2_*` pins
asserting the healed shapes; both flippable by construction).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_cap2`
- `bash tools/check-abi-freeze.sh`
- `rustfmt --edition 2021 kernel/tests/r01a-host/src/r_audit_cap2.rs`
- marker scan (`^<{7}|^>{7}|^\|{7}`) over lane files
- US-ASCII byte scan over authored files

## Corrective addendum (corr-w25-cap2)

Lane `corr-w25-cap2` healed both findings at the fused
`wave1-integration` tip `36f352764` (branch `corr/w25-cap2`, PR into
`wave1-integration`); the armed `defect_cap2_1`/`defect_cap2_2` pins
flip green via the real healed literals. Per-finding closures:

| id | status | closure |
|----|--------|---------|
| F-CAP2-1 | CLOSED | `SharedNarrowBound` now carries the demoted leaf's `leaf_pages` extent (`[gpa, gpa + leaf_pages*4096)`); `narrow_bound_record` is extent-keyed `(owner, gpa, leaf_pages)` so two protects naming pages of one leaf intersect the same record; `sharedframe_protect` writes one bound record per distinct in-scope leaf -- the target's pending installs plus every live descendant's `sharedframe_page_installs` covering set, all keyed under the target window's handle, still records-first before any PTE or install record moves, with a fresh-record capacity pre-count preserving the honest refusal; `sharedframe_effective_bound` consults OVERLAP (`b.gpa.wrapping_sub(gpa) < leaf_pages*4096 || gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64*4096`), so a sub-extent re-install inside a demoted leaf hits the bound both directions and `narrowed_bound_for` folds every covering extent demote-only. The demote-only gate, leaf-covering selection, descendant `m.map_flags & new_flags` word, capacity refusal literal, and `b.owner.id == obj_id` eviction all stand verbatim. |
| F-CAP2-2 | CLOSED | `cap_owns_phys` untyped arm now reads `p.wrapping_sub(base) < untyped.size()` -- the file's own `frame_id_covering_phys` wrap-safe shape; a wrap-crossing untyped reports its pages owned and `size()`'s 0-saturation for `size_bits >= 64` matches the sibling arm's `size_bits < 64` guard. |

Defect pins: `defect_cap2_1_narrowed_bound_records_leaf_extent` passes
via `span_in_struct` (`pub leaf_pages: u32`) + `span_param`
(`leaf_pages` on `narrow_bound_record`) + `single_page_call_gone`;
`defect_cap2_2_cap_owns_phys_wrap_safe_range` passes via the
`wrapping_sub` region check. Frozen-surface discipline: zero edits to
this doc's findings, census, or evidence sections; the audit pin's
`defective_sites_verbatim_at_pin`/`lexical_spine_recount`/
`census_re_derived_at_pin_point` cells and the w5-family pins'
narrowed-bound consult needles are re-aimed to the healed literals
under `/* Re-aim (corr-w25-cap2): ... */` tags in the lane's freeze
commit, never silently.
