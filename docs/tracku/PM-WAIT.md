# PM-WAIT — the `wait` readback (Wave B3)

Lane `feat/wave-b3` · commits `feat/wave-b3: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start.

Track U Wave B step 3 (PLAN-TRACKU-NEXT): a caller — the shell's
`run`, or any spawned-and-waiting parent — can read a child's
terminal status (`running` / `exited(code)` / `faulted(code)` /
`killed(code)`) instead of the current poll-the-band loop. This is
the user-facing half of the kernel-carried exit-status story
(ADR-0013): the kernel records `class<<32 | code` at the terminal
transition, the pm sweep publishes it into the proc row's packed
word 1, and this lane is the reader that makes it observable.

## The wire is already sufficient — no new op

The question the lane poses is whether `wait` needs a wire word.
It does not:

- `SPAWN_OP_STATUS` (`0x73`, `[op, pid]`) already answers `ACK|1`
  and arms a pull of the target row's `SPAWN_ROW_WORDS` (6) words —
  and word 1 packs `state | exit_code<<32`, so every terminal class
  and its code is already on the wire;
- STATUS is a **sweep entry point** — the door runs
  `reap_dead_bands` + `sweep_dead_domains` before serving the row,
  so each poll reaps just-dead bands: a dead child's terminal row
  surfaces within one round-trip of its death;
- STATUS sits **outside** the `PM_SPAWN_CLIENTS` caller-class gate
  (it mutates nothing — the gate covers RUN/KILL/BUDGET/RUNV/ARG),
  so any bound holder may wait: the shell, and any spawned parent
  that HELLO'd the door;
- no blocking primitive exists that a reply-bound door could honor —
  the fabric's IPC is deadline-armed `SYS_CALL` + NEXT pulls, so a
  door-side blocking `WAIT` op could only be the same poll wearing
  a worse shape (one request occupying the serve loop while it
  spins).

So the wait is a **client-side bounded poll over STATUS**: no
contract edit, no §8 additive change, no §13 amendment row, no
manifest rebake — `check-abi-freeze` stays green on byte parity.

## `userland_rt::spawn_wait` — the shared client leg

```rust
pub enum SpawnWait {
    Exited(u64),   // SPAWN_STATE_EXITED — the child's exit(code)
    Killed(u64),   // SPAWN_STATE_KILLED — kernel kill reason
    Faulted(u64),  // SPAWN_STATE_FAULTED — kernel fault reason
    Running,       // poll bound spent, row still `live`
    Refused(u64),  // the door's typed ERR verbatim (no-such-pid…)
    Lapsed,        // transport lapse / pull-shape fault — re-waitable
}

pub const SPAWN_WAIT_POLLS: u32 = 256;

pub fn spawn_wait(ep: u64, pid: u64) -> SpawnWait;
```

`ep` is the caller's bound pm requester epoch (HELLO'd, not yet
CLOSE'd). Each poll is one deadline-armed STATUS
(`IPC_REPLY_TIMEOUT_US`), a `SPAWN_ROW_WORDS` NEXT drain under
`pull_bounded`/`spawn_pull_word` (sentinel-in-window = ambiguity, the
error band = lapse), and one `SYS_YIELD` so the child gets its
timeslices back — the bound caps both round-trips and scheduler
attention. Outcomes:

- row `exited`/`killed`/`faulted` → the typed verdict carrying the
  word-1 high-half code;
- row still `live` after 256 polls → `Running` — an honest
  still-running answer, never a fabricated exit and never a
  refusal;
- `ERR` on STATUS or as the pull terminator → `Refused(code)`
  verbatim;
- a reply that never landed or a pull whose shape broke the armed
  window → `Lapsed` — the pull cursor advanced server-side, so the
  wire state is unknowable and the caller may re-wait on the same
  epoch.

`Running` is load-bearing, not a defect path: `run filereader` /
`run hello` park forever, and the TCG evidence script's later
`kill <pid>` leg depends on `run` returning the console — an
unbounded wait would wedge the session exactly where the parked
children prove the pool works.

## The shell's `run` waits and reports

```
veridian> run bye 7
spawned bye pid=14 state=live
wait pid=14 exited code=7
```

`run` prints its verdict as ONE write (`wait pid=N <class>
[code=C]`) so the line survives the SCHED interleave whole; the
`wait` prefix keeps the verdict outside the scripted session's
`killed pid=` / `state=live` grep space. The verdict classes:

| verdict | marks `fail()`? |
| --- | --- |
| `exited code=0` | no — clean |
| `exited code≠0` | yes — a failure exit is distinguishable |
| `faulted code=C` | yes |
| `killed code=C` | yes |
| `running` | no — the child is healthy, still running |
| `refused <tag>` | yes (via `pm_err_tag`) |
| `lapsed` | yes |

`fail()` feeds `CMD_FAILED`, so `$?`/`&&`/`||` read a child's
nonzero exit exactly like any other failed command —
`run bye 7 && echo ok` does not run `echo`.

`status <pid>` and `ps` share the fix: `pm_row_print` now splits
row word 1 (`state` low-32, `code` high-32) — a coded row prints
`exit`/`kill`/`fault` (not `?`) and appends ` code=C` when a code
is recorded. Every existing grep row (`  pid N kill hello` et al.)
is byte-intact; the code rides after the name.

## `user/bye` — the reachable nonzero leg

Nothing in userland called `exit(nonzero)` — every program exited
0 or parked. `bye` now reads `argv[1]` through the corroborated
DDENV args block as an optional decimal exit-code override:
`run bye` still exits 0 (`argc ≤ 1` is the honest no-arg record),
`run bye 7` exits 7. A non-numeric or absent arg keeps 0; the
`[BYE] exit` marker survives as `[BYE] exit code=N`. This makes the
whole path exercisable end-to-end: `exit(7)` → kernel records
`EXITED<<32|7` → the sweep's STATUS serves `state=2, code=7` →
`run` prints `wait pid=N exited code=7` and marks `$?=1`.

## Not done (scoped out per the lane constraint)

- init's bootstrap spawns ride `record_boot_domain` proc rows and
  init never waits on children — the same STATUS readback would
  serve it (`spawn_wait` is door-generic), noted but not wired;
- no `wait <pid>` verb — `run` is the consumer the lane names; a
  bare verb is a one-arm dispatch if a later lane wants it;
- the epoch is held for the wait's duration — the sequential-
  requester door means a second `run` (or `ps`) caller sees `busy`
  while one waits. That is the fabric's existing discipline, not a
  new wedge: the bound caps the hold at 256 sweep-entry polls.

## Pins

`kernel/tests/r01a-host/src/r_pm_wait.rs` — wire-unchanged census
(no `SPAWN_OP_WAIT`, version 3, band ends `0x7C`, `state | code<<32`
packing), the `spawn_wait` shape + verdict enum + bound, `run`'s
verdict line + `fail()` semantics + the surviving `state=live` ACK
shape, `pm_row_print`'s word-1 split, bye's argv leg, STATUS's
sweep-entry + ungated position, and the deliverables row/decl.
