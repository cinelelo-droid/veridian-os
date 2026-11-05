# ADR-0013: Kernel-carried exit status — SYS_PROCESS_EXIT status arg + SYS_TCB_EXIT_STATUS

- **Date:** 2026-09-27
- **Status:** **RECORDED** — the Track U §8 ruling (see
  `docs/plans/PLAN-TRACKU-NEXT.md` §4): process exit status is
  kernel-carried through a formal amendment of `SYS_PROCESS_EXIT`
  plus one additive read syscall; `pm.elf` (a separate domain)
  provides `wait()`. This file is the amendment record; the §13 row
  in `ABI-FREEZE-1.0.md` is the amendment marker.

## Context

`SYS_PROCESS_EXIT` (row 49) took no argument: a process that ended
itself left no status, so init's process table could publish only
`live`/`exited`/`killed` classes — never a code — and a faulted
domain was indistinguishable from an orderly exit. Track U's
native-userland work needs `{exited, killed, faulted, code}` per
process.

**Backward-compat proof (required by §8):** the pre-amendment
`SYS_PROCESS_EXIT` dispatch arm in `kernel/src/syscall/mod.rs` reads
**no** argument register — the teardown path consumes only the
caller-derived `self_idx`/roots, and RDI was reserved-ignored (the
arm's own comments describe the register file as unused; every
in-tree caller passed `0` via `libveridian::process_exit()`). The
arg-shape change is therefore additive-in-fact: existing callers'
`0` continues to mean "exit code 0", and no kernel behavior is
withdrawn.

## Decision

### Encoding — `status := class << 32 | code`

- **class 1 `EXITED`** — `SYS_PROCESS_EXIT(code)`; `code` is the
  caller's low 32 bits (a signed i32 exit code, two's-complement
  preserved verbatim).
- **class 2 `KILLED`** — written by the kernel at every
  delete-shaped terminal transition; `code` is the kernel-assigned
  reason: `EXIT_REASON_TCB_DELETE (0)` for the `SYS_TCB_DELETE`
  door, `EXIT_REASON_KERNEL_TEARDOWN (1)` for internal
  `delete_thread` kills (PROCESS_EXIT sibling teardown,
  component/spawn rollback — exit-status-r1-corr F-ES1-2), and
  `EXIT_REASON_FAULT_REPLY_PARK (2)` for the fault handler's
  action-0 park (F-ES1-2). Kill causes are kernel evidence, never
  caller-supplied.
- **class 3 `FAULTED`** — written by `park_faulted` when a ring-3
  thread parks on `ThreadState::Faulted` (no live fault handler);
  `code = (error_code & 0xFFFFFF) << 8 | vector`.
- **Forge-resistance:** the class field is kernel-assigned on each
  terminal transition. The `SYS_PROCESS_EXIT` arm masks RDI to
  `& 0xFFFF_FFFF` before OR-ing `EXITED << 32` — userland cannot
  write class bits, and no door lets userland write a record for a
  thread it doesn't own (the write sites are the thread's own exit,
  the in-erase stamp of every non-reaper `delete_thread_impl`, the
  `SYS_TCB_DELETE` arm's own post-delete same-key refresh, the
  fault-reply park, and the fault path — F-ES1R1-3 enumeration).

### Storage — bounded, no allocation, leak-free

`kernel/src/sched/scheduler.rs` gains `EXIT_STATUS: Mutex<[(usize,
u64, u64); MAX_THREADS]>` — `(thread_idx, generation, status_word)` records.
The scheduler-sized bound replaces the original eight slots: the boot
gauntlet can leave eight unread records before a shell-spawned program
exits, discarding its nonzero code. At `MAX_THREADS = 256`, the table
occupies 6144 bytes on x86_64; `PENDING_EXIT_VSPACES` remains eight slots.
Records are written
at the terminal transition and survive thread-entry erase, so a
post-reap read still resolves. A full table **drops the new
record** — status is evidence, never a refusal: teardown never
blocks on bookkeeping, and a dropped record degrades to the
pre-amendment class-only state. Same-index superseded-generation
records are evicted on the recycled incarnation's write, so the
table cannot leak stale rows across thread-slot recycling.

**Ordering — first-terminal-wins (exit-status-r1-corr F-ES1-3):**
two writes for the same `(idx, generation)` never overwrite — the
earliest terminal transition is the authoritative record, so a
parked FAULTED's vector/ec word survives a later door-authored
KILLED stamp for the same incarnation. The pre-corrective
refresh-same-key leg was undocumented last-writer-wins, and a door
kill could overwrite a FAULTED record unread; the first writer now
holds the slot. Idempotent writers (the arm's post-delete refresh
of the in-erase stamp's identical word) are same-word no-ops under
the rule.

**Stamp-then-erase (exit-status-r2-corr, F-ES1R1-1):** the
non-reaper `delete_thread_impl` kill record is written inside the
erase's own CQ+THREADS hold, ahead of `*thread = None` — the slot
can never be observed erased with its record absent. `take_exit_status`
takes no scheduler lock, so indivisibility is real-time ordering: a
racing bound read either precedes the stamp (the entry still resolves
live — the probe's own record leg then finds nothing, and the next
sweep catches it) or follows it (the record is found on the bound or
dead-bound leg and the death publishes `killed`, never `exited(0)`).

**Post-pop re-stamp class (F-ES1R1-3 — enumerated, admitted):** every
`record_exit_status` writer that can stamp after a pop: (a) the
`SYS_TCB_DELETE` arm's refresh — same-word same-key, reachable while
the `dead_thread` breadcrumb lives; (b) the in-erase stamp on an
already-consumed terminal thread (e.g. `reap_dead_band`'s tolerated
delete of a popped bound-Faulted band, `spawn_unwind`'s delete of a
never-started TCB) — the re-stamp is reachable while the breadcrumb
lives and becomes a table-only row once the cap is revoked. Each
orphan occupies one of `MAX_THREADS` slots until a same-index supersede evicts
it — bounded, self-healing on slot recycle; accepted, not closed.

**Bound-terminal residual (F-ES1R1-2 — admitted):** a bound
parked-Faulted (or fault-reply-parked) thread whose record was
dropped at a full table probes `live` forever — nothing sets
`dying`, nothing erases it while it stays bound, and init's own
delete path goes through the probe. The scheduler-sized table reduces
pressure but does not remove this full-table residual; accepted residual.

### Read — `SYS_TCB_EXIT_STATUS` (row 80), cap-gated, reap-once

RDI = a TCB CPtr carrying `READ`; returns the status word or
`u64::MAX` (live thread, no record, already reaped, foreign or
unbound cap). The read **consumes** the record — `take_exit_status`
pops it — so each death's status is delivered exactly once.

The cap resolves the recorded `(idx, generation)` binding pair —
**live or dead**: the death sweep
(`unbind_all_tcb_objects_bound_to`) still clears `bound_thread()`,
but `unbind_thread` now leaves that pair in a new read-side-only
`dead_thread` breadcrumb on the TCB object. Every mutating door
keeps resolving `bound_thread()` and still fails on a dead binding
(the A-I1-1 stale-binding defense is unchanged); only this read
arm consults `dead_thread`, and the generation-exact table lookup
means a re-bound or recycled object can never name another
incarnation (`bind_thread` clears the breadcrumb).

**Why a new syscall and not the notification/reap path:** the only
existing death-adjacent channel — `park_faulted`'s fault-handler
endpoint forward — is fault-scoped, badge-less for exit, and not
present for kills; a notification-badge channel would need a new
binding verb and a notification-cap mint story per process (a much
larger amendment). The read is naturally a capability-gated lookup
(the TCB cap holder IS the authority the spec names), and number
80 sits past the device/broker block in previously-`_`-arm space —
additive, no reserved row consumed.

**Killed-record observability (corrected, exit-status-r1-corr
F-ES1-4):** `SYS_TCB_DELETE` does NOT consume the killer's cap —
the arm's `unbind_thread` leaves it dead-bound on the
`dead_thread` breadcrumb, so the killer itself holds a working
post-delete read path (and init's door now uses it: `op_kill`
consumes the record its delete authored before publishing
`killed`). The pre-corrective text claimed the cap was consumed
by teardown — false.

**Authority model — pop-on-READ (named, F-ES1-6):** any TCB cap
carrying READ that still resolves the `(idx, generation)` pair —
live-bound or dead-bound — may consume the record, and the FIRST
reader wins the only copy. This is a deliberate
single-consumer/any-READ-holder model (the same consuming-read
precedent as IPC receive), not a per-authority mailbox: a foreign
READ holder can take the evidence before the intended consumer
sees it — a denial-of-evidence exposure, accepted because the
only in-tree READ-scoped binding on a spawned domain's TCB is
init's own band cap, and a principal holding a domain's TCB cap
already controls that domain's lifecycle.

### Userspace surface

- `libveridian`: `exit(code: i32) -> !` (the new canonical exit;
  `process_exit()` stays as `exit(0)`), `tcb_exit_status(cptr) ->
  Option<u64>`.
- `init`: the dead-band probe (`band_dead_status`) consults the
  record as the terminal authority on a still-bound cap — the
  priority-probe alone read a parked FAULTED as live forever
  (F-ES1-1) — and `reap_dead_band` publishes the consumed class;
  `op_kill` reads-before-delete so the FAULTED record is consumed
  before the door's own delete, and consumes the kill's record
  post-delete for `mark_killed`'s reason (F-ES1-5). `proc_table`
  rows carry `state | exit_code<<32` in LIST/STATUS word 1 —
  `SPAWN_STATE_FAULTED (4)` adjoined, KILLED records map to
  `SPAWN_STATE_KILLED`, live/zero-code rows bit-identical to
  before.
- The `pm.elf` `wait()` surface is a separate-domain follow-up
  (per the §4 ruling) — this amendment only carries the status to
  the authority that can consume it.

## Surface touched (per §8)

| Path | Rows/keys amended or adjoined |
|---|---|
| `shared/src/syscall_abi.rs` | `SYS_PROCESS_EXIT` doc row arg cell `—` → `code††`; new consts `SYS_TCB_EXIT_STATUS = 80`, `EXIT_CLASS_EXITED`, `EXIT_CLASS_KILLED`, `EXIT_CLASS_FAULTED`, `EXIT_REASON_TCB_DELETE`; `††` register-map note |
| `kernel/src/syscall/abi.rs` | same consts adjoined (twin): `SYS_TCB_EXIT_STATUS`, `EXIT_CLASS_*`, `EXIT_REASON_TCB_DELETE` |
| `kernel/src/syscall/mod.rs` | `SYS_PROCESS_EXIT` arm body (reads `frame.rdi`, masks to low-32, records post-commit); `SYS_TCB_DELETE` arm body (records KILLED post-delete); new `SYS_TCB_EXIT_STATUS` dispatch arm (match-sites + body sha256) |
| `kernel/src/sched/scheduler.rs` | `EXIT_STATUS` static; `record_exit_status`, `take_exit_status`, `exit_status_self_test` (`cfg bringup-self-tests`) |
| `kernel/src/cap/space.rs` | `TcbObject.dead_thread` field + `dead_thread()`; `bind_thread`/`unbind_thread` bodies; `alloc_tcb` literal |
| `kernel/src/arch/x86_64/interrupts.rs` | `park_faulted` body (FAULTED record pre-park) |
| `kernel/src/main.rs` | `run_bringup_self_tests` body (self-test call) |
| `shared/src/spawn_contract.rs` | `SPAWN_STATE_FAULTED = 4` adjoined; `SPAWN_ROW_WORDS` doc note (word-1 `state \| exit_code<<32` packing — row shape unchanged) |
| `init/src/proc_table.rs` | `ProcRow.exit_status` field; `mark_exited` signature gains `kernel_status: Option<u64>`; `mark_killed`, `row_word`, module doc |
| `init/src/spawn_door.rs` | `reap_dead_band` and the KILL-dead leg read `tcb_exit_status` before teardown; r1-corr: `band_dead_status` probe (record-aware liveness), `reap_dead_band` takes the consumed `status`, `op_kill` post-delete consume + record-driven `mark_exited`/`mark_killed` |
| `kernel/src/sched/scheduler.rs` (r1-corr) | `delete_thread_impl` gains `kill_reason`, erase tail records `KILLED|reason` on non-reaper deletes; `delete_thread_door` adjoined; fault-reply action-0 park records `KILLED|EXIT_REASON_FAULT_REPLY_PARK`; `record_exit_status` first-terminal-wins |
| `kernel/src/sched/scheduler.rs` (r2-corr) | the non-reaper KILLED stamp moves inside the erase's CQ+THREADS hold ahead of `*thread = None` (stamp-then-erase, F-ES1R1-1); `kernel/src/syscall/mod.rs` SYS_TCB_DELETE arm comment re-pointed; this ADR gains the five-site write enumeration + the orphan/live-forever residual classes |
| `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` (r1-corr) | `EXIT_REASON_KERNEL_TEARDOWN = 1`, `EXIT_REASON_FAULT_REPLY_PARK = 2` adjoined (twins) |
| `init/src/proc_table.rs` (r1-corr) | `mark_exited` maps `EXIT_CLASS_KILLED → SPAWN_STATE_KILLED`; `mark_killed` gains `kernel_status: Option<u64>` (record's own reason, TCB_DELETE fallback) |
| `libveridian/src/syscalls.rs` | `exit`, `tcb_exit_status` adjoined; `process_exit` body delegates to `exit(0)` |
| `docs/ring0/ABI-FREEZE-1.0.md` | §13 amendment row for this record (doc-hash) |

## Consequences

- `SYS_PROCESS_EXIT` gains a meaningful arg (additive — the register
  was ignored; proven above).
- One new served row (80) — additive-only per the compat policy.
- `spawn_contract` stays 6-word rows; the state word's high half is
  new payload, its low half unchanged — contract-internal growth
  inside the existing negotiated window per §7 convention.
- Reap-once + bounded storage mean a reader that never reaps sees
  MAX and a table that cannot grow.
