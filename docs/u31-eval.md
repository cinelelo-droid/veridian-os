# U.31 — `eval`: the last POSIX metaprogramming primitive

Lane `u/31-eval`, one commit `u31: ×N`, pushed for the architect to
merge onto `hoplite/parion-f1e092d0`.

vars (U19) + `$(cmd)` substitution (U25) + `source` (U26) landed —
`eval` completes dynamic scripting: `eval "$CMD"`, `eval echo $$X`,
`for v in a b; do eval "$v=1"; done`. **All client-executed inside
the shell's own line loop — zero wire changes, no `0x4B` minted,
R-U-4 intact.**

## The verb

`eval [args...]` joins its arguments with single spaces (consecutive
blanks collapse — the POSIX join) and re-parses/re-dispatches the
joined text through `dispatch_line` — **the SAME pipeline a typed
line takes**: connector scan, `u19_expand`, glob, pipe split, U23
construct census. Nothing is re-implemented: `cmd_eval` only joins +
re-enters, so ShellConfirmGate's confirmed-line grammar and `tool
run`'s union gate see eval'd content exactly like the typed line
that produced it.

- `eval` alone / all-whitespace args — POSIX exit 0 (no join, no
  dispatch; the segment-cleared flag stands).
- `eval "exit"` — the quit family propagates: `cmd_eval` returns the
  inner dispatch's keep verdict, the `source`d mid-session row
  shape.
- `false; eval "echo $?"` — prints `1`: the `$?` expands on the
  OUTER segment before dispatch, reading `false`'s flag — the same
  left-to-right order sh's word expansion takes.
- `eval echo hi > tmp:x` — the redirect is inside the joined text,
  so the inner `echo`'s own `>` arm writes the file.
- Journal: `[SHELL] eval line=<joined>` prints the re-parsed text
  before every inner dispatch — the leg TCG pins, like `[!]` echoing
  the bang-expanded line.

## Bounds

- **`EVAL_DEPTH_MAX = 4`** in-flight eval frames + `static mut
  EVAL_DEPTH` — the depth gate runs BEFORE the join, so a refused
  eval isn't an eval: `eval: too deep` typed via `u26_refuse` (the
  `source: too deep` posture; the enclosing line's verdict stands via
  `CMD_FAILED`). Nested eval therefore terminates typed, never
  silently.
- **LINE_CAP by construction** — the args are a slice of a LINE_CAP
  segment and the join only removes bytes, so `joined` can never
  overflow; the inner dispatch's own per-class bounds apply verbatim.
- The `EVAL_DEPTH += 1`/`−= 1` pair balances every dispatch exit
  path — quit-family propagation decs on the way out.

## Named divergences — each the honest typed refusal

- **eval never rides a pipe stage.** `eval 'a|b' | c` would run the
  inner dispatch's pipe-staging reset inside the outer stage's
  capture, releasing it silently — so `eval` stays out of
  `U21_CONSUME`/`U21_PRODUCE_ONLY`, and an `|`-stage headed by it is
  `[SHELL] pipe refused verb=eval` + `pipe: err unsupported` at
  census. `eval 'a | b'` and `$(eval 'a | b')` still run inner pipes
  (SUBST_CAP is a separate capture door).
- **`tool run 'write …; eval …'` refuses at the union gate.** The
  joined payload's verbs hide behind the join, so the head census
  can't prove the line mutates nothing — the `edit`/`lookup`/`mem`/
  `source` exclusion class, refused pre-propose (nothing writes).

## Surfaced-and-closed: `$\x03` is `$?`

A `?` quoted in the source stores its glob sentinel (`0x03`) — but a
`?` reaching `u19_expand` right after a stored `$` is the `$?`
status form, never a glob meta. Before this lane `"echo $?"` printed
`got$?` literally (the inherited u27 quote-mask quirk). `u19_expand`
gains a `Some(GLOB_QQUEST)` arm emitting the same `0`/`1` status —
uniform with the shell's `$`-inside-quotes convention (`'$v'`
already expanded; quotes guard metas and connectors, never
`$`-syntax). Typed `echo "got$?"` and eval'd `echo got$?` now both
read the flag. One arm, no pin needles displaced (`Some(b'?')=>{`
stays verbatim), r_u27's quote-arm census untouched.

## Staging window 1340..1413

The eval section carried shell.elf's real demand 70→73 (PT_LOAD
pages + 4 stack + DDENV), 3 over the U.29 window's 1340..1410 — the
band extended three slots upward (base 1340 kept, below the llm
idx-1 floor 1500, above test-echo rodata 1300..1339), the
U.29 upward-extension precedent. `stage_span` re-declared
`SlotSpan{base:1340,limit:1413}` in `init/src/loader.rs`,
`1340..1413` in `init/src/loader/spawn_pool.rs`,
`SHELL_STAGE_LIMIT = 1413` in `u5_spawn.rs`, and every band pin
re-aimed (r28_1/r_urt_r1_corr/r_u22/r36_2/r_urt_rev1/r29_5/
r_urt_corr/r_shell_rev1/r_u31 — `Re-aim (u31)` markers). Demand 73 ==
span 73 — edge-exact, the same posture as U.29's demand-70 edge;
documented honestly, never truncated.

## TCG legs (tools/run-u31-tcg.sh)

Boot leg (LF at `irq4 armed` → `tmpfs epoch bound` → `rc name=rc`
→ `rc: no file` → `rc_lines=0 rc_err=0` → first prompt →
`serving door=97`) → `help` (eval at the HELP_TEXT tail + its row)
→ `eval && echo EVALOK` (bare eval = POSIX exit-0, the `&&` gate
fires) → `eval echo U31HI` (`eval line=echo U31HI` + `cmd=echo` +
`U31HI`) → var legs `C=echo`/`X=U31WORLD` → `eval $C U31SUB`
(dynamic dispatch — the var expands outer, the inner dispatch runs
the joined text) → `eval echo $$X` (`$$` escapes to the literal `$`
that re-parses into expansion → `U31WORLD`) → `false; eval "echo
got$?"` (`eval line=echo got1` + `got1`) → `eval 'v=U31INNER; echo
$$v'` (inner `;`-chain: `var set v` + `U31INNER`) → `for v in p q;
do eval "$v=VAL$v"; done` (`eval line=p=VALp`/`eval line=q=VALq` +
`var set p`/`var set q`; `echo $p $q` → `VALp VALq` — eval'd assigns
persist session-visible) → `eval 'echo pipe | wc'` (inner pipe
through the SAME pipeline: `cmd=wc` + `wc: 1 1 6 -`) → `eval 'echo
U31FILE > tmp:x'` (`wrote 8 bytes to tmp:x`) → `cat tmp:x`
(`U31FILE`) → `eval eval eval eval echo U31D4` (depth 4 works —
`U31D4`) → `eval eval eval eval eval echo boom` (`eval: too deep`
typed) → `eval 'echo hi' | grep h` (`pipe refused verb=eval` +
`pipe: err unsupported`) → `tool run 'write tmp:z hi; eval rm
tmp:x'` (`refused run: verb not allowed` — the union gate inside the
quoted payload) → `echo $(eval 'echo U31CAP')` (`U31CAP` — eval
inside substitution splices) → `rm tmp:x` → `eval "exit"`
(`eval line=exit` + `cmd=exit` + `console epoch released` +
`[SHELL] parked`).

`kernel/logs/solo-integration/u31-eval.cmd.txt` — CHAIN_S +
ORDER_PAIRS + detail/count rows + `VERDICT=PASS`. TCG-only evidence,
never hardware; tmpfs writes gated on `[ASSIST] serving door=97`.
