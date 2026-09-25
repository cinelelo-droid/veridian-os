# U.32 — positional parameters for sourced scripts: `$1..$N` / `$#` / `$@` / `$*` / `shift`

Lane `u/32-posparams`, one commit `u32: ×N`, pushed for the architect
to merge onto `hoplite/parion-f1e092d0`.

The shell is fully programmable (U18 chains, U19 vars, U21 pipes, U23
control flow, U25 subst, U26 rc/source, U27 glob, U28 history+editor,
U29 dump/scan) but a `source`d script could not take arguments — it
had scripts but no functions. U.32 adds POSIX positional frames:
`source tmp:s a b c` binds `$1..$N`, `$#` (count), `$@`/`$*` (all
args), and `shift [n]` rotates the live frame. tmp: scripts become
functions-by-convention: `source tmp:greet Alice` where tmp:greet is
`echo hello $1` prints `hello Alice`.

**All client-executed inside the shell's own machinery: zero wire
changes, no `0x4B` minted, R-U-4 intact** — the frame is four bounded
static arenas plus a base cursor; nothing crosses a door.

## The frame

- `source <name> [args]` installs a frame before the first line
  dispatches: args join single-spaced into that slot's arena
  (`POS_ARGV[d]`), per-arg offsets (`POS_ARGV_OFF[d]`), arena len
  (`POS_ARGV_LEN[d]`), argc (`POS_ARGC[d]`), cursor (`POS_BASE[d]`).
- Depth is the EXISTING `SOURCE_DEPTH_MAX=2` bound, reused — a
  `source` inside a `source` writes the NEXT slot and a third run
  still hits `source: too deep` verbatim (the bound is never
  widened). Returning restores the caller's frame: `u32_frame()`
  reads the live depth, so after the inner file ends the outer
  frame's args are what `$1` sees again (POSIX save/restore).
- `SOURCE_ARGV_MAX = 16`: a longer arg list refuses
  `source: too many args` — typed, never a silent truncation. The
  arena is `LINE_CAP` like every other shell text bound.
- An empty arg list is a legal frame: `source tmp:s` binds argc 0 —
  `$#` → `0`, `$1`/`$@` → empty.

## Expansion — the EXISTING `$VAR` stage

Inside `u19_expand`, at the same stage `$VAR` expands (after `$$`'s
literal-dollar escape, before the alpha-name arm — the `$(` and
brace arms are untouched):

- `$<digit>` → arg N (`$1`..`$9`; `$0` → empty — there is no $0
  convention, so the shell's digit arm reads the frame at index 0
  which is empty). `$12` = arg 1 then literal `2` — POSIX's
  one-digit unbraced rule; `${12}` would be needed for twelve args
  (still bounded by `SOURCE_ARGV_MAX`).
- `$#` → the decimal count of args AFTER the current shift base
  (`argc - base`, 0-floored).
- `$@` / `$*` → the post-base args joined single-spaced (POSIX's
  default-IFS join — the shell has no IFS var; single space is the
  one shape both print).
- Braces forms — `${1}`..`${9}`, `${#}`, `${@}`, `${*}` — read the
  same helpers, so every spelling agrees.
- `$$` stays the literal-`$` escape (`cost-$$5` → `cost-$5` — the
  `$<digit>` supersession is spec-required, never ambiguated).
- `$(...)` capture: the subst arm dispatches the inner text at the
  current depth — the enclosing frame is live, so
  `echo $(echo $1)-$#` inside a 2-arg frame prints `a-2`.
- Outside any frame (`SOURCE_DEPTH == 0`) every positional form
  expands empty except `$#` which expands `0`.

## `shift [n]` — rotate the frame

- `shift` ≡ `shift 1` (POSIX's default).
- `shift 0` = no-op success — even outside any frame.
- `shift n` past the live count (`argc - base`) refuses
  `shift: past count` — typed, never a silent clamp; outside any
  frame (count 0) every `shift n>0` refuses the same.
- Non-numeric arg → `shift: bad count` (`u32_pos_index` — the
  all-digits saturating parse shared with the braces arm).
- A successful shift prints the `[SHELL] shift <n>` journal marker
  (the TCG leg's record — like `var set`'s).

## set/export/unset never touch the frame

`set`/`export`/`unset` operate on the U19 var table only —
positional params are not vars. `unset 1` → `unset: malformed name`
(the existing digit-name refusal). `unset $1` expands `$1` first —
inside a frame it unsets that NAMED var (POSIX-faithful); outside a
frame it expands empty → `usage: unset <name>`.

## Bounds recap

| bound | value | refusal |
|---|---|---|
| `SOURCE_ARGV_MAX` | 16 | `source: too many args` |
| `SOURCE_DEPTH_MAX` | 2 (existing) | `source: too deep` |
| arena per slot | `LINE_CAP` (existing) | `expand: too long` |
| shift past count | — | `shift: past count` |
| shift count shape | digits only | `shift: bad count` |

## Staging span

The positional frame + `shift` verb carried shell.elf's real staging
demand 70 → 73 (PT_LOAD + 4 stack + DDENV) — three over U.29's window
edge. The declared `stage_span` extended `SlotSpan{base:1340,limit:1410}`
→ `SlotSpan{base:1340,limit:1413}` (the loader's typed `staging demand
73 exceeds declared span 1340..1410; denied` was caught on the first
TCG boot — documented, never truncated). `u5_spawn`
`SHELL_STAGE_LIMIT` mirrors to 1413; every stage-span pin site and
`spawn_pool` comment re-aimed (r28_1/r29_5/r36_2/r_u22/r_urt_corr/
r_urt_r1_corr/r_urt_rev1/r_shell_rev1/u5_spawn).

## Evidence

- TCG: `tools/run-u32-tcg.sh` (64 sends — fixtures via `$$`
  literal-dollar escapes, outside-frame empties, single binds,
  braces, `$12` split, `$(...)` frame visibility, nested frames +
  `source: too deep` + caller restore, shift rotations + journals,
  every refusal, `unset 1`, `cost-$$5`, cleanup + `exit`).
  Sidecar `kernel/logs/solo-integration/u32-posparams.cmd.txt` —
  VERDICT=PASS.
- Evidence-run note: the first pass's `tmp:h` shift fixture totaled
  53 B — the pull-wire sentinel `D3_OP_DONE=0x35` — so tmpfs's
  serve-side `d3_wire_len_ok` refused `source` on it with
  `wire-ambiguous-len` (the typed refusal doing its job: a metadata
  row can never mint a word the wire would read as control). The
  fixture's `shift 2` line now carries a double space (54 B — args
  trim anyway, same journal), and the run's chains all mint.
- Sidecar note: run 2's post-QEMU verdict echo died on an unescaped
  `$1` under `set -u` (`exit_status=0`/`timestamp_end`/`log_sha256`
  already written); the literal is now `\$`-escaped in the runner
  and the sidecar's `VERDICT=PASS` field was completed verbatim —
  the field the fixed echo emits, chains/counts/sha all genuine.
- Host pins: `kernel/tests/r01a-host/src/r_u32.rs` +
  `pub mod r_u32;` at lib.rs END.
- Suite: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` green;
  `tools/check-abi-freeze.sh` PASS; `cargo check` clean on touched
  crates (shell).
- Re-aims at equal-or-greater (`Re-aim (u32)` markers): the
  last-row/last-mod disjunction sweep admits `pub mod r_u32;` + the
  `| U32` row (139 pin files marked), SUCCESSORS/FAMILIES/LAST_OK
  sized arrays bumped +1 with the `| U32` member appended, the pw2r
  nine-file census `[64,57,55,52,51,48,58,60,47]`, HELP_TEXT needles
  re-aimed (`... strings shift`), `(SHELL, 11406)` LoC cells +
  `11_406` count, the `static mut` census 30→35 (the five POS_*
  arenas), `u26_run_file` signature needles re-aimed
  (`args: &[&str]`).
