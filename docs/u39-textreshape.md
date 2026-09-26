# U-39 — the text-reshape verbs for the shell

Lane `u/39-textreshape`. Six POSIX row-shapers land on the shared
U17 staged arms: `nl` (line numbering), `tac` (line-order
reversal), `rev` (per-line byte reversal), `fold` (hard wrap),
`comm` (three-column sorted-file compare), `join` (field
equijoin). All are client-side shell surface — zero wire changes,
no `0x4B` minted, R-U-4 intact, zero new `static mut` (staged rows
rent `SORT_LINES`/`SORT_LENS` halves like `diff`/`sed` — the census
stays 45).

## Synopsis

```
nl [-b t|a] [name]
tac [name]
rev [name]
fold [-w N] [name]
comm [-1] [-2] [-3] <a> <b>
join [-1 F] [-2 F] [-t C] <a> <b>
```

Parse discipline (the U37 grammar verbatim): flags lead, operands
follow, `--` terminates the flag scan, a dash-named file stays
reachable through its `tmp:`/`blk:` prefix. `nl`/`tac`/`rev`/`fold`
take an optional operand — absent it they read the armed U21 pipe
seat (file-arg-beats-stdin) — and sit in `U21_CONSUME` (16→20).
`comm`/`join` take two required file operands and sit in
`U21_PRODUCE_ONLY` (27→29). Reads serve both namespaces
(`tmp:`+`blk:`/bare→vfs — the sibling read-verb contract, not
sed's tmp-only restriction).

## Semantics

- `nl` — `-b t` (default) numbers only non-empty rows; `-b a`
  numbers all; emitted shape `<n>\t<line>` (1-based index, tab,
  row bytes — within `LINE_CAP`).
- `tac` — stages the operand's rows and emits them last-to-first.
- `rev` — reverses each row's bytes; row order preserved.
- `fold` — each row emits as `⌈len/w⌉` chunks of ≤`w` bytes, no
  word-boundary care (hard wrap). `-w`/`-wN`/`-w=N` parse.
- `comm` — merge on whole-line compare: a-only rows print in
  column 1, b-only in column 2, common in column 3; each `-N`
  suppresses its column and the surviving columns' leading tabs
  shrink left (`comm -12` emits the clean intersection — the GNU
  shape).
- `join` — equijoin on key field `F` (default 1, per-file `-1`/`-2`),
  separator `-t C` one byte (default space); equal-key runs emit
  the a-run × b-run cross product, output shape
  `<key><sep><a's other fields><sep><b's other fields>`; a field
  index past the line's count is empty (the byte-split grammar —
  doubled separators mint empty fields).

## Bounds (named consts)

| const | value | refusal |
|-------|-------|---------|
| `U39_MAX_LINES` | `DIFF_MAX_LINES` = 256 rows | `<verb>: too-large` |
| `DIFF_LINE_LEN` | 128 per row | `<verb>: too-large` |
| `U39_MAX_BYTES` | `DIFF_MAX_BYTES` = 33024 on the wire | `<verb>: too-large` (preflight) |
| `FOLD_W_DEFAULT` | 80 | — |
| `FOLD_W_MAX` | `DIFF_LINE_LEN` (wider never wraps a staged row) | `fold: bad width` |

Zero new `static mut` — `tac`/`comm`/`join` stage in
`SORT_LINES`/`SORT_LENS` through `split_at_mut(U39_MAX_LINES)`
(the `diff` two-half split), the streaming verbs ride
`u17_scan_lines`/`u21_pipe_lines` closures (the census stays 45).

## Typed refusals (verbatim)

```
usage: nl [-b t|a] [name]               — no operand, no pipe
usage: tac [name]                       — "
usage: rev [name]                       — "
usage: fold [-w N] [name]               — "
usage: comm [-123] <a> <b>              — fewer than two operands
usage: join [-1 F] [-2 F] [-t C] <a> <b> — "
<verb>: flag                            — a `-x` outside the verb's set (all six)
nl: bad style                           — `-b` outside {t,a}
fold: bad width                         — non-decimal, 0, or >FOLD_W_MAX
join: bad field                         — non-decimal or 0 field number
join: separator must be one char        — `-t` value longer than 1 byte
join: bad separator                     — `-t` at end of args
comm: unsorted / join: unsorted         — a row/key below its file's previous
<verb>: too many operands               — operand beyond the verb's count
<verb>: name exceeds the 32-byte wire bound — VFS_NAME_CAP preflight
<verb>: too-large                       — over U39_MAX_LINES / DIFF_LINE_LEN / U39_MAX_BYTES
```

Missing-file legs ride the shared `u17_epoch`/`u17_stat_open`
refusals (typed `<verb>: err ...` rows — never silent).

## Classification

ReadOnly — `nl`/`tac`/`rev`/`fold` join `U21_CONSUME`
(`[&[u8]; 20]`), `comm`/`join` join `U21_PRODUCE_ONLY`
(`[&[u8]; 29]`); `TOOL_RUN_VERBS` stays `[&str; 9]` (all six
classify through the `script_head_class` fallthrough — no Mutating
arm). `HELP_TEXT` gains the six names at END plus two usage rows;
the pipe-stage help line lists the four consumers.

## Staging band

PT_LOAD page-spans sum **86** + 4 stack + 1 DDENV = demand
**91 > 87** — the band extends four slots upward, base 1340 kept:
`stage_span` = `SlotSpan{base:1340,limit:1431}` in
`init/src/loader.rs`, `SHELL_STAGE_LIMIT: u64 = 1431` in
`u5_spawn.rs`, `1340..1431` in `spawn_pool.rs` comments, and every
`1340..14xx`/`limit:14xx` pin needle re-aimed. Honest note: the
g26 merge had already carried the merged demand to 89 unmeasured
(its `assist_toolcall` legs link into shell.elf but its lane never
re-measured the band) — u39's own growth is +2 pages over u38's
87; the 1431 edge still keeps 69 slots of headroom under the llm
idx-1 floor at 1500.

## Host pins

`kernel/tests/r01a-host/src/r_u39.rs` (`pub mod r_u39;` at lib.rs
END) — 10 tests: machinery consts/fns/dispatch arms + the merge-leg
flat needles; every refusal string + the value-flag arms + the `--`
terminator census; help rows + `U21_CONSUME`/`U21_PRODUCE_ONLY`
verbatim + classification; zero-wire cell + `static mut`==45
recount; the 1431 staging span at all three sites;
lib-END/ledger-END/report/sidecar/runner presence + runner-leg
needles; the re-aim census (15 `(file,n)` tuples at +1, 16
FAMILIES tables, LAST_OK `[&str; 64]`, the pw2r nine-tuple
`[86usize,79,77,74,73,70,80,82,69]` + string mirrors, marker
census ≥95); the kernel/src recount re-measured at 246 files /
148,528 LOC / 571 `unsafe` / 135 `asm!`.

## TCG evidence

`tools/run-u39-tcg.sh` (COM1-FIFO injection, 41 sends) — nine
tee-built tmp: fixtures (sorted/blank-line/key-field/colon-sep/
deliberately-unsorted), the `cat` round-trip, all six verbs on
their operands plus the four pipe-seat legs, comm's three
suppression columns, join's `-1/-2`/`run cross-product`/`-t :`
legs, both unsorted refusals, and the full refusal battery
verbatim; sidecar `kernel/logs/solo-integration/u39_textreshape.cmd.txt`.

**Post-U4 visibility bound (recorded honestly):** once the console
provider's `ioport_enable` mints the COM1 grant, the U4
claimed-UART gate diverts every domain `print()` — including all
`[SHELL] cmd=` markers and the verbs' output rows — to the
kernel's held ring, off the COM1 wire. No lane after U4 has run
marker-driven TCG for the same reason (u36's TCG PASS predates
U4). The runner's legs + send gating remain correct for an
observable channel; the gate is a base property, not a u39
regression.
