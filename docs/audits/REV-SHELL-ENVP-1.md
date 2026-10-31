# REV-SHELL-ENVP-1 — `rev/shell-envp-1`

Independent hostile review of the merged `feat/shell-envp` lane
(`0c5fb8dd` `shell-envp: ×1`, merge `21dc66a7` + re-aim `1081c241`
on `hoplite/parion-f1e092d0`; reviewed tree = base tip `1081c241`).
Read-only on production sources — zero production bytes changed.

**Verdict: REVISE — 0 critical / 0 major / 2 minor / 1 note.**

The transport mechanism verifies end to end: envp really rides the
ARG channel the door validates, `SPAWN_ENVP_MAX` is enforced on all
three layers, the `=` placement is guaranteed by construction, and a
bare `run` still ships `envc=0`. Two minor defects filed: the
wire-alphabet invariant the lane documents is false (non-console
var-write paths can store bytes the contract refuses, and that
refusal lands past `pm_open` as an unattributed `malformed`), and the
16-slot table vs 8-entry wire bound makes `run` refuse persistently
in states ordinary scripting reaches.

## Verified claims (mechanism level)

### V1 — envp rides the same validated ARG channel; bounds are triple-gated

`cmd_run` packs each live `SHELL_VAR` slot into a bounded local
`envbuf` (`shell/src/main.rs` ~L588-613) and calls
`spawn_runv(ep, name, &argv[..argc], &envp[..envc])`. The wire burst
is `SPAWN_OP_RUNV [op, name_w0..3, argc, envc]` then
`argc + envc` `SPAWN_OP_ARG` pushes in strict `seq` order — argv
first, envp second — through the *same* `spawn_entry_pack` /
`spawn_entry_decode` strict-shape channel as argv
(`shared/src/spawn_contract.rs`). The bound is enforced three times
with identical constants:

* shell staging refuses `envc >= SPAWN_ENVP_MAX` or
  `n + 1 + v >= SPAWN_ARG_BYTES` *before* `pm_open` (refuse-before-
  door verified — the clip check precedes `pm_open` in `cmd_run`);
* `spawn_runv` pre-validates `envp.len() > SPAWN_ENVP_MAX`, every
  entry's packability, and `=` at `≥1` for `i >= argv.len()` — all
  before the first `ipc_call`, so a client-side refusal never arms
  a half stage (`libveridian/src/syscalls.rs` ~L1626-1642);
* `op_runv` refuses `envc > SPAWN_ENVP_MAX` in the header and
  `op_arg` refuses `seq >= total`, out-of-order seq, failed decode,
  and envp entries without `=` at position ≥1
  (`pm/src/spawn_door.rs` ~L777-855).

`envc` cannot overflow the wire bound before the shell's refusal —
it is counted as it is staged and the cap refuses in-loop. The
door's own cap is independent of anything the client claims.

### V2 — `=` placement and argv/envp boundary hold by construction

Only `nlens[i] > 0` slots stage, and `u19_name_shape` admits
`[A-Za-z_][A-Za-z0-9_]*` — so the spliced `=` lands at index `n ≥
1`, always satisfying the door's envp shape rule. Values may contain
`=` freely (`set X=a=b` stores `a=b`); envp semantics split on the
*first* `=` so `NAME=a=b` is one legal entry — no entry smuggling
or argv-boundary shift is possible: the door classifies by `seq <
argc` (arm-time fixed count), never by content, so an argv token
containing `=` stays argv and an envp entry can never be consumed
as argv or vice versa. Empty values yield `NAME=` — legal wire
text. `u8` lengths: `n + 1 + v < 32` is checked before the
`envlens[envc]` cast, so no truncation.

### V3 — envc=0 regression and argv placement intact

A bare `run` skips every dead slot (`nlens[i] == 0` → `continue`),
stages `envc = 0`, and passes `&envp[..0]`; `spawn_runv` pushes only
argv entries and the door arms `envc = 0` (no `envc < 1` refusal —
only `argc < 1` is malformed). `spawn_wait`/reply handling is
unchanged; argv lands in `argv[0..argc]` slots exactly as before
(the door writes `argv[seq]` for `seq < argc`).

### V4 — zero ABI/wire-byte claim is true

The merge touches `shell/src/main.rs` and `user/bye/src/main.rs`
only — `shared/src/spawn_contract.rs`, `shared/src/ddenv.rs`,
`libveridian`, and `pm/` are byte-identical; `SPAWN_ENVP_MAX = 8`,
`SPAWN_ARG_BYTES = 32`, DDENV v3 all predate the lane.
`check-abi-freeze.sh` passes on the merged tip.

### V5 — child-side readback is bounded and corroborated

`bye` reads the staged envp through `ddenv_args(rdi)`, which
corroborates both magics and both versions before lending the
reference (`userland_rt/src/lib.rs` ~L118); `args.env(i)` returns
`None` at `i >= envc`, bounding the echo loop; the printed slice
ends at the field's first NUL, and the door's decode guarantees a
clean NUL-terminated tail.

## Findings

### m-SE-1 (minor) — the "console line discipline" wire-alphabet invariant is false

`cmd_run`'s staging comment claims "the console's printable-ASCII
line discipline keeps every stored byte inside the wire alphabet, so
the only refusal class left is the bounds one." That invariant does
not exist. `u19_assign` validates name shape and the 24/64-byte
lengths only — **no charset check ever runs on a var value**
(`shell/src/main.rs` ~L8100-8127). Two producers write non-console
bytes into the table:

* **`read` under a pipeline** binds `pipe_in()` staged-row bytes
  verbatim (~L9014-9092) — `cat <file> | read X` carries raw file
  bytes; only *trailing* NULs and `\r` are trimmed, so interior
  NULs, `<0x20` control bytes, `0x7f`, and `≥0x80` bytes all store.
  (The `u17`/`u26` consumers of the same staged rows DO gate this —
  `bad byte` refusals at ~L14055 and ~L12436 — `read` does not.)
* **`$(cmd)` substitution** whitespace-normalizes only `c <= b' '`
  (~L9317): bytes `0x7f` and `0x80..=0xff` splice into the line
  verbatim, so `set X=$(cat tmp:bin)` binds high bytes through the
  ordinary `u19_assign` path. Multi-byte UTF-8 typed at a line edit
  that survives to `set` (the line buffer is `&str`-shaped) hits
  the same hole.

Consequence: a var holding a non-wire byte passes `cmd_run`'s
bounds clip (length only), `pm_open` binds the epoch, and the
refusal then surfaces inside `spawn_runv`'s pack probe as a generic
`malformed` ERR — after the door opened and misattributed (it reads
as a wire error, not an envp-bounds refusal). Still fail-closed:
the pre-validation runs before the first `ipc_call`, so nothing
ever reaches the wire and `pm_close` reclaims the epoch. The
defect is the false invariant plus the displaced/ambiguous refusal
class — fix direction: a `0x20..=0x7e` gate on `val` in
`u19_assign` (or on `cmd_run`'s staging loop alongside the length
clip) so the refusal is typed and pre-door, matching the comment's
claim.

### m-SE-2 (minor) — table capacity (16) exceeds the wire bound (8); refusal is all-or-nothing and reachable by scripting

`SHELL_VARS_MAX = 16` live slots vs `SPAWN_ENVP_MAX = 8` wire
entries. The staging loop `break`s with `env_clipped` on the first
failing slot — no skip-and-continue — so the *ninth* live var, or
any single var with `n + 1 + v ≥ 32` (cheap: name 8 + val 24), makes
**every** `run` refuse `run: envp exceeds the contract bounds`
until an `unset`. This is fail-closed and honestly messaged, but
the budget is shared with shell bookkeeping that lands in the same
table: `getopts` binds `OPTIND`/`OPTARG`/the option var (~L16589+),
`for` binds its loop variable through `u19_store` for the body's
duration (~L7596), `read`/`let` bind freely. A script that
accumulates vars crosses the bound mid-session and bricks `run`
with an envp diagnosis that names the contract, not the table.
Fix direction options: an export flag (the POSIX split), or
first-8-fitting staging with a clip notice — both change the
documented "whole table" semantic deliberately.

### n-SE-1 (note) — whole-table propagation leaks shell-internal state into every child's env

The lane documents the missing export flag honestly ("the table IS
the shell's env"), and the pins record it. Recorded as a note, not
a defect — but the propagation surface is broader than the doc
implies: `for`-loop variables (live during the body — `for X in a b;
do run bye; done` ships `X=a`), `getopts` scratch
(`OPTIND`/`OPTARG`), `read`-captured input (the natural place a
script puts a secret), and `let` intermediates all land in every
spawned domain's DDENV page. No authority breach — the DDENV page
is the child's own read-only spawn record — but a POSIX reader will
not expect bookkeeping vars in child envp, and `read`-captured data
propagating to every `run` is an information-flow surprise worth a
doc line if the no-export shape is kept.

## Regression / pin notes

* Pins assert the verified-sound mechanisms (V1-V5) and bind the
  two defect shapes at current truth so a corrective flips them
  red; the defect tests are marked `Re-aim (rev-shell-envp-1)` in
  place.
* `r_shell_envp`'s own pins assert the merged truth correctly; the
  re-aim at `1081c241` carried the rev-door-3-1 END-decl hatch.
  `census:SHELL`/`census:SHELL_k` are at merged truth (16902);
  review adds no production bytes, so no census cell moves.
* Sidecar `kernel/logs/solo-integration/rev-shell-envp-1.cmd.txt`
  carries the gate tails; no TCG evidence claimed (no KVM on this
  box).

## Non-vacuity

Each pin's needle was verified against the tree at `1081c241`
(line-level greps quoted above); the defect pins assert the CURRENT
(defective) shapes — a corrective that gates `val`'s charset in
`u19_assign`/`cmd_run`, or rebalances the 16-slot table against the
8-entry wire bound, flips them red.
