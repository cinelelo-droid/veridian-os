# g22-r2-corr — closing `g22-r1-corr-rev-1`'s three findings

The r2 corrective on the `[[tool:script]]` union census/dispatch, addressing
every finding the adversarial review filed (`docs/g22-r1-corr-rev1.md`, row
`| g22-r1-corr-rev-1 |`, verdict REVISE — 0c/0M/1m/2n). Base:
`hoplite/parion-f1e092d0` @ `a40a9c4c`; branch `g22/r2-corr`.

## R-G22-R1-REV-1-1 (minor) — FIXED, shape (a)

**Finding.** `head.contains(&b'$') → Mutating` in `script_stage_class` fired
BEFORE `script_head_class`, so expansion-minted interactive verbs —
`$(echo edit)`, `x=edit; $x`, `$(echo ask)`, `$(echo tool)`,
`$(echo toolrep)`, `$(echo toolseq)` — collapsed to Mutating and dispatched
post-confirm, where the same verb as-written refused `script: interactive`.
The union gate asked consent for the *spelled* text while the *expanded*
verb ran interactive — silent authority widening.

**Closing shape: (a), the review's preference.** In `shell/src/main.rs`
`dispatch`, after the non-UTF8 arg arm and before the `cmd=` journal, the
post-expansion head re-runs the classifier under the script capability:

```rust
if unsafe { SCRIPT_CAP }
    && tc::script_head_class(name.as_bytes()) == tc::ScriptClass::Interactive
{
    print("[SHELL] script interactive head="); print(name); print("\n");
    u26_refuse(con, "script", ": interactive");
    return true;
}
```

- Coverage is structural: `SCRIPT_CAP` arms at `exec_script` entry and clears
  at exit, so the guard holds for script rows whether they arrive via
  `exec_script` directly, a nested `source`, a `$(…)` capture leg, `eval`'s
  inner re-entry, a `case` arm, or a pipeline stage — every dispatch path a
  script row can take. REPL lines, rc rows, and the gate's own confirm-exec
  are untouched (cap unarmed there).
- It is a REFUSAL, never a re-gate: the row fails the line (`fail()` →
  `script_err` counts it), the run continues to the next row, and `cmd=` —
  the dispatched-command journal — never prints for the refused head. The
  as-written Interactive invariant is restored verbatim.
- `script_head_class` is now `pub` in `shared/src/assist_toolcall.rs` —
  freeze-safe: `tools/check-abi-freeze.sh`'s manifest does not watch that
  file.

Shape (b) — sanctioning the collapse as consent-visible — was rejected: the
consent display names the as-written union (`$(echo edit) tmp:x`), not the
verb the operator would think they approved; a minted interactive verb that
dispatches after `y` still surprises the human who read a Mutating proposal.
Shape (a) is cheap (one branch on the already-expanded name), total (every
expansion form routes through the same classifier), and honest.

**Minted-interactive traces re-mapped** (each as-written Mutating → proposed
→ approve → refused mid-run):

| Trace | Union verdict | Post-expansion head | Verdict |
|---|---|---|---|
| `$(echo edit) tmp:x` | Mutating → CONFIRM | `edit` | `script: interactive`, `script_lines=1 script_err=1` |
| `x=edit; $x tmp:x` | Mutating → CONFIRM | `edit` | `script: interactive`, `script_lines=2 script_err=1` |
| `$(echo ask)` / `$(echo tool)` / `$(echo toolrep)` / `$(echo toolseq)` | Mutating → CONFIRM | the minted verb | `script: interactive` (same site — the classifier's Interactive arm covers all six) |

## R-G22-R1-REV-1-2 (nit) — FIXED

**Finding.** `history -c` whitespace parity: the census arm matched
`arg == b"-c"` (space-only skip) while dispatch applies
`arg.unwrap_or("").trim()` (Unicode whitespace). Dead today — `exec_script`'s
bad-byte arm refuses every byte outside `0x20..=0x7e` before dispatch — but
latent if the alphabet ever widens.

**Closing.** The census arm now mirrors dispatch verbatim:
`core::str::from_utf8(tail).unwrap_or("").trim() == "-c"` → Mutating. The
non-UTF8 leg resolves identically on both sides (`unwrap_or("")` never
matches `-c`), and the printable-range evasions the review swept
(`history -c `, `history  -c`, `history -c\t`, `history -c\u{a0}`…) classify
identically census-side and dispatch-side — the latent case is closed at
the mechanism, not just pinned. The bad-byte arm (`row.iter().any(|&b|
!(0x20..=0x7e).contains(&b))` → `script: bad byte`) remains the live cover;
pin asserts it verbatim.

## R-G22-R1-REV-1-3 (nit) — FIXED, the narrower shape

**Finding.** The `echo`/`history` tail rule `tail.contains(&b'$') → Mutating`
over-gated fixed-literal forms — `$$` (splices `$`), `$?`/`$\x03` (splices
the status byte), `$5`/`$-`/`$=` (literal pass-through), trailing bare `$` —
none of which can mint a `>`.

**Closing.** New `tail_dollar_sourced(tail)` scans the tail and returns true
iff a `$` is followed by an `u19_expand`-sourced name-start — ascii
alphabetic, `_`, `{`, or `(` — verbatim the dispatch expansion's own
alphabet (`$NAME` → var lookup, `${NAME}`/`${z:-a}` → var-with-op, `$(` →
subst). These are exactly the forms whose expansion text could carry `>`
into the head's `>` scan. Everything else — `$$`, `$?`, `$\x03`, `$<digit>`,
`$-`, `$=`, `a$`, trailing `$` — is ReadOnly: dispatch splices a fixed
literal and the head's `>` scan sees it as text it could not have minted.

The `$(` span marker in `script_row_class`'s nbuf now writes `b'$'` +
`b'('` (two bytes, both quoted and unquoted arms) so the span survives into
the tail as a self-describing `$(` — the earlier lone-`$` marker made a
`$(…)` span indistinguishable from a literal `$$`/`$` tail and would have
under-gated `echo $(history)` under the narrowed predicate (caught by the
pin suite; fixed here). Existing pins `nbuf[nlen]=b'$'` ×2 and
`last_b=b'$'` ×2 are unchanged; the new `nbuf[nlen]=b'('` ×2 /
`last_b=b'('` ×2 are pinned.

**Honest bound.** `${z:-a}`-family forms still gate: the `${` head is
sourced and its fallback text can carry `>` post-expansion — correct, not
over-gating. `$(` tails stay Mutating regardless of what the span wraps.
Non-printable tails are dead anyway via the bad-byte arm (unchanged).

## Sites

- `shared/src/assist_toolcall.rs`: `script_row_class` `$(` arms (two-byte
  marker), `script_stage_class` tail rule → `tail_dollar_sourced` + the
  `history` trim-parity arm, `tail_dollar_sourced` (new), `script_head_class`
  now `pub`.
- `shell/src/main.rs`: `dispatch` — the `SCRIPT_CAP`-gated post-expansion
  Interactive refusal.
- `kernel/tests/r01a-host/src/r_g22_r2_corr.rs` (new, 7 tests);
  `pub mod r_g22_r2_corr;` at lib.rs END; `| g22-r2-corr |` row at the
  U-ledger END; sidecar `kernel/logs/solo-integration/g22_r2_corr.cmd.txt`.
- `tools/run-ai-g22-tcg.sh` legs 11–15 (g22r2): the two minted-interactive
  refusals, `echo $$`/`echo $?` ungated, `history -c` deny.
- Zero `kernel/src` bytes; zero wire bytes.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml --lib` — green; `tools/check-abi-freeze.sh`
— PASS. TCG: `tools/run-ai-g22-tcg.sh` run attempted 2026-09-25 —
iter1_exit_status=124 timed_out, every inject counter 0 (the AI-DAEMON
model-staging leg consumed the 4200s window before the shell prompt; the
identical posture g22's own committed run recorded in `g22.cmd.txt`). Legs
11–15 are staged in the runner for the next window (TCG-only evidence,
never hardware).
