# Page-table edit-lock ordering audit (Lane 7, Wave 9)

Base: `d605ef963` (wave-8 integrated). Branch: `orch2/lane7-sec7`.
Scope: every `PAGE_TABLE_EDIT_LOCK` acquisition in `kernel/src`, the
`map_page`/`unmap_page` funnels above them, their callers' lock sets,
the scheduler exit path, and TLB shootdown initiators/handlers.
Method: exhaustive symbol search over `kernel/src`, then a full read
of every cited function body. No production code changes.

## Verdict

**BLOCKED — not safe to hold across the copy as the copy is called
today.** One ordering cycle blocks it (B1 below). Every other
dimension passes: the proposed hold adds no allocation, sleeping,
IPI, or nested lock of its own; the shootdown handler is lock-free;
CAP_SPACE, VMM, CORE_QUEUES, PMM, and admission ordering are all
compatible. Fix B1 first (conditions in "What wave 10 must do"),
and the hold becomes sound for the funnel-editor residual class.

## Executive findings

1. The edit lock has exactly **two** acquisition sites in `kernel/src`,
   both inside the funnels: `map_page` (`mm/vmm.rs:491`) and
   `unmap_page` (`mm/vmm.rs:551`). It is a private `spin::Mutex<()>
   ` (`mm/vmm.rs:217`, `use spin::Mutex` at `mm/vmm.rs:18`), with no
   `try_lock` and no accessor anywhere. Privacy is structural: no
   other module can take it directly today.
2. Both funnels hold it across PMM allocation (map only) **and** the
   full acknowledged shootdown, including the ack spin-wait. On
   shootdown success the coordinator is dropped and then
   `mark_inactive_threads_stale` takes **every** `THREADS` slot lock
   in turn — still under the edit lock. That creates today's
   `EDIT -> THREADS` edge (`mm/tlb.rs:387-390`, `:493-502`).
3. The usercopy hold proposed in wave 8 takes the lock from inside
   `copy_to_user_in_vspace`, whose only two callers already hold the
   peer's `THREADS` slot (`with_tcb_mut` closures at
   `syscall/mod.rs:3297` SYS_CALL and `:3663` SYS_REPLY_RECV). That
   is a new `THREADS -> EDIT` edge. B1: the two edges close an AB-BA
   cycle across CPUs (Section "Blocker B1").
4. No funnel caller today holds `THREADS`, any `CORE_QUEUES` lock, or
   the admission counter across `map_page`/`unmap_page`. The
   CONFIGURE funnel holds `THREADS` across `inspect_page` (lock-free)
   but never maps/unmaps. Admission is a short counter section under
   `CREATED_VSPACES`, never a held mutex across thread/edit work.
5. `map_page_no_flush` bypasses the edit lock at six call sites, all
   mapping direct-map kernel VAs only (never peer user mappings).
   `unmap_page_no_flush` is private and funnel-only. `destroy_vspace`
   edits reclaim state without the edit lock and without a shootdown,
   excluded instead by its claiming and quiescence preconditions.
6. Under the edit lock today: PMM buddy allocation (brief spin
   section), IPI sends, an ack busy-wait (bounded, `TLB_ACK_SPIN_LIMIT
   ` = 2,000,000 iterations), and the `THREADS` sweep. No sleep, no
   yield, no heap allocation, and (production build) no serial
   logging except panic paths. The r01d test feature adds a serial
   trace under the coordinator; that is test-only.
7. The TLB IPI handler (`handle_tlb_shootdown_ipi`, vector 251 via
   `arch/x86_64/idt.rs:189-197`) takes **no lock at all**: atomics,
   a CR3 reload, and an ack bit. An editing CPU spinning for acks
   never waits on a handler-held lock, and a handler interrupting a
   `THREADS` holder never waits on that holder.

## Lock inventory (definitions verified by reading)

| Lock | Definition | Type / discipline |
|---|---|---|
| `PAGE_TABLE_EDIT_LOCK` | `mm/vmm.rs:217` | private `spin::Mutex<()>`; spans PTE edit + shootdown (doc `:214-216`) |
| `VMM` | `mm/vmm.rs:165` | `spin::Mutex<PageTableManager>` (global kernel manager only) |
| `PMM` | `mm/pmm.rs:37` | buddy allocator spin mutex |
| `CAP_SPACE` | `cap/space.rs:171` | capability-space spin mutex |
| `THREADS` | `sched/scheduler.rs:202-203` | per-slot `spin::Mutex<Option<ThreadEntry>>` array |
| `CORE_QUEUES` | `sched/scheduler.rs:178-183` | per-core run-queue spin mutexes (4) |
| `CREATED_VSPACES` | `mm/vmm.rs:940` | registry mutex; admission is a counter inside it (`:962-982`), held only for the increment/decrement itself |
| `TLB_COORDINATOR` | `mm/tlb.rs:95` | initiator-only spin mutex; handlers never take it (`:94`) |
| `BOUND_INTERRUPTS` | `syscall/abi.rs:123` | IRQ registry; taken with interrupts masked in thread context (`:137-141`) |

`with_tcb_mut` (`sched/scheduler.rs:1875-1882`) is the standard
`THREADS[idx]` holder: the closure runs entirely under the slot lock.

## Edit-lock acquisitions (complete inventory)

Exhaustive search result for `PAGE_TABLE_EDIT_LOCK` in `kernel/src`:
the definition (`vmm.rs:217`), two `.lock()` takes (`vmm.rs:491`,
`:551`), zero `try_lock` uses, and three comment mentions
(`sched/spawn.rs:125,131`, `mm/usercopy.rs:453,457`). There are no
other direct takes and no accessor.

| # | Site | Guard held across | What runs under it |
|---|---|---|---|
| E1 | `map_page` `mm/vmm.rs:490-507` | PTE install + shootdown | `map_page_no_flush` (`:492`) — PMM alloc via `alloc_zeroed_table` (`:714-729`, `PMM.lock()` at `:716`); then `flush_vspace_invalidations_batched` (`:495`) — coordinator, IPIs, ack spin, `THREADS` sweep. Shootdown failure **panics** (`:500-505`). |
| E2 | `unmap_page` `mm/vmm.rs:549-564` | PTE clear + shootdown | `unmap_page_no_flush` (`:553`, private, no alloc); then flush (`:557`). Shootdown failure returns `Err(ShootdownFailed)` (`:562`) — no panic, no sweep (`mm/tlb.rs:396-414`). |

`map_page`'s panic-on-shootdown-failure is pre-existing and
unrelated to the copy hold; noted here because it is the only
production serial/panic path under the edit lock in E1.

### Caller lock sets at each funnel (grouped by held locks)

Every production `map_page`/`unmap_page` caller was read. No caller
holds `THREADS`, `CORE_QUEUES`, or the admission counter across a
funnel call today.

| Group | Call sites (all inside the funnel take/release) | Held by caller |
|---|---|---|
| G1 `CAP_SPACE` held | `SYS_FRAME_MAP` `syscall/mod.rs:836` in `with_frame_mut` (`:813`); `SYS_FRAME_UNMAP` `:900` in `with_frame_mut` (`:872`); `SYS_FRAME_PROTECT` unmap+map `:993,:1010` in `with_frame_mut` (`:966`); `SYS_VSPACE_MAP_FRAME` `:2879` in `with_frame_mut` (`:2831`). `with_frame_mut` holds `CAP_SPACE.lock()` across the closure (`cap/space.rs:1387-1394`). | `CAP_SPACE` (and nothing else) |
| G2 no locks held | Stack unmap in exit path `sched/scheduler.rs:3731`; `release_provisioned_user_stack` `syscall/helpers.rs:258` (called from CONFIGURE cleanup `syscall/mod.rs:2040,2075,2102` with no lock held); CONFIGURE stack map `:1928` (PMM guard dropped at `:1912-1923`, target `THREADS` read at `:1960` is a separate completed `with_tcb_mut`); `SYS_VSPACE_MAP_ANON` loop `:4327` (feature-gated; `with_tcb_mut` at `:4292` and per-page PMM guard complete before each map). | none (locals only) |
| G3 `VMM` held | Boot framebuffer maps `mm/mod.rs:173` under `VMM.lock()` (`:141`); VMM self-test `mm/vmm.rs:878,909`; r01d fixture `mm/tlb.rs:641` et al. under `VMM.lock()` (`:631`), feature-only. | global `VMM` mutex |
| G4 local manager, spawn/boot | Telemetry map in `create_new_vspace` `mm/vmm.rs:792` (PMM guard dropped `:750-753`); ELF segments `loader/elf.rs:227,247` (PMM statement guard completes first); loader stacks/telemetry/initramfs `loader/mod.rs:47,134,177`; component stacks `component/consumer.rs:541` (PMM explicitly dropped first, comment `:510-513`); A1 self-test `mm/vmm.rs:1289`. | none of `THREADS`/`CAP_SPACE`/`CORE_QUEUES`/global `VMM` |

## Editors that bypass the edit lock (scope of any hold)

Holding the edit lock excludes funnel editors only. The bypasses,
each read in full, never edit a peer user mapping:

| Path | Sites | Exclusion today |
|---|---|---|
| `map_page_no_flush` (pub, `mm/vmm.rs:418`) | `map_mmio_region` `:206` (under `VMM`); LAPIC/IOAPIC `mm/mod.rs:153,158` (boot, under `VMM`); HPET `:293` (under `VMM`); ECAM `pci/ecam.rs:190` (under `VMM`); AMD-Vi `iommu/amd_vi.rs:465` (under `VMM`); VT-d `iommu/intel_vtd.rs:582` (under `VMM`) | All map `DIRECT_MAP_OFFSET + phys` kernel VAs. Serialised by the global `VMM` mutex, not the edit lock. A copy hold would not stop these — and does not need to: they cannot unmap/remap the peer's user pages. |
| `unmap_page_no_flush` (private, `mm/vmm.rs:511`) | sole caller `unmap_page` `:553` | Funnel-only by construction (private `fn`, exactly two occurrences in `kernel/src`). |
| `destroy_vspace` (`mm/vmm.rs:1033-1258`) | registry claim (`:1133-1147`), per-slot `THREADS` scan (`:1064-1082`), full walk+free under `PMM.lock()` (`:1160-1227`), record release (`:1231-1240`), local CR3 reload (`:1245-1249`) | No edit lock, no shootdown. Excluded by `destroying` claim + `thread_admissions == 0` + no-CPU-transition + quiescent-owner checks. A `THREADS`-holding copier blocks the scan's slot lock until the copy ends; the scan never needs the edit lock, so the copier (waiting only for the edit lock, which destroy never holds) still progresses. No cycle through destroy. |
| Direct entry writes at boot / on unpublished roots | `setup_direct_map` `mm/vmm.rs:293-412` (boot); PML4 fill in `create_new_vspace` `:767-782`; loader upper-half copy `loader/mod.rs:110-114`; PDPT clear `mm/mod.rs:180-196` (boot, under `VMM`) | Boot/single-CPU or not-yet-published roots; no peer can copy to them concurrently. |

## TLB shootdown: initiators and handler

Initiators (production): exactly the two funnels (`mm/vmm.rs:495`,
`:557`). The only other caller is the r01d timeout fixture
(`mm/tlb.rs:815`, feature-gated, terminal test boot, no edit lock).
`flush_vspace_invalidations_batched` (`mm/tlb.rs:292-415`) takes
`TLB_COORDINATOR` (`:302`), publishes atomics, invalidates locally,
sends IPIs, then busy-waits for acks (`:380-394`). On success it
**drops the coordinator before the sweep** (`drop(_serial)` `:387`,
comment `:383-386`: taking `THREADS` under the coordinator would
close an AB-BA cycle) and calls `mark_inactive_threads_stale`
(`:390`), which locks each `THREADS[idx]` in turn (`:493-502`) and
sets `tlb_stale` on inactive threads of the edited vspace. On
timeout it returns `Err` with the coordinator still held until
return and no sweep (`:396-414`). Note the sweep runs **while the
caller's edit-lock guard is still live** — the coordinator drop does
not drop the edit lock. Hence `EDIT -> THREADS` today.

Handler: vector 251 (`arch/x86_64/idt.rs:189-197`) calls
`handle_tlb_shootdown_ipi` (`mm/tlb.rs:419-468`): atomic loads, CR3
reload, `acknowledge_local`. No `.lock()`, no serial, no allocation
(read in full). The r01d serial trace (`mm/tlb.rs:839`) runs under
coordinator+edit only with `r01d-tlb-ack` and a nonzero test phase;
production builds compile it to a no-op (`:856`). The preemption
handler (vector 250, `idt.rs:179-188`) calls `yield_now`; the
exhaustive inventory above proves it never takes the edit lock.

## Scheduler exit path (`delete_thread_identified_inner`)

Read in full (`sched/scheduler.rs:3574-3756`). Phase 1 stamps
Inactive+dying under `THREADS[idx]` (`:3588-3621`, guard dropped).
Phase 2 sweeps endpoint queues under `CAP_SPACE` with no scheduler
lock held (`:3657`, wrapper `cap/space.rs:1319-1321`). Phase 3 takes
`CORE_QUEUES[cpu]` then `THREADS[idx]` (`:3674-3676`), erases the
slot, captures the provisioned stack, and drops both guards
(`:3708`). `unbind_tcb_objects_for` (`cap/space.rs:1407-1414`, own
`CAP_SPACE` section) and `release_interrupts_for_thread`
(`syscall/abi.rs:137-141`, interrupts masked) run next, lock-free
w.r.t. the caller. Only then does `unmap_page` run (`:3731`) with
**no caller locks held** (G2), and the stack frame is freed to the
PMM strictly after the acknowledged unmap returns (`:3734`, edit
guard already dropped). The comment at `mm/tlb.rs:384` ("holds a
THREADS lock while unmapping") describes the concurrent-delete
hazard for the coordinator drop, not this call's lock set: in
current code the unmap itself holds no `THREADS` lock.

CONFIGURE funnel (`configure_user_thread_identity_inner`,
`sched/scheduler.rs:3203-3310`): admission counter increment
(`:3212`, mutex dropped inside `vspace_thread_admission_begin`),
then `THREADS[thread_idx]` across a lock-free `inspect_page` walk
(`:3248`; `inspect_page` reads entries only, `mm/vmm.rs:623-708`)
and the identity commit. It calls no funnel map/unmap, so it adds
no edge today. The wave-8 proposal to hold the edit lock there too
(`sched/spawn.rs:128-137`) would create the same `THREADS -> EDIT`
edge as the copy hold and hits the same B1.

## Ordering graph (edges observed in code today)

`X -> Y` means X is held while Y is taken. Every edge was observed
in a read function body; absence claims are scoped to the audited
paths (all funnel callers, exit path, CONFIGURE funnel, copy
callers, shootdown initiator/handler).

- `CAP_SPACE -> EDIT`: G1 frame syscalls (PMM alloc + shootdown spin
  + sweep all run with `CAP_SPACE` held).
- `CAP_SPACE -> THREADS`: `caller_has_tcb_write_cap_for_vspace`
  takes `THREADS` via `with_tcb_mut` while called on the
  `CAP_SPACE` guard (`cap/space.rs:1251-1255`, caller
  `syscall/helpers.rs:218-220`).
- `VMM -> EDIT`: G3 boot/self-test/fixture funnel calls.
- `EDIT -> PMM`: `alloc_zeroed_table` (`mm/vmm.rs:716`), map path
  only. No reverse edge: every audited `PMM` guard is dropped before
  its funnel call (consumer comment `component/consumer.rs:510-513`
  states the self-deadlock reason explicitly).
- `EDIT -> TLB_COORDINATOR -> (drop) -> THREADS`: every successful
  funnel shootdown (sweep still under the caller's edit guard).
- `CORE_QUEUES -> THREADS`: exit phase 3 (`sched/scheduler.rs:3674-3676`).
- `CREATED_VSPACES` is a leaf: begin/end/claim/release sections
  never nest `THREADS`, `EDIT`, `PMM`, or `CAP_SPACE` (claim dropped
  before the scan/walk in destroy; admission dropped before
  `THREADS` in create/configure funnels).
- No `EDIT -> CAP_SPACE / VMM / CORE_QUEUES / CREATED_VSPACES` edge
  exists in audited paths (the sweep touches only `THREADS` flags;
  serial is absent in production funnel bodies).
- No `THREADS -> EDIT`, `THREADS -> CAP_SPACE`, or `THREADS ->
  CORE_QUEUES` edge exists today: funnel calls hold no `THREADS`
  (groups G1-G4); delete phase 2/3 sections are sequential, never
  nested; the copy sites' cap work (`try_deposit`) completes before
  `with_tcb_mut` opens (`syscall/mod.rs:3660-3663` comment + code).

Today's graph is acyclic. The partial order
`CAP_SPACE / VMM > EDIT > {PMM, TLB_COORDINATOR, THREADS}` with
`CORE_QUEUES > THREADS` and `CREATED_VSPACES` leaf is consistent.

## Blocker B1: the sweep closes an AB-BA cycle with the copy hold

The wave-8 closure (documented at `mm/usercopy.rs:443-459`) holds
the edit lock across re-validation and execution inside
`copy_to_user_in_vspace`. Both callers run under the peer's
`THREADS` lock: SYS_CALL copies inside `with_tcb_mut(rx_idx, ...)`
(`syscall/mod.rs:3297-3327`, T5 comment `:3295-3296`) and
SYS_REPLY_RECV inside `with_tcb_mut(tx_idx, ...)` (`:3663-3692`,
T5 comment `:3660-3662`), via `write_recv_output_to_vspace`
(`syscall/helpers.rs:331-360`). The hold therefore adds
`THREADS[peer] -> EDIT`. Combined with today's
`EDIT -> THREADS[each]` sweep edge:

- CPU-A (copier): holds `THREADS[peer]`, spins acquiring `EDIT`.
- CPU-B (any successful funnel editor — frame unmap under
  `CAP_SPACE`, exit-path stack unmap, CONFIGURE cleanup, …):
  holds `EDIT`, finishes its shootdown, drops the coordinator,
  then spins acquiring `THREADS[peer]` in the sweep. The sweep
  locks the slot before checking the vspace (`mm/tlb.rs:495-499`),
  so it blocks even if the peer is on a different vspace.

Neither CPU can progress: both wait on spin mutexes, and the
copier holds its slot for the whole copy. This is a hard SMP
deadlock, reachable whenever a copy races any funnel edit's
sweep. The CONFIGURE-funnel variant (`sched/spawn.rs:128-137`,
order "admission, then THREAD, then edit") is the identical cycle
with the funnel's `THREADS[thread_idx]` as the peer slot. Answer
to the spawn doc's audit precondition (`:134-137`): **no, the
shootdown under the edit lock does wait on a THREAD-lock holder —
by design, in the sweep — so `THREAD -> EDIT` is an inversion,
not a safe extension.**

## Other hold dimensions (all pass)

- **Sleep / yield / block:** none in the copy path. Pass 1, pass 2a,
  and execution (`mm/usercopy.rs:460-500`) are pure walks plus
  `copy_nonoverlapping`; `translate` takes no lock
  (`mm/vmm.rs:571-615`). Contrast the funnel holds, which busy-wait
  for acks — already the status quo for every editor.
- **Allocation:** none. The plan is a bounded stack value built
  without allocation (wave-10 design, `mm/usercopy.rs:406-414`);
  the sole caller copies 128 bytes. No PMM/heap traffic is added
  under the edit lock beyond today's map-side table allocation.
- **IPIs issued by the holder:** the copy issues no shootdown and
  sends no IPI. It only waits for the edit lock behind editors
  already spinning for acks; handlers need no lock the copier
  holds, so ack delivery is never blocked by the hold.
- **Serial logging:** the in-vspace copy path prints nothing (the
  `[DEBUG USERCOPY]` print at `mm/usercopy.rs:521-525` is in the
  separate active-space `validate_user_window`). Callers log only
  after the copy returns and locks unwind (`syscall/mod.rs:3323-3326`,
  `:3688-3691`).
- **CAP_SPACE / admission / CORE_QUEUES interaction:** the copy
  sites hold no `CAP_SPACE` during the copy (deposit precedes the
  closure), no admission counter, and no core queue. Adding
  `EDIT` under `THREADS` creates no new edge to those locks;
  frame-path editors waiting on `EDIT` with `CAP_SPACE` held just
  extend an existing convoy (B1 aside, no cycle: `CAP_SPACE ->
  EDIT` and the sweep's `EDIT -> THREADS` stay acyclic once the
  copy takes `EDIT` before `THREADS`, see below).
- **Bypass completeness:** the hold closes exactly the documented
  residual class — independent funnel unmap/remap/protect of the
  peer frame (`SYS_FRAME_UNMAP` etc. all funnel, groups G1/G2).
  No-flush writers touch kernel direct-map VAs only; destroy is
  excluded by `THREADS` + admission + quiescence (Section
  "Editors that bypass"). The hold claims no more than that.

## What wave 10 must do (conditions to unblock)

Any one of these removes the `THREADS -> EDIT` vs `EDIT ->
THREADS` cycle; (a) is the smallest change:

(a) **Take `EDIT` before `THREADS` at the copy sites.** Hoist an
edit-guard accessor call outside `with_tcb_mut` at both sites
(`syscall/mod.rs:3297`, `:3663`), so nesting is `EDIT -> THREADS`,
matching the sweep and the frame path's `CAP_SPACE -> EDIT ->
THREADS`. Same reorder for the CONFIGURE funnel proposal
(`THREAD` lock after the edit guard, admission counter first as
today). The accessor itself is Lane 3's parallel work.
(b) **Remove the `EDIT -> THREADS` edge:** sweep after the edit
guard drops (restructure flush/funnels), with a proof that a
concurrent editor cannot reclaim past a not-yet-swept stale mark.
(c) **Try-lock with fail-before-write abort:** if `EDIT` is
contended, abort the copy before any byte is written (all-or-
nothing preserved). Liveness cost: editors hold `EDIT` across
full shootdowns, so aborts under load would be routine — fallback
only, not recommended as the primary design.

Until one lands, the residual stays as documented in
`mm/usercopy.rs:425-459`: bounded to frozen destinations, peer
mutation/destruction/reuse excluded by `THREADS`, independent
funnel unmap residual. This audit does not change that posture;
it proves the naive hold is a deadlock and names the fix.

## Pins added with this audit

`kernel/tests/r01a-host/src/usercopy_plan_tests.rs` gains source
pins (extending, not duplicating, the wave-8
`usercopy_residual_window_exact_and_edit_lock_private_pin`):

- `edit_lock_taken_exactly_twice_inside_both_funnels_pin` — exactly
  two takes, zero try-locks, each take before its funnel's flush.
- `shootdown_sweep_takes_threads_after_coordinator_drop_pin` —
  synchronous `drop(_serial)` precedes the sweep; sweep locks
  `THREADS[idx]` (the B1 edge).
- `tlb_ipi_handler_takes_no_lock_pin` — handler body contains no
  `.lock()` (the no-wait-on-holder fact).
- `funnel_bypass_shape_pin` — `map_page_no_flush` stays `pub`
  (bypass exists, kernel-VA callers only per audit);
  `unmap_page_no_flush` remains funnel-only (2 occurrences);
  exactly two production flush call sites, both in `vmm.rs`.
- `with_frame_mut_holds_cap_space_across_closure_pin` — the
  `CAP_SPACE -> EDIT` edge's caller half.

## Scope limits

- Active-space `copy_to_user` (`mm/usercopy.rs:121-177`) was read
  to confirm it shares the validate-then-copy shape and prints in
  `validate_user_window`, but its callers' lock sets were not
  audited; the wave-10 hold scoped by both wave-8 designs is the
  in-vspace copy (and, separately, the CONFIGURE funnel). No
  verdict is offered for an active-space hold.
- Preemption IPI (vector 250) internals beyond "never takes the
  edit lock" (exhaustive inventory) were not traced.
- QEMU is absent in this environment; nothing here was booted.
  Lock-order claims rest on code inspection plus the source pins.



