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
- **class 2 `KILLED`** — written by the kernel after a `SYS_TCB_DELETE`
  settles; `code = EXIT_REASON_TCB_DELETE (0)`. Kill causes are
  kernel evidence, never caller-supplied.
- **class 3 `FAULTED`** — written by `park_faulted` when a ring-3
  thread parks on `ThreadState::Faulted` (no live fault handler);
  `code = (error_code & 0xFFFFFF) << 8 | vector`.
- **Forge-resistance:** the class field is kernel-assigned on each
  terminal transition. The `SYS_PROCESS_EXIT` arm masks RDI to
  `& 0xFFFF_FFFF` before OR-ing `EXITED << 32` — userland cannot
  write class bits, and no door lets userland write a record for a
  thread it doesn't own (the three write sites are the thread's own
  exit, the cap-gated delete, and the fault path).

### Storage — bounded, no allocation, leak-free

`kernel/src/sched/scheduler.rs` gains `EXIT_STATUS: Mutex<[(usize,
u64, u64); 8]>` — `(thread_idx, generation, status_word)` records,
the same 8-slot bound discipline as `PENDING_EXIT_VSPACES` (the
table this lane just hardened under F-C3B-1). Records are written
at the terminal transition and survive thread-entry erase, so a
post-reap read still resolves. A full table **drops the new
record** — status is evidence, never a refusal: teardown never
blocks on bookkeeping, and a dropped record degrades to the
pre-amendment class-only state. Same-index superseded-generation
records are evicted on the recycled incarnation's write, so the
table cannot leak stale rows across thread-slot recycling.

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

**Killed-record observability (documented):** `SYS_TCB_DELETE`
deletes the caller's own cap slot on the killed thread's TCB, so
the killer holds no post-delete read path — the KILLED record is
kernel-side evidence consumed at generation recycle, and init's
door already publishes `killed` on its own record. Any *other*
live holder of a TCB cap bound to the victim can read it.

### Userspace surface

- `libveridian`: `exit(code: i32) -> !` (the new canonical exit;
  `process_exit()` stays as `exit(0)`), `tcb_exit_status(cptr) ->
  Option<u64>`.
- `init`: `reap_dead_band` (and the KILL door's dead-band legs)
  reads the band TCB's status before teardown; `proc_table` rows
  carry `state | exit_code<<32` in LIST/STATUS word 1 —
  `SPAWN_STATE_FAULTED (4)` adjoined, live/zero-code rows
  bit-identical to before.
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
| `init/src/spawn_door.rs` | `reap_dead_band` and the KILL-dead leg read `tcb_exit_status` before teardown |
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
