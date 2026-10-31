# U.35 — the pipe/format verbs: `printf`, `tee`, `xargs`

Lane `u/35-pipefmt`, one commit `u35: ×N`, pushed for the architect
to merge onto `hoplite/parion-f1e092d0`.

The programmable shell — chains (U18), vars (U19), pipes (U21),
control flow (U23), `$(cmd)` (U25), `tmp:rc`/`source` (U26), glob
(U27), history+`ed` (U28), byte dumps (U29), `case` (U30), `eval`
(U31), positional params/`shift` (U32), `$((expr))`/`expr`/`let`
(U33) — still lacked the three remaining scripting-critical POSIX
primitives: formatted output, pipeline tee, and capture-to-argv.
U.35 adds all three **client-side in `shell/src/main.rs` — zero
wire changes, no `0x4B` minted, R-U-4 tmpfs-only intact.**

## `printf` — formatted output, validate-before-emit

`printf 'A=%s n=%d\n' hi 3` → `A=hi n=3`. The format string is
`u35_printf_split`'d into literal/escape runs, validated by
`u35_fmt_ok` BEFORE anything emits, then `u35_fmt_emit` renders:

- `%s` — the next argv word verbatim; a missing word prints empty.
- `%d` / `%x` — the next argv word parsed decimal, printed decimal
  or lowercase hex (`x=ff` for 255); a missing word prints `0`.
- `%%` — a literal `%`.
- `\n` → newline (the wire's `\r\n`), `\t` → tab, `\<other>` → the
  next char verbatim — `printf 'a\%b'` → `a%b`.
- An unknown spec (`%z`), a dangling `%`/`\` at the tail, or a
  non-numeric `%d`/`%x` word → `printf: bad format` — the typed
  refusal, never a silent partial row. Validation runs before the
  first con_write, so the refusal emits NO output.
- POSIX printf repeats the format on overflow; ours is the
  documented one-shot subset (the row is LINE_CAP anyway).
- No implicit trailing newline — `printf 'x'` stays mid-row like
  POSIX (the prompt already over-writes rows; documented).

## `tee` — the staged capture's write-through

`cmd | tee tmp:f` — the staged bytes write through the existing
`u14_write_gate` → `fs_open`/`u14_parent_check`/`fs_create`/
`fs_write_all` machinery (the `write`/`cp` file path verbatim:
`tee:`-prefixed refusals, `vfs_bye` + `cnode_revoke` +
`[SHELL] vfs epoch released` on every exit) AND pass through
verbatim — mid-pipe they stage onward, at the last stage they
print. `[SHELL] tee name=<path>` + `bytes=<n>` journal the write.

- The pipeless shape (`tee tmp:f`, `tee` bare, `tee` with no
  staged capture) is `usage: tee <file>` — POSIX has stdin; the
  shell's stdin IS the staged capture, so outside a pipe there is
  no stdin to write. Three refusal sites (missing arg, multi-word
  arg, no capture) — all typed, never a silent empty file.
- `tee` is Mutating wherever it runs — `TOOL_RUN_VERBS` (10) gains
  it, and `script_stage_class`/`$(` census treat it like `cp`/`rm`.
- Only tmpfs (R-U-4): `u14_write_gate` refuses `blk:`/`vfs:` names
  at the gate — tee rides the same refusal as `write`.
- F-SHELL-1-6's minted-destination arm honored: a mid-write ERR
  deletes the partial before `fs_err_show`.

## `xargs` — staged lines → argv through the SAME dispatch

`cmd | xargs <verb> [own args]` — each staged capture line becomes
one argv word appended after `<verb>`'s own args; the joined line
(`[u8; LINE_CAP]`) re-enters `dispatch` — the SAME census every
typed line takes. `[SHELL] xargs line=<joined>` journals the
composed line before the inner dispatch — one extra `cmd=` row,
the re-dispatch observable, never a second executor. So
`printf 'a\nb\nc' | xargs echo` → `a b c` (three `cmd=` rows:
printf, xargs, the inner echo).

- Bare `xargs` → `usage: xargs <verb>` (typed, never a silent
  no-op). `xargs` outside a pipe joins an empty capture — the verb
  still runs (POSIX's every-time rule).
- The join bounds at `LINE_CAP` — over-cap join, or a staged line
  past `DIFF_LINE_LEN` (`LineScan::TooLarge`), → `xargs: too many
  args` — the staged rows' `\r` folds per line, empty lines skip.
- `xargs`' stage class recurses into the inner head: `xargs rm`
  classifies Mutating exactly like `rm`; `xargs` alone is
  ReadOnly — `$(xargs rm tmp:x)` inside `tool run`/`script_gate`
  rides the inner verb's class verbatim.

## Pipe seats + HELP tail

`tee`/`xargs` join `U21_CONSUME [&[u8]; 14]` (they take stdin;
`tee` also produces its pass-through). `printf` joins
`U21_PRODUCE_ONLY [&[u8]; 25]` — a pipe-leg producer; `printf x |
wc` stages its row like `echo`/`help`. `HELP_TEXT`'s census tail
ends `... strings case expr let eval shift printf tee xargs` —
the three verbs appended at the END, in lane order. The
frozen-at-u29 `RUN_PIPE_*` mirrors in `assist_toolcall.rs` stay
verbatim (the u30/u31/u32/u33 precedent).

Zero new mutable statics — tee/xargs ride the existing U21 staged
capture (`pipe_in()`); `static mut` census stays 40.

## Staging window — 1340..1424

`cargo build --release -p shell --target x86_64-unknown-none` +
`readelf -l`: five PT_LOADs page-spans 46+6+1+1+24 = 78 payload
pages + 4 DOMAIN_STACK_PAGES + 1 DDENV = **demand 84 > 83** — the
band extends one slot upward (base 1340 kept — U.31/U.32/U.33's
documented shape): `stage_span: SlotSpan{base:1340,limit:1424}`,
`u5_spawn` `SHELL_STAGE_LIMIT=1424`, `spawn_pool.rs` comments and
every `1340..14xx`/`limit:14xx` pin needle re-aimed.

## Evidence

- Host pins `kernel/tests/r01a-host/src/r_u35.rs` (+`pub mod
  r_u35;` at lib.rs END, after `r_init_r1_corr`): verbatim needles
  for every new fn/verb/refusal/HELP tail/census array, the
  classification pins, zero-wire `!sec.contains("0x4B")`, the
  `static mut` 40 recount, staging-span pins, own artifacts
  (report + sidecar + runner + ledger END), the re-aim census.
- Re-aims equal-or-greater (`// Re-aim (u35)` markers): every
  last-mod disjunction / last-row admission / SUCCESSORS /
  FAMILIES / LAST_OK census tripped by the new END mod + END row
  admits `pub mod r_u35;` or `| U35 |` (+1 sizes); pw2r nine-tuple
  + string mirrors re-derived; `(SHELL, <LoC>)` cells and HELP
  tail needles re-aimed; `TOOL_RUN_VERBS`/`U21_*` pins bumped.
- TCG `tools/run-u35-tcg.sh` (COM1-FIFO, 15 sends): every leg in
  the choreography — the spec legs, `a%b`, `q0q`, the bad-format
  refusal, the tee write + pass-through + `cat tmp:t1`
  round-trip + both usage shapes, `a b c`, bare xargs, the two wc
  legs, `help | xargs echo` → `xargs: too many args`, and the
  `cmd=printf/tee/xargs` census counts.
- Sidecar `kernel/logs/solo-integration/u35-pipefmt.cmd.txt` —
  verbatim tails of every gate.
- `| U35 |` appended at `## U-ledger` END.

All client-side. TCG-only evidence, never hardware.
