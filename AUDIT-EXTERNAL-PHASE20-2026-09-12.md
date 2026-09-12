# EXTERNAL ADVERSARIAL AUDIT — PHASE 20 / R0.9 SURFACE

**Date:** 2026-09-12
**Reviewer:** external (GLM-5.3 role) — read-only audit; no implementation changes
**Scope:** `docs/ring0/KERNEL_INVARIANTS.md` terminal section "R0.9 audit scope"
as bounded by `PLAN-PHASE20.md` ruling R-20-2: IPC data paths, scheduler
placement (SCHED-001/002), non-DMA MM, plus the Phase-20 delta interactions
(C2-N1 tri-state VSpace classifier + tombstone ring; retained-frame re-drive).

## 0. Commit / tree confirmation

- Branch: `hoplite/parion-f1e092d0` (pulled before audit)
- HEAD confirmed: `2f83a9bf9a69d87521da50074e54667fc01958ce`
  ("phase 20.4: R-20-1 write-out — dedicated kernel reclaim thread model")
- Worktree clean at audit start; delta under review `80c00786..2f83a9bf`.
- This report is the only file added. No source files modified.

## 1. Executive verdict

**HOLD — CORRECTIVE CYCLE.**

The Phase-20 delta itself (tri-state `VSpaceRegistration`, tombstone ring,
ledger refresh, R-20-1 write-out, G-19-2 stale-comment correction) is
verified sound against source — see §3 "Phase-20 delta disposition". However,
the adversarial sweep of the *remaining* R0.9 surface found five HIGH
defects in scope areas that Phase 19 never covered:

- F-20-1 HIGH — stale `TimerEvent` unconditionally ghost-enqueues threads (SCHED-002)
- F-20-2 HIGH — bare-`u64` root-id escape defeats the `cap_usable` migration
- F-20-3 HIGH — `destroy_vspace` unsynchronized vs map/unmap; PMM double-free unprotected
- F-20-4 HIGH — retained-frame re-drive drops the record while a stale TLB may persist
- F-20-5 HIGH — `FrameObject::add_mapping` silently drops records at capacity after `map_page` commits

plus four MEDIUM and one LOW (notification lifecycle asymmetries, IPC
commit-window vs timeout, `map_page` panic-on-timeout, endpoint/notification
destroy without waiter drain, PMM double-free blindness).

Phase 20 may **not** close as a conformance gate. It should proceed to a
corrective cycle (20.5+) covering F-20-1..F-20-5 at minimum; F-20-6..F-20-8
are required follow-ups before any Kernel-1.0 claim.

## 2. Gates run

| Gate | Result | Evidence quality |
|---|---|---|
| `r01a-host` suite, **serial** | 1166 passed / 0 failed / 19 ignored | authoritative |
| `r01a-host` suite, **parallel** | 1153 passed / 13 failed / 19 ignored | NOT authoritative — see below |
| doctests | 19 passed / 0 failed | authoritative |
| `r20_c2n1` (new tri-state tests) | 7/7 pass | authoritative |
| isolated rerun of each parallel failure (e.g. `r19_b4::*`, `r19_reclaim_*`, `r19_untyped_*`, `dmar_ivrs::golden_*`) | all pass | authoritative |

The 13 parallel-run failures (CDT/pool exhaustion, free-log assertions,
expected untyped frees missing) reproduce **only** under the default
multi-threaded harness and each passes in isolation and under `--test-threads=1`.
They are test-isolation/global-state contamination in the host model, not a
source regression — but they should be tracked as a harness-hygiene item:
shared statics across test threads make the parallel signal unusable as a
gate. Recommendation (non-blocking): run the suite serially in CI or shard
the global model state.

## 3. Phase-20 delta disposition (`80c00786..2f83a9bf`)

Verified in source, not docs:

- **C2-N1 tri-state** (`kernel/src/mm/vmm.rs:944-1025`): `Registered` is
  checked against `CREATED_VSPACES` **before** the tombstone ring
  (`vspace_registration_state`, :974-987), so a recycled PML4 phys that was
  re-registered cannot be misclassified `Destroyed`. `note_vspace_destroyed`
  dedups and ring-overwrites the oldest entry on overflow (:993-1001);
  `clear_vspace_tombstone` runs inside `register_created_vspace` under the
  established lock order `CREATED_VSPACES → DESTROYED_VSPACES`
  (`helpers.rs:178-197`).
- **Capacity eviction direction — conservative, verified.** An evicted
  tombstone degrades its root to `NeverRegistered`. Every consumer treats
  `NeverRegistered` as *unproven-lifecycle → retain/deny*:
  `unmap_frame_translations` returns `false` (retain the record,
  `space.rs:5016-5026`); `delete_thread` skips stack unmap/free (bounded
  leak, `scheduler.rs:3097-3116`); `caller_can_use_vspace` requires a
  registry entry, so an evicted/destroyed root is denied
  (`helpers.rs:199-213`). No consumer was found that allows
  `NeverRegistered` to proceed destructively. Eviction can only cost
  precision, never safety — the design claim holds.
- **Tombstone reuse after PML4-phys recycling** — handled: registration
  clears the tombstone (`helpers.rs:190-192`); even the pathological
  ordering "PMM recycles the PA to a new VSpace *between* the destroy walk
  and `note_vspace_destroyed`" is safe because `Registered` is checked
  first and the live record is authoritative.
- **G-19-2 disposition** — confirmed in source: `unmap_page` →
  `flush_vspace_invalidations_batched` implements IPI + per-CPU ACK + bounded
  spin + `TimedOut` error (`tlb.rs:280-403`); the stale "local invlpg only"
  comment correction is accurate. TCG `-smp 4` evidence exists in
  `kernel/logs/r20-2/`.
- **R-20-1 write-out** — documentation-only; model consistent with the
  reclaim-pin machinery (`reclaim_pins`, `space.rs:5088+`).

The delta introduces **no new defects**; F-20-4 below is a pre-existing
interaction that the delta's own ledger entry correctly flagged and the
audit now adjudicates as a real defect.

## 4. Findings

---

### F-20-1 — Stale `TimerEvent` ghost-enqueues a non-blocked thread (SCHED-002)

**Severity: HIGH**
**Area:** scheduler placement / IPC timeout machinery

**Evidence.**
`kernel/src/sched/scheduler.rs:2041-2073` — the expired-timer loop:

```
let thread_idx = evt.thread_idx;
q.timer_queue.pop();
let mut is_ipc_timeout = false;
let priority = { ... match entry.tcb.state {
        BlockedOnSend | BlockedOnReceive => { is_ipc_timeout = true; ... state = Ready; }
        _ => {}   // <-- non-IPC states fall through
    } entry.tcb.priority };
...
push_ready_back_inner(&mut q, priority as usize, thread_idx);   // :2069 UNCONDITIONAL
```

`arm_ipc_timeout` (:2208-2226) pushes a `TimerEvent` for **every** blocking
IPC that supplies R15; `take_ipc_timeout` (:2233-2241) only clears the TCB
fields — it never removes the event. The comment at :2230-2232 claims the
expired loop "ignores threads that are no longer IPC-blocked" — **false**:
the push at :2069 runs regardless of `is_ipc_timeout`.

`push_ready_back_inner` (:975-1015) removes-then-inserts: for a thread that
is `Running`, `BlockedOnNotification`, `BlockedOnException`, or queued on
**another** CPU after migration, removal is a no-op or — worse — rewrites
`prev_ready`/`next_ready` that belong to a *different* CPU's list.

**Defect mechanism / mutation reasoning.**
Every blocking IPC that arms a timeout and is *delivered normally* leaves a
stale event; at expiry the thread is inserted into the ready queue while it
may be (a) Running — literal SCHED-002 violation, transiently on two
structures; (b) legitimately queued on another CPU — the unlink uses the
TCB's *current* prev/next, which point into the foreign queue, corrupting
`head`/`tail`/`ready_count` bookkeeping on *both* queues; (c) dead —
`THREADS[idx]==None` yields `priority = 0` and a ghost entry for a freed
slot. Mutation test: gate the push on `is_ipc_timeout` → all three cases
vanish; the unconditional push is the defect, not contained fallout.
Containment is partial: `pick_next_inner` (:1754) filters
`state == Ready && !is_migrating`, so local scheduling prunes ghosts — but
the work-steal candidate scan in `handle_pull_task_ipi` (:3632-3650) selects
by `affinity_mask` alone with **no state/migrating check**; a ghost of a
Running thread can be pulled into `begin_remote_migration`, hand off a
mailbox entry, and only be rejected at the destination drain
(:1424-1448), leaving `is_migrating`/`assigned_cpu` churn until
`rollback_expired_migrations`.

**Impact.** Ready-queue integrity violations: `ready_count` drift, phantom
work, cross-CPU list desync, transient wrongful migration — a direct breach
of SCHED-002 with a SCHED-001-adjacent escalation path. Deterministic
trigger: any blocking IPC with a timeout that completes before expiry.

**Required follow-up.** Gate the expiry push on `is_ipc_timeout` (or on a
state re-check); remove the stale event on delivery (or accept laziness but
then make the push conditional); add the same `Ready && !is_migrating`
filter to the steal-candidate scan; regression test: armed-then-delivered
IPC must leave `ready_count` unchanged at deadline.

---

### F-20-2 — Bare-`u64` cspace-root escape: the `cap_usable` migration does not cover the root's own identity

**Severity: HIGH**
**Area:** capability identity / syscall surface

**Evidence.**
`current_cspace_root()` validates the full retained `Capability`
(`helpers.rs:13-56`) — then ~20 syscall arms reduce it to
`root.object_ref: u64` and later call `CAP_SPACE` methods that resolve the
root **by bare id inside the hold**:

- `lookup_slot_cap(root_cnode_id: u64, …)` walks `self.cnode(cnode_id)`
  with no generation check on the root (`space.rs:1010-1087`; looked-up
  *slot* caps are checked at :1076 — the *root* never is).
- `retype_into_slot(root_cnode_id, source_untyped_id, source_rights, …)`
  resolves `self.cnode(root_cnode_id)` (:1353) and
  `self.untyped_mut(source_untyped_id)` (:1390) by bare id; called from
  `SYS_RETYPE` (`mod.rs:620-648`) which passes `source.object_ref` /
  `source.rights` captured before the hold.
- `resolve_dest_cnode` / `copy_cap_to_cnode_slot` / `mint_cap_to_cnode_slot`
  (`space.rs:1487-1566`); `bind_virtio_to_cnode_slot` (:1574+);
  `lookup_vm_authority` / `vm_create` (:1652+, :1705+); `insert_cap_slot`
  (:1483) — all keyed on `root_cnode_id: u64`.
- Arms confirmed: `SYS_FRAME_MAP` (:719), `SYS_FRAME_UNMAP` (:778),
  `SYS_FRAME_PROTECT` (:872), `SYS_VSPACE_CREATE` (:2230),
  `SYS_VSPACE_MAP_FRAME` (:2254), virtio bind (:4143-4149),
  `SYS_VM_CREATE`/`VCPU_CREATE`/`VM_DERIVE_GMEM`/`GMEM_MAP`/`GMEM_UNMAP`/
  `VM_INJECT_INTERRUPT`/`MSR`/`IO`-intercept/`VCPU_RUN_PREPARE`/`VCPU_PAUSE`
  (:4170-4407), `DMA_DOMAIN_*` (:4419-4539).
- Ownership comparisons `owner_cspace_root() == caller_root`
  (:731, :2344) and `caller_can_use_vspace`/`decode_vspace_root_for_caller`
  (`helpers.rs:199-232`) also compare bare ids.
- Contrast: the `object_handle()` + `ensure_tcb_target_isolation` arms
  (:1115+, :1244+, …) do generation-exact compares — the correct pattern
  exists side-by-side, proving this is an escape, not the design.

**Defect mechanism / mutation reasoning.**
Between `cap_still_live` validation and the later `CAP_SPACE.lock()` call,
a concurrent teardown (sibling sharing the cspace exits — the r19_b4
scenarios — or an authority holder revokes the root) frees the root CNode;
`alloc_cnode` then recycles the slot index → same `id`, new `generation`.
The bare `u64` cannot distinguish; `lookup_slot_cap`/`insert_cap_slot` then
walk/patch the **new** CNode: caps are looked up from or installed into an
alien cspace (cap injection), `retype_into_slot` carves from a recycled
`source_untyped_id` (cross-domain physical memory authority), and ownership
checks alias the new owner. Mutation: revalidate the root handle
generation-exactly under the same hold (as `with_frame_mut` does at
`space.rs:4126-1137` via `cap_usable`) → every recycled-id path closes.

**Impact.** Authority confusion across the recycle boundary on ~20 syscall
arms — precisely the class the `cap_usable` migration was chartered to
eliminate; the migration covered use-side *slot* resolvers but not the
root's own identity on the delayed-hold paths.

**Required follow-up.** Thread the full `Capability`/`ObjectHandle`
(not `object_ref`) into the internal CAP_SPACE methods and re-check
`cap_usable`/`slot_matches_handle` in-hold; audit every `.object_ref`
consumer at `mod.rs` grep-listed sites.

---

### F-20-3 — `destroy_vspace` runs unsynchronized against map/unmap/translate; PMM cannot detect the resulting double-free

**Severity: HIGH**
**Area:** non-DMA MM lifetime

**Evidence.**
- `map_page`/`unmap_page` take `PAGE_TABLE_EDIT_LOCK`
  (`vmm.rs:491`, :551); `translate` takes none (:571+);
  **`destroy_vspace` takes no edit lock at all** — the entire page-table
  walk and per-frame `pmm.lock().free(...)` runs lock-free
  (`vmm.rs:1097-1178`). The only guards are `active_pml4()` (:1080) and the
  registry-affinity check (:1084-1090) — both exclude only *CR3-active*
  vspaces.
- A not-yet-launched vspace (built by `SYS_VSPACE_CREATE` +
  `SYS_VSPACE_MAP_FRAME`, zero affinity) passes both guards.
- `SYS_VSPACE_MAP_FRAME` decodes Registered (`mod.rs:2298`), then maps under
  `with_frame_mut` → `map_page` (:2389) — no post-decode recheck, no shared
  lock with destroy.
- `PMM::free` is a bare buddy coalesce + `push_free` — `NotOwned`/
  `DoubleFree` are declared but *never returned* (`pmm.rs:545-584`,
  :35-39): a double-free re-pushes the block and corrupts `free_frames`.

**Defect mechanism / mutation reasoning.**
CPU-A `SYS_VSPACE_MAP_FRAME` passes `decode` (Registered) → CPU-B
`destroy_vspace` (reaper/`PROCESS_EXIT` path) frees the PML4/PDPT/PD/PT
frames → PMM reallocates them → CPU-A's `map_page` walk reads recycled
contents and writes leaf PTEs into another object's frame → memory
corruption; the `FrameMapping` then records a map into a dead root
(tombstoned → later dropped as stale, but the *written* page-table frame is
already aliased). Independently, two reaper contexts can run
`destroy_vspace(same_root)` concurrently — the walk is not even internally
serialized — double-freeing every table frame into the blind PMM → the same
frame is handed out twice → arbitrary aliasing. Mutation: take
`PAGE_TABLE_EDIT_LOCK` across the destroy walk + re-check liveness under it
→ the map/destroy interleave closes; add bitmap double-free detection → the
double-destroy becomes a loud error instead of silent corruption.

**Impact.** Writes into freed/reallocated page-table frames and silent
allocator corruption — conservation (MM-001) and isolation both broken;
userspace-reachable via the vspace-build + exit race.

**Required follow-up.** Serialize `destroy_vspace` under
`PAGE_TABLE_EDIT_LOCK` (or an equivalent lifecycle lock) and re-validate
the root under it; implement the reserved PMM `DoubleFree` detection before
relying on structural correctness of callers.

---

### F-20-4 — Retained-frame re-drive: `ShootdownFailed` retention is single-shot; the next reclaim pass frees the frame anyway

**Severity: HIGH**
**Area:** TLB shootdown ↔ reclaim interaction (the edge KERNEL_INVARIANTS flagged)

**Evidence.**
- `unmap_page` clears the PTE *before* the shootdown
  (`vmm.rs:539` inside `unmap_page_no_flush`, called at :553), then
  `flush_vspace_invalidations_batched` → `TimedOut` →
  `Err(UnmapError::ShootdownFailed)` (:557-563).
- `unmap_frame_translations` retains the record on `ShootdownFailed`
  (`space.rs:5045-5048`) — "the frame must not be reused while a stale
  translation may persist".
- **But on the next reclaim pass** the same record reaches
  `vmm.translate(m.user_vaddr)` → the PTE is already cleared → `None` →
  the `_ =>` arm (:5051-5057) treats it as "stale bookkeeping only" and
  `remove_mapping_exact` drops it. With the record gone the frame becomes
  reclaimable and is freed — while the non-ACKing CPU may still hold the
  stale TLB entry.
- No durable wedged-CPU quarantine exists: `TimedOut` is per-request state
  overwritten by the next request (`tlb.rs:384-402`); the CPU stays in
  `ONLINE_TLB_CPUS`; `ACK_FOR_ID` only prevents *misattribution* of a late
  ACK, not continued stale translation.

**Defect mechanism / mutation reasoning.**
The R0.1D contract defended at :5046-5047 is enforced for exactly one
reclaim pass; the second pass silently un-enforces it through the
`translate → None` bookkeeping branch. This is not defended by the
bounded-contract reading: nothing proves the non-ACKing CPU is dead — a
delayed IPI, SMI, or virtualized pause that exceeds `TLB_ACK_SPIN_LIMIT`
(:24) produces a *live* CPU with a stale entry. Mutation: mark the record
"shootdown-pending" (or quarantine the non-ACKing CPU durably) so
re-drive re-attempts the shootdown instead of dropping the record → the
defect closes; the current drop is the bug. The same asymmetric trap exists
in `SYS_FRAME_UNMAP` (post-failure retries see `NotMapped` forever — a
permanent pin/leak, harmless direction) and `release_provisioned_user_stack`
(helpers.rs:277-285 — retains correctly; only the frame-object path leaks
*unsafe*-ly).

**Impact.** Frame freed while a stale translation may still translate it →
the freed PA is reallocated and aliases the stale mapping → classic
UAF-by-stale-TLB, the exact failure the retention mechanism exists to
prevent.

**Required follow-up.** Distinguish "PTE absent because never mapped" from
"PTE absent because shootdown failed" in the record (a flag, or a durable
non-ACK set consulted by reclaim); re-drive the shootdown or retain until
the CPU provably reloaded; document the wedged-CPU semantics wherever the
R0.1D contract lives.

---

### F-20-5 — `FrameObject::add_mapping` silently drops the record at capacity — after `map_page` committed the PTE

**Severity: HIGH**
**Area:** frame-mapping bookkeeping ↔ reclaim

**Evidence.**
`MAX_MAPPINGS = 4` (`space.rs:130`); `add_mapping` (:210-229) scans for a
free slot and **silently does nothing** when full — returns `()`. Both
callers invoke it only *after* `map_page` succeeded:

- `SYS_FRAME_MAP`: `vmm.map_page(...)` (:750) then `add_mapping` (:752) —
  no capacity pre-check, no rollback on drop.
- `SYS_VSPACE_MAP_FRAME`: same order (:2389-2390).

**Defect mechanism / mutation reasoning.**
The 5th mapping of the same frame (5 distinct VAs in one vspace, or spread
across vspaces) commits a live PTE with **no `FrameMapping` record**.
`unmap_frame_translations` enumerates only recorded mappings — the
unrecorded PTE is never unmapped; on last-cap revoke the frame is freed
while a live user translation still names it → the frame's next owner
aliases a mapped user page → UAF. Mutation: return a capacity error and
unwind `map_page`, or pre-check capacity before mapping → the unrecorded
PTE cannot exist.

**Impact.** Silent loss of the unmap-then-free invariant (REV-02/MM-001)
via a trivially reachable path — map the same frame cap five times.

**Required follow-up.** Make `add_mapping` fallible; either pre-flight
capacity before `map_page` or roll back the map on failure; regression
test: 5th mapping must fail the syscall *without* a committed PTE.

---

### F-20-6 — Endpoint/notification destroy frees the object without draining queued waiters

**Severity: MEDIUM**
**Area:** IPC object lifecycle

**Evidence.** `free_residual_object` clears the slot
(`space.rs:4823-4830`) — no queue drain, no waiter wakeup.
`reclaim_pins` has no `Endpoint`/`Notification` arm — they fall to
`_ => None` (:5195), so a queued object is never pinned. The queue
head/tail live *inside* the freed object; waiter linkage lives in TCB
fields (`next_blocked`), so no dangling memory — but every thread blocked
on the destroyed object stays `BlockedOnSend`/`BlockedOnReceive`/
`BlockedOnNotification` **forever** (no timeout armed ⇒ no rescue;
`remove_thread_from_ipc_queues` iterates only live objects).
seL4-equivalent semantics would wake waiters with an error.

**Impact.** Permanent lost wakeup / thread leak reachable by destroying an
endpoint with blocked peers — a liveness/conservation defect, not memory
unsafety.

**Required follow-up.** Drain-and-fail waiters on destroy (wake with a
typed error) or pin objects with non-empty queues in `reclaim_pins`.

---

### F-20-7 — `SYS_SIGNAL` performs pop+consume in two CAP_SPACE holds; notification queues lack the endpoint dying-filters

**Severity: MEDIUM**
**Area:** notification lifecycle / signaling races

**Evidence.** `notif.signal(bits)` ORs the word and pops the head waiter
(`notification.rs:131-138`) under one `with_notification_mut` hold; the
syscall then calls `notif.wait(thread_idx)` under a **second** hold to
consume the word (`mod.rs:1866-1889`). Between the holds: a second signaler
pops W2, then its `wait(W2)` sees `word == 0` → `wait` **re-enqueues W2**
(`notification.rs:147-151` sets `state = BlockedOnNotification` and pushes)
— after which `unblock_thread` wakes it with `notification_bits = 0`
(`mod.rs:1887-1889`): a spurious empty wake leaving a Running thread linked
in the wait queue; or a racing `SYS_WAIT` consumes the merged word so the
popped waiter re-queues and loses it. Additionally `push_wait`/`pop_wait`
(:29-74) carry none of the `tcb.dying` filters the endpoint queues have —
a dying waiter can consume (and thereby drop) signal bits.

**Impact.** Signal mis-delivery, spurious zero-bit wakes, ghost queue
membership — notification semantics broken under concurrent signalers.

**Required follow-up.** Make signal→consume atomic under one hold (pass the
bits out of `signal`, or have `wait` skip a re-enqueue when the caller was
just popped); port the endpoint dying-filters to the notification queue.

---

### F-20-8 — IPC delivery commit-window vs timeout: exactly-once holds at the state level, not at delivery semantics

**Severity: MEDIUM**
**Area:** send/recv/call commit ordering

**Evidence.** Popped peers are revalidated generation+state
(`mod.rs:204-215`, :391-395`, :2652-2655`) — then the TCB lock is dropped
before `try_deposit_received_caps` → `set_pending_ipc` →
`unblock_thread` (:217-282, :2702-2715). `timer_tick` marks
`BlockedOn* → Ready` and queues the thread (scheduler.rs:2050-2069).
Between revalidation and `unblock_thread` the peer can time out: caps were
already deposited, `pending_ipc` is set — but `unblock_thread` no-ops on
`Ready`, the woken thread takes `SYS_ERR_IPC_TIMEOUT` *without* consuming
`pending_ipc` (`mod.rs:492`), and the stale pending is consumed by its
**next** blocking recv — a phantom late delivery plus silent cap injection
into its cspace; for `SYS_CALL`, `reply_thread` links (:2677, :2715) are
left pointing at a peer that already abandoned the exchange.

**Impact.** Timeout is reported while delivery partially commits — a
bounded but real violation of the exactly-once delivery contract the
revalidation layers were built to provide.

**Required follow-up.** Recheck the peer state under the same hold used for
`set_pending_ipc`/deposit commit (or consume-and-clear `pending_ipc` on the
timeout-resume path); clear `reply_thread` on timeout resume.

---

### F-20-9 — `map_page` panics on shootdown timeout (userspace-reachable kernel halt)

**Severity: MEDIUM**
**Area:** availability

**Evidence.** `map_page` calls the batched shootdown and
`unwrap_or_else(|e| panic!(...))` (`vmm.rs:495-505`). The adjacent unmap
path explicitly propagates the error because it "is reachable from
syscalls and from delete_thread, which must not take the kernel down"
(:554-556) — map lacks the same discipline even though both are reachable
from `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME`. Any wedged/over-delayed CPU
turns a user-driven map into a kernel panic.

**Impact.** Userspace-triggerable availability loss on the wedged-CPU edge;
also inconsistent with the documented syscall-path contract.

**Required follow-up.** Propagate `ShootdownFailed` from `map_page` after
rolling back the just-installed PTE (the page is new, so a local-only
invlpg plus error is safe), or quarantine the CPU; at minimum document the
deliberate fail-stop and its trigger surface.

---

### F-20-10 — PMM `free` has no double-free/ownership detection

**Severity: LOW (amplifier of F-20-3)**
**Area:** PMM allocator invariants

**Evidence.** `PmmError::{NotOwned, DoubleFree}` are declared and
documented "reserved for the future bitmap-backed detector … not returned
today" (`pmm.rs:31-39`, :550-553); `free` unconditionally coalesces and
`push_free`s (:553-584). A double-free re-adds the block and inflates
`free_frames` — silent allocator corruption that turns any caller-side
lifetime bug (e.g., F-20-3's double-destroy) into frame aliasing.

**Impact.** No detection layer beneath the conservation invariants; every
double-free is a silent alias.

**Required follow-up.** Implement the reserved detector (bitmap or
free-list membership check) before Kernel-1.0 claims on MM-002.

---

## 5. R0.9 gate status

### Now evidence-backed (source + tests)

- **CAP-001/002/003** — discharged-with-evidence (Phase-19): `cap_usable`
  at use points, generation-exact revoke, rights masking — *with the
  F-20-2 carve-out below*.
- **IPC resolution layer** — `resolve_ipc_send_caps` validates under
  `cap_usable(root)`; `deposit_ipc_caps_transactional` revalidates root,
  rights, frame ownership, live object, CDT edge, commit-time generation;
  `lookup_cap`/`with_endpoint_mut`/`with_notification_mut`/`with_frame_mut`/
  `with_tcb_object_mut` all gate on `cap_usable`; `PoppedPeer` generation +
  state revalidation present on SYS_SEND/SYS_RECV/SYS_CALL (T4c.1/2/3);
  stale-frame requeue branches exist.
- **Scheduler single-ownership for migration** — mailbox drain validates
  `assigned_cpu`/`is_migrating`/`migration_sequence`/checksum under the TCB
  lock (scheduler.rs:1424-1448); `unblock_thread` transitions only blocked
  states (:2268-2291); `block_current`/`reschedule_current_inner` keep
  source ownership until handoff; timeout rollback shares the TCB lock.
- **C2-N1 classifier + tombstone ring** — eviction direction conservative,
  recycling handled, consumers verified (§3).
- **ELF/loader W^X** — `PF_W`/`PF_X` merge and W^X rejection verified
  (`loader/elf.rs:43-83` + bounds checks); negatives covered.
- **PMM order discipline** — `PmmOwned` frees at recorded order, `Foreign`
  bounded-visible leak (`space.rs:4837+`, :5155+; r19_untyped tests).
- **G-19-2** — cross-CPU ACK shootdown confirmed in source + TCG -smp 4
  runtime evidence.

### Still open / now contradicted

- **CAP-001/002/003 partial re-open** — F-20-2: the *root* cap's own
  identity is reduced to a bare `u64` on ~20 arms; the generation-exact
  model does not hold there.
- **SCHED-002 (and SCHED-001 margin)** — F-20-1: stale-timer ghost
  membership + unfiltered steal candidates break "at most one run queue".
- **MM-001 conservation** — F-20-3 (unsynchronized destroy + blind PMM),
  F-20-4 (retained-frame re-drive), F-20-5 (unrecorded committed PTE).
- **IPC-001/003 liveness/delivery** — F-20-6 (permanent lost wakeup on
  object destroy), F-20-7 (notification race), F-20-8 (commit-window vs
  timeout).
- **R0.1D bounded contract** — F-20-4 defeats it on the second pass;
  F-20-9 turns its trigger into a kernel halt.
- **MM-002 allocator integrity** — F-20-10 (no double-free detection).

## 6. Determination

Phase 20 must **not** be recorded as the R0.9 convergence gate.

Required corrective cycle (recommended ordering):

1. **F-20-2** — restore generation-exact root identity on the delayed-hold
   arms (mechanical; the `object_handle()` pattern already exists).
2. **F-20-1** — gate the expiry push; filter steal candidates.
3. **F-20-3** — serialize `destroy_vspace`; then F-20-10 as its safety net.
4. **F-20-4** — persistent "shootdown-pending" state (or durable CPU
   quarantine) so re-drive cannot drop a retained record.
5. **F-20-5** — fallible `add_mapping` + rollback/pre-check.
6. **F-20-6..F-20-8** — drain-on-destroy, atomic signal-consume,
   commit-window recheck.
7. **F-20-9** — propagate-or-quarantine on map shootdown timeout.
8. Harness hygiene: make the host suite's parallel run reliable or gate on
   the serial result (the 13 parallel failures are isolation noise, but a
   gate that fails 1% of the time will eventually hide a real one).

None of the findings implicate the Phase-20 delta as its cause; the delta's
own ledger correctly surfaced the F-20-4 edge. Re-audit of the corrected
paths (F-20-x → mutation tests) is required before closure.
