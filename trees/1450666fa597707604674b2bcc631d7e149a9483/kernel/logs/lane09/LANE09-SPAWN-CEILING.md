# Lane-09 round 2 — live dynamic-spawn-table ceiling evidence

Branch: `lane/09-memory-mm` (worktree `lane09`)
Gate: `tools/ci-boot-smoke.ps1 -ScriptedShell -SkipBuild -Smp 1 -QemuTimeoutSec 360 -LogDir kernel/logs/lane09/gate-ceiling`
Verdict: **PASS** — 13/13 ordered markers, **48/48** shell steps, exit 0.

## What this proves live (was: host-test-only)

`init/src/dynrows.rs` caps the dynamic spawn table at `DYN_SPAWN_MAX = 4`
and `init/tests/exec-loader-host` pins the transition table
(`table_full_when_all_rows_live`), but no run had shown the *service*
behaviour at the ceiling. The new tail of the scripted-shell battery
(steps 35–48 of the built-in `$shellSteps`) drives the whole cycle over
QEMU+TCG through the real `run`/`tasks`/`kill` verbs:

| gate step | command | expected | evidence |
|---|---|---|---|
| fill | `run hello` ×2 | `spawned row 2` / `spawned row 3` | rows 0+1 already live from the lane-03 natural-exit block; lowest-free alloc takes 2 then 3 |
| probe | `tasks` | `run-spawned tasks (4/4 rows in use)` | table at ceiling |
| **ceiling** | `run hello` (5th) | `run: spawn table full (max 4 components)` | `spawn_op_run`'s `alloc_row → None` arm: `SPAWN_REPLY_TABLE_FULL`, bounded error, not a wedge |
| liveness | `tasks` | `run-spawned tasks (4/4 rows in use)` | service still answers after the refusal — an unhandled handler error would have wedged the endpoint and timed the step out |
| release | `kill 0` | `kill: task 0 terminated` | `SYS_TCB_DELETE` + inline drain: `[spawn-srv] row 0 reclaimed — free for reuse` |
| confirm | `tasks` | `run-spawned tasks (3/4 rows in use)` | freed capacity visible |
| **reuse** | `run hello` (6th) | `spawned row 0` | lowest-free alloc re-hands row 0 *after* a refusal — the release-and-reuse proof the host test cannot give |
| hygiene | `tasks`, `kill 0..3`, `tasks` | `4/4` → terminated ×4 → `0/4` | every row drains; `-ExtraShellSteps` callers inherit an empty table |

## Observed serial lines (gate-ceiling/boot-smoke.serial.log)

```
[spawn-srv] spawned row 2 component via `run`          (L531)
[spawn-srv] spawned row 3 component via `run`          (L540)
run-spawned tasks (4/4 rows in use):                   (L548)
[spawn-srv] dynamic spawn table full                   (L553)
run: spawn table full (max 4 components)               (L556)
run-spawned tasks (4/4 rows in use):                   (L559, post-refusal)
[spawn-srv] row 0 reclaimed — free for reuse           (L564)
[spawn-srv] killed run-component row 0                 (L565)
run-spawned tasks (3/4 rows in use):                   (L569)
[spawn-srv] spawned row 0 component via `run`          (L584, 6th run)
```

## Spawnable long-lived component audit

`run hello` is the only payload needed — `hello.elf` is staged in every
profile's initramfs and parks forever *under the spawn-srv contract*: its
lane-11 goodbye `SYS_SEND` targets child-CSpace slot 4 (the exec endpoint),
which `spawn_component` never provisions, so the send fails and hello
falls into its `park()` yield loop (`[hello] goodbye send failed; parking
(bank stays live)` — serial L348/373/…). A parked thread keeps its row
LIVE and is `kill`-able, so sequential `run hello` calls claim distinct
rows deterministically — no new component required. `spawn_exit.elf` is
the complementary deliberately-exiting payload (lane-03 natural-exit
block, unchanged).

## Two pre-existing gate defects found and fixed (ci-boot-smoke.ps1)

1. **Ambiguous TAB prefix** (`cat he`+0x09): lane-01's step relied on `he`
   uniquely prefixing `hello.txt` when the initramfs had 5 entries; the
   merged tree stages 7 including `hello.elf`, so `he` is ambiguous and
   the completion correctly no-ops → `cat: 'he' not found` → step
   timeout. Repaired to `cat hello.t`+TAB (still unique to `hello.txt`;
   same verb/shape/expectation).
2. **`spawn-srv` stripped from the match window**: the lane-01 r2
   reply-normalization regex removed every `[spawn-srv] …` line before
   expectation matching, which made lane-03's committed `'spawned row N'`
   expectations unmatchable (the row index only exists on serial, not in
   the shell reply). Removed `spawn-srv` from the strip alternation with
   a comment; all other tags still stripped (bisection-flake protection
   intact). Observed failure mode before the fix: step 30 `run hello`
   timed out at 300 s although `[spawn-srv] spawned row 0` and a fresh
   prompt were both on the wire.

## Merge note

Round-2 base is a merge of `integration/native-alpha` @ 82fab53 into this
branch (amended merge commit below). Two fold-dups had to be deleted by
hand — both sides defined `destroy_vspace_owned` (mine `owner: u64`,
theirs `owner: ObjectHandle` after the L13-6 port in 5bc01e2) and
`SYS_VSPACE_DESTROY` (=70 both): the stale `u64` copies were dropped so
the merge commit itself compiles.

## Artifacts

- `gate-ceiling/boot-smoke.serial.log` — full capture (matches the table above)
- `gate-ceiling/boot-smoke.commands.txt` — injected commands + nudges + timestamps
- `gate-ceiling-run4.log` — runner transcript (PASS tail)
