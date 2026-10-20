# Lane-09 — Spawn OOM/Exhaustion Audit & Rollback

**Scope.** What happens when an untyped pool (or any other resource) runs
out *mid-spawn*? Audited paths: `init/src/loader.rs` `spawn_agent` /
`spawn_virtio_driver` (the user-mode dynamic-spawn pipeline, called
`spawn_component` in earlier docs), `kernel/src/component/consumer.rs`
`spawn_component` (kernel manifest path), and
`kernel/src/cap/space.rs` `retype_into_slot` (the carve every typed
allocation funnels through).

**Branch note.** The task named `spawn_component`, `DYN_SPAWN_MAX`, and
`DYN_HEAP_PAGES`. This branch has no `DYN_SPAWN_MAX`/`DYN_HEAP_PAGES`
symbols; the live dynamic-spawn code is the loader pipeline above plus
the kernel manifest path, and the capacity bound is derived per-resource
below rather than from a single constant.

## Leak paths found and fixed

### 1. `spawn_agent` / `spawn_virtio_driver` (init/src/loader.rs)

Every error return after `vspace_create` succeeded used to leak the
entire allocation prefix. The stages, in order:

| # | Stage | Object charged on failure (pre-fix) |
|---|-------|--------------------------------------|
| 1 | `vspace_create` | VSpace record (registry) — reclaimed by step 7 |
| 2 | `retype_tcb` | TCB cap + object |
| 3 | `retype_cnode_into` | child CNode cap + object |
| 4 | `virtio_bind` (driver only) | handoff latch (mint-once) |
| 5 | `cnode_mint` TCB/registry/endpoint | CDT children under parents |
| 6 | `retype_endpoint`/`retype_tcb` provider/self | endpoint/TCB caps+objects |
| 7 | `retype_agent_image_frame` scratch | frame cap+object |
| 8 | LLM worker `retype_tcb`/`retype_notification` | per-worker caps+objects |
| 9 | `map_elf_image` per page: retype→scratch map→fill→unmap→vspace map | frame caps+objects+PTEs |
| 10 | safetensors frame loop (same per-page sequence) | frame caps+objects+PTEs |
| 11 | stack frame loop | frame caps+objects+PTEs |
| 12 | `provision_zeroed_region` heap + LLM worker stacks | banked tank caps, consumed pool pages |
| 13 | `tcb_create` (bind) | scheduler thread |
| 14 | `tcb_configure`/`tcb_set_priority`/`tcb_start` | started thread |

**Fix — `SpawnGuard`.** A journal struct records every root-CNode slot
the spawn populates (`tcb_slot`, `cnode_slot`, an `extra[]` table for
endpoints/scratch/provider objects, worker TCB/notification windows,
and a contiguous frame window `[frame_base, frame_hi)` advanced by
`frame_retyped` the instant each retype succeeds — *before* the map
calls that may still fail). `Drop` before `commit()` runs:

1. `tcb_suspend` + `tcb_delete` if bound/started — a bound thread pins
   the child CNode as `cspace_root` (`reclaim_pins`), so the CNode object
   cannot be freed until the thread is gone.
2. `SYS_CNODE_REVOKE` on the child CNode *first* — while it lives, the
   mints staged inside it keep the TCB/endpoint/frame objects referenced
   and their revokes would return `SYS_ERR_RECLAIM_RETAINED`.
3. Revoke `extra[]` object slots, the TCB cap, LLM worker windows, then
   the frame window — revoke invalidates the cap's CDT subtree (mints
   die with their parents) and reclaims the object unmap-then-free,
   including scratch-window mappings a failed `frame_unmap` left behind
   and child-VSpace PTEs.
4. `SYS_VSPACE_DESTROY` on the journaled VSpace root — LAST, strictly
   after every cap revoke. A frame revoke unmaps its leaf PTEs through
   `unmap_frame_translations`, which must pin the still-live
   `CREATED_VSPACES` record while it walks the tables; destroying first
   would flip every leaf frame's revoke to `SYS_ERR_RECLAIM_RETAINED`.
   The destroy is owner-exact (record-present + owner-match + the same
   atomic claim the orphan sweep uses) and reclaims the page-table
   frames, the PML4, and the registry record; cap-owned leaf frames a
   retained revoke left behind are skipped by the leaf walk — their
   PTEs die with the tables and `drop_dead_vspace_records` retires the
   stale mapping records.
5. Emits `[loader] spawn rollback: revoked=N retained=N failed=N
   vspace-destroyed=1` (or `vspace-leaked=1` when the kernel refused the
   teardown) so a rollback is greppably distinct from silence.

On success `guard.commit()` disarms the guard. **Every allocation stage
listed above now fails without leaking the prefix it consumed** —
subject to the documented residuals below.

### 2. `retype_into_slot` orphan carve (kernel/src/cap/space.rs)

The untyped watermark advanced *before* the registry object existed.
An `alloc_*` failure (registry table full — e.g. 256 endpoints) left a
carved range charged to the untyped with no object ever owning it.
Untyped memory returns only on whole-untyped revoke, so a registry-full
retry loop converted a recoverable condition into permanent pool
exhaustion (count × object_size lost per failed call).

**Fix:** capture `prior_watermark` before the carve; restore it when the
registry alloc fails. On `insert_cap_slot` failure (CDT exhaustion,
slot-taken), drop the object through `free_orphan` and restore the
watermark **only when the drop happened** — a scheduler-pinned TCB
(`free_orphan` → `false`) keeps its carve consumed, because restoring
the watermark while a live object still names the range would let the
untyped re-issue it to a second owner (capability aliasing). That
residual is bounded and consistent with monotonic-untyped semantics.

Host evidence: `registry_full_retype_restores_untyped_watermark`,
`insert_failure_frees_frame_and_restores_watermark`,
`insert_failure_retains_pinned_tcb_and_keeps_watermark` in
`kernel/tests/r01a-host/src/mm_spawn_rollback.rs` run the production
`CapabilitySpace` (mounted by `#[path]`).

### 3. `spawn_component` (kernel/src/component/consumer.rs)

The collection-level rollback (`consume_collection_and_spawn`) tore down
only *already-booted* components. A failure inside `spawn_component`
itself leaked the registered VSpace, the minimal CSpace, and the stack
frames — at three points: stack-alloc (PMM OOM), stack map, and
`load_elf`.

**Fix:** a `fail()` helper frees the allocated-but-*unmapped* stack
prefix to the PMM (VSpace teardown cannot reach unmapped leaves — they
have no PTE to walk), then runs the L13-T1 ordering used by
`SYS_PROCESS_EXIT`: `destroy_vspace` (which reclaims mapped non-cap-owned
leaves + page tables + the registry record) then `destroy_cspace_handle`.

## Documented residuals (bounded, by design)

* **Doomed VSpace (loader path) — RECLAIMED.** `SYS_VSPACE_DESTROY`
  (ABI 70) lets the owner tear down a `SYS_VSPACE_CREATE`d VSpace:
  `SpawnGuard::drop` step 7 calls it after the cap revokes, releasing
  the `CREATED_VSPACES` record, page tables, and PML4 — a failed spawn
  leaves zero VSpace records (host-pinned:
  `failed_spawn_leaves_zero_vspace_records`). The residual shrinks to a
  REFUSED destroy — live-CPU affinity, a concurrent destroy claim, or a
  walk pin held by an in-flight `unmap_frame_translations`; none is
  reachable from a never-started doomed child. Even then the record
  stays bounded by `MAX_VSPACES_PER_OWNER` (= 16) and the orphan sweep
  remains the backstop should init's own CSpace die with records
  outstanding. Reported as `vspace-leaked=1` only on refusal, else
  `vspace-destroyed=1`.
* **TCB registry object.** `PinReason::SchedulerManaged`; the cap and
  thread are reclaimed, the registry slot is retained (256-slot bound;
  the orphan sweep does not free pinned objects).
* **Agent-memory pages already banked into the grant tanks** (slots
  491/492). Tank caps are unreachable by root-slot revoke and the pool
  watermark is monotonic; `AGENT_MEM_FAILED` already refuses retry.
* **Image-pool pages consumed by a failed spawn** stay consumed
  (monotonic `AGENT_IMG_ALLOCATED_PAGES`); the up-front budget probe
  (`check_agent_image_budget`) fails short spawns fast instead.
* **Untyped watermarks** generally: carved memory returns only on a
  whole-untyped revoke (the pools are never revoked).
* **`virtio_bind` handoff latch** (`mark_handed_off`, mint-once): a
  driver spawn failing after bind cannot rebind the device.
* **`create_user_thread` slot exhaustion** in the kernel manifest path
  panics (`expect`) rather than returning an error — fail-closed halt,
  not a leak; changing panic-on-exhaustion policy is out of scope.

## Theoretical maximum concurrent dynamic spawns

Budgets (production constants pinned by `spawn_ceiling_constants_match_production`):

| Resource | Total | Per live spawn |
|---|---|---|
| Agent-memory untypeds | 5 × 4 MiB = 5120 × 4 KiB pages | LLM: 4096 heap + 3×4 worker stacks = 4108; Vision: 512; Registry/VFS: 0 (heap-exempt) |
| Agent-image untypeds | 2 × 4 MiB = 2048 pages | PT_LOAD pages + 1 scratch + safetensors + 4 stack |
| VSpace records / owner | 16 (`MAX_VSPACES_PER_OWNER`, init is the registrar) | 1 |
| Scheduler threads | 256 (`MAX_THREADS`) | 1 (+3 per LLM worker cap… workers are scheduler threads of the child, not init-spawned) |
| TCB registry objects | 256 | 1 (+ 3 worker TCBs per LLM) |
| CNode registry objects | 256 | 1 (+ 2 tanks total, shared) |
| CDT nodes | 12288 (per-principal quota 3072) | ~6–16 edges + 1 per banked heap cap |
| Init root-CNode slots | 4096 | ~10 + frame window (per-agent windows sized ~1000) |

Concurrent-live ceiling per kind — **simultaneous** spawns, which is
what `DYN_SPAWN_MAX`-style limits mean elsewhere:

- **LLM agent:** `floor(5120 / 4108) = 1` — agent-memory bound.
- **Vision agent:** `floor(5120 / 512) = 10` — agent-memory bound
  (assuming a ~50-page image: image pool allows `floor(2048/55)=37`).
- **Heap-free agent** (registry/vfs shape, heap=0): bound is
  `MAX_VSPACES_PER_OWNER = 16`, provided the image fits
  (`image+5 ≤ 2048/N`; at N=16 an image may be at most ~123 pages).
- **Absolute ceiling** for a minimal heap-free spawn is therefore
  **16 concurrent live children** — the VSpace record cap, not any
  untyped pool. Raising it requires VSpace-record attribution to the
  child's own CSpace or a larger registry.

Sequential (non-concurrent) spawns are further bounded by monotonic
watermarks: revoking caps frees *objects*, not the carved ranges — total
sequential spawns are limited by cumulative page consumption regardless
of concurrency.

## Runtime exhaustion proof

**Demonstrated under QEMU** (feature `lane09-spawn-rollback-probe`).
`init/src/loader.rs::spawn_rollback_probe` runs 18 sequential forced
spawn failures — `18 > MAX_VSPACES_PER_OWNER (16)`, so the run only
completes if every failed spawn's `CREATED_VSPACES` record is
reclaimed. Each attempt drives the real `spawn_agent` with a crafted
8-page `PROBE_ELF` against a root-slot blocker that fails late, after
`vspace_create` registered the doomed record: even attempts occupy the
doomed TCB slot (shallow, `revoked=0`); odd attempts occupy the first
stack-frame slot so the TCB/CNode/mints/endpoint/scratch and all 8
`PT_LOAD` leaves are staged first (deep, `revoked=11 retained=1` — the
retained cap is the documented scheduler-pinned TCB residual).

Observed live: 18/18 rollbacks ended `vspace-destroyed=1`,
`records-live` returned to baseline after every attempt, a post-attempt
double-destroy refused (`VSpace record already released`), and the
summary printed `vspace-destroyed=18 vspace-leaked=0
residual-records=0 verdict=PASS`. Gate:
`tools/ci-boot-smoke.ps1 -Markers lane09-rollback -KernelFeatures
lane09-spawn-rollback-probe` (15 ordered markers; `verdict=FAIL` is a
reject marker). Evidence excerpt:
`kernel/logs/lane09/rollback-probe.serial.txt`; write-up:
`kernel/logs/lane09/ROLLBACK-PROBE-QEMU.md`. Host-side model evidence
remains `kernel/tests/r01a-host/src/mm_spawn_rollback.rs`.

The interactive shell's command set (`init/src/main.rs`) supports
`help`, `echo`, `mem`, `ps`, `cap` — there is no `run`/spawn verb on
the pre-merge lane tree, so the probe runs at the end of the spawn
sequence instead of via `ExtraShellSteps`.

## Dynamic spawn-table ceiling (round 2, merged tree)

Post-merge the shell *does* have `run`/`tasks`/`kill` backed by the
spawn service and its 4-row `DynRows` table (`init/src/dynrows.rs`,
`DYN_SPAWN_MAX = 4`). The scripted-shell gate now proves the live
ceiling end-to-end: four `run hello` calls occupy all rows (hello parks
forever under the spawn-srv child-CSpace contract — its lane-11 goodbye
endpoint at slot 4 is unprovisioned, so the send fails closed into
`park()`), `tasks` renders `run-spawned tasks (4/4 rows in use)`, a
fifth `run` is refused with the bounded reply `run: spawn table full
(max 4 components)` (`SPAWN_REPLY_TABLE_FULL` — the `alloc_row → None`
arm of `spawn_op_run`, init/src/main.rs), a subsequent `tasks` still
answers (service not wedged by the refusal), `kill 0` drains row 0
(`row 0 reclaimed — free for reuse`), and a sixth `run hello` lands
`spawned row 0` — release-and-reuse on the freed lowest row. Gate
PASS: 13/13 markers + 48/48 shell steps. Evidence:
`kernel/logs/lane09/gate-ceiling/` + `LANE09-SPAWN-CEILING.md`.

## Physical frame-exhaustion boundary (round 3, merged tree)

**Demonstrated under QEMU** (feature `lane09-frame-exhaustion-probe`).
The spawn-table ceiling and rollback probes covered *object* ceilings;
the remaining OOM gap was the PMM itself. `kernel/src/mm/exhaustion_probe.rs`
runs once right after `mm::init` - PMM + direct map live, IRQs unarmed,
single boot thread - and drains `PMM::allocate(0)` (the same order-0
path every `FrameAllocator` client takes) until it returns `None`.
The drained-frame ledger is written into the held frames themselves
via the direct map (first 8 bytes = previous frame's address), so the
probe needs no heap and no size-dependent table.

Ordered marker chain (gate profile `lane09-frame-exhaust`):
`begin baseline=<F0>` -> `alloc-until-refusal count=<N> residual=0` ->
`refusal=clean re-refused=yes consistent-drained=yes` (a still-drained
retry refuses again and `verify_reservations` walks consistent empty
lists) -> `alive post-refusal` (serial + PMM lock cycle while holding
every frame) -> `freed=16 realloc-ok=16` (bounded recovery window) ->
`recovered baseline=<F0> free=<F1> consistent=yes` -> `verdict=PASS`.
The downstream boot chain - initramfs, loader spawn, ring-3 init,
registry spawn - runs *after* full exhaustion and is the post-refusal
liveness proof. `verdict=FAIL` and the panic/halt markers are global
rejects, so a wedge or leaked accounting fails closed.

Host side: `kernel/tests/r01a-host/src/phase2_tests/pmm_frame_exhaustion.rs`
drives the production `BuddyAllocator` (`mm_s7a::pmm` #[path] mount,
identity mode) through the same boundary - clean+repeated refusal,
alloc-after-free, bounded subset recovery, second-drain identical
ceiling, typed `PmmError` refusal under pressure, plus a
descending-order drain-ladder variant and a LIFO free-all scaling
diagnostic (the data behind the live probe's drain-shape note).
Evidence: `kernel/logs/lane09/frame-exhaustion.serial.txt` +
`kernel/logs/lane09/FRAME-EXHAUSTION-QEMU.md`.
# Lane-09 — Spawn OOM/Exhaustion Audit & Rollback

**Scope.** What happens when an untyped pool (or any other resource) runs
out *mid-spawn*? Audited paths: `init/src/loader.rs` `spawn_agent` /
`spawn_virtio_driver` (the user-mode dynamic-spawn pipeline, called
`spawn_component` in earlier docs), `kernel/src/component/consumer.rs`
`spawn_component` (kernel manifest path), and
`kernel/src/cap/space.rs` `retype_into_slot` (the carve every typed
allocation funnels through).

**Branch note.** The task named `spawn_component`, `DYN_SPAWN_MAX`, and
`DYN_HEAP_PAGES`. This branch has no `DYN_SPAWN_MAX`/`DYN_HEAP_PAGES`
symbols; the live dynamic-spawn code is the loader pipeline above plus
the kernel manifest path, and the capacity bound is derived per-resource
below rather than from a single constant.

## Leak paths found and fixed

### 1. `spawn_agent` / `spawn_virtio_driver` (init/src/loader.rs)

Every error return after `vspace_create` succeeded used to leak the
entire allocation prefix. The stages, in order:

| # | Stage | Object charged on failure (pre-fix) |
|---|-------|--------------------------------------|
| 1 | `vspace_create` | VSpace record (registry) — reclaimed by step 7 |
| 2 | `retype_tcb` | TCB cap + object |
| 3 | `retype_cnode_into` | child CNode cap + object |
| 4 | `virtio_bind` (driver only) | handoff latch (mint-once) |
| 5 | `cnode_mint` TCB/registry/endpoint | CDT children under parents |
| 6 | `retype_endpoint`/`retype_tcb` provider/self | endpoint/TCB caps+objects |
| 7 | `retype_agent_image_frame` scratch | frame cap+object |
| 8 | LLM worker `retype_tcb`/`retype_notification` | per-worker caps+objects |
| 9 | `map_elf_image` per page: retype→scratch map→fill→unmap→vspace map | frame caps+objects+PTEs |
| 10 | safetensors frame loop (same per-page sequence) | frame caps+objects+PTEs |
| 11 | stack frame loop | frame caps+objects+PTEs |
| 12 | `provision_zeroed_region` heap + LLM worker stacks | banked tank caps, consumed pool pages |
| 13 | `tcb_create` (bind) | scheduler thread |
| 14 | `tcb_configure`/`tcb_set_priority`/`tcb_start` | started thread |

**Fix — `SpawnGuard`.** A journal struct records every root-CNode slot
the spawn populates (`tcb_slot`, `cnode_slot`, an `extra[]` table for
endpoints/scratch/provider objects, worker TCB/notification windows,
and a contiguous frame window `[frame_base, frame_hi)` advanced by
`frame_retyped` the instant each retype succeeds — *before* the map
calls that may still fail). `Drop` before `commit()` runs:

1. `tcb_suspend` + `tcb_delete` if bound/started — a bound thread pins
   the child CNode as `cspace_root` (`reclaim_pins`), so the CNode object
   cannot be freed until the thread is gone.
2. `SYS_CNODE_REVOKE` on the child CNode *first* — while it lives, the
   mints staged inside it keep the TCB/endpoint/frame objects referenced
   and their revokes would return `SYS_ERR_RECLAIM_RETAINED`.
3. Revoke `extra[]` object slots, the TCB cap, LLM worker windows, then
   the frame window — revoke invalidates the cap's CDT subtree (mints
   die with their parents) and reclaims the object unmap-then-free,
   including scratch-window mappings a failed `frame_unmap` left behind
   and child-VSpace PTEs.
4. `SYS_VSPACE_DESTROY` on the journaled VSpace root — LAST, strictly
   after every cap revoke. A frame revoke unmaps its leaf PTEs through
   `unmap_frame_translations`, which must pin the still-live
   `CREATED_VSPACES` record while it walks the tables; destroying first
   would flip every leaf frame's revoke to `SYS_ERR_RECLAIM_RETAINED`.
   The destroy is owner-exact (record-present + owner-match + the same
   atomic claim the orphan sweep uses) and reclaims the page-table
   frames, the PML4, and the registry record; cap-owned leaf frames a
   retained revoke left behind are skipped by the leaf walk — their
   PTEs die with the tables and `drop_dead_vspace_records` retires the
   stale mapping records.
5. Emits `[loader] spawn rollback: revoked=N retained=N failed=N
   vspace-destroyed=1` (or `vspace-leaked=1` when the kernel refused the
   teardown) so a rollback is greppably distinct from silence.

On success `guard.commit()` disarms the guard. **Every allocation stage
listed above now fails without leaking the prefix it consumed** —
subject to the documented residuals below.

### 2. `retype_into_slot` orphan carve (kernel/src/cap/space.rs)

The untyped watermark advanced *before* the registry object existed.
An `alloc_*` failure (registry table full — e.g. 256 endpoints) left a
carved range charged to the untyped with no object ever owning it.
Untyped memory returns only on whole-untyped revoke, so a registry-full
retry loop converted a recoverable condition into permanent pool
exhaustion (count × object_size lost per failed call).

**Fix:** capture `prior_watermark` before the carve; restore it when the
registry alloc fails. On `insert_cap_slot` failure (CDT exhaustion,
slot-taken), drop the object through `free_orphan` and restore the
watermark **only when the drop happened** — a scheduler-pinned TCB
(`free_orphan` → `false`) keeps its carve consumed, because restoring
the watermark while a live object still names the range would let the
untyped re-issue it to a second owner (capability aliasing). That
residual is bounded and consistent with monotonic-untyped semantics.

Host evidence: `registry_full_retype_restores_untyped_watermark`,
`insert_failure_frees_frame_and_restores_watermark`,
`insert_failure_retains_pinned_tcb_and_keeps_watermark` in
`kernel/tests/r01a-host/src/mm_spawn_rollback.rs` run the production
`CapabilitySpace` (mounted by `#[path]`).

### 3. `spawn_component` (kernel/src/component/consumer.rs)

The collection-level rollback (`consume_collection_and_spawn`) tore down
only *already-booted* components. A failure inside `spawn_component`
itself leaked the registered VSpace, the minimal CSpace, and the stack
frames — at three points: stack-alloc (PMM OOM), stack map, and
`load_elf`.

**Fix:** a `fail()` helper frees the allocated-but-*unmapped* stack
prefix to the PMM (VSpace teardown cannot reach unmapped leaves — they
have no PTE to walk), then runs the L13-T1 ordering used by
`SYS_PROCESS_EXIT`: `destroy_vspace` (which reclaims mapped non-cap-owned
leaves + page tables + the registry record) then `destroy_cspace_handle`.

## Documented residuals (bounded, by design)

* **Doomed VSpace (loader path) — RECLAIMED.** `SYS_VSPACE_DESTROY`
  (ABI 70) lets the owner tear down a `SYS_VSPACE_CREATE`d VSpace:
  `SpawnGuard::drop` step 7 calls it after the cap revokes, releasing
  the `CREATED_VSPACES` record, page tables, and PML4 — a failed spawn
  leaves zero VSpace records (host-pinned:
  `failed_spawn_leaves_zero_vspace_records`). The residual shrinks to a
  REFUSED destroy — live-CPU affinity, a concurrent destroy claim, or a
  walk pin held by an in-flight `unmap_frame_translations`; none is
  reachable from a never-started doomed child. Even then the record
  stays bounded by `MAX_VSPACES_PER_OWNER` (= 16) and the orphan sweep
  remains the backstop should init's own CSpace die with records
  outstanding. Reported as `vspace-leaked=1` only on refusal, else
  `vspace-destroyed=1`.
* **TCB registry object.** `PinReason::SchedulerManaged`; the cap and
  thread are reclaimed, the registry slot is retained (256-slot bound;
  the orphan sweep does not free pinned objects).
* **Agent-memory pages already banked into the grant tanks** (slots
  491/492). Tank caps are unreachable by root-slot revoke and the pool
  watermark is monotonic; `AGENT_MEM_FAILED` already refuses retry.
* **Image-pool pages consumed by a failed spawn** stay consumed
  (monotonic `AGENT_IMG_ALLOCATED_PAGES`); the up-front budget probe
  (`check_agent_image_budget`) fails short spawns fast instead.
* **Untyped watermarks** generally: carved memory returns only on a
  whole-untyped revoke (the pools are never revoked).
* **`virtio_bind` handoff latch** (`mark_handed_off`, mint-once): a
  driver spawn failing after bind cannot rebind the device.
* **`create_user_thread` slot exhaustion** in the kernel manifest path
  panics (`expect`) rather than returning an error — fail-closed halt,
  not a leak; changing panic-on-exhaustion policy is out of scope.

## Theoretical maximum concurrent dynamic spawns

Budgets (production constants pinned by `spawn_ceiling_constants_match_production`):

| Resource | Total | Per live spawn |
|---|---|---|
| Agent-memory untypeds | 5 × 4 MiB = 5120 × 4 KiB pages | LLM: 4096 heap + 3×4 worker stacks = 4108; Vision: 512; Registry/VFS: 0 (heap-exempt) |
| Agent-image untypeds | 2 × 4 MiB = 2048 pages | PT_LOAD pages + 1 scratch + safetensors + 4 stack |
| VSpace records / owner | 16 (`MAX_VSPACES_PER_OWNER`, init is the registrar) | 1 |
| Scheduler threads | 256 (`MAX_THREADS`) | 1 (+3 per LLM worker cap… workers are scheduler threads of the child, not init-spawned) |
| TCB registry objects | 256 | 1 (+ 3 worker TCBs per LLM) |
| CNode registry objects | 256 | 1 (+ 2 tanks total, shared) |
| CDT nodes | 12288 (per-principal quota 3072) | ~6–16 edges + 1 per banked heap cap |
| Init root-CNode slots | 4096 | ~10 + frame window (per-agent windows sized ~1000) |

Concurrent-live ceiling per kind — **simultaneous** spawns, which is
what `DYN_SPAWN_MAX`-style limits mean elsewhere:

- **LLM agent:** `floor(5120 / 4108) = 1` — agent-memory bound.
- **Vision agent:** `floor(5120 / 512) = 10` — agent-memory bound
  (assuming a ~50-page image: image pool allows `floor(2048/55)=37`).
- **Heap-free agent** (registry/vfs shape, heap=0): bound is
  `MAX_VSPACES_PER_OWNER = 16`, provided the image fits
  (`image+5 ≤ 2048/N`; at N=16 an image may be at most ~123 pages).
- **Absolute ceiling** for a minimal heap-free spawn is therefore
  **16 concurrent live children** — the VSpace record cap, not any
  untyped pool. Raising it requires VSpace-record attribution to the
  child's own CSpace or a larger registry.

Sequential (non-concurrent) spawns are further bounded by monotonic
watermarks: revoking caps frees *objects*, not the carved ranges — total
sequential spawns are limited by cumulative page consumption regardless
of concurrency.

## Runtime exhaustion proof

**Demonstrated under QEMU** (feature `lane09-spawn-rollback-probe`).
`init/src/loader.rs::spawn_rollback_probe` runs 18 sequential forced
spawn failures — `18 > MAX_VSPACES_PER_OWNER (16)`, so the run only
completes if every failed spawn's `CREATED_VSPACES` record is
reclaimed. Each attempt drives the real `spawn_agent` with a crafted
8-page `PROBE_ELF` against a root-slot blocker that fails late, after
`vspace_create` registered the doomed record: even attempts occupy the
doomed TCB slot (shallow, `revoked=0`); odd attempts occupy the first
stack-frame slot so the TCB/CNode/mints/endpoint/scratch and all 8
`PT_LOAD` leaves are staged first (deep, `revoked=11 retained=1` — the
retained cap is the documented scheduler-pinned TCB residual).

Observed live: 18/18 rollbacks ended `vspace-destroyed=1`,
`records-live` returned to baseline after every attempt, a post-attempt
double-destroy refused (`VSpace record already released`), and the
summary printed `vspace-destroyed=18 vspace-leaked=0
residual-records=0 verdict=PASS`. Gate:
`tools/ci-boot-smoke.ps1 -Markers lane09-rollback -KernelFeatures
lane09-spawn-rollback-probe` (15 ordered markers; `verdict=FAIL` is a
reject marker). Evidence excerpt:
`kernel/logs/lane09/rollback-probe.serial.txt`; write-up:
`kernel/logs/lane09/ROLLBACK-PROBE-QEMU.md`. Host-side model evidence
remains `kernel/tests/r01a-host/src/mm_spawn_rollback.rs`.

The interactive shell's command set (`init/src/main.rs`) supports
`help`, `echo`, `mem`, `ps`, `cap` — there is no `run`/spawn verb on
the pre-merge lane tree, so the probe runs at the end of the spawn
sequence instead of via `ExtraShellSteps`.

## Dynamic spawn-table ceiling (round 2, merged tree)

Post-merge the shell *does* have `run`/`tasks`/`kill` backed by the
spawn service and its 4-row `DynRows` table (`init/src/dynrows.rs`,
`DYN_SPAWN_MAX = 4`). The scripted-shell gate now proves the live
ceiling end-to-end: four `run hello` calls occupy all rows (hello parks
forever under the spawn-srv child-CSpace contract — its lane-11 goodbye
endpoint at slot 4 is unprovisioned, so the send fails closed into
`park()`), `tasks` renders `run-spawned tasks (4/4 rows in use)`, a
fifth `run` is refused with the bounded reply `run: spawn table full
(max 4 components)` (`SPAWN_REPLY_TABLE_FULL` — the `alloc_row → None`
arm of `spawn_op_run`, init/src/main.rs), a subsequent `tasks` still
answers (service not wedged by the refusal), `kill 0` drains row 0
(`row 0 reclaimed — free for reuse`), and a sixth `run hello` lands
`spawned row 0` — release-and-reuse on the freed lowest row. Gate
PASS: 13/13 markers + 48/48 shell steps. Evidence:
`kernel/logs/lane09/gate-ceiling/` + `LANE09-SPAWN-CEILING.md`.

## Physical frame-exhaustion boundary (round 3, merged tree)

**Demonstrated under QEMU** (feature `lane09-frame-exhaustion-probe`).
The spawn-table ceiling and rollback probes covered *object* ceilings;
the remaining OOM gap was the PMM itself. `kernel/src/mm/exhaustion_probe.rs`
runs once right after `mm::init` - PMM + direct map live, IRQs unarmed,
single boot thread - and drains `PMM::allocate(0)` (the same order-0
path every `FrameAllocator` client takes) until it returns `None`.
The drained-frame ledger is written into the held frames themselves
via the direct map (first 8 bytes = previous frame's address), so the
probe needs no heap and no size-dependent table.

Ordered marker chain (gate profile `lane09-frame-exhaust`):
`begin baseline=<F0>` -> `alloc-until-refusal count=<N> residual=0` ->
`refusal=clean re-refused=yes consistent-drained=yes` (a still-drained
retry refuses again and `verify_reservations` walks consistent empty
lists) -> `alive post-refusal` (serial + PMM lock cycle while holding
every frame) -> `freed=16 realloc-ok=16` (bounded recovery window) ->
`recovered baseline=<F0> free=<F1> consistent=yes` -> `verdict=PASS`.
The downstream boot chain - initramfs, loader spawn, ring-3 init,
registry spawn - runs *after* full exhaustion and is the post-refusal
liveness proof. `verdict=FAIL` and the panic/halt markers are global
rejects, so a wedge or leaked accounting fails closed.

Host side: `kernel/tests/r01a-host/src/phase2_tests/pmm_frame_exhaustion.rs`
drives the production `BuddyAllocator` (`mm_s7a::pmm` #[path] mount,
identity mode) through the same boundary - clean+repeated refusal,
alloc-after-free, bounded subset recovery, second-drain identical
ceiling, typed `PmmError` refusal under pressure, plus a
descending-order drain-ladder variant and a LIFO free-all scaling
diagnostic (the data behind the live probe's drain-shape note).
Evidence: `kernel/logs/lane09/frame-exhaustion.serial.txt` +
`kernel/logs/lane09/FRAME-EXHAUSTION-QEMU.md`.

## Frame-untyped pool bound and typed refusal (round 4, merged tree)

Rounds 2–3 covered the *row* ceiling (`DYN_SPAWN_MAX = 4`) and the raw
PMM boundary; the remaining gap was the `run` path's actual backing
pool — `CPTR_FRAME_UNTYPED` (root slot 23,
`shared/src/slot_layout.rs:52`), one PMM-owned order-10 block = 4 MiB
(`kernel/src/cap/space.rs:127`, inserted `space.rs:1514-1543`), shared
by every dynamic-spawn carve: TCB (cold rows only), child CNode,
endpoint, scratch, and one 4 KiB frame per mapped page (ELF `PT_LOAD`
+ 4 stack + heap + argv), plus boot-time phase-6/console/GCP consumers
through the same wrappers.

**Pool model.** `UntypedMemory::retype` (`kernel/src/cap/untyped.rs`)
is a monotonic align-then-bump watermark; carved ranges return only on
a whole-untyped revoke, and slot 23 is never revoked. So `kill`/reap
frees the *objects* — banked frames via the child-CNode subtree
revoke, endpoint, scratch — but never the carved bytes. Warm rows save
the 2 KiB TCB carve (scheduler-pinned TCBs never return either).
`DYN_FRAME_RECYCLE_SLOT` is a root-slot staging reuse, not physical
recycling.

**Fixes.** `init/src/frameut.rs` is a host-testable shadow of the
kernel watermark, fed by the four retype wrappers' success path only
(kernel restores its own watermark when the registry/insert side of a
retype fails, so success-path counting is exact). `spawn_component`
now returns `Result<(), SpawnFail>` and runs a whole-sequence
preflight (`frameut::spawn_preflight`) before `vspace_create`: a
short pool is a typed `SpawnFail::UntypedExhausted`, never a doomed
carve ladder. `spawn_op_run` maps it to the new
`SPAWN_REPLY_UNTYPED_EXHAUSTED` (14) — distinct from `TABLE_FULL` (3,
transient: `kill` frees a row) and `SPAWN_FAILED` (2, other stage
failures) — and the shell prints `run: frame pool exhausted (spawn
budget gone; kill frees rows, not bytes)`. The GCP exec agent breaks
its 30 s spawn retry immediately on the same class. `[MM] untyped`
serial lines print the pool baseline at spawn-srv start, the free
bytes after each successful `run`, and free/need inside each
preflight refusal.

**Live probe.** Feature `lane09-untyped-drain-probe` runs
`loader::untyped_drain_probe` at the end of the init spawn sequence:
the REAL `spawn_component` on a dedicated 4-row set (54-page carve per
spawn), reaping between cycles until refusal. Observed under QEMU:
`cycles=5 ok=17 exhausted=7 other-fail=0 post-exhaust-ok=0
delete-refused=0 reap-freed=0 wm-end=4055040 shadow-expect=4055040
free=139264 verdict=PASS` — 17 successful spawn/reap cycles (≫ the
4-row concurrent ceiling, so the bound is bytes, not rows), a
permanent typed edge, zero reaped bytes across every reap, and a
byte-exact shadow. Boot had consumed `wm=69632` pre-probe; console
rodata provisioning after the probe burned the remaining 139264 and
hit the kernel's `free=0` refusal — the same pool, end to end. Gate:
`tools/ci-boot-smoke.ps1 -Markers lane09-untyped-drain -KernelFeatures
lane09-untyped-drain-probe` (15 ordered markers). Evidence:
`kernel/logs/lane09/untyped-drain.serial.txt` +
`kernel/logs/lane09/UNTYPED-DRAIN-QEMU.md`.

**Host tests.** `init/tests/exec-loader-host` mounts `frameut.rs` by
`#[path]`: 8 pool-math tests pin the align-then-bump carve, the
pool-edge refusal boundary, the cold/warm spawn carve sequence
(warm saves exactly the TCB footprint), preflight edge consistency
with the kernel refusal, and the monotonic-drain contract itself
(consecutive spawn/reap drains the pool past `DYN_SPAWN_MAX` because
reap returns no bytes).
