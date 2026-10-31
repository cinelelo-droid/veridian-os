# U-40 — the small file/stream verbs for the shell

Lane `u/40-pipeutils`. Eight POSIX-family utilities land on the
shared U17 staged arms: `paste` (side-by-side merge), `split`
(tmpfs chunk fan), `fmt` (paragraph reflow), `seq` (i64 sequence),
`yes` (bounded repeat), `mktemp` (unique tmp: name), `time`
(tick-delta re-dispatch), `uname` (fixed identity). All are
client-side shell surface — zero wire changes, no `0x4B` minted,
R-U-4 intact. One new `static mut`: `U40_MKTEMP_CTR` (the mktemp
uniqueness counter — the census moves 45→46); every other stage
rents `SORT_LINES`/`SORT_LENS` halves like `diff`/`comm`.

## Synopsis

```
paste [-d LIST] <a> <b>
split [-l N] <file> [prefix]
fmt [-w N] [name]
seq [FIRST [INC]] LAST
yes [STR]
mktemp [TEMPLATE]
time <cmd...>
uname [-a]
```

Parse discipline (the U37 grammar verbatim): flags lead, operands
follow, `--` terminates the flag scan, a dash-named file stays
reachable through its `tmp:`/`blk:` prefix. `fmt` takes an optional
operand — absent it reads the armed U21 pipe seat
(file-arg-beats-stdin) — and sits in `U21_CONSUME` (20→21).
`paste`/`split` read required file operands and `seq`/`yes`/
`mktemp`/`uname` emit rows from args alone — all six sit in
`U21_PRODUCE_ONLY` (29→35). `time` stays unseated verbatim like
`eval` — an uncensused inner-line re-dispatch, not a pipe stage.
Reads serve both namespaces (`tmp:`+`blk:`/bare→vfs through
`resolve_ns`).

## Semantics

- `paste` — emits row `i` of `a`, a delimiter, and row `i` of `b`
  side-by-side; the missing side prints empty. `-d LIST` cycles the
  delimiter list per column boundary (TAB default); `\t`, `\n`,
  `\0`, and `\x`-for-x escapes walk; a `\x` outside the table types
  `paste: bad delimiters`. Both operands stage through
  `u17_stage_lines` on the `SORT_LINES`/`SORT_LENS` halves.
- `split` — `N` lines per chunk (default `SPLIT_L_DEFAULT`=1000),
  writing `tmp:<prefix>aa`, `ab`, … (suffix = base-26 lower-alpha).
  The whole plan **preflights** `ceil(lines/N) <= U40_TMPFS_SLOTS`
  (= `DF_TMPFS_SLOTS` = 8) BEFORE any `fs_create` — an over-cap
  plan types `split: too many chunks` with zero partial writes;
  per-chunk `fs_create`+`fs_write_all` and a mid-write ERR closes +
  deletes the partial chunk honestly. Prefix must be a bare tmpfs
  name (`/`, `:` rejected, `len+2 <= VFS_NAME_CAP`) —
  `split: bad prefix` otherwise. Output row: `split: wrote <n>
  chunks`.
- `fmt` — greedy word-wrap at `N` (default `FMT_W_DEFAULT`=75,
  bound `FMT_W_MAX`=`DIFF_LINE_LEN`): words pack until the next
  would overflow, a word ≥ the width emits alone, a blank input
  row flushes the paragraph and emits blank. `-w`/`-wN`/`-w=N`
  parse; non-decimal/0/over-cap types `fmt: bad width`.
- `seq` — prints `FIRST`, `FIRST+INC`, … to `LAST` (inclusive by
  step sign); one-operand form = `seq 1 1 LAST`, two-operand =
  `seq FIRST 1 LAST`. `INC=0` types `seq: zero increment`;
  `checked_add` bounds the walk; the row cap `U40_ROW_MAX`=
  `DIFF_MAX_LINES` tails `+<rem> more` where `rem` is the exact
  remaining count in i128 (clamped u64::MAX).
- `yes` — emits `STR\r\n` (default `y`) exactly `U40_ROW_MAX` rows
  then prints `+? more` and stops cleanly — self-capped by design,
  never infinite; COM1 journals `yes capped rows=`.
- `mktemp` — fills the TEMPLATE's trailing X-run (default
  `u40XXXXXX`, the `tmp:` prefix strips) with hex digits of a live
  counter: `U40_MKTEMP_CTR` bumps once per attempt, a bounded
  `MKTEMP_TRIES`=32 loop retries `fs_stat_typed`-not-found →
  `fs_create` → close → print `tmp:<name>`. A template with no
  trailing X, an empty/`/`/`:`-bearing/over-32-byte base types
  `mktemp: bad template`; exhaustion types `mktemp: too many
  tries`. There is no RNG in the shell — the counter + stat-gated
  create is the honest uniqueness source.
- `time` — re-dispatches the inner line through `dispatch_line`
  under the shared `EVAL_DEPTH` bound (a `time` inside `time`
  inside … refuses `time: too deep` at 4) and prints `real <n>
  ticks` from the telemetry page's `cpu_ticks` field —
  `u40_ticks()` reads `U40_TELEMETRY_VA` (0x7FFF_FF00_0000, the RO+
  USER+NO_EXECUTE page mapped into every domain's vspace) +
  `U40_TICKS_OFF` (24, the `TelemetryData.cpu_ticks` slot) via
  `read_volatile`. The inner command's own rows precede the `real`
  line; the delta is `saturating_sub` honest.
- `uname` — bare prints `veridian`; `-a` prints the full row
  `veridian 0.1.0 x86_64` (`UNAME_RELEASE` tracks the kernel
  banner's `v0.1.0`). Any other flag types `uname: flag`; operands
  type `usage: uname [-a]`.

## Bounds (named consts)

| const | value | refusal |
|-------|-------|---------|
| `U40_MAX_LINES` | `DIFF_MAX_LINES` = 256 rows | `<verb>: too-large` (fmt scan) / `+? more` (seq/yes) |
| `U40_MAX_BYTES` | `DIFF_MAX_BYTES` = 33024 on the wire | `u17_stage_lines` typed err |
| `U40_ROW_MAX` | `DIFF_MAX_LINES` = 256 | `+<rem> more` tail |
| `FMT_W_DEFAULT` / `FMT_W_MAX` | 75 / `DIFF_LINE_LEN` | `fmt: bad width` |
| `SPLIT_L_DEFAULT` | 1000 | `split: bad count` |
| `U40_TMPFS_SLOTS` | `DF_TMPFS_SLOTS` = 8 chunks | `split: too many chunks` (preflight, before any write) |
| `MKTEMP_TRIES` | 32 | `mktemp: too many tries` |
| `U40_TELEMETRY_VA` + `U40_TICKS_OFF` | 0x7FFF_FF00_0000 + 24 | — (read_volatile; always mapped) |

## Typed refusals (verbatim)

```
usage: paste [-d LIST] <a> <b>          — !=2 operands
usage: split [-l N] <file> [prefix]     — 0 or >2 operands
usage: fmt [-w N] [name]                — no operand, no pipe
usage: seq [FIRST [INC]] LAST           — 0 operands
usage: mktemp [TEMPLATE]                — >1 operand
usage: time <cmd...>                    — empty inner line
usage: uname [-a]                       — bare operands present
<verb>: flag                            — a `-x` outside the verb's set (paste/split/fmt/seq/mktemp/uname)
paste: bad delimiters                   — a `\x` outside {\t,\n,\0,\x=x}
split: bad count                        — non-decimal/0 -l value
fmt: bad width                          — non-decimal/0/over-cap -w value
seq: bad number                         — non-i64 operand
seq: zero increment                     — INC=0
split: bad prefix                       — empty/`/`/`:`/over-cap prefix
split: too many chunks                  — chunk plan > 8 tmpfs slots (preflight)
mktemp: bad template                    — no trailing X / bad base shape
mktemp: too many tries                  — MKTEMP_TRIES exhausted
<verb>: tmpfs not registered            — tmpfs door absent (split/mktemp)
<verb>: too many operands               — operand beyond the verb's count
<verb>: name exceeds the 32-byte wire bound — VFS_NAME_CAP preflight
fmt: too-large                          — staged input over U40_MAX_LINES
time: too deep                          — EVAL_DEPTH bound (shared with eval)
```

Missing-file legs ride the shared `u17_epoch`/`u17_stat_open`
refusals (typed `<verb>: err <tag>` rows — never silent).

## Classification

`fmt` joins `U21_CONSUME` (`[&[u8]; 21]`); `paste`/`split`/`seq`/
`yes`/`mktemp`/`uname` join `U21_PRODUCE_ONLY` (`[&[u8]; 35]`);
`time` stays unseated (the `eval` precedent — its inner line
re-dispatches, uncensused by the pipe grammar). In
`script_head_class` (`shared/src/assist_toolcall.rs`), `split`,
`mktemp`, and `time` mint Mutating arms (split/mktemp write tmp:,
time re-dispatches an uncensused inner line); `paste`/`fmt`/`seq`/
`yes`/`uname` ride the ReadOnly fallthrough. `TOOL_RUN_VERBS`
stays `[&str; 9]`. `HELP_TEXT` gains the eight names at END plus
three usage rows; the pipe-stage help line adds `fmt`.

## Staging band

PT_LOAD page-spans sum **89** + 4 stack + 1 DDENV = demand
**94 > 91** — the band extends three slots upward, base 1340 kept:
`stage_span` = `SlotSpan{base:1340,limit:1434}` in
`init/src/loader.rs`, `SHELL_STAGE_LIMIT: u64 = 1434` in
`u5_spawn.rs`, `1340..1434` in `spawn_pool.rs` comments, and every
`1340..14xx`/`limit:14xx` pin needle re-aimed equal-or-greater.
The edge keeps 66 slots of headroom under the 1500 floor.

## Drops (named in the lane contract — not implemented)

`realpath`, `link`, `unlink`, `sync`, `sleep`, `date`, `watch`,
`timeout`. Nearest covers: `stat` resolves names (`realpath`'s
read shape), `time <cmd>` measures a command (`timeout`'s arm
shape without the kill), and tmpfs deletes ride `rm`/`split`'s
cleanup path (`unlink`'s write shape).

## Host pins

`kernel/tests/r01a-host/src/r_u40.rs` (`pub mod r_u40;` at lib.rs
END) — 10 tests: machinery consts/fns/dispatch arms + the
split-preflight/seq-i128/yes-cap flat needles; every refusal
string + the `-d`/`-l`/`-w` value-flag arms + the `--` terminator
census; help rows + `U21_CONSUME`/`U21_PRODUCE_ONLY` verbatim +
classification (`script_head_class` Mutating ×3, TOOL_RUN_VERBS
`[&str;9]`); zero-wire cell + `static mut`==46 recount; the 1434
staging span at all three sites; lib-END/ledger-END/report/
sidecar/runner presence + runner-leg needles; the re-aim census
(15 `(file,n)` tuples at +1, 16 FAMILIES tables, LAST_OK,
the pw2r nine-tuple + string mirrors, marker census ≥30); the
kernel/src recount re-measured at 246 files / 148,753 LOC /
574 `unsafe` / 138 `asm!`.

## TCG evidence

`tools/run-u40-tcg.sh` (COM1-FIFO injection, 42 sends) — five
tee-built tmp: fixtures (u40a/u40b paste pair, u40s 5-line split
leg, u40big 10-line over-cap leg, u40w two-paragraph fmt leg),
the `cat` round-trip, `paste` default+`-d :`, `fmt -w 20` file +
pipe seat, `seq` forward/descent/zero-inc, `yes` capped,
`split -l 2` + `cat tmp:partab`, `split -l 1` over-cap refusal,
`mktemp` ×2, `time seq 3`, `uname`/`-a`, the six flag refusals,
the value refusals, the missing-file/bad-prefix/bad-template
legs, the produce-only pipe-seat refusal, six usage rows, and
the parked `exit`; sidecar
`kernel/logs/solo-integration/u40_pipeutils.cmd.txt`.

**Post-U4 visibility bound (recorded honestly):** once the console
provider's `ioport_enable` mints the COM1 grant, the U4
claimed-UART gate diverts every domain `print()` — including all
`[SHELL] cmd=` markers and the verbs' output rows — to the
kernel's held ring, off the COM1 wire. No lane after U4 has run
marker-driven TCG for the same reason (u36's TCG PASS predates
U4). The runner's legs + send gating remain correct for an
observable channel; the gate is a base property, not a u40
regression.
