# A-IPC5-1: R15 redefined — absolute IPC deadline on `sched_now_us` (ipc-fase5)

- **Date:** 2026-10-01
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment (wire-class
  semantic redefinition of the `R15` cell on the four blocking IPC
  rows: SEND, RECV, CALL, REPLY_RECV). No new register, no new error
  code, no new row. `R15` keeps its name and position; its
  *interpretation* changes from a relative per-arm µs budget to an
  absolute µs instant on the published scheduler clock. The two
  `body` sha256 cells the change touches land under the dispatcher
  and scheduler sections; the freeze manifest rebake carries the
  `ipc-fase5` marker.

## Context

IPC Fase 5 of the native-userland IPC evolution program: **timeout
with honest semantics**. `R15` was a RELATIVE microsecond count that
the contract called a "deadline" — but a budget is not a deadline.
Any userland retry loop accumulated skew: the caller's budget was
measured at `int 0x80` time, converted inside the kernel arm to
`local_ticks + timeout`, and a retried call re-spent the whole budget
rather than the caller's original wall-clock intent. The program's
stated preference ("Preferência") is an **absolute deadline on a
defined monotonic clock**; the fallback was "keep relative, rename
everything `timeout_us`".

The absolute path was implementable: the scheduler's per-core
`local_ticks` µs counter already exists, the BSP face is already the
system-wide monotonic base every IPC wait converts against, and the
n-page telemetry surface (`shared/src/syscall_abi.rs`
`TelemetryData`, RO at `0x7FFF_FF00_0000`) already publishes kernel
state to userland — the only missing piece was a published `now` cell.
This lane adds it rather than taking the rename fallback.

## Decisão

1. **Clock source (named):** `TelemetryData.sched_now_us` — the BSP
   `local_ticks` face, published by `publish_sched_now_us` adjoined to
   the single `local_ticks` mutation under `cpu == 0` in
   `kernel/src/sched/scheduler.rs`, readable RO at
   `0x7FFF_FF00_0056`. TSC rejected: frequency-varying, not the base
   the wait machinery uses, and a wire-visible "instant" must be on
   the same base the kernel arms — `local_ticks` is that base.
2. **Unit:** microseconds — unchanged from the relative form; the
   TCB's `ipc_deadline`, the `TimerEvent.deadline`, and the n-page
   cell all speak µs.
3. **`R15 = 0` = block forever** — the sentinel is unchanged and is
   checked first (`frame.r15 == 0 ||` in
   `arm_ipc_timeout_from_frame`), before any clock read.
4. **Deadline already reached at arm time (`deadline <=
   sched_now_us`) resolves IMMEDIATELY** as `SYS_ERR_IPC_TIMEOUT` on
   the same syscall — the `IPC_TIMEOUT_LAPSED` leg of
   `arm_ipc_timeout` — never queued, never parked. This is NOT a new
   error: it is the queue-full `IPC_TIMEOUT_REFUSED` refusal's exact
   shape (flag `ipc_timed_out` pre-marked, typed return, no enqueue).
   The boundary is `<=`: `deadline == now` is lapsed.
5. **Clean redefinition, not a flag bit.** The program prefers it
   and nothing forced coexistence: the wire compat concern (a caller
   hand-rolling a relative budget) resolves to "deadline in the
   past → immediate typed timeout", which fails loudly rather than
   silently. Documented in ADR `docs/adr/IPC-FASE5.md` §Decisões.
6. **`SYS_CALL`'s single R15 binds the whole call** — the send leg's
   instant is carried to the reply wait via `Thread.call_deadline`;
   the reply wait re-arms the SAME instant, not a re-derived budget.
7. **Idle-BSP heartbeat:** `schedule_next_timer` arms
   `IDLE_CLOCK_HEARTBEAT_US = 1_000` when the BSP would otherwise
   mask the LAPIC with no pending timer — the published clock can
   never freeze while a blocked IPC deadline is outstanding.
8. **NBSEND/NBRECV never consult R15** (pinned, zero `frame.r15`
   reads in either arm); `SYS_WAIT` refuses `r15 != 0` loudly.

## Surface touched

- `kernel/src/sched/scheduler.rs` — `arm_ipc_timeout(deadline_us,
  door, ep)` gains the arm-time lapsed consult via
  `timer_rearm::deadline_remaining(deadline_us, sched_now_us())`
  before `wait_seq` is stamped; `publish_sched_now_us` adjoined to
  the `local_ticks` mutation; idle-BSP heartbeat arm.
- `kernel/src/sched/timer_rearm.rs` — `deadline_remaining` +
  `IDLE_CLOCK_HEARTBEAT_US` (pure, host-mounted verbatim).
- `kernel/src/syscall/telemetry.rs` — `sched_now_us` cell + publish
  + reader.
- `kernel/src/syscall/mod.rs` — `arm_ipc_timeout_from_frame` doc
  reworded to the absolute-instant semantics; every call site's
  arm-gate shape unchanged.
- `shared/src/syscall_abi.rs` — `TelemetryData` gains `sched_now_us`
  (the last field; page layout append-only).
- `libveridian/src/syscalls.rs` — `sched_now_us()` +
  `ipc_deadline_after(budget)` = `sched_now().saturating_add(budget)`;
  every surviving `inout("r15")` site carries a derived instant or
  `0u64`.
- Contract rows: R15 register cell, §3.6 item 2, `MAX-1` error row
  ("already reached at arm time"), the Fase-5 dispositions section;
  rows 1/2/33/34 name `R15=deadline` verbatim (unchanged name).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| `SYS_SEND` / `SYS_RECV` / `SYS_CALL` / `SYS_REPLY_RECV` | `R15` semantics | **redefined**: relative µs budget → absolute µs instant on `sched_now_us`; `0` unchanged; lapsed ⇒ immediate `SYS_ERR_IPC_TIMEOUT` |
| `SYS_NBSEND` / `SYS_NBRECV` | `R15` | **unchanged** — unused; the row itself is the zero-timeout |
| `SYS_WAIT` | `R15` | **unchanged** — no deadline input; nonzero refused loudly |
| Error table `MAX-1` | `wording` | amended: covers both in-wait lapse and at-arm lapse |

## Disposition

Fallback not taken — the clock plumbing existed; the absolute path
landed. Consequence for callers: any hand-rolled relative `R15`
budget now reads as "a deadline already reached" and returns
`SYS_ERR_IPC_TIMEOUT` on the same syscall — loud, not silent. All
in-tree callers migrated to `ipc_deadline_after` (or `0`); the pin
`anchors_userland_every_r15_is_derived_or_zero` in `r_ipc_fase5.rs`
sweeps every surviving `inout("r15")` site.
