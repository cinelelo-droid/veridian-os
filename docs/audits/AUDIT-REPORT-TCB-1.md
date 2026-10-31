# AUDIT-REPORT-TCB-1 — the nineteenth external adversarial audit cycle

**Lane:** `audit/tcb-1` (audit-tcb-1). Audited tree `cdb9d59b` on
`hoplite/parion-f1e092d0` (head `41b90f4c`). Read-only on `kernel/src`,
`user/`, `init/`, `bootloader/`, `shared/` — this lane adds this report,
the host pins `kernel/tests/r01a-host/src/r_tcb_audit1.rs`, the README
tally row, the `| audit-tcb-1 |` U-ledger row, and the lane sidecar.
Conventions replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/
CAP/LLM/SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/VMM cycles.

**Verdict:** `findings-filed` — **0c/3M/4m/0n** — F-TCB-1-1..7 plus
notes A-TCB-1-1..11. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| the TCB object — every field's writers and their holds | `kernel/src/sched/tcb.rs` (whole, 617 LoC); writers censused across `kernel/src/sched/scheduler.rs`, `kernel/src/ipc/endpoint.rs`, `kernel/src/ipc/notification.rs`, `kernel/src/arch/x86_64/syscall.rs`, `kernel/src/arch/x86_64/interrupts.rs`, `kernel/src/sched/mod.rs` | `findings-filed` — F-TCB-1-6 (idx-keyed PI records), F-TCB-1-7 (affinity/migrate incoherence); the generation-producer census is exact: `generation` 1 site (`tcb.rs:470`, `NEXT_GENERATION` atomic from 1), `migration_generation` 1 site (`scheduler.rs:1157`, per-TCB — reset at `:539`), `vspace_generation` 4 sites (`:1672`, `:1768`, `:3414`, `tcb.rs:562`/`576`) |
| lifecycle doors — the `SYS_TCB_*`/`SYS_PROCESS_EXIT`/`SYS_SET_AFFINITY`/`SYS_THREAD_*` family arms | `kernel/src/syscall/mod.rs` (`:1224-1310` CREATE, `:1311-1386` PROCESS_EXIT, `:1387-1502` DELETE, `:1503-1552` BIND_CURRENT, `:1553-1652` BIND_THREAD, `:1653` SET_PRIORITY, `:1712` SUSPEND, `:1760` RESUME, `:1803-2054` CONFIGURE, `:2055-2097` START, `:2371-2417` SET_FAULT_HANDLER, `:2418-2485` FAULT_GET_SNAPSHOT, `:2486-2665` FAULT_REPLY, `:5045-5106` MIGRATE, `:5107` SET_AFFINITY, `:2098-2110` THREAD_ID/ARG0); `kernel/src/syscall/helpers.rs` `:224-335` | `findings-filed` — F-TCB-1-2 (CONFIGURE carries no state gate), F-TCB-1-4 (occupancy-only idx probes), F-TCB-1-5 (racing delete releases the committed exit record); cap-check shape is uniform: `lookup_typed_cptr(Tcb, WRITE)` → `current_cspace_root` → `bound_tcb_thread_idx` → `thread_cspace_root_handle` → `ensure_tcb_target_isolation` |
| lifecycle state machine — create → configure → bind → block → wake → suspend → migrate → delete → slot-recycle | `kernel/src/sched/scheduler.rs` (`:1691-1746` create_user_thread, `:1749-1790` create_managed_user_thread, `alloc_slot`/`reserved_placeholder`, `:2397` block_current, `:2828` unblock_thread, `:3018` suspend_thread, `:3124` resume_thread, `:3296` migrate_thread_core, `:3442` start_thread, `:3640-3931` delete_thread) | `findings-filed` — F-TCB-1-2 (`state = Inactive` clobber reachable from every non-Running state), F-TCB-1-3 (no `dying` gate on any re-admission path or in `pick_next_inner`) |
| generation discipline — every site that reads `generation`/`migration_generation`/`vspace_generation` for a revalidation decision vs every site that should | gen readers: `scheduler.rs` `:2783`/`:2810` (commit gates), `mod.rs` `:121` (pair_pending_call `sender_gen`), `:3481-3504`/`:3889-3940` (reply legs ×2), `cap/space.rs` `:7366-7372` (deposit leg), `arch/x86_64/syscall.rs` `:900` (fastpath pop parity), `interrupts.rs` `:693-722` (fault-forward sender capture); `vspace_generation` consults `helpers.rs` `:262-282`, `mod.rs` `:1451-1475`/`:1912-1926`, `scheduler.rs` `:3796`/`:3871`/`:4101`, `mm/vmm.rs` `:1348-1420` | `findings-filed` — F-TCB-1-1 (the ONE revalidation surface that omits slot generation: `drain_push_mailbox`), F-TCB-1-4 (occupancy probes); every other censused reader carries gen-exact or (idx, gen) pairing |
| `dying`/`pending_exit` post-fix census — every `.dying =` write through `was_dying \|\| pending_exit_committed`, every read under the right hold | writes — the entire production census: `scheduler.rs` `:3674` mark, `:3737`/`:3747`/`:3757` conditional restores, `:4140` exit mark; `PENDING_EXIT_VSPACES` `:4089-4165`; reaper `:4347-4373`/`reap_exited_thread` `:4184-4276`; readers: `endpoint.rs`/`notification.rs` push gates, `scheduler.rs` `:1371`/`:1378`/`:4366`, `arch/x86_64/syscall.rs` | `findings-filed` — F-TCB-1-3 (the omission is on the re-admission side — nothing checks `dying` before re-queueing), F-TCB-1-5 (racing delete releases a committed record); the write census itself stands: five writes, zero `= false`, conditional-restore shape preserved |
| migration — `migration_generation` producers/consumers, stale mailbox delivery, index moves across cores | `scheduler.rs` `:1079-1114` enqueue_remote_ready, `:1119-1193` begin_remote_migration, `:1197-1308` rollback family + deadline sweep, `:1495-1582` drain_push_mailbox, `:4317-4341` staged publish; `sched/placement.rs` `:215-273` MigrationMessage/checksum | `findings-filed` — F-TCB-1-1, F-TCB-1-7 |
| `pending_ipc`/`fault_handler` cap lifetime — revoke on delete, stale handler ≡ no-handler | `tcb.rs` `:85-105`, `:293`, `:581-603`; `interrupts.rs` `:640-757`; `cap/space.rs` `ipc_deposit_commit_leg` `:7346-7394`; `mod.rs` `:2371-2417` | `conformant` — both fields die with the slot; `fault_handler` re-resolves generation-exact at every use (`with_endpoint_mut` `interrupts.rs:680`) so a dead cap parks identically to no handler (F-ARCH-REV-1-3 parity standing) |
| `syscall_frame` validity — who may write a frame, lifetime vs delete/reuse | `mod.rs` `:36-47` stamp; `arch/x86_64/syscall.rs` `:492`/`:643`/`:722` fastpath stamps; consumes `mod.rs` `:3481-3504`/`:3889-3940`/`:3957-4024` | `conformant` — stamped under the running thread's context every dispatch; every consume leg revalidates gen+state under the same THREADS hold; the field dies with the TCB and re-initializes at 0 for a recycled occupant; sole non-dispatch writer is the self-test `:7264` |
| `fpu_owner` lifecycle — migrate, fault-forward, delete-while-owner-on-remote | `scheduler.rs` `:3203`/`:3319` (pre-flush), `:3820-3825` (delete sweeps every queue), `:4031-4068` (remote-refuse), `interrupts.rs` `:184-219` (#NM protocol), `arch/x86_64/syscall.rs` `:513`/`:763` (fastpath clears) | `conformant` — the owner record dies with the occupant on every core (arch-r1 fix stands); remote save refused fail-closed; A-TCB-1-2 registers the occupancy-only `with_tcb_mut(last_owner)` probe as inert under `fpu_init` gating |
| `kernel/src/loader/mod.rs` TCB handoff — init domain, DDENV arg0, reserved_placeholder legs | `loader/mod.rs` (whole, 241 LoC); `scheduler.rs` `:1650-1690` idle threads + `alloc_slot`/`reserved_placeholder`; `tcb.rs` `:459-468` | `conformant` — boot single-threaded, `create_user_thread` pushes BSP-ready; `reserved_placeholder` mints tid=0/gen=0 — `thread_idx_by_tid` skips tid 0 and no consume gate can match gen 0; A-TCB-1-9 names the `alloc_slot().expect` panic (boot-only) |
| unsafe census + hold discipline — CORE_QUEUES / CAP_SPACE / TCB-table lock ordering | whole `kernel/src` census 248 files / 144,763 LoC / 559 unsafe lines / 133 asm! lines; in-scope: `tcb.rs` 0, `placement.rs` 0, `loader/mod.rs` 4, `scheduler.rs` 20 | `conformant` — every in-scope unsafe is register/stack asm, the `LAST_SWITCHED_OUT` raw-static, the `active_vcpu` `&'static` escape, or scope-clear-TS `fpu_save`; declared order CAP_SPACE → CORE_QUEUES → THREADS holds at every site censused — `with_tcb_mut` nests THREADS inside CAP_SPACE legally, no CAP_SPACE under THREADS anywhere; `PENDING_EXIT_VSPACES` is a leaf under THREADS by contract (`:4135`) |

## B. Surface dispositions

### The TCB object — findings-filed (F-TCB-1-6, F-TCB-1-7)

The field census is exhaustive: every `entry.tcb.<field> =`/`take()`/
`store()` write site was enumerated (73 `state`, 39 `prev_blocked`,
37 `reply_owed`, 31 `next_blocked`, 24 `blocked_on`, 23 `reply_thread`,
21 `pi_donated_to`, 13 `effective_priority`, 11 `ipc_deadline`,
10 `ipc_timed_out`, 10 `active_on_cpu`, 9 `pending_send_error`,
8 `notification_bits`, 8 `ipc_wait_cancelled`, 8 `dying`,
8 `donated_by`, 8 `assigned_cpu`, 7 `syscall_frame`, 7 `pending_ipc`,
6 `vspace_root`, 6 `switch_out_pending`, 6 `priority`, 6 `next_ready`,
6 `migration_sequence`, 6 `generation`, 5 `prev_ready`,
5 `migration_destination`, 5 `migration_deadline`, 5 `is_migrating`,
5 `ipc_message`, 5 `ipc_badge`, 5 `fault_snapshot`, 5 `affinity_mask`,
4 `vspace_generation`, 4 `ipc_object_destroyed`, 4 `ipc_block_seq`,
3 `kernel_stack_top`, 3 `ipc_wait_seq`, 3 `context`, 2 `tid`,
2 `ready_pri`, 2 `provisioned_user_stack`, 2 `pending_migration_target`,
2 `migration_generation`, 2 `cspace_root`, 1 `tlb_stale`, 1 `fpu_init`,
1 `allowed_io_ranges`). Every state/write family outside tcb.rs sits
under the sanctioned hold — `endpoint.rs:1189`/`:1219` and
`notification.rs:339` publish inside `prepare_waiter`-shaped arms under
CAP_SPACE+THREADS; the fastpath writes (`syscall.rs:466`/`:497`/
`:715`/`:725`/`:917`/`:944`/`:948`) hold both entries' THREADS locks.
The defect is not a rogue write site — it is the idx-keyed record
family (F-TCB-1-6) and the two doors that disagree about the mask
contract (F-TCB-1-7).

### Lifecycle doors — findings-filed (F-TCB-1-2, F-TCB-1-4, F-TCB-1-5)

The bound-target door pattern is uniform — `lookup_typed_cptr(Tcb,
WRITE)` → `current_cspace_root` → `bound_tcb_thread_idx` →
`thread_cspace_root_handle` → `ensure_tcb_target_isolation` — and the
same-root/REVOKE isolation rule is total across DELETE, SUSPEND,
RESUME, CONFIGURE, START, SET_PRIORITY, SET_FAULT_HANDLER,
FAULT_GET_SNAPSHOT, FAULT_REPLY, SET_AFFINITY. Three defects stand:
CONFIGURE never gates the target's state (F-TCB-1-2); the idx probes
themselves are occupancy-only (F-TCB-1-4); and DELETE racing a
committed pending exit releases the record whose destroy is the
reaper's only job (F-TCB-1-5). `SYS_TCB_BIND_THREAD`'s inner tid
re-verify inside the CAP_SPACE hold (`mod.rs:1618-1621`) and the
REVOKE re-bind gate (`:1624`) are the pattern the stale probes should
copy — the class is known and fixed *there*, absent everywhere else.

### Lifecycle state machine — findings-filed (F-TCB-1-2, F-TCB-1-3)

Transitions verified: `alloc_slot` installs `reserved_placeholder`
(tid=0, gen=0 — invisible to `thread_idx_by_tid` and unmatchable by
every consume gate) then the creator overwrites under the same slot
lock; `create_managed_user_thread` leaves `Inactive`;
`configure_user_thread` rewrites context/vspace/cspace and *forces*
`Inactive`; `start_thread` admits `Inactive`/`Suspended`;
`block_current` preserves a `Suspended` mark; `suspend_thread` refuses
the pre-block window (`q.current` gate); `resume_thread` requires
`Suspended` + `q.current != idx`; `pick_next_inner` selects `Ready &&
!is_migrating`; `delete_thread` refuses `switch_out_pending`/
`q.current`/`active_vcpu`/`Running` with the `was_dying ||
pending_exit_committed` conditional restores; the reaper drives
destroy-then-delete. The gaps: the Inactive clobber is unconditional
(F-TCB-1-2); no transition or the pick itself consults `dying`
(F-TCB-1-3); and delete has no `is_migrating` arm (F-TCB-1-1's
producer hole).

### Generation discipline — findings-filed (F-TCB-1-1, F-TCB-1-4)

`generation` is written exactly once (`tcb.rs:470`, `NEXT_GENERATION`
fetch_add from 1 — a fresh occupant can never alias a dead one).
`vspace_generation` is re-salted at every binding site (`:1672`,
`:1768`, `:3414`, `tcb.rs:562`/`:576`) and every consumer is
gen-exact (`vspace_is_registered_at`/`vspace_registration_state_at`
— the `generation == 0` leg is the documented phys-keyed posture for
untracked roots). `migration_generation` is the one counter that is
per-TCB (resets at `:539`) and its consumer omits the slot generation
(F-TCB-1-1); the occupancy probes omit it entirely (F-TCB-1-4).

### `dying`/`pending_exit` post-fix census — findings-filed (write census conformant; F-TCB-1-3/-1-5 are the residual class)

The entire production write census is five sites: the delete mark
(`:3674`), the three conditional restores
(`:3737`/`:3747`/`:3757` — `entry.tcb.dying = was_dying ||
pending_exit_committed(thread_idx)` verbatim), and the exit mark
inside `mark_dying_commit_pending_exit` (`:4140`) — whose commit flip
rides the same THREADS hold. Zero `tcb.dying = false` anywhere; the
`*.dying =` writes in `cap/space.rs`/`vm.rs` are on `vcpu.latch`, a
different object. Every reader sits under its correct hold (endpoint
`prepare_waiter`, pop gates, the `:1371`/`:1378` PI arms, the reaper's
`:4366`). What remains broken is not the write discipline but the two
edges that never consult the mark at all (F-TCB-1-3) and the release
that ignores commit state (F-TCB-1-5).

### Migration — findings-filed (F-TCB-1-1, F-TCB-1-7)

`begin_remote_migration` refuses re-entry (`:1154`), bumps the
per-TCB `migration_generation` (`:1157`), stamps deadline + destination,
and the staged publish fires only after save-completion
(`:4317-4341` — the F-21-2-1 ordering holds). Rollback cancels a
still-staged message and destination-side staleness handles an
already-published one — *for the same occupant*: sequences are
monotone per TCB so a stale message can never collide within one
incarnation. The hole is the slot-recycle boundary — the counter
resets and the drain tuple lacks the slot generation (F-TCB-1-1),
and neither migrate door nor drain consults `affinity_mask`
(F-TCB-1-7).

### Cap lifetime, `syscall_frame`, `fpu_owner` — conformant

`fault_handler`/`pending_ipc` die with the slot and re-resolve
generation-exact at use (stale cap ≡ no-handler, `interrupts.rs:756`);
`syscall_frame` is stamped every dispatch and revalidated
gen+state on every consume; `fpu_owner` dies with the occupant on
every core and remote saves refuse fail-closed. The loader handoff is
conformant (A-TCB-1-9 names the boot-only `.expect` panic).

### unsafe census + hold discipline — conformant

248/144,763/559/133 whole-tree; in-scope unsafe is register/stack asm,
the `LAST_SWITCHED_OUT` raw-static, the `active_vcpu` `&'static`
escape, and the scope-clear-TS `fpu_save` — each justified. The
declared CAP_SPACE → CORE_QUEUES → THREADS order holds at every site
censused; `remove_thread_from_ipc_queues` is always called at zero
scheduler holds (the post-hold unlink pattern in `suspend_thread`
`:3110-3114` is the canonical shape); `PENDING_EXIT_VSPACES` nests
under THREADS as a leaf by contract.

## Findings

#### F-TCB-1-1 (M) — the migration mailbox has no slot-generation discipline: `drain_push_mailbox`'s revalidation tuple omits `tcb.generation` while `delete_thread` lacks an `is_migrating` gate — a stranded message delivers the *recycled* occupant to a foreign CPU

**surface:** migration — `kernel/src/sched/scheduler.rs`
(`:1079-1114` `enqueue_remote_ready`, `:1119-1193`
`begin_remote_migration`, `:1197-1308` rollbacks, `:1495-1582`
`drain_push_mailbox`, `:4317-4341` staged publish, `:3640-3931`
`delete_thread`), `kernel/src/sched/placement.rs` `:215-273`,
`kernel/src/sched/tcb.rs` `:414`/`:539`

**stream:** `SYS_TCB_MIGRATE` (37) → `migrate_thread_core` /
`request_current_thread_migration`; `SYS_SET_AFFINITY`'s
invalid-current-cpu arm (`:3191-3252`); `SYS_TCB_DELETE` (20) →
`delete_thread`; the staged self-migration publish in
`clear_last_switched_out`

**reach:** any domain holding a `Policy` cap with WRITE (the migrate
door) or a bound `Tcb` WRITE cap within the target's root (delete,
affinity) — on the multi-core build (`r01c2-smp-migration` machinery
is the production shape; the mailbox path is unconditional where
SMP queues exist).

**bound analysis:** the revalidation tuple that must distinguish a
live occupant from a recycled index never reads the field that does:

- Producer: `begin_remote_migration` refuses `is_migrating` re-entry
  (`:1154`), bumps `entry.tcb.migration_generation.wrapping_add(1)`
  (`:1157`), and stamps `message.sequence = (tcb_id << 32) |
  local_seq` (`placement.rs` `for_tcb`). The counter is *per-TCB* —
  `new_internal` re-initializes `migration_generation: 0` at `:539`,
  so a recycled occupant's monotone restarts at zero and re-traverses
  every sequence number the dead occupant ever emitted.
- Consumer: `drain_push_mailbox` (`:1516-1543`) validates
  `entry.tcb.assigned_cpu == message.source_cpu`,
  `state == ThreadState::Ready`, `entry.tcb.is_migrating`,
  `entry.tcb.migration_sequence == message.sequence`, and
  `message.destination_cpu == cpu` — the slot `generation` the TCB
  carries for exactly this purpose (`tcb.rs:417`) is absent.
- Stranding edge: `delete_thread`'s authoritative gate list
  (`switch_out_pending`/`q.current` `:3736`, `active_vcpu` `:3746`,
  `Running` `:3754`) has no `is_migrating` arm — a `Ready &&
  is_migrating` thread sits in *no* ready queue (removed at
  `:1245`/`:3325`, awaiting mailbox delivery), so the `Ready` arm's
  `remove_from_ready_queues_inner` is a no-op and the erase
  (`*thread = None` `:3806`) lands cleanly, leaving the message in
  `PUSH_MAILBOXES[destination]` until that cpu's next schedule pass.
- No backstop: the rollbacks clear `is_migrating`/sequence for the
  *live* occupant (`:1196-1228`, `:1274-1284`) but a mailbox entry
  survives them; `enqueue_remote_ready`'s bounded-queue refusal
  (`:1094`) is the only drop path.

**severity + trigger sketch:** **major.** Chain: occupant A at idx I
on cpu S is migrated S→D (gen counter reaches k, message M queued in
`PUSH_MAILBOXES[D]`); A is deleted (no `is_migrating` gate → erase);
slot I is recycled into occupant B (assigned_cpu S — a fresh spawn or
configure default); B requests or is migrated S→D′ while
`migration_generation` reaches k again (first migration suffices if
the stale `local_seq` was k=1); D drains M: `assigned_cpu == S` ✓,
`Ready` ✓, `is_migrating` ✓, `migration_sequence == k` ✓ — delivery
fires: `entry.tcb.assigned_cpu = D`, `is_migrating = false`,
`migration_sequence = 0`, and B is pushed onto **D's** ready queue.
B now executes on a CPU nobody requested — outside its own
`affinity_mask` possibly (never consulted in the drain, F-TCB-1-7) —
while B's genuine D′ message is refused (sequence was zeroed), leaving
B's placement and every (idx → cpu) record in disagreement. A queued
stale message need only survive until the recycled occupant is
mid-migration — mailbox depth is 8 and drains are FIFO, so a burst of
traffic widens the window materially. Placement integrity is the load
the whole two-core discipline rests on; this crosses it.

**owner suggestion:** stamp the slot `generation` into
`MigrationMessage` (or the mailbox entry) and revalidate
`entry.tcb.generation == message.generation` inside the drain's held
guard; add `is_migrating` to `delete_thread`'s gate list with the same
`was_dying || pending_exit_committed` conditional-restore refuse
shape; refuse `dying` in the drain for symmetry. Audit lane does not
fix.

#### F-TCB-1-2 (M) — `configure_user_thread` forces `state = Inactive` from every non-Running state: a bound-cap CONFIGURE on a live thread orphans ready-queue nodes and leaks IPC-wait residue

**surface:** lifecycle state machine + lifecycle doors —
`kernel/src/sched/scheduler.rs:3387-3439`
(`configure_user_thread`), `kernel/src/syscall/mod.rs:1803-2054`
(`SYS_TCB_CONFIGURE` arm — no state gate anywhere in the arm)

**stream:** `SYS_TCB_CONFIGURE` (17) — plus the spawn door's configure
leg on the same helper

**reach:** any domain holding a bound `Tcb` cap with WRITE for the
target within its own cspace root (or any root with REVOKE) — the
ordinary same-domain authority — against a target in `Ready`,
`BlockedOnSend`/`BlockedOnReceive`/`BlockedOnNotification`/
`BlockedOnException`, `Suspended`, or `Faulted`. Only `Running` is
refused (`:3398`).

**bound analysis:** the transition that must be limited to the
pre-start window is unconditional:

- `configure_user_thread` rewrites `switch_ctx`, `tcb.context`,
  `vspace_root` (+ re-salted `vspace_generation`), `cspace_root`,
  then writes `entry_slot.tcb.state = ThreadState::Inactive`
  (`:3419`) with no gate but `== Running`.
- A `Ready` target stays linked: `prev_ready`/`next_ready`/
  `ready_pri`/`ready_count` remain live on the queue, but
  `pick_next_inner`'s runnable tuple (`:1843` — `Ready &&
  !is_migrating`) can never select a now-`Inactive` node — the node
  is **orphaned in place**: `ready_count` stays inflated, the chain's
  tail cursor may point at it, and every pick of that level scans a
  permanently-unrunnable node until `start_thread` re-pushes (the
  remove-then-push splices the tail — partial self-heal) or
  `delete_thread`'s Ready-arm unlink runs.
- A `BlockedOn*` target keeps `blocked_on`/`prev_blocked`/
  `next_blocked` bound to its endpoint/notification — pops shed it on
  the state gates, but the wait-queue link persists until a pop or
  `remove_thread_from_ipc_queues` runs, and an `ipc_wait_cancelled`
  flag armed by a prior suspend (`:3086-3088`) survives into the new
  lifecycle: the re-started thread's next consume returns a spurious
  `SYS_ERR_IPC_CANCELLED`.
- A `Suspended`/`Faulted` target is likewise clobbered to `Inactive`
  — a suspension or a fault park is silently erased.

**severity + trigger sketch:** **major.** The scheduler's
`ready_count` ↔ chain-membership invariant is the same class
F-SCH-1-1's `ready_pri` fix guarded — here it is reachable from an
ordinary WRITE cap with one door call, no timing needed: a
Ready-queued sibling's own manager can orphan the node, inflate
`ready_count` permanently, and wedge the level's tail cursor. The
blocked-thread arm's stale-cancel leak adds a second, independent
contract violation.

**owner suggestion:** gate `configure_user_thread` to
`state == Inactive` (or the documented re-configure window) — refuse
Ready/Blocked/Faulted/Suspended typed; the intended
create→configure→start sequence is unaffected. Audit lane does not
fix.

#### F-TCB-1-3 (M) — no `dying` gate on any re-admission path or in `pick_next_inner`: a marked thread can be re-queued and dispatched mid-teardown (the zombie class)

**surface:** `dying`/`pending_exit` census + lifecycle state machine —
`kernel/src/sched/scheduler.rs` (`start_thread` `:3442-3478`,
`resume_thread` `:3124-3158`, `unblock_thread` `:2828-2883`,
`pick_next_inner` `:1843`, rollback re-push `:1245`/`:1305`,
`reap_exited_thread` `:4184-4217`, `mark_dying_commit_pending_exit`
`:4137`), `kernel/src/syscall/mod.rs` `:2055-2097` (START arm)

**stream:** `SYS_PROCESS_EXIT` (self-exit) → mark→reap window;
`SYS_TCB_START` (18) / `SYS_TCB_RESUME` (16) / `SYS_TCB_SUSPEND`
(15); delivery `unblock_thread` legs

**reach:** the exiting thread is marked `dying && Inactive` by its own
`SYS_PROCESS_EXIT`; the re-admission actor needs a surviving bound
`Tcb` cap with WRITE — the exiting CSpace is already destroyed
(`mod.rs:1364`), so same-root caps die with it and the actor is a
cross-root manager holding REVOKE (the domain-manager posture the
isolation rule is built for).

**bound analysis:** the mark's consume side never exists:

- `start_thread` (`:3442-3478`) gates only `context.rip != 0` and
  `state ∈ {Inactive, Suspended}` — no `dying` read — then
  `state = Ready` + `push_ready_back_inner`.
- `resume_thread` (`:3124-3158`) requires `Suspended` and
  `q.current != idx` — no `dying` read.
- `unblock_thread` (`:2828-2883`) moves `BlockedOn*` → `Ready` + push
  — no `dying` read (a delivery committed to a marked thread legally
  reaches it: the commit gates check gen+state+`!ipc_timed_out`,
  not `dying`).
- `pick_next_inner`'s runnable tuple (`:1843`) is `Ready &&
  !is_migrating` — no `!dying` — so a re-queued marked thread is
  dispatched like any other.
- The deadline-rollback sweep (`:1269-1308`) and rollback re-push
  re-queue `Ready && is_migrating` without a `dying` consult either.

**severity + trigger sketch:** **major.** Window: `SYS_PROCESS_EXIT`
marks+commits then `block_current(Inactive)` parks the thread; the
record rides until the next `clear_last_switched_out` sweep on some
cpu. A REVOKE-holding manager's `SYS_TCB_START` inside the window
flips the zombie `Ready` and pushes it; `pick_next_inner` dispatches
it — `do_switch_inner` marks `Running` + `q.current` (`:2048-2067`)
and the thread executes user code on a half-torn process: its CSpace
is destroyed, its VSpace is the reaper's live target. Two teeth: (a)
the reaper's `destroy_vspace` refuses while the root is CR3-active on
the zombie's cpu (`:4199-4208`) — the teardown is *pinned* while the
zombie keeps running (a running zombie defeats process exit
indefinitely); (b) if the zombie is merely queued on a sibling cpu
when `destroy_vspace` succeeds, the destroy→delete gap (`:4199` →
`:4213`) admits a concurrent pick whose `switch_to` loads the freed
PML4 root — the freed-page-table CR3 shape, UAF-class. Both teeth need
the narrow window; the class itself — re-admission of a marked thread
— is structural.

**owner suggestion:** add `!entry.tcb.dying` to `pick_next_inner`'s
runnable tuple (the mark is the scheduler's own non-runnable signal —
one conjunct), and refuse `dying` in `start_thread`/`resume_thread`/
`unblock_thread` and the rollback re-push arms. Audit lane does not
fix.

#### F-TCB-1-4 (m) — door-side index probes are occupancy-only: `bound_tcb_thread_idx` and `thread_idx_by_tid` resolve identity to a bare index, then act under a later hold

**surface:** lifecycle doors + generation discipline —
`kernel/src/syscall/helpers.rs:321-335` (`bound_tcb_thread_idx`),
`kernel/src/sched/scheduler.rs:1820-1832` (`thread_idx_by_tid`),
`kernel/src/syscall/mod.rs:5088-5097` (`SYS_TCB_MIGRATE`),
`kernel/src/cap/space.rs:8051-8093` (the bound-object census + the
idx-keyed `unbind_tcb_object_if_bound_to` `:8075-8082`)

**stream:** every bound-target `SYS_TCB_*` door (DELETE, SUSPEND,
RESUME, CONFIGURE, START, SET_PRIORITY, SET_FAULT_HANDLER,
FAULT_GET_SNAPSHOT, FAULT_REPLY, SET_AFFINITY) plus `SYS_TCB_MIGRATE`
(37) — the `thread_idx_by_tid` consumer with no in-hold re-verify

**reach:** any holder of a bound `Tcb` cap (or `Policy` WRITE for the
migrate door); the consequence is confined by
`ensure_tcb_target_isolation` to same-root/REVOKE actors — i.e.
within-domain self-harm, not a privilege boundary.

**bound analysis:** the probes prove occupancy, not identity:

- `bound_tcb_thread_idx` (`helpers.rs:321-335`) reads the object's
  `bound_thread_idx` under CAP_SPACE, then probes
  `scheduler::with_tcb_mut(idx, |_| ()).is_some()` — `Some` means only
  "some entry occupies the slot". Between the two holds — and between
  the probe and the door's own later holds — the index can erase and
  recycle: the door then operates on the replacement occupant.
- The object's stored `bound_thread_idx` itself goes stale from the
  erase (`*thread = None` `scheduler.rs:3806`) until
  `unbind_all_tcb_objects_bound_to` (`:3843`) sweeps — and the sweep
  is idx-keyed: a *fresh* same-idx bind landing inside the window is
  over-cleared by `unbind_tcb_object_if_bound_to` `:8075-8082`.
- `SYS_TCB_MIGRATE` resolves `thread_idx_by_tid(target_tid)`
  (`mod.rs:5088`) then calls `migrate_thread_core`, which locks the
  slot later — no tid/generation re-verify inside the final hold.
  Contrast `SYS_TCB_BIND_THREAD` `:1618-1621`, which re-verifies
  `tid` inside CAP_SPACE precisely because the slot may have recycled
  — the fix's shape already exists; it is applied to only one door.

**severity + trigger sketch:** **minor.** A racing `SYS_TCB_DELETE` +
`SYS_TCB_CREATE` makes a bound-cap door act on the wrong live thread
— `SYS_TCB_DELETE` deletes an innocent fresh spawn inside the
caller's own domain, `SYS_TCB_SUSPEND` suspends it,
`SYS_TCB_MIGRATE` moves it. Confined to the caller's own root (or
REVOKE) by the isolation gate, so the privilege consequence is nil —
the defect is the bound-cap contract observably breaking ("this cap
governs that thread") under a reachable interleave.

**owner suggestion:** bind identity inside the final hold — record
the target's `tid`/`generation` at bind time (or carry it through the
probe) and compare it under the same THREADS lock that performs the
mutation; apply the `SYS_TCB_BIND_THREAD` re-verify pattern to every
bound-door arm and to `thread_idx_by_tid`'s consumers. Audit lane
does not fix.

#### F-TCB-1-5 (m) — a `SYS_TCB_DELETE` racing a committed pending exit releases the record before the reaper runs: the exited process's VSpace leaks permanently

**surface:** `dying`/`pending_exit` census —
`kernel/src/sched/scheduler.rs:4118-4125`
(`release_pending_exit` — unconditional, commit-agnostic),
`:3835` (delete's call site), `:4184-4217` (the reaper is the only
`destroy_vspace` caller for the record),
`kernel/src/syscall/mod.rs:1311-1386` (the exit sequence)

**stream:** `SYS_PROCESS_EXIT` (records, commits, parks) ×
`SYS_TCB_DELETE` (20) on the exiting thread

**reach:** a cross-root REVOKE cap on the exiting thread (its own
CSpace is already destroyed — only a manager cap survives), landing
between `mark_dying_commit_pending_exit`/`block_current` and the
reaper's sweep.

**bound analysis:** the teardown split hands the VSpace destroy to a
record the racing delete discards:

- `SYS_PROCESS_EXIT`: `record_pending_exit` (:1355 — gen-exact
  `vspace_generation` captured), `destroy_cspace` (:1364),
  `mark_dying_commit_pending_exit` (:1381 — mark+commit under one
  THREADS hold), `block_current(Inactive)` (:1383). The VSpace
  destroy itself is deferred to `reap_exited_thread`.
- A `SYS_TCB_DELETE` on the now-`dying && Inactive` thread passes
  every gate (not current, not pending, not running, not vcpu) →
  erase → `release_pending_exit` (`:3835`) clears the record —
  committed or not, the release never consults `slot.3`.
- The reaper's `ready` probe (`:4366`) then sees the slot empty (or
  the record absent) → `reap_exited_thread` finds nothing →
  `destroy_vspace(vspace, gen)` never runs → the whole exited
  process's PML4 chain plus every mapped user frame leaks
  permanently — the `CREATED_VSPACES` record stays `Registered` and
  nothing else tears it down.

**severity + trigger sketch:** **minor.** Bounded-but-unrecoverable
kernel memory leak — an entire VSpace incarnation per raced exit —
repeatable by a manager that deletes exiting children; the window is
the mark→sweep interval (one scheduling cycle class). Resource-leak
denial-of-service, not corruption.

**owner suggestion:** on the erase path, leave a *committed* record
for the reaper (or have `delete_thread` perform the gen-exact
`destroy_vspace` consult inline before releasing); the speculative
(uncommitted) release is correct as-is. Audit lane does not fix.

#### F-TCB-1-6 (m) — PI donation records are idx-keyed without generation: a dead donor's boost persists on other peers, and a recycled index grafts or strips fresh records

**surface:** the TCB object + delete-vs-everything —
`kernel/src/sched/scheduler.rs:1365-1431` (`pi_offer_chain`/
`pi_release_at`), `:1450-1484` (`pi_move_donation`/
`pi_release_donation`), `:3779`/`:3852` (delete's sole release —
`pi_donated_to` only), `kernel/src/ipc/endpoint.rs:44`/`:85-89`/
`:592-857` (`pi_counterpart` + per-pop clears)

**stream:** the `pi-inheritance` donation machinery — feature-gated,
non-default profile

**reach:** reachable only under `pi-inheritance` builds; the IPC paths
that publish donation edges are the ordinary send/reply/link legs.

**bound analysis:** the donation records name the index, not the
incarnation:

- `donated_by` (on the recipient) and `pi_donated_to` (on the donor)
  and `pi_counterpart` (on the endpoint) all store bare `usize`.
  `apply_release(record, donor_idx)` and `apply_offer` key on that
  raw index — no generation anywhere in the PI record family.
- `delete_thread` captures and releases only the dying thread's own
  `pi_donated_to` link (`:3779` → `:3852`). Records naming the dead
  donor on *other* peers persist wherever the 4-hop
  `pi_offer_chain`/`hops_done` bound truncated propagation — a dead
  donor's boost stays pinned.
- On recycle: `apply_release(dead_idx)` against a peer carrying a
  *fresh* record from the new occupant of the same index strips that
  record (over-clear → lost boost), and `pi_move_donation`'s offer
  side can write a new record into the recycled occupant's
  `donated_by` — a dead thread's donation grafted onto an unrelated
  live one.

**severity + trigger sketch:** **minor.** Stale or misattributed
effective-priority boosts — correctness only, feature-gated; no
memory-safety or cross-domain class.

**owner suggestion:** carry `(idx, generation)` in donation records,
or sweep every peer's `donated_by` on delete — matching the
slot-reuse discipline the IPC commit gates already implement. Audit
lane does not fix.

#### F-TCB-1-7 (m) — the migrate path never consults `affinity_mask`: `migrate_thread_core` and `drain_push_mailbox` place a thread outside its own mask, leaving mask and placement incoherent

**surface:** migration — `kernel/src/sched/scheduler.rs`
(`migrate_thread_core` `:3296-3336`, `drain_push_mailbox`
`:1495-1582`, `request_current_thread_migration` `:3365-3375`,
`set_affinity` `:3163-3293`, steal filter `:4580`),
`kernel/src/syscall/mod.rs:5045-5106` (`SYS_TCB_MIGRATE` door)

**stream:** `SYS_TCB_MIGRATE` (37) vs `SYS_SET_AFFINITY`; the drain
consume on every destination cpu

**reach:** `SYS_TCB_MIGRATE` needs `Policy` WRITE — the management
authority that plausibly *should* override a mask; the finding is
that nothing else agrees with that override: the mask is left behind.

**bound analysis:** the two migration doors disagree, and the consumer
is mask-blind:

- `request_current_thread_migration` refuses a target outside
  `affinity_mask` (`:3374` — `affinity_mask & (1<<target_cpu) == 0` →
  refuse); `migrate_thread_core` performs the identical placement with
  no mask read at all (`:3296-3336`).
- `drain_push_mailbox` applies `entry.tcb.assigned_cpu = cpu`
  (`:1533`) with no mask consult — the delivery side has no opinion
  on affinity whatsoever.
- The mask is only a filter: the steal path consults it (`:4580` —
  `affinity_mask & (1<<thief_cpu)`) but nothing re-derives or repairs
  placement vs mask — a thread migrated outside its mask sits there
  permanently, unstealable, with `affinity_mask` reporting a lie.

**severity + trigger sketch:** **minor.** Placement/mask
incoherence: `SYS_TCB_MIGRATE` a masked thread to an unmasked cpu —
it runs there while its mask says it may not; a later affinity read
or steal decision treats the mask as authoritative and never touches
the misplaced thread. Correctness/liveness smell, not safety — but
the same mask-blind drain is what lets F-TCB-1-1's stale delivery
land on an unmasked core.

**owner suggestion:** pick the contract: either the migrate door
updates `affinity_mask` to include the target (management authority
made explicit), or door + drain re-validate the mask and refuse —
either way, stop leaving `assigned_cpu` and `affinity_mask` in silent
disagreement. Audit lane does not fix.

## Notes (A-TCB-1)

- **A-TCB-1-1 (n)** — `suspend_thread`'s Ready arm (`:3050-3054`) and
  `set_affinity`'s non-Ready arm (`:3266-3282`) lack `is_migrating`
  gates: suspending a mid-migration thread strands the mailbox message
  (the drain refuses it on `state != Ready`) and latches `is_migrating`
  until the deadline-rollback sweep restores it on resume; affinity's
  direct `assigned_cpu` write under an in-flight migration diverges
  the drain's `assigned_cpu == source` check → refusal → rollback.
  Convoluted but self-recovering — no corruption.
- **A-TCB-1-2 (n)** — the #NM handler's `with_tcb_mut(last_owner_idx)`
  probe (`interrupts.rs:189-191`) is occupancy-only: a recycled owner
  index would write foreign live registers into the new occupant's
  `fpu_state`. Inert by construction — a fresh occupant's
  `fpu_init == false` takes the `fninit` path and never restores the
  field, `q.fpu_owner` is then overwritten with `current_idx`, and
  delete sweeps `fpu_owner` on every core (`:3820-3825`).
- **A-TCB-1-3 (n)** — `enter_vcpu_run`'s `unsafe` `&'static` escape of
  `entry.tcb.active_vcpu` (`:1804-1814`) is justified by the delete-gate
  contract (a slot never recycles while `active_vcpu` is nonzero);
  registered as the surface's one non-asm unsafe.
- **A-TCB-1-4 (n)** — `LAST_SWITCHED_OUT` (`:4288-4308`) is consumed
  atomically — both arms clear the record before touching the entry —
  and the `switch_out_pending` clear is owner-scoped
  (`== Some(cpu)` at `:4302`), so a migrated thread's flag is never
  cleared by the wrong cpu. The recycled-index hazard is closed.
- **A-TCB-1-5 (n)** — the `dying`/`pending_exit` write census stands
  exactly at five production sites (`:3674` mark,
  `:3737`/`:3747`/`:3757` conditional restores, `:4140` exit mark),
  zero `dying = false`, mark+commit under one THREADS hold
  (`:4137-4148`) — the i1-corr2/i2-corr discipline is intact.
- **A-TCB-1-6 (n)** — IPC timer-queue stale events are closed by the
  per-core monotone `ipc_wait_seq` + `ipc_deadline` tuple
  (`timer_event_live` `:2487`): a recycled slot's 0/0 can never match,
  and a fresh wait's seq is always past any stale event's —
  generation-free staleness discipline that works.
- **A-TCB-1-7 (n)** — `syscall_frame` is stamped every dispatch
  (`mod.rs:44`, fastpath `:492`/`:643`/`:722`), consumed under
  gen+state revalidation (`:3481-3504`, `:3889-3940`,
  `:3957-4024`), dies with the TCB, re-inits at 0 per occupant; the
  only non-dispatch writer is the self-test (`:7264`).
- **A-TCB-1-8 (n)** — `fault_handler` re-resolves generation-exact at
  every use (`with_endpoint_mut` `interrupts.rs:680`); a revoked or
  recycled endpoint cap is inert and parks the faulted thread exactly
  as "no handler" does (`:756` — F-ARCH-REV-1-3 parity). The stored
  cap dies with the TCB; `pending_ipc` likewise.
- **A-TCB-1-9 (n)** — `create_user_thread` panics on slot exhaustion
  (`alloc_slot().expect`, `:1702`) — loader/component-spawn path only;
  the door path `create_managed_user_thread` returns `Err` properly.
  Boot-time DoS surface, unreachable post-boot.
- **A-TCB-1-10 (n)** — `PENDING_EXIT_VSPACES`/`reap_exited_thread` is
  conformant: the record carries `vspace_generation` (`:4101-4106`),
  the destroy is gen-exact (`:4199`), the `ready` probe re-reads the
  record under the table lock, and release is idx-scoped.
- **A-TCB-1-11 (n)** — unsafe census: `tcb.rs` 0, `placement.rs` 0,
  `loader/mod.rs` 4 (boot-time pointer writes, single-threaded),
  `scheduler.rs` 20 (`KERNEL_STACKS` derives `:74`/`:81`, cr3 reads
  `:269`/`:410`, IPI sends `:1101`/`:2868`/`:3272`/`:4007`,
  scope-clear-TS `fpu_save` `:4044-4052`, `LAST_SWITCHED_OUT` `:4288`,
  wrmsr GS_BASE `:4465`, cli/sti/pushfq `:4523-4543`, `switch_to`
  `:4514`) — each justified; CAP_SPACE → CORE_QUEUES → THREADS holds
  at every censused site.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| TCB object — every field's writers and their holds | mechanical `entry.tcb.<field> =` census (73 `state` … 1 `allowed_io_ranges`), each family mapped to its hold | `findings-filed` — F-TCB-1-6, F-TCB-1-7; producer census exact: `generation` ×1, `migration_generation` ×1, `vspace_generation` ×4, `dying` ×5 |
| lifecycle doors — cap checks, retyping, slot allocate/recycle | every `SYS_TCB_*`/`SYS_PROCESS_EXIT`/`SYS_SET_AFFINITY`/`SYS_THREAD_*` arm end-to-end + `helpers.rs` probes + `space.rs` TCB-object registry arms | `findings-filed` — F-TCB-1-2, F-TCB-1-4, F-TCB-1-5; cap-check pattern uniform; BIND_THREAD's in-hold tid re-verify is the model the other arms lack |
| lifecycle census — transition ordering invariants | create→configure→bind→block→wake→suspend→migrate→delete→recycle, each transition's preconditions vs reachable states | `findings-filed` — F-TCB-1-2 (configure on live states), F-TCB-1-3 (re-admission of marked threads) |
| slot-reuse class — every stored idx without its generation | queue nodes, pending records, IPC pairing, fault-forward, mailbox, `fpu_owner`, `LAST_SWITCHED_OUT`, `PENDING_EXIT_VSPACES`, bound objects, `thread_idx_by_tid` consumers, PI records | `findings-filed` — F-TCB-1-1, F-TCB-1-4, F-TCB-1-6; queue nodes/`fpu_owner`/`LAST_SWITCHED_OUT`/timer events/pending-exit records verified closed |
| `dying`/`pending_exit` post-fix census | all five write sites + commit shape + every reader's hold | `findings-filed` — write discipline intact (A-TCB-1-5); the residual class is re-admission (F-TCB-1-3) and the racing-delete release (F-TCB-1-5) |
| `pending_ipc`/`fault_handler` cap lifetime | stored-cap re-resolve per use, revoke/death parity, consume gates | `conformant` — stale ≡ no-handler; both fields die with the slot |
| `syscall_frame` validity | stamp sites ×4, consume revalidation legs, recycle re-init | `conformant` |
| `fpu_owner` lifecycle | migrate/affinity pre-flush, #NM owner protocol, delete sweep, remote refuse | `conformant` — A-TCB-1-2 names the inert occupancy probe |
| loader TCB handoff | `spawn_user_process`, `create_user_thread`, `reserved_placeholder`, DDENV arg0 | `conformant` — A-TCB-1-9 names the boot-only `.expect` |
| migration — producers/consumers/mailbox/two-core class | `begin_remote_migration`, rollbacks, deadline sweep, `drain_push_mailbox`, staged publish, `placement.rs` checksum | `findings-filed` — F-TCB-1-1, F-TCB-1-7; A-TCB-1-1 names suspend/affinity mid-migration transitions |
| unsafe census + hold discipline | all 20 in-scope unsafe sites; every CAP_SPACE/THREADS/CORE_QUEUES nest | `conformant` |

## D. Reproduction notes

Source-traceable chains only — this lane is read-only. The four
reachable-by-door classes:

- F-TCB-1-2 needs no race: `SYS_TCB_CREATE` a thread, `SYS_TCB_START`
  it (now `Ready`-queued), then `SYS_TCB_CONFIGURE` on the same bound
  cap — the node orphans in place and `ready_count` inflates by one,
  permanently.
- F-TCB-1-3's zombie needs the mark→sweep window: `SYS_PROCESS_EXIT`
  on the victim, then a cross-root REVOKE cap's `SYS_TCB_START` before
  the next `clear_last_switched_out` — observable as a Running thread
  whose CSpace is gone and whose `reap_exited_thread` keeps refusing.
- F-TCB-1-1 needs the full recycle+sequence-collision chain (delete a
  mid-migration thread; recycle the slot; reach the same
  `migration_generation` count while in-flight) — narrow but
  structurally reachable through lawful doors.
- F-TCB-1-5 needs the same mark→sweep window with `SYS_TCB_DELETE`
  instead of START — observable as a `Registered` VSpace record with
  no live thread and no destroy.

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-TCB-1-1 | M | migration mailbox lacks slot `generation` in its drain tuple + `delete_thread` lacks an `is_migrating` gate — stranded stale message delivers the recycled occupant to a foreign CPU (per-TCB `migration_generation` resets to 0 on recycle) |
| F-TCB-1-2 | M | `configure_user_thread` forces `state = Inactive` for every non-Running target — ready-queue orphans + inflated `ready_count` + IPC wait-link residue + stale `ipc_wait_cancelled` leak |
| F-TCB-1-3 | M | no `dying` gate in `start_thread`/`resume_thread`/`unblock_thread`/rollback re-push/`pick_next_inner` — a marked thread re-enters the ready queue and can be dispatched mid-teardown (freed-PML4 CR3 in the destroy→delete gap; pinned teardown while running) |
| F-TCB-1-4 | m | `bound_tcb_thread_idx` + `thread_idx_by_tid` (MIGRATE) probes prove occupancy, not identity — erase→recycle between probe and use makes bound doors act on the wrong live thread (same-root/REVOKE confined) |
| F-TCB-1-5 | m | racing `SYS_TCB_DELETE` on a committed pending-exit thread releases the record → `destroy_vspace` never runs → the whole exited VSpace leaks permanently |
| F-TCB-1-6 | m | PI donation records (`donated_by`/`pi_donated_to`/`pi_counterpart`) idx-keyed without generation — dead-donor boost persists; recycled idx grafts/strips records (feature `pi-inheritance`) |
| F-TCB-1-7 | m | `migrate_thread_core`/`drain_push_mailbox` never consult `affinity_mask` — placement lands outside the mask and the mask is never updated |
| A-TCB-1-1..11 | n | suspend/affinity vs `is_migrating` self-recovering transitions; inert #NM occupancy probe; `active_vcpu` escape justified; `LAST_SWITCHED_OUT` consumed atomically; the `dying` write census intact (5 sites, 0 `=false`); timer-event staleness closed; `syscall_frame`/`fault_handler`/pending-exit chain conformant; boot-only `alloc_slot().expect`; unsafe census clean |

## F. Context register

- Prior fixes verified in place, not re-reported: the i1-corr2/i2-corr
  `was_dying || pending_exit_committed` conditional restores (all
  three sites verbatim); the committed-flag indivisibility
  (`mark_dying_commit_pending_exit` under one THREADS hold);
  `switch_out_pending` + `q.current` + `active_vcpu` + `Running`
  delete gates; `remove_thread_from_ipc_queues` called at zero
  scheduler holds (CAP_SPACE never nests under CQ+THREADS);
  `ipc_wait_seq` monotone wait-instance keying; `commit_pending_ipc`/
  `commit_reply_link`/`pair_pending_call`/reply-leg gen+state
  revalidations; `purge_ipc_waiter`'s `(blocked_on, ipc_block_seq)`
  identity pair; `push_ready_back_inner`'s remove-before-push dedupe;
  `do_switch_inner`'s two-lock ordered take + migrated re-pick to
  idle; `SYS_TCB_BIND_THREAD`'s in-hold tid re-verify + REVOKE re-bind
  gate; `SYS_TCB_CREATE`'s double bind-check + delete-on-fail; the
  process-exit sibling gate (`process_exit_shared_sibling_gate`
  deletes every shared-root sibling before the CSpace destroy);
  `fpu_owner` cleared on every core at delete; `fault_handler` stale
  cap ≡ no-handler; `vspace_generation` gen-exact consults; the
  reaper's record→destroy→delete ordering.
- Held carries: none — every finding is actionable inside
  `kernel/src/` (drain-tuple + delete gate, the configure state gate,
  the `dying` re-admission gates, the identity probes, the release's
  commit consult, the PI record keying, the mask consult).
- Threat posture: the commissioned adversary is any ring-3 domain
  holding `Tcb`/`Policy` caps — same-root WRITE for the bound doors,
  cross-root REVOKE for the zombie/delete-vs-exit windows, `Policy`
  WRITE for migrate. F-TCB-1-1/-1-3's windows are reachable with
  ordinary capability authority and ordinary scheduler timing.
- TCG-only evidence; never claim hardware. Findings are source-traced
  chains; the SMP legs are the r01c2 machinery's production shape.

## G. Gaps

- **No mailbox/SMP host harness** — `drain_push_mailbox`,
  `begin_remote_migration`, and the staged publish are exercised only
  on the TCG/r01c2 feature path; the stale-delivery chain is
  source-verified but no host test drives a slot-recycle mid-mailbox.
- **`cap/space.rs` TCB-object internals read to door-contract depth**
  — `bind_thread`/`unbind_thread`/`bound_thread_idx` and the registry
  sweep were read for the binding lifecycle; the registry's full
  generality is the CAP lane's audited surface.
- **The PI machinery is feature-gated** (`pi-inheritance`,
  non-default) — F-TCB-1-6 is filed minor on that footing; the
  donation-graph invariants were traced, not driven.
- **`fpu_state` recovery semantics under migration** — the
  remote-refuse fail-closed shape is verified; the lazy-FPU protocol's
  cross-core corner cases beyond the censused paths are the ARCH
  lane's scope.

## H. Recommendations

1. Stamp the slot `generation` into `MigrationMessage`/the mailbox
   entry and revalidate it in `drain_push_mailbox`; add `is_migrating`
   to `delete_thread`'s gate list with the conditional-restore shape.
   (F-TCB-1-1)
2. Gate `configure_user_thread` to `state == Inactive` — typed refuse
   for Ready/Blocked/Faulted/Suspended. (F-TCB-1-2)
3. Add `!dying` to `pick_next_inner`'s runnable tuple and refuse
   `dying` in `start_thread`/`resume_thread`/`unblock_thread`/rollback
   re-push — the mark is the scheduler's own non-runnable signal.
   (F-TCB-1-3)
4. Carry tid/generation identity through `bound_tcb_thread_idx` and
   `thread_idx_by_tid`'s consumers — the `SYS_TCB_BIND_THREAD`
   in-hold re-verify is the model. (F-TCB-1-4)
5. Leave committed pending-exit records for the reaper on the erase
   path (or destroy the VSpace inline, gen-exact). (F-TCB-1-5)
6. Carry `(idx, generation)` in PI donation records, or sweep
   `donated_by` on delete. (F-TCB-1-6)
7. Pick the mask contract on migrate — update `affinity_mask` on the
   door, or re-validate it in door + drain. (F-TCB-1-7)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-tcb-1.cmd.txt`.
TCG-only evidence; never claim hardware.
