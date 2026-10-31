# AUDIT-SHELL-SURFACE — `audit/shell-surface`

Hostile, mechanism-level audit of `shell/src/main.rs` as a unit
(17,007 lines, census key `census:SHELL`), post-envp/post-ps tree, on
base `acf08f03` ("merge audit/merge-10"). Read-only on production
files — every finding below is evidence, not a patch; a corrective
lane owns the fixes. Scope per the lane card: variable-slot lifecycle
(mint/restore/unset aliasing), capture buffers (`$( )` surfaces),
dispatcher coverage, boundedness of every buffer/loop, export-mark ×
snapshot/restore interaction, door epoch lifecycle, refusal-class
consistency, and cross-composer shared-state mutation.

**Verdict: REVISE — 0c/2M/3m/7n.** The module's invariants are
otherwise strong: every capture is bounded with a typed OFLOW
refusal, every observed door epoch is released, the var table holds
its dense-prefix invariant, and every numeric fold is checked —
except `history`'s `!n`, which wraps into a wrong-command dispatch,
and the PIPE_*/capture statics, which are not reentrant and corrupt
across a nested `dispatch_line`. Five live defects, seven latent or
consistency notes.

## Audit surface + method

Single-pass full read of `shell/src/main.rs` (17,007 lines) plus the
mechanism boundaries it leans on: `userland_rt/src/lib.rs`
(`pull_bounded`, `vfs_read_bulk`, `spawn_pull_word`, 470–658),
`userland_rt/src/toolcall.rs` (`exec`, `tool_loop`, `res_buf`,
2998–3823), `shared/src/assist_contract.rs` (op/ERR alphabet,
`ASSIST_OP_ABORT`), `shared/src/assist_toolcall.rs`
(`script_head_class`/`script_stage_class`/`script_ro_stage_ok`/
`SCRIPT_RO_VERBS`, 3060–3363), `shared/src/spawn_contract.rs`, and
the workspace `Cargo.toml` profiles (`release` is `panic = "abort"`
with **no `overflow-checks`** — release arithmetic wraps silently,
checked-math discipline in the shell is the only defense).

## Verified invariants (presence pins in r_audit_shellsurf.rs)

- **Capture doors are bounded and typed.** `con_write` arms
  PIPE_CAP → SUBST_CAP → SCRIPT_CAP in order (main.rs:119–182); each
  capture appends `min(room, len)` and sets `*_OFLOW` rather than
  clamping silently, and the wire leg chunks at
  `cc::CONSOLE_CHUNK_BYTES` (183–196). PIPE_IN and PIPE_OUT share the
  same `PIPE_MAX = 4096` bound (5497–5512).
- **Door epochs are balanced.** `u17_release` is `vfs_bye` +
  `cnode_revoke` + marker (9560–9564); every observed command path
  releases on every arm (`u17_stage_lines` 9661–9692, `u26_run_file`
  stat/open legs at 14097–14232, the U29 dump verbs, `fs_copy`'s
  delete-partial). `SOURCE_DEPTH`/`EVAL_DEPTH`/`TRAP_BUSY` increment
  and decrement are paired on all observed paths.
- **Pull windows are bounded.** Every `NEXT`/`LIST`/STAT/BULK window
  is sized by a contract constant (`SPAWN_ROW_WORDS=6`,
  `SPAWN_BUDGET_ROW_WORDS=6`, `u29_pull`'s word windows) and
  `pull_bounded` refuses sentinel-in-window/overrun/lapse typed.
- **The var table keeps its dense prefix.** `u19_slot` scans
  `nlens > 0` slots (8117–8123); `u19_unset` shift-compacts
  names/vals/lens/export in lockstep (8241–8250); `u19_store` mints
  only into the first free slot and clears EXPORTED on mint
  (8186–8211); `u19_assign` enforces name shape/24-byte/64-byte/wire
  alphabet before any store (8144–8175); `u23_for_parse` bounds the
  `for` name ≤24 and each word ≤64/≤32 words (6786–6825) so the
  raw `u19_store` path can't panic.
- **Dispatcher coverage is total.** Every composer funnels through
  `dispatch`/`dispatch_line`: `eval` (15924), `time` (12134),
  `xargs` (re-enters `dispatch` on the composed line — a `;`/`|` in
  staged rows stays data, no connector injection), `source`d rows
  (13943), trap delivery (16527), `$( )` inner text (9403),
  confirm-exec `exec_line` (12350), `case` arms/`for`/`while` bodies
  via `u23_run_list`. `cmd_run` is the sole pm SPAWN leg.
- **Numeric folds are checked everywhere else** — `parse_pid`'s
  checked mul/add, `u32_pos_index`'s saturating parse (14448), the
  `od`/`strings`/`head` `-n` folds (`.parse::<u64>()` → typed
  refusal), `cmd_edit`'s address fold (`saturating_mul`/`add`
  13312), `u19_expand`'s `emit` cap. The single exception is
  F-SS-1.
- **`$( )` grammar is judged at scan time for unquoted text** and
  the runtime arm re-checks `SUBST_CAP` (9381) so nesting is
  impossible twice-over; `CMD_FAILED` is saved/restored around the
  inner dispatch (9393–9407).
- **`u26_run_file` is balanced**: `SOURCE_DEPTH += 1` (14097) pairs
  `-= 1` (14232) on every arm including the mid-scan break;
  provider hold/unhold pairs the epoch; `u32_pos_install` bounds
  `POS_ARGV` writes under `LINE_CAP`.

## Findings

### F-SS-1 (M) — `u28_expand`'s `!n` fold wraps into a wrong-command dispatch

`u28_expand`'s numeric-spec leg folds digits unchecked
(shell/src/main.rs:14666–14669):

```rust
let mut n = 0usize;
for &b in spec {
    n = n * 10 + (b - b'0') as usize;
}
```

The spec is `t[1..tok_end]` — up to ~126 digits, way past
`usize::MAX`. The release profile carries **no** `overflow-checks`
(workspace `Cargo.toml` `[profile.release]` has `panic = "abort"`
and nothing else), so the fold wraps mod 2^64 silently. The wrapped
value is then fed to `u28_entry` (14581: `e == 0 || e >
HISTORY_TOTAL || e < u28_oldest()` → `None`), which happily resolves
a wrapped index that still lands inside the 32-entry window:
`!18446744073709551618` folds to `2` mod 2^64 and dispatches
**history entry 2's stored text verbatim** — a command the operator
never typed on this line (`rm`, `kill`, `source`, whatever sits in
the slot). On a dev build the same fold panics inside a
`panic = "abort"` domain. Every sibling fold is checked
(`u32_pos_index` saturates at 14448, `parse_pid` uses
`checked_mul`/`checked_add`, the dump/head `-n` arms route through
`.parse::<u64>()` → typed refusal) — this one regressed past the
convention.

### F-SS-2 (M) — the `PIPE_*` statics are not reentrant: a nested `dispatch_line` clobbers an armed pipeline

`u23_run_segment`'s pipeline executor unconditionally resets the
shared pipe state before staging (7370–7376):

```rust
PIPE_CAP = false; PIPE_IN_ACTIVE = false;
PIPE_OUT_LEN = 0; PIPE_IN_LEN = 0; PIPE_OFLOW = false;
```

and arms `PIPE_CAP = !last` per stage (7383–7389). There is no
save/restore: the statics assume `dispatch_line` can never re-enter
a pipeline from inside one. It can. The only verb that is both a
consume+produce pipe stage AND re-enters the line runner is
`xargs` — but that is enough. `xargs` mid-pipe dispatches its
composed line through `dispatch` (`echo rows | xargs eval '…' |
wc`), and the inner `eval`/`time`/`source` heads re-enter
`dispatch_line` (15924/12134/13943) while the outer stage's
`PIPE_CAP` is still armed. The inner pipeline's reset then runs
against the outer pipeline's live state:

- the outer stage's captured `PIPE_OUT` bytes are dropped
  (`PIPE_OUT_LEN = 0`) — downstream stages consume the inner
  pipeline's leftovers or nothing;
- `PIPE_IN_ACTIVE`/`PIPE_IN_LEN` clear mid-dispatch;
- the inner pipeline's last stage runs with `PIPE_CAP = false`, so
  its output leaks to the console wire mid-pipeline — bytes the
  outer pipeline was supposed to stage;
- a `$(…)` expansion inside the nested dispatch hits `con_write`'s
  PIPE_CAP-first arm (119) — see F-SS-3.

Trigger shape: `printf 'echo hi | wc\n' | xargs eval | wc` — stage 1
(`xargs eval`) runs with PIPE_CAP armed; the inner `eval` re-enters
`dispatch_line("echo hi | wc")`, the inner pipeline resets PIPE_*,
`wc`'s row prints straight to the wire, and the outer stage-2 `wc`
reads an empty/corrupted `PIPE_IN`. `source`-in-`xargs` reaches the
same reset through `u26_dispatch_row` → `dispatch_line(row)`
(13943), and an ERR trap inside such a `source` adds a third re-entry
path via `u36_trap_deliver` (16527).

### F-SS-3 (m) — capture-priority inversion: `$(…)` under an armed outer PIPE_CAP splices empty and leaks into the pipe

`con_write` checks `PIPE_CAP` **before** `SUBST_CAP` (119 vs 142).
The ordering is correct for a `$( )` inside a pipeline's own stage
text — expansion runs before the stage loop arms PIPE_CAP, so the
subst capture wins — and the comment at 138–141 acknowledges the
intent. But under the F-SS-2 reentry path, `u19_expand` runs while
an outer stage's `PIPE_CAP` is still armed: `echo x | xargs eval
'echo $(cat tmp:g)' | wc` → the `$(cat tmp:g)` arm arms SUBST_CAP
(9394–9398), the inner `cat`'s `con_write` hits PIPE_CAP first, and
the file bytes land in the **outer** pipeline's `PIPE_OUT` — while
`SUBST_LEN` stays 0 and the splice is silently empty. Two
corruptions in one: the substituted text vanishes (no refusal) and
the outer stage's downstream consumer reads file bytes it never
requested. The U25 arm's own comment ("the span is already
grammar-cleared by the connector scan… this arm only runs the
capture", 9370–9374) doesn't contemplate expansion running under a
live outer capture.

### F-SS-4 (m) — interactive input is reachable inside capture contexts: `$(edit …)`/`$(ask …)`/`$(tool …)` blind-prompt hang

`cmd_read` carries the explicit capture gate (9051: refuses
`read: no-stdin` when `PIPE_CAP || SUBST_CAP || SCRIPT_CAP`), which
proves the design knows interactive input can't run under capture.
The coverage is incomplete: `cmd_edit`'s sub-REPL loops on
`con_write(EDIT_PROMPT)` + `con_read_line` (13252–13253) with no
such gate, and `ShellConfirmGate::propose`'s `confirm? [y/n]`
prompt + `con_read_line` (12322–12327) sits inside `ask`'s and the
`tool` family. Under `$(edit tmp:x)`/`$(ask …)`/`$(tool run …)` —
or a `[[tool:script]]`/`source` row reaching the same heads — every
prompt byte is captured into SUBST_OUT/PIPE_OUT instead of the
wire, while `con_read_line` blocks on console input the operator
was never shown a prompt for. The shell isn't dead (blind `q` exits
the editor), but to the operator it is a hung REPL with invisible
mutations possible (an `a`/`i`/`w` session writes `tmp:` with no
visible transcript). The script-side census refuses Interactive
heads (`script_head_class` 3289–3297 → `script: interactive` at
13684–13692); nothing refuses them under SUBST_CAP/PIPE_CAP at
dispatch time.

### F-SS-5 (m) — a quoted `$(` escapes the upfront grammar judgment: the "half-parsed line never runs" invariant fails

`dispatch_line`'s scan gives the quote arm precedence: at
6233–6246, `quote != 0` stores every byte verbatim (demarked via
`u27_qmark`) and `continue`s — so `$(` inside `'`/`"` never reaches
the `u25_subst_close` grammar check at 6264. This is not a
uniform-`$`-divergence dodge: the U19 convention expands `$(…)`
inside quotes (quoted text still `$`-expands), so `'…$(x'` IS live
substitution syntax — it's just never judged at scan time. The
refusal (`subst: unclosed`/`subst: too deep`) only fires when that
segment reaches `u19_expand` at run time — after every earlier
segment of the same line has already dispatched. `echo ok; echo
'$(x'` prints `ok` then refuses, contradicting the documented
contract twice ("both grammar refusals run INSIDE the connector
scan, before any segment of the line dispatches: a half-parsed line
never runs", 5543–5544; "so `subst: unclosed`/`subst: too deep`
refuse the whole line with zero dispatches", 6260–6263).

## Notes (latent / consistency — non-blocking)

### F-SS-6 (n) — `u19_var_restore` is lossy by construction; the "cannot fail" claim rides on the RO census

`u19_var_restore` (8282–8291) does `let _ = u19_store(name,
&buf[..len])` — a table-full verdict is dropped on the floor — and
`if exp { u19_mark_exported(name) }` only ever arms the mark, never
clears one a body armed. Both are the mutations the snapshot exists
to prevent ("the body can't remove a pre-existing var under
SCRIPT_RO" is the invariant). Today they are unreachable: under
SCRIPT_RO every var-table writer (`unset`/`let`/`read`/`getopts`/
`shift` in `script_head_class`, 3281–3285; non-empty `set`/`export`
tails in `script_stage_class`, 3205–3215; bare `NAME=VAL` at the
dispatch assign gate, 13622–13629) is refused, so the slot can't be
evicted and the mark can't be armed mid-body. The comment's
"the post-loop `u19_store` reuses `name`'s live slot, so it cannot
run out of table" (8279) is therefore a property of the *census*,
not of the restore primitive — a latent trapdoor the moment any
table-mutating verb joins the RO alphabet.

### F-SS-7 (n) — `fs_stat_typed`/`fs_stat_pair` drain exactly one NEXT: an over-delivering provider leaves the pull armed

`fs_stat_typed` runs STAT → CHUNK → 2 NEXTs → ONE drain NEXT
(1899–1902 region; `fs_stat_pair` at 4006 same shape). That consumes
exactly the documented 2-word STAT pull; a provider that pushes a
third word (a conforming-but-chatty reply) leaves the pull armed
inside the bound epoch and the NEXT op's replies misalign within
the same epoch. In-tree providers honor the contract; the drain is
a fixed-count loop, not a drain-to-DONE — robustness gap, not a
live bug.

### F-SS-8 (n) — `push_str_lim`/`push_dec_lim` panic if ever called with `n > buf.len()`

`push_str_lim` (511–) computes `room = len - n.min(len)` but indexes
`buf[n..n + w]` — a caller passing `n > buf.len()` slices out of
bounds rather than saturating. Every observed caller keeps `n ≤
buf.len()`; the precondition is undocumented and unguarded (a
`debug_assert!(n <= buf.len())` would name it).

### F-SS-9 (n) — `elif` misses both refusal classes; the dispatch keyword arms are unreachable dead defense

`u23_delim` (6540–6542) omits `elif`, and dispatch's keyword arm
(13811–13815) omits it too, so a top-level `elif …` lands in
`unknown command: elif - try help` rather than `elif: stray` — the
one keyword that strays into a different refusal class than
`then`/`else`/`fi`/`do`/`done`/`in`/`esac`. Related dead-defense:
the dispatch keyword arm is itself unreachable (the census consumes
every construct head and refuses every stray delimiter before any
segment dispatches), which is harmless defense-in-depth but means
the arm only exists for a future caller that skips the census.

### F-SS-10 (n) — `exec_history`/`exec_vars` tail-pop can underflow `rows` into an OOB index, latent under `TOOL_RESULT_MAX`

`exec_history` (12651–12663) and `exec_vars` (12738–12750) drop
staged rows until the `+N more\n` marker fits: `rows -= 1; w =
starts[rows];`. If the FIRST row already exceeds `out` (marker plus
row can't both fit even at `rows == 0`), `rows -= 1` wraps to
`usize::MAX` and `starts[usize::MAX]` panics on the bounds check —
`panic = "abort"` in a no_std domain is a shell crash, and the loop
guard checks the marker fit, not `rows > 0`. Unreachable today:
`tool_loop` hands both `res_buf = [0u8; TOOL_RESULT_MAX]` (896 B,
assist_toolcall.rs:291; call sites toolcall.rs:3796/3821), far
above any single row (~150 B worst). A latent precondition — a
future caller with a small `out` trips it.

### F-SS-11 (n) — `$(…)` has no subshell scoping: inner dispatch mutates live session state, unnamed in the U25 divergence list

`$(X=1)` mints into the caller's live `SHELL_VAR` table;
`$(unset x)`/`$(export x)` hit it too; `$(trap 'cmd' ERR)` arms a
real trap; `$(history -c)` clears the audit ring; `$(source tmp:f)`
runs the whole file against live state. The U25 header names the
POSIX divergences it carries (`exit`/`quit` ending only the inner
dispatch at 9399–9402, `$?` preservation at 9375–9379, absent
backticks at 5558–5560) but does not name the stateful-side-effect
class — an operator reading the header can reasonably expect the
subshell isolation POSIX gives. Compounding: an ERR trap armed
inside a `source`d subst body delivers through `u36_trap_deliver`
whose output captures into `SUBST_OUT` (it is suppressed under
SCRIPT_CAP only, not SUBST_CAP) — trap text splices into the outer
command's expansion.

### F-SS-12 (n) — `dispatch_line` silently drops bytes past `LINE_CAP` per segment; `getopts`' U36 header class is stale

Two small housekeeping notes:
- `dispatch_line`'s byte stores are `if lens[n] < LINE_CAP`
  (6278/6312/6319) — over-cap bytes drop silently. Every caller
  today feeds ≤ `LINE_CAP` (REPL `con_read_line`, `u28_expand`
  `eff[..LINE_CAP]`, `cmd_eval`'s bounded join, `TRAP_ACT` sized at
  `LINE_CAP`, `exec_line`'s `TOOL_RUN_LINE_MAX = 86`, `source` rows
  at `RC_LINE_MAX = LINE_CAP`), so it is a latent input contract,
  not a live drop.
- The U36 section header still claims `getopts` is "Class:
  ReadOnly" (comment above `TRAP_MAX`) — `script_head_class`
  reclassed it Mutating at a-shell-r3cc-corr (3284). Stale doc, no
  behavioral divergence.

## Pins

`kernel/tests/r01a-host/src/r_audit_shellsurf.rs` carries:

- **Defect pins, FAIL-on-unfixed** (assert the fixed shape, red on
  this tree): F-SS-1 checked `!n` fold, F-SS-2 nested-pipeline
  refusal/guard, F-SS-3 subst-under-pipe refusal, F-SS-4
  interactive-under-capture gate, F-SS-5 quoted-`$(` scan-time
  judgment.
- **Presence pins** for the verified invariants above (capture
  bounds/OFLOW, epoch release pairs, dense var table, checked-fold
  convention elsewhere, xargs→`dispatch` shape, SUBST_CAP reentrancy
  guard, SOURCE_DEPTH balance, RO assign/stage gates).
- **Bookkeeping pins** — MODS/ROWS admits, END decl, ledger END row,
  sidecar 5-field, re-aim marker census.
