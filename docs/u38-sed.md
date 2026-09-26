# U-38 — `sed`: a bounded stream editor for the shell

Lane `u/38-sed`. `sed` is the scripting sibling of `edit`/`diff` —
a non-interactive line editor usable inside `|` pipelines. This is
a deliberately bounded subset: literal-substring patterns only
(the grep engine's grammar — no regex is minted), tmpfs input or
the U21 pipe seat, stdout-only output (never a write-back — `edit`
is the in-place surface).

## Synopsis

```
sed [-n] [-e <cmds>].. [<cmds>] [tmp:<file>]
```

A script is a comma-free command list; each command is
`[<addr>[,<addr>]]<op>`:

| op | effect |
|----|--------|
| `p` | print the row (on top of the auto-print unless `-n`) |
| `d` | drop the row (skips the auto-print) |
| `s/old/new/[gp]` | substitute first hit per row; `g` substitutes every hit; `p` prints the substituted row |

Addresses:

| form | selects |
|------|---------|
| `N` | the 1-based row number |
| `$` | the last row |
| `/lit/` | rows containing the literal substring |
| `a,a` | the inclusive range — a `/lit/,/lit/` pair latches from the first match until the second |

`-e` chains up to `SED_MAX_CMDS=8` scripts; `-n` suppresses the
auto-print (the `/lit/p` and range legs' dominant shape). Input is
the trailing `tmp:` operand — read through the shared
`u17_stage_lines` epoch arm — or the U21 pipe seat (`pipe_in()`
split on the same `\n` row grammar; a trailing partial row counts
as a row).

## Bounds (named consts)

| const | value | refusal |
|-------|-------|---------|
| `SED_MAX_LINES` | 256 rows staged | `sed: too-large` |
| `SED_MAX_LINE` | `DIFF_LINE_LEN` per row | `sed: too-large` |
| `SED_MAX_OUT` | `PIPE_MAX` cumulative output | stops emitting, typed |
| `SED_MAX_CMDS` | 8 commands total | `sed: too many commands` |
| `SED_PAT_MAX` | `GREP_PAT_MAX` pattern cap | `sed: bad script` |
| `SED_MAX_BYTES` | file-size cap (u17 scan) | `sed: too-large` |

Zero new `static mut` — input rows reuse `SORT_LINES`/`SORT_LENS`
through `split_at_mut(SED_MAX_LINES)` (the census stays 45).

## Typed refusals (verbatim)

```
usage: sed [-n] [-e c].. <c> [tmp:f]      — no script at all
sed: bad script                          — malformed address, range, op, or s/// field
sed: unsupported flag                    — a `-`-word that is not -n/-e/--/-i
sed: in-place not supported; use edit    — the -i steer
sed: too many operands                   — a second file token
sed: only tmp: file operands             — blk:/bare/vfs names read nothing
sed: name exceeds the 32-byte wire bound — checked before u14_parent_check
sed: too many commands                   — >SED_MAX_CMDS
sed: too-large                           — over SED_MAX_LINES / SED_MAX_LINE / SED_MAX_BYTES
```

Missing-file legs ride the shared `u17_epoch`/`u17_stat_open`
refusals (typed `sed: err ...` rows — never silent).

## Classification

ReadOnly — `sed` joins `U21_CONSUME` (`[&[u8]; 16]`, last member)
as a pipe-capable consumer and stays out of `TOOL_RUN_VERBS`
(`[&str; 9]` after the recensus); no Mutating arm (it never
writes). Zero wire changes — all client-side, no `0x4B` minted,
R-U-4 tmpfs-only intact.

## Staging band

PT_LOAD page-spans sum 82 + 4 stack + 1 DDENV = demand **87 > 86** —
the band extends one slot upward, base 1340 kept (the U.31..U.36
shape): `stage_span` = `SlotSpan{base:1340,limit:1427}` in
`init/src/loader.rs`, `SHELL_STAGE_LIMIT: u64 = 1427` in
`u5_spawn.rs`, `1340..1427` in `spawn_pool.rs` comments, and every
`1340..14xx`/`limit:14xx` pin needle re-aimed.

## Host pins

`kernel/tests/r01a-host/src/r_u38.rs` (`pub mod r_u38;` at lib.rs
END) — 10 tests: machinery consts/types/helpers + dispatch arm +
staging arms + eval-leg flat needles; every refusal string + the
bad-script count (≥8) + the name-bound-before-parent-check order;
help row + `U21_CONSUME` verbatim + classification; zero-wire cell
+ `static mut`==45 recount; the 1427 staging span at all three
sites; lib-END/ledger-END/report/sidecar/runner presence +
runner-leg needles; the re-aim census (15 `(file,n)` tuples, 16
FAMILIES tables, LAST_OK `[&str; 61]`, the pw2r nine-tuple
`[83usize,77,75,71,71,68,78,80,67]` + string mirrors, marker census
≥100); the kernel/src recount re-measured at 246 files /
148,528 LOC / 571 `unsafe` / 135 `asm!`.

## TCG evidence

`tools/run-u38-tcg.sh` (COM1-FIFO injection, 17 sends) — the
tee-built `tmp:sed.in` fixture, s/// first-hit + `g` rows, `-n`
print, both range forms, `Nd`, `-e` multi-script, the pipe-seat
substitute, and all five refusal legs verbatim; sidecar
`kernel/logs/solo-integration/u38_sed.cmd.txt`.

**Post-U4 visibility bound (recorded honestly):** once the console
provider's `ioport_enable` mints the COM1 grant, the U4
claimed-UART gate diverts every domain `print()` — including all
`[SHELL] cmd=` markers and sed output rows — to the kernel's held
ring, off the COM1 wire. The live run reached `[uart] claimed by
23` + the `U3WIRE` write-ack and stopped being observable; no lane
after U4 has run marker-driven TCG for the same reason (u36's TCG
PASS predates U4). The runner's legs + send gating remain correct
for an observable channel; the gate is a base property, not a u38
regression.
