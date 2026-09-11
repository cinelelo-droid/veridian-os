# EXTERNAL RE-REVIEW — Phase 19 Corrective Cycle

**Date:** 2026-09-11
**Repository branch:** `hoplite/parion-f1e092d0`
**Required/reviewed HEAD:** `7785f0e60161d069925b385d8fc62231d7068851`
**Range under review:** `8713271d..7785f0e6`
**Method:** independent source-level conformance and correctness review of every
commit in the range against the correction map, rulings 8-12, and the HOLD
basis (`REVIEW-EXTERNAL-PHASE19-FOUNDATION-2026-09-11.md`, `9c360748`), plus a
targeted host-suite execution. No file other than this report was modified.

## 1. Commit and tree confirmation

```text
$ git branch --show-current
hoplite/parion-f1e092d0

$ git rev-parse HEAD
7785f0e60161d069925b385d8fc62231d7068851

$ git status --short
<empty>
```

The eleven commits in `8713271d..7785f0e6` were inspected in order:

```text
3e95182  phase19 19.8: shared reclaim pass + orphan sweep
8c9401e  phase19 19.9: deferred queue + drain + retained ABI code
9c36074  audit(phase19): require corrective foundation cycle   (the HOLD)
b46b7da  phase19 19.R: architect acceptance of external HOLD + corrective cycle
e43d141  phase19 19.10: REV-06 + REV-04 — generation-authoritative reclaim + ref-before-pin
875ebe7  phase19 19.R: amend ruling 8 — foreign-ownership pins retain, never refuse destroy
628089a  phase19 19.11: REV-02 + REV-05 — complete pin inventory + unmap-then-free
a46d819  phase19 19.12: REV-01 + REV-10 — generation-exact identity at every use point
1acd92a  phase19 19.13: REV-03 + REV-07 + REV-09 — generic orphan progress, slot-keyed queue, complete A-19-5
43bf0a5  phase19 19.14: REV-08 — claim/release/quiesce/reacquire/revalidate/free drain
7785f0e  phase19 19.15: test honesty — weak-test replacement + section-8.3 remainder
```

Targeted verification performed by this review (host suite must run with
`--manifest-path` from outside the repo tree; the repo-root `.cargo/config.toml`
`build-std` leaks into host builds — same quirk the implementer recorded in
`r19-13-orphan.cmd.txt`):

```text
$ RUST_MIN_STACK=16777216 rustup run nightly-2026-09-02 cargo test \
    --manifest-path kernel/tests/r01a-host/Cargo.toml r19_ \
    --no-fail-fast -- --test-threads=1

result: 83 passed; 0 failed; 0 ignored; 1077 filtered out

$ ... cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml \
    --no-fail-fast -- --test-threads=1

result: 1141 passed; 0 failed; 19 ignored      (lib)
result: 19 passed; 0 failed                    (doctests)

$ cargo check -p veridian-kernel --features virtio                 PASS
$ cargo check -p veridian-kernel --target x86_64-unknown-none     PASS
```

This reproduces the 19.15 ledger claims exactly (`r19-15-honesty.cmd.txt`:
`r19_*` 83/83, suite 1141/0/19, doctests 19). It does not change the source
findings below.

## 2. Executive verdict

# HOLD — SECOND CORRECTIVE CYCLE REQUIRED

The corrective cycle did what its correction map claims: REV-01 through REV-10
and Q-1 through Q-5 are closed in source, verified by tracing the fixed paths
rather than the commit messages, and the §8.3 test-honesty work is real — the
replaced tests carry genuine mutation criteria and the suite is green at HEAD.
The generation-authoritative reclaim (`slot_matches_handle` at every decision),
the single use-side identity contract (`cap_usable`), the pin-retains
asymmetry removal, the unmap-then-free frame path, the slot-keyed quiesce
queue, and the claim→release→unlocked-quiesce→reacquire→revalidate→free drain
are all present and correctly shaped.

The phase still cannot be closed, for two load-bearing reasons and one
secondary one:

1. **A new defect was introduced by the corrective cycle itself.** 19.10's
   REV-04 fix — the generic valid-reference gate placed before the per-type
   free arms — made the referenced-skip unlatch branches in the `Vcpu` and `Vm`
   arms unreachable. A `dying` latch taken by `park_preflight` on a
   still-referenced vCPU (or on any vCPU of a still-referenced Vm) now survives
   a successful destroy/revoke, permanently refusing `SYS_VCPU_RUN`/
   `SYS_VCPU_PAUSE` for the surviving authorized cap holder (NEW-1, high,
   single-CPU reachable, introduced by `e43d141`).
2. **The F-2 closure claim is incomplete.** `destroy_vspace`
   (`kernel/src/mm/vmm.rs:981`) PMM-frees every present user-half leaf at
   order 0 with no consultation of the frame registry or untyped parentage. A
   frame carved from an untyped and mapped into a dying VSpace while a
   delegated cap survives in a foreign CSpace has its physical page returned to
   the PMM by the VSpace teardown — an order-0 free of an interior page of a
   still-live parent block — and the page is freed a second time when the
   parent untyped is later reclaimed. INV-PHYS clauses "at most once", "only if
   the PMM owned it", and "at the order it was allocated with" are all
   violated (NEW-2, high; pre-existing path, undispositioned by any review,
   invalidating the R-19-2 closure claim the phase makes).
3. **The new generic-progress flag has an SMP logic hole.** The drain clears
   `ORPHAN_WORK_PENDING` after a "clean revolution" measured in cursor visits,
   outside the `CAP_SPACE` hold; a retention flagged by another CPU
   mid-revolution at a slot the cursor already passed is clobbered when the
   revolution completes clean, losing the retry signal (NEW-3, medium,
   SMP-latent).

None of these require reverting the cycle. All three fixes are localized; the
19.10–19.15 mechanisms should be corrected forward.

## 3. Per-REV closure matrix

| Finding | Disposition | Evidence (traced in source, not commit messages) |
|---|---|---|
| REV-01 generation-safe lookup bypassed at point of use | **CLOSED** | `cap_usable` is the single use-side contract (`space.rs:848-851`: `slot_matches_handle` + `cap_edge_valid`); every `with_*_mut` resolver, `cnode_radix_bits`, `lookup_cap`, and every root-walking boundary op takes `&Capability`/`ObjectHandle` and revalidates inside its own `CAP_SPACE` hold (`space.rs:3816-3990`); `current_cspace_root` revalidates the stored TCB root via `cap_still_live` (`helpers.rs:13-30`); `BoundInterrupt` retains the full Notification cap (`abi.rs:248-257`) and `trigger_hardware_interrupt` resolves through `with_notification_mut` (`mod.rs:5185-5210`); fault routing retains and revalidates the handler cap (`interrupts.rs:519-570`); `ensure_tcb_target_isolation` compares handles; `BootedComponent.cspace_root` is an `ObjectHandle` and teardown goes through `destroy_cspace_handle`. Regressions `r19_identity_a4` (3 tests) pass. |
| REV-02 VSpace/GuestMemory mappings do not pin Frame or parent Untyped | **CLOSED FOR THE RECLAIM PATH — F-2 CLOSURE NOT ACCEPTED** | Ruling 9's unmap-then-free is implemented: `free_frame_object` calls `unmap_frame_translations` before the slot clears (`space.rs:4741-4787`); the walk tears down recorded VSpace translations (dead owner → stale record dropped; `NotMapped` → stale record dropped; phys mismatch → retain; `ShootdownFailed` → retain) and then scans the gmem table for `frame_ref` matches and `unmap_4k`s them (`space.rs:4823-4898`); `dma_ref_count` follows. Tests `vspace_mapped_frame_is_unmapped_before_free` / `gmem_mapped_frame_is_unmapped_before_free` verify translation absence and rank ordering. The **inverse direction is open**: a *surviving* frame's page is freed by `destroy_vspace` (NEW-2). |
| REV-03 generic orphan progress absent from revoke/drain | **CLOSED** | `ORPHAN_WORK_PENDING` is set on candidate/worklist truncation, non-domain pins, refused enqueues, failed frees, and folded pass errors (`space.rs:348,4332-4349,4404,4479-4610,5105-5170`); both drains run bounded `orphan_sweep` loops until a full clean revolution or the `REGISTRY_SLOTS_TOTAL` visit bound (`space.rs:569-584,2178-2191`). `overflow_omits_distinct_domain_but_drain_recovers_it` proves the omitted-distinct-object recovery end to end. Residual SMP caveat: NEW-3. |
| REV-04 non-last cap quiesces a still-authorized domain | **CLOSED for domains — REGRESSED for vCPU/Vm latch protocol (NEW-1)** | The generic gate `object_referenced_valid → continue` runs before pin classification and enqueue in the ranked pass (`space.rs:4448-4450`), and `claim_drain_entry` drops a referenced entry without quiescing (`space.rs:2046-2049`); `non_last_active_domain_is_not_queued_or_quiesced_after_next_drain` passes. But the same gate made the referenced-skip unlatch branches in the Vcpu/Vm arms dead code — see NEW-1. |
| REV-05 standalone GuestMemory destroy bypasses the vCPU gate | **CLOSED** | The `pin_check = !destroying` asymmetry is gone: every candidate on every trigger gets identity → reference → pin → free through the same ranked pass; `reclaim_pins(GuestMemory)` returns `GmemOwnedByLiveVm` on every trigger (`space.rs:4962-4974`); destroy's refuse-preflights are unchanged (TCB, A-16-5, park gate — `space.rs:4295-4319`). `destroy_of_foreign_gmem_cap_retains_live_vm_gmem` passes. |
| REV-06 generation discarded by reclaim machinery | **CLOSED** | `slot_matches_handle` (`space.rs:5246-5268`) gates every free helper, `park_preflight`, `dma_domain_teardown_preflight`, `reclaim_pins`, both reference predicates, `object_referenced_valid_outside_tree`, the destroy root free, and the drain claim/complete steps; candidate dedup carries the full identity triple (`space.rs:4241-4270`); worklist/Vm-owner checks are generation-exact (`space.rs:4490-4499`). `r19_reclaim_a3` (3 tests) passes. |
| REV-07 queue capacity not structural | **CLOSED** | `PENDING_RECLAIM` is keyed by registry slot id: an exact-handle repeat reports `AlreadyQueued`, a stale generation is replaced in place, never a second entry (`space.rs:377-401`); enqueue returns `EnqueueOutcome` and `CapacityRefused` sets the orphan flag; `purge_pending_reclaim` runs on every domain free and covers the claimed set (`space.rs:404-421,5781-5784`); `CLAIMED_RECLAIM` prevents same-generation re-enqueue behind an in-flight drainer. `stale_and_recycled_generations_cannot_consume_two_queue_slots` passes. |
| REV-08 deferred quiesce under CAP_SPACE with IF=0 | **CLOSED** | The kernel drain is claim (`claim_drain_entry` under `CAP_SPACE`, `space.rs:2039-2090`) → `kernel_quiesce_dma_domain_unlocked` on a `DmaDomainClaim` snapshot with **no** `CAP_SPACE` (compile-time: the signature takes only the snapshot, `space.rs:433-477`) → reacquire + revalidate + conditional commit (`complete_drain_entry`, `space.rs:2093-2141`); the commit writes the snapshot back only if the live lifecycle still equals `pre_lifecycle`; the batch pop takes only entries present at call start (no livelock on permanently non-eligible domains); both ratified drain points run it at the top of `SYS_CNODE_REVOKE`/`SYS_PROCESS_EXIT` before `CAP_SPACE` (`mod.rs:1052,1824`). Hardware DTE/flush/poll stays G-19-1-gated. |
| REV-09 A-19-5 can report clean success with retained resources | **CLOSED** | Revoke-mode `reclaim_pass` is infallible at the interface: internal `Err` folds into `retained += candidates.len()` + orphan flag (`space.rs:3203-3209`); truncated candidates, refused free helpers, and non-domain pins all increment `retained` (`space.rs:4332-4352,4479-4610,5158-5165`); dispatch maps `retained > 0` to `SYS_ERR_RECLAIM_RETAINED` (`mod.rs:1834-1847`). `phase_b_backend_refusal_returns_reclaim_retained` and `reclaim_pass_err_after_phase_a_never_maps_to_clean_success` pass. |
| REV-10 virtio handoff installs a rootless cap | **CLOSED** | `bind_virtio_to_cnode_slot` mints via the broker and installs through `insert_cap_slot`, whose `ensure_root_cdt_node` stamps a live CDT root edge (`space.rs:1501-1520,853-906`); `mark_handed_off` is claimed only after a successful install. `virtio_handoff_cap_has_live_cdt_edge_and_is_revocable` passes (verified by name-filtered run). |

### Q-1 through Q-5 under the new code

| Q | Disposition |
|---|---|
| Q-1 ObjectHandle generation discarded | **Closed.** Every preflight/pin/reference/free decision passes `slot_matches_handle`; stale candidates and stale sweep handles are no-ops; dedup is the full triple. |
| Q-2 orphan progress outside destroy | **Closed.** Both drain points run the bounded sweep loop; the two named liveness failures (256-duplicate overflow hiding a distinct domain; in-flight vCPU retained by park preflight) are each covered by a passing regression (`overflow_omits_distinct_domain_but_drain_recovers_it`, `parked_vcpu_retained_by_revoke_is_retried_by_drain`). SMP caveat: NEW-3. |
| Q-3 quiesce execution context | **Closed** for the ratified software shape (no `CAP_SPACE`, non-blocking body); G-19-1 records the IF=1 non-IRQ hardware gate as open, as ruled. |
| Q-4 reclaim error reporting | **Closed.** See REV-09 row; the specific `Err`-to-`0` mapping is gone and A-19-5 counts omissions. |
| Q-5 queue capacity proof | **Closed.** Slot-keyed occupancy makes old+new generations of one slot structurally impossible; the queue and claimed set are each bounded by `MAX_DMA_DOMAINS`. |

## 4. New findings

### NEW-1 — Still-referenced vCPU/Vm candidates keep the park-gate `dying` latch (corrective-cycle regression)

- **Severity:** high.
- **Reachability:** reachable now; single CPU; ordinary delegation; no hardware
  or SMP dependency. Introduced by `e43d141` (19.10, the REV-04 generic
  reference gate).
- **Evidence:** `kernel/src/cap/space.rs:4448-4450` (generic
  `object_referenced_valid → continue` before the per-type arms);
  `space.rs:4502-4507` (Vcpu arm referenced-skip unlatch — now unreachable);
  `space.rs:4513-4549` (Vm arm referenced-skip unlatch — now unreachable);
  `space.rs:5409-5520` (`park_preflight` latches every standalone Vcpu candidate
  and every vCPU of every Vm candidate with no reference check);
  `kernel/src/vm.rs:884-900` (`run` refuses a `dying` vCPU);
  `space.rs:2212` area (`vcpu_pause` refuses). Pre-cycle confirmation: at
  `8c9401e` the reference checks lived *inside* the arms and unlatched
  (former `space.rs:3990-4015`); the 19.10 reordering moved the check ahead of
  the arms and orphaned the unlatches.
- **Precise failure sequence (standalone vCPU):** CSpace A's tree holds a cap
  to vCPU V; CSpace B holds a second, valid cap to V. A exits (or a subtree
  containing A's cap is revoked). `park_preflight` finds V `Parked` with no
  active runner and sets `dying = true`. The ranked pass reaches V: identity
  OK, `object_referenced_valid(Vcpu, V)` → true (B's cap) → `continue` —
  the Vcpu arm's unlatch branch never executes. The destroy/revoke succeeds.
  V is alive, referenced, and permanently `dying`: every `SYS_VCPU_RUN` and
  `SYS_VCPU_PAUSE` through B's cap returns `VcpuDying` until V's last cap
  dies. The Vm variant is broader: a single surviving foreign cap to a Vm
  skips the Vm at rank 2 before its referenced branch unlatches, so **every**
  vCPU in that Vm's table keeps `dying = true` — one non-last revoke of a Vm
  cap bricks the whole VM's vCPU set.
- **Fix direction:** unlatch inside the generic referenced-skip for Vcpu
  candidates and for the `vcpu_table` of Vm candidates (equivalently, move the
  per-type unlatch ahead of the generic gate, or release surviving latches at
  pass end); all three are equivalent under the single `CAP_SPACE` hold.
- **Regression test:** `revoke_of_a_non_last_vcpu_cap_leaves_it_runnable` —
  two caps to one Parked vCPU in different CSpaces; revoke one; assert
  `dying == false` afterwards and that a model `run` succeeds. Add the Vm
  twin: a surviving Vm cap plus a revoked subtree containing a vCPU cap;
  assert every vCPU of the Vm is unlatched and runnable.

### NEW-2 — `destroy_vspace` PMM-frees pages the capability system owns (F-2 closure incomplete)

- **Severity:** high.
- **Reachability:** reachable now; single CPU; ordinary cross-CSpace frame
  delegation; no hardware gating. Pre-existing path (A3-era), not introduced
  by the cycle — but undispositioned by any review, and it invalidates the
  R-19-2/INV-PHYS closure the phase claims.
- **Evidence:** `kernel/src/mm/vmm.rs:1023-1070` (the destroy walk PMM-frees
  every present user-half leaf at order 0 with no frame-registry or parentage
  consultation); `kernel/src/syscall/mod.rs:720-769` (`SYS_FRAME_MAP` permits
  mapping a foreign-owned frame when the cap carries REVOKE, which A-19-4
  grants on every first cap); `space.rs:4741-4799` (a frame retained by a
  surviving reference is never unmapped — ruling 9's unmap runs only inside
  `free_frame_object`); `kernel/src/sched/scheduler.rs:3299-3312` (reaper:
  `destroy_vspace` then `delete_thread`).
- **Precise failure sequence:** B retypes frame F from PMM-owned untyped U
  (`ParentRef::Untyped{U}`), grants a cap to A; A maps F into its VSpace V.
  A exits: `destroy_cspace` revokes A's copy; F is still referenced by B's
  valid cap, so the ranked pass skips it — no unmap, the PTE stays, the frame
  and its mapping record survive. The reaper runs `destroy_vspace(V)`: the
  walk sees F's present leaf and calls `PMM.free(F.phys, 0)` — an order-0
  free of an interior page of U's still-allocated order-N block. B later
  revokes: `free_frame_object` unmaps nothing (V is dead — stale record
  dropped), F is freed with no direct PMM free (parent owns the range), then
  rank 6 frees U and returns the **whole** range — the same physical page
  enters the free structure a second time. `BuddyAllocator::free`
  (`kernel/src/mm/pmm.rs:553-583`) has no double-free detection (the bitmap
  is deferred per ruling 4), so the free lists silently corrupt: the page can
  be handed out twice, once via the order-0 entry and once via a later split
  of U's block — cross-component physical aliasing, the exact F-2 payload.
- **Same-root secondary (pre-existing, A3):** the auto-provisioned user stack
  is a present leaf, so `destroy_vspace` frees it, and `delete_thread` then
  unmaps the stack VA (walking page tables already returned to the PMM) and
  frees `stack_phys` a second time (`scheduler.rs:3080-3100`). Every exit of a
  thread with an auto-provisioned stack double-frees that page. The A3
  conservation evidence evidently exercises explicit-stack threads only. This
  shares NEW-2's root cause and should be fixed with it.
- **Fix direction:** `destroy_vspace` must not free leaves whose pages the
  capability system owns. Before the table walk, reverse-scan the frame
  registry for mappings whose `vspace_root` equals the dying root and unmap
  them through the frame-side path (removing records and issuing the
  invalidation), then skip (or leave to their own ranks) any leaf whose phys
  is a registered `FrameObject` or inside a live `ParentRef::Untyped` range;
  kernel-provisioned leaves (telemetry, provisioned stacks) need an explicit
  owner check so each page is freed exactly once by exactly one subsystem.
- **Regression test:** `delegated_frame_mapped_into_a_dying_vspace_is_not_pmm_freed`
  — retype F from a PMM-owned untyped, grant the cap to a second CSpace, map
  F into a registered VSpace, destroy the mapping CSpace (F survives by
  reference), run `destroy_vspace`, assert the PMM free log contains no
  order-0 free of F's phys and that a later revoke of the surviving cap frees
  F then U exactly once. Add a provisioned-stack exit test asserting the
  stack phys is PMM-freed exactly once across `destroy_vspace` +
  `delete_thread`.

### NEW-3 — Drain-side orphan flag clear is not atomic with concurrent sets (SMP)

- **Severity:** medium (SMP-only; liveness only).
- **Reachability:** source-permitted on a multi-AP machine; requires a
  retention flagged by one CPU while another CPU's drain is mid-revolution.
- **Evidence:** `kernel/src/cap/space.rs:569-584` (kernel drain) and
  `space.rs:2178-2191` (host mirror): the "clean revolution" is measured in
  cursor visits and the flag clear (`ORPHAN_WORK_PENDING.store(false)`) runs
  after the sweep's `CAP_SPACE` scope has closed.
- **Precise failure sequence:** CPU A is draining and has accumulated a clean
  revolution. CPU B, between two of A's sweeps, runs a revoke whose
  `reclaim_pass` retains a vCPU (`VcpuInFlight`) — the pin is at a slot A's
  cursor already passed — and sets the flag. A's remaining sweeps are clean
  (the pinned slot is behind the cursor), the clean count reaches
  `REGISTRY_SLOTS_TOTAL`, and A clears the flag — clobbering B's still-pending
  signal. When the vCPU later parks, no flag is set and no drain-point sweep
  runs; the object waits for the next unrelated retention/truncation event to
  be retried. Repeated occurrences can strand vCPU slots (64) indefinitely.
- **Fix direction:** make the clear conditional on no intervening set — e.g.
  replace the bool with an epoch counter (setters `fetch_add`; the drainer
  records the epoch at revolution start and clears only if unchanged), or
  clear under the `CAP_SPACE` hold with the revolution bound anchored to a
  set-epoch, so a mid-revolution set forces at least one more revolution.
- **Regression test:** host-model: flag set mid-revolution behind the cursor
  (fabricate via the test seams), then complete the revolution; assert the
  flag survives (the retained object must remain pending work).

## 5. Verified non-issues

1. **Batched drain pop cannot lose entries.** The batch bound equals the queue
   bound (`MAX_DMA_DOMAINS`); a popped entry is either dropped (stale),
   re-enqueued (Retain/retention), or freed — never silently discarded
   (`space.rs:511-568`).
2. **Claim/complete lifecycle is leak-free.** `complete_drain_entry` removes
   the claim before revalidating; a mid-drain re-enqueue waits for the next
   drain by design (batch discipline); `purge_pending_reclaim` covers queue
   and claimed sets on every domain free; a different generation cannot occupy
   a claimed slot (the claimed instance still occupies the registry slot).
3. **Standalone vCPU free while its owner Vm lives is clean.** `free_vcpu`
   clears the owner's `vcpu_table` entry and frees by generation-exact handle;
   the orphan sweep cannot strand a dangling owner-table id
   (`space.rs:5660-5710`).
4. **Id-only gmem `frame_ref` records are structurally safe.** Every frame free
   runs the reverse gmem scan before the slot clears; a retained frame never
   clears its slot, so no gmem record can name a reused slot's new occupant
   (`space.rs:4876-4898`).
5. **Unmap fail-closed.** Physical mismatch and `ShootdownFailed` retain the
   frame; dead-owner and `NotMapped` records are dropped as stale bookkeeping
   (`space.rs:4834-4875`).
6. **Queue/claim lock discipline.** The only nesting is
   `PENDING_RECLAIM → CLAIMED_RECLAIM` inside `enqueue_pending_reclaim`,
   consistently ordered at every site; all enqueue/purge/claim sites hold
   `CAP_SPACE`.
7. **Corpse caps cannot pin.** Both `object_referenced` and
   `object_referenced_valid` require `cap_names_live_object` **and**
   `cap_edge_valid` (`space.rs:5283-5341`); a dead cap no longer defers any
   free.
8. **`free_untyped_object`'s slot-before-PMM order** remains inverted on the
   typed-free refusal path (slot cleared, then a refused PMM free counts
   `untypeds_pinned` with no object left to retry). Unchanged from the prior
   review's disposition: unreachable in a well-formed boot (recorded orders,
   PMM initialized before any rank-6 free); latent, not a regression.
9. **The drain visit bound is honest.** Persistent pins cost at most
   ~`REGISTRY_SLOTS_TOTAL / ORPHAN_SWEEP_BUDGET` bounded sweeps per drain; the
   flag stays set, matching the ratified "budget exhaustion" design.
10. **`insert_cap_slot` stamps a live CDT root edge on every installed cap**
    (`ensure_root_cdt_node` at the funnel tail), which is what closes REV-10
    structurally, not just at the virtio call site.
11. **ABI twins:** `SYS_ERR_RECLAIM_RETAINED = u64::MAX - 9` is equal and
    unique across `kernel/src/syscall/abi.rs:155` and
    `shared/src/syscall_abi.rs:249`, now behaviorally gated
    (`abi_gates::typed_error_values_are_equal_and_unique_in_both_twins`).
12. **Destroy refuse-preflights preserved per ruling 8:** TCB-present,
    A-16-5 domain eligibility (outside-tree references exempted), and the park
    gate all still refuse with zero mutation on the destroy trigger; foreign
    pins retain on every trigger (`space.rs:4295-4347`).
13. **Ruling-8 liveness holds for genuine pins:** DmaRefCount, GmemOwnedByLiveVm,
    CspaceRoot, UntypedChildren, VcpuInFlight all retain + flag and are
    collected by the drain-side sweep once the pin clears;
    SchedulerManaged is intentionally excluded from cap-reclaim work.
14. **The 19.15 test replacements are genuine upgrades**, not renames:
    `foreign_iomem_parent_never_reaches_pmm` (Foreign parent, zero PMM frees),
    `iomem_to_frame_same_slot_reuse_rejects_stale_iomem_cap` (same-slot reuse
    + live-edge stale cap), the rebuilt `bootstrap_profile_rights_are_unchanged`
    (real root, installed caps inspected), `dma_domain_create_cdt_exhaustion_rolls_back_registry`
    (CDT init(4), slot reuse on retry), and the strengthened
    `pending_exit_released_on_destroy_failure` (behavioral + complement).
15. **Suite integrity at HEAD:** full host suite, doctests, `r19_*`, the
    virtio test, and both kernel `cargo check` invocations re-run green by
    this review (§1).

## 6. Residual coverage gaps (documented, not HOLD-blocking by themselves)

1. §8.3-18 (quiesce-hook IF instrumentation) stands as 19.14's compile-time
   signature gate plus a source-scan test; the real IF=1 probe is bound to
   G-19-1. Honest, documented.
2. §8.3-20 (SMP scheduler test for the `ENTERING → vcpu_id → 0` marker
   lifecycle under concurrent revoke/destroy) is still absent — the 19.15
   sidecar records it as an open gap. It must land before any SMP closure
   claim.
3. The 19.15 sidecar's "not covered" note still lists §8.3-7/8 as pending the
   mapping-pin inventory; those tests landed in 19.11
   (`vspace_mapped_frame_is_unmapped_before_free`,
   `gmem_mapped_frame_is_unmapped_before_free`) — the sidecar note is stale,
   the ledger itself is correct.

## 7. Required corrective work order (second cycle)

1. **NEW-1 (19.10 regression):** restore the referenced-skip unlatch for Vcpu
   candidates and Vm-candidate `vcpu_table`s inside (or ahead of) the generic
   reference gate; land the two unlatch regressions first
   (`revoke_of_a_non_last_vcpu_cap_leaves_it_runnable` and the Vm twin).
2. **NEW-2:** teach `destroy_vspace` which leaves it owns — reverse-scan the
   frame registry for the dying root, unmap through the frame path, skip
   cap-owned phys; fix the provisioned-stack double free in the same change
   (owner check for kernel-provisioned leaves). Land the delegated-frame and
   provisioned-stack regressions.
3. **NEW-3:** epoch- or hold-guard the `ORPHAN_WORK_PENDING` clear so a
   mid-revolution concurrent set survives; land the behind-cursor
   mid-revolution regression.
4. Re-run the gates of §1 plus `cargo check` for all five recorded feature
   combinations; no new feature flags; no `iommu-program` enablement.

## 8. Exact accepted commit range

**Accepted without rollback as the forward-correction foundation:**

```text
8713271d..7785f0e6
```

All eleven commits — the previously held 19.8/19.9 slices corrected forward
rather than reverted, the plan/audit bookkeeping, and the corrective steps
19.10 through 19.15 — are retained as mechanisms. "Accepted" means the
generation-authoritative reclaim, the use-side identity contract, the
unmap-then-free frame path, the slot-keyed quiesce queue, the unlocked
drain, and the honest tests remain valid building blocks.

**Closure withheld pending the second corrective cycle:**

- F-1 closure: **accepted** (REV-01/REV-06/REV-10 verified closed).
- F-2 closure: **not accepted** — NEW-2 leaves the VSpace-teardown direction
  of INV-PHYS open.
- F-3/A-19-1 closure: **not accepted** — NEW-1 leaves the §9.4 latch protocol
  broken for still-referenced vCPU/Vm candidates, and NEW-3 leaves the new
  generic-progress signal unreliable on SMP.
- A-19-5: **accepted** (REV-09 verified closed).

No commit outside `8713271d..7785f0e6` was adjudicated by this review, and no
missing VMX/SVM/IOMMU hardware implementation is included in this HOLD (G-19-1
and the host-gated opens stand as recorded).
