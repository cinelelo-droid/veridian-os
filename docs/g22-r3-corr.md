# g22-r3-corr — closing `g22-r2-corr-rev-1`'s four findings

The r3 corrective on the `[[tool:script]]` union census + `[[tool:run]]`
line gate, discharging every finding the adversarial review of the r2
corrective filed (`docs/g22-r2-corr-rev-1.md`, row `| g22-r2-corr-rev-1 |`,
verdict REVISE — 0c/1M/2m/1n). Base: `hoplite/parion-f1e092d0` @ merged
tip; branch `corr/g22-r3`. Sanctioned shapes taken verbatim; census-first
— every fix lives in `shared/src/assist_toolcall.rs`; zero
`shell/src/main.rs` and zero `kernel/src` bytes.

## R-G22-R2-REV-1-1 (major) — FIXED

**Finding.** `script_head_class` named no `eval` → every `eval …` stage
was ReadOnly, while `cmd_eval` joins its args and re-enters
`dispatch_line` with no census — `script|eval rm tmp:v|` ran `rm` with
no consent.

**Closing shape — the review's sanction.** `eval` is structurally a mint
verb: it produces a second dispatch line whose verbs are beyond the
consent display — the same reason `source`/`.` sit in the Mutating
table. `eval` now names the **Mutating** class of `script_head_class`:

```rust
|| head == b"source"
|| head == b"."
|| head == b"eval"
```

**Every dispatch re-entry censused** — no ReadOnly row mints a mutation
verb:

| Hole shape (review, verbatim) | Census path | Verdict |
|---|---|---|
| `eval rm tmp:v` / `eval 'rm tmp:v'` | stage head → Mutating table | Mutating (gated) |
| `eval 'source tmp:f'` | stage head → Mutating table | Mutating |
| `eval 'rm;ls'` | quote-aware scan — `;` inside `'` is stage text; head eval | Mutating |
| `xargs eval rm tmp:v` / `xargs xargs eval …` | xargs arm's inner-head recursion lands on `eval` | Mutating |
| `if eval rm tmp:v; then ls; fi` / `while …; do eval …; done` / `case a in a) eval …;; esac` | construct-delimiter / `)`-arm rest re-enters the head class | Mutating |
| `eval echo hi $x` | head eval — the var-carried `>`-mint closes with the head | Mutating |
| `eval echo $$` / `eval eval rm tmp:v` | head eval | Mutating |
| `$(eval rm tmp:v) tmp:x` / `echo $(eval rm tmp:v)` | `script_subst_arm` inner re-census → `Hit(Mutating)` | Mutating |
| `ls \| eval rm tmp:v` | pipe stage head | Mutating |
| `x=eval; $x rm tmp:v` | `$`-head → derived text | Mutating |

`eval edit` **still refuses `script: interactive` mid-run**: the row
gates Mutating at census (the operator's `y` consents to the script),
then the minted `edit` head lands on the unchanged
`SCRIPT_CAP && script_head_class(name) == Interactive` guard — a
refusal, never a re-gate. `ScriptClass::Mutating` still does not appear
in `shell/src/main.rs`; no dispatch-side change was needed.

**Enshrined pin corrected.** `r_g22_r2_corr.rs`'s sanctions tuple
`("eval rm tmp:v", "eval head — inner dispatch refuses")` asserted the
hole under a false label (inner dispatch RUNS the verb). Re-aimed
(`// Re-aim (g22-r3-corr)`): the tuple now asserts Mutating under
`"eval head — a mint verb, Mutating like source"`, joined by
`("eval 'source tmp:f'", "eval mints source through the join")`.

**Run side unchanged by sanction**: `eval`/`xargs`/`source`/`rm` are
outside the run alphabets (`run_verb_union`/`run_subst_verb_ok`) — they
refuse by non-membership at every depth; the review's "keep it" is
kept (`eval ls`, `ls $(eval rm tmp:v)`, `ls $(xargs eval rm tmp:v)`
all refuse).

## R-G22-R2-REV-1-2 (minor) — FIXED

**Finding.** `run_line_gate`'s depth≠0 `history` arm kept space-only
strip while the script-side arm trims `from_utf8(tail).unwrap_or("")
.trim()` — `$(history -c\t)` slipped the census but dispatch fired
`-c` → cleared the audit ring inside a consented span.

**Closing shape — verbatim parity.** The run-side arm now reads:

```rust
let tail = &stage[head_end..];
if &stage[..head_end] == b"history"
    && (core::str::from_utf8(tail).unwrap_or("").trim() == "-c"
        || tail.contains(&b'>'))
{
    return false;
}
```

Every Unicode-whitespace `-c` shape — `-c `, `-c\t`, ` -c`,
`-c\u{b}`, `-c\u{a0}` (NBSP — UTF-8 tail, `trim()` covers it), quoted
`'-c'`/`"-c"` — refuses inside `$( )`, matching the class the verb
dispatches as. Dead variants (`-cx`, `-c x`, `-C`, `--clear`, bare
`history`, `history | wc`) stay admitted — dispatch usage-refuses
them, never a ring-clear. The space-only strip is gone from the
census; the trim-parity needle now fires twice (script arm + run
arm).

## R-G22-R2-REV-1-3 (minor) — FIXED

**Finding.** `run_subst_verb_ok` admitted `echo`+TOOL_VERBS inside
`$( )` name-only — `[[tool:run|ls $(echo $x)]]` minted a
`u14_write_gate` write from a var armed by a prior ReadOnly
`x=$(cat tmp:f)`, while `ls $(echo 'a>b')` refused (raw `>` is
quote-blind at depth≠0).

**Closing shape — the run-side sibling of the script arm.** Inside
`$( )`, an `echo`/`history` stage whose tail carries a SOURCED
expansion refuses:

```rust
if (&stage[..head_end] == b"echo"
    || &stage[..head_end] == b"history")
    && tail_dollar_sourced(tail)
{
    return false;
}
```

`tail_dollar_sourced` is the same alphabet the script side established
(`$NAME`/`${NAME}`/`$(` — the `u19_expand` name-start alphabet), so
expansion-carried and byte-carried mints now share the refusal at both
depths: `ls $(echo $x)`, `ls $(echo "$x")`, `ls $(echo ${x})`,
`ls $(echo a $x b)`, `ls $(history $x)`, `ls $(echo $x | wc)` all
refuse; a nested `$( $( )` arms at depth 1 and refuses outright. The
sanctioned direction holds: `echo $$`/`$?`/`$5`/`$@`/`$-`/trailing-`$`
tails still admit (fixed splices / unreachable frames), `$(wc $x)` /
`$(cat tmp:f)` admit (non-scanning verb / read verb), and depth-0
`echo $x` is untouched — the consent shows the line and only the
inner census arms the span.

## R-G22-R2-REV-1-4 (nit) — FIXED

**Finding.** The docs said `$N`/`$@`/`$*`/`$#` are ReadOnly "because
fixed splices can't mint `>`" — wrong reason: they read the innermost
live `source` frame; ReadOnly holds because no ReadOnly-classed row
can arm a frame.

**Closing shape.** `script_stage_class`'s tail doc and
`tail_dollar_sourced`'s doc now name the real invariant:
`u32_pos`/`u32_pos_joined`/`u32_pos_count` read frame slots armed by
`u32_pos_install` — which exists ONLY inside `u26_run_file` under
`SOURCE_DEPTH`; `u32_frame()` is `None` otherwise. Every head that
reaches a frame-armer — `source`/`.`, `eval`, `xargs`-inner,
`$( )`/var-minted heads — is Mutating at every census, so no
ReadOnly-classed row ever sees a live frame. The eval hole was the
near-miss: pre-fix, `script|eval 'source tmp:f a>b'|` would have armed
a frame ungated — REV-1-1's fix is what keeps the invariant true.

The arm-reachability pin (`rev_1_4_frame_arm_reachability`) trips if
the invariant ever breaks: positional tails stay ReadOnly, every
frame-armer path asserts Mutating, `u32_pos_install` keeps exactly one
call site, and the Mutating table keeps naming `source`/`.`/`eval` +
the `xargs` recursion arm.

## Sites

- `shared/src/assist_toolcall.rs` — `script_head_class` Mutating arm
  (+eval, doc paragraph), `script_stage_class`/`tail_dollar_sourced`
  docs (the positional invariant), `run_line_gate` depth≠0 history arm
  (verbatim trim parity) + the new echo/history sourced-tail arm,
  `run_subst_verb_ok` doc.
- `kernel/tests/r01a-host/src/r_g22_r3_corr.rs` — this lane's pins at
  lib.rs END.
- `kernel/tests/r01a-host/src/r_g22_r2_corr.rs` — enshrined tuple
  re-aimed + last-mod/last-row disjunctions admit this lane.
- `kernel/tests/r01a-host/src/r_g22_r2_corr_rev1.rs` — finding pins
  re-aimed to the closed truth (`// Re-aim (g22-r3-corr)`).
- `kernel/tests/r01a-host/src/r_g22_r1_corr.rs`,
  `kernel/tests/r01a-host/src/r_g22_rev1.rs` — stale
  `eval rm tmp:v`→ReadOnly tuples re-aimed.
- `kernel/tests/r01a-host/src/lib.rs` — `pub mod r_g22_r3_corr;` at END.
- `TRACK-U-NATIVE-USERLAND.md` — `| g22-r3-corr |` row at END of
  `## U-ledger`.
- `kernel/logs/solo-integration/g22_r3_corr.cmd.txt` — this lane's
  sidecar.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 \
  cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-shared -p veridian-shell
```

Results verbatim in the sidecar. Findings closed: **4/4** (1M + 2m +
1n). Carry: none — the run-side eval/xargs immunity is intentionally
non-membership (the review's "keep it"), and `${z:-a}`-family over-gate
residuum stands as documented in g22-r2-corr.
