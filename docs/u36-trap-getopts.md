# U.36 — the final POSIX builtins: `trap`, `getopts`

Lane `u/36-trap-getopts`, one commit `u36: ×N`, pushed for the
architect to merge onto `hoplite/parion-f1e092d0`.

The programmable shell — chains (U18), vars (U19), pipes (U21),
control flow (U23), `$(cmd)` (U25), `tmp:rc`/`source` (U26), glob
(U27), history+`ed` (U28), byte dumps (U29), `case` (U30), `eval`
(U31), positional params/`shift` (U32), `$((expr))`/`expr`/`let`
(U33), `read` (U34), `printf`/`tee`/`xargs` (U35) — was missing
exactly two POSIX verbs: the trap table and the option scanner.
U.36 lands both **client-side in `shell/src/main.rs` — zero wire
changes, no `0x4B` minted, R-U-4 tmpfs-only intact.** The
HELP_TEXT census tail now ends `... printf tee xargs trap
getopts` — the shell's verb set is closed.

## `trap` — the bounded trap table

The signals a POSIX shell traps don't exist in this userland —
there is no hardware signal delivery, no `kill`, no SIGSEGV
propagation to a script. The honest bound: `trap` covers exactly
the classes the shell itself can *deliver* — a **TRAP_MAX=3**
slot table over `EXIT`, `ERR`, `INT`:

- **EXIT** delivers once: when the REPL's dispatch returns the
  quit verdict (`quit`/`exit`, or a propagated `source`/`eval`
  exit), before the epoch close. `[SHELL] trap deliver EXIT`
  journals it.
- **ERR** delivers on a line's last-executed failure, at the
  shell's own legs — REPL rows plus `source`/rc rows. `$(…)` and
  eval'd text count through their enclosing line; a mid-line
  failure a later segment covers never fires (line granularity —
  POSIX's per-command rule is the documented divergence). The
  `[[tool:script]]` and `[[tool:run]]` paths never deliver: the
  consent display showed the as-written text and a trap action is
  opaque code beyond it. `[SHELL] trap deliver ERR` journals it.
- **INT** is an admitted-but-dead slot — a caller can arm it, it
  lists and resets like the others, and nothing in this userland
  raises it. Named `INT` or POSIX's `SIGINT` spelling; `0` maps
  to EXIT per POSIX's pseudo-signal.

The action is opaque code delivered through **the SAME
`dispatch_line` every typed line takes** — never a second
executor, never a parallel grammar. `TRAP_BUSY` keeps delivery
flat (an action's own failure cannot re-fire ERR, and delivery
never nests); `$?` is preserved across delivery.

Operand shapes — the action/sig boundary rebuilds from the END
(the maximal trailing run of signal names is the condition list;
the quote-strip-erased empty action is indistinguishable, the
u35 printf boundary trick verbatim):

- `trap` / `trap -p` — list armed slots as POSIX `trap --
  '<action>' <SIG>` rows; unarmed slots never print.
- `trap -` — reset every slot; `trap - <sig>...` / `trap
  <sig>...` — reset each named slot (POSIX's dash arm +
  condition-only shape carried to the bounded list).
- `trap <action> <sig>...` — arm the action on each named slot.
- `trap '' <sig>` — POSIX's ignore form is **unreachable**: the
  quote-strip grammar erases an empty quoted operand (the `echo
  ''` rule), so it arrives identical to `trap <sig>` = reset —
  the same disarm in a shell that boots unarmed.

Bounds — every one a typed refusal, never silent truncation:
unknown names → `trap: bad signal`; a sig list longer than
TRAP_MAX (`trap a EXIT ERR INT EXIT` — four names incl. the
duplicate) → `trap: too many sigs`; flag/arity shapes → `trap:
usage`. Action text bounds at LINE_CAP by construction (the arg
tail can never outgrow it).

## `getopts` — the POSIX option scanner

`getopts <optstring> <name> [args]` — one step of the scan per
call, state in the var table exactly as POSIX frames it:

- **optstring** — leading `:` = silent mode; then letters each
  optionally `:`-marked (argument required). Anything else —
  empty body, a non-letter, a `:` where a letter sits — is
  `getopts: bad optstring`.
- **argv** — with `[args]` the explicit word list is scanned
  (>`GETOPTS_ARGV_MAX`=`SOURCE_ARGV_MAX` → `getopts: too many
  args`); without them the scan rides the innermost live
  `source` frame's positional params — the U32 machinery's
  `$1..$N`, `shift`-rotated, POS_BASE-honoring.
- **binds** — OPTIND/OPTARG/name all write through `u19_assign`
  verbatim — the var-table sanction `read`/`set`/`export`/`unset`
  take (same refusal classes: `getopts: malformed name`, name/
  value bounds, `variable table full (16 vars)`); POSIX's unset
  legs ride `u19_unset`.
- **OPTIND** reads back per call — unset → 1, digits → index
  (saturating `u32_pos_index`), anything else `getopts: bad
  optind`. POSIX's internal intra-arg pointer is `GETOPT_INNER`;
  a caller-set OPTIND resets it (`GETOPT_SEEN` mismatch — POSIX's
  own reset rule).
- **end of options** — a non-option arg (left in place; OPTIND
  points AT it so `shift $((OPTIND-1))` leaves the operands), a
  consumed `--`, or exhaustion → binds name=`?`, unsets OPTARG,
  returns nonzero (the loop-end verdict — a `fail()`, never a
  refusal row).
- **reporting verbatim** — unknown option: non-silent prints
  `getopts: illegal option -- <c>` + name=`?` + OPTARG unset;
  silent binds name=`?` + OPTARG=<c>. Missing argument:
  non-silent prints `getopts: option requires an argument --
  <c>` + name=`?` + OPTARG unset; silent binds name=`:` +
  OPTARG=<c>.

## Classification + pipe seats

`script_stage_class` sees both verbs. `trap` set/reset arms
classify **Mutating** — the action string is opaque code
re-dispatched later, `source`'s own precedent; `trap`/`-p` list
forms are ReadOnly. `getopts` is **ReadOnly** — it IS the
var-table sanction (`read`'s class: the OPTIND/OPTARG/name
writes are `u19_assign` calls, no stronger than `read` itself).
Pipe seats: `trap` joins `U21_PRODUCE_ONLY` (`[&[u8]; 27]` — the
list form emits rows like `env`/`history`; a `| trap` consume
leg refuses census-side `pipe: err unsupported`); `getopts`
produces nothing — unseated, same census refusal. HELP rows:

```
  trap [-p|-] [ACTION] [SIG..] - bounded EXIT/ERR/INT trap table: list, arm, disarm
  getopts OPTSTRING NAME [ARGS..] - POSIX option scan into NAME/OPTIND/OPTARG
```

`static mut` census 40 → **45** (TRAP_ACT/TRAP_LEN/TRAP_BUSY/
GETOPT_INNER/GETOPT_SEEN — all bounded, all documented).

## Staging window — 1340..1425

`cargo build --release -p shell --target x86_64-unknown-none` +
`readelf -lW`: PT_LOAD page-spans sum 80 payload pages + 4
DOMAIN_STACK_PAGES + 1 DDENV = **demand 85 > 84** — the band
extends one slot upward (base 1340 kept — U.31..U.35's
documented shape): `stage_span: SlotSpan{base:1340,limit:1425}`,
`u5_spawn` `SHELL_STAGE_LIMIT=1425`, `spawn_pool.rs` comments and
every `1340..14xx`/`limit:14xx` pin needle re-aimed.

## Evidence

- Host pins `kernel/tests/r01a-host/src/r_u36.rs` (+`pub mod
  r_u36;` at lib.rs END, `// Re-aim (u36)`): verbatim needles for
  every new const/static/fn/dispatch arm/refusal string, the
  HELP tail + census arrays (CONSUME 15, PRODUCE_ONLY 27), the
  classification pins (trap Mutating arm, getopts ReadOnly —
  absent from the Mutating arm), zero-wire `!sec.contains("0x4B")`,
  `static mut`==45 recount, staging-span pins, own artifacts
  (report + sidecar + runner + ledger END), the re-aim census
  (markers ≥ 140 files).
- Re-aims equal-or-greater (`// Re-aim (u36)`): every last-mod
  disjunction / last-row admission / SUCCESSORS / FAMILIES /
  LAST_OK census tripped by the new END mod + END row admits
  `pub mod r_u36;` or `| U36 |` (+1 sizes); pw2r nine-tuple +
  string mirrors + the `(file,n)` tables re-derived to measured
  truth (`[77,70,68,65,64,61,71,73,60]`); `(SHELL, 14126)` /
  `(ASTOOL, 2913)` census cells measured; HELP tail needles
  re-aimed `...xargstrapgetopts`.
- TCG `tools/run-u36-tcg.sh` (COM1-FIFO, 28 sends): every leg in
  the choreography — `set z=u36deliv` + `trap 'env' EXIT` (the `env`
  action's var-table dump is what makes the delivered row unique —
  `z=u36deliv` is never journaled or echoed earlier: a literal in
  an `echo` action collides with the list row's verbatim action
  text, and a `$v` splice expands at arm-time), arm/list/`-p`, the
  ERR delivery through `badverb`, reset, `trap: bad signal`,
  `trap: too many sigs`, `set OPTIND=1` re-armed per getopts leg
  (POSIX carries the scan index across calls — the legs would
  otherwise hit end-of-options),
  the getopts binds + read-backs (`o=a`, `OPTIND=2`, `o=?`,
  `OPTARG=z`, `OPTARG=x`), `getopts: illegal option -- z`,
  `getopts: option requires an argument -- a`, `getopts: bad
  optstring`, `usage: getopts <optstring> <name> [args]`, the
  EXIT delivery at `exit` (`cmd=env` + `z=u36deliv`), and every
  `cmd=set`/`cmd=trap`/`cmd=getopts`/`cmd=echo`/`cmd=env`/
  `cmd=exit` census row counted on the wire.
- Sidecar `kernel/logs/solo-integration/u36_trap_getopts.cmd.txt`
  — verbatim tails of every gate.
- `| U36 |` appended at `## U-ledger` END.

All client-side. TCG-only evidence, never hardware.
