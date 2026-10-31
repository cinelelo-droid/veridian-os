# SHELL-SURFACE-R1-CORRECTIVE — `corr/shell-surface-r1`

Corrective for `docs/audits/AUDIT-SHELL-SURFACE.md` (lane
`audit/shell-surface`, verdict **0c/2M/3m/7n**), closing both majors,
all three minors, and all seven n-notes. Production scope:
`shell/src/main.rs` only (+205 LoC net, 17,007 → 17,212). Zero
wire/ABI drift — no contract ordinal, op, or word moved; two new
*typed refusal strings* join the shell's own vocabulary
(`pipe: nested`, `subst: nested`) plus two `no-stdin` members
(`edit: no-stdin`, `confirm: no-stdin`) and one line refuse
(`line: too long`).

## F-SS-1 (M) — `u28_expand`'s `!n` fold wrapped mod 2^64 — CLOSED

The defect: `n = n * 10 + (b - b'0') as usize` folded the digit spec
unchecked — release has no `overflow-checks`, so
`!18446744073709551618` resolved `u28_entry(2)` and dispatched a
stored command the operator never asked for.

The fix: the fold is `n.checked_mul(10).and_then(|v| v.checked_add(d))`
inside `u28_expand`; on overflow the arm returns
`U28Expand::Refuse(": no such entry")` — the same refusal an
out-of-range index takes. Every other numeric fold in the module was
already checked; `!n` now joins them.

## F-SS-2 (M) — `PIPE_*` statics were not reentrant — CLOSED

The defect: `u23_run_segment`'s unconditional `PIPE_CAP = false;
PIPE_IN_ACTIVE = false; PIPE_OUT_LEN = 0; PIPE_IN_LEN = 0;
PIPE_OFLOW = false` reset ran ahead of the stage loop. A nested
`dispatch_line` reaching the pipeline executor while an outer stage's
statics were still armed (xargs composing `eval`/`time`/`source`, or
an ERR trap inside `source`-in-`xargs`) clobbered the outer capture:
`PIPE_OUT` dropped, downstream stages read inner leftovers, the inner
last stage's output leaked to the wire.

The fix is the refusal the audit prescribed as the honest model:
before the reset, `if unsafe { PIPE_CAP || PIPE_IN_ACTIVE }` refuses
`pipe: nested` typed (fail + line + COM1 journal). Save/restore was
considered and rejected as dishonest — the capture doors are
single-buffer by design: `con_write` has exactly one PIPE_OUT and one
SUBST_OUT; restoring a clobbered outer buffer after the inner run
would resurrect a capture whose bytes the inner dispatch already
interleaved. Refusal is the mechanism a single-buffer shell can
honestly offer. A nested **non-pipeline** segment still composes:
it dispatches into the outer stage's capture like always, since the
single-stage path never touches the PIPE_* reset.

## F-SS-3 (m) — `$(…)` under an armed outer PIPE_CAP — CLOSED

The defect: `con_write`'s door order is PIPE > SUBST > SCRIPT, so a
`$(…)` expanding while an outer pipeline's PIPE_CAP was armed spliced
empty — and worse, the inner dispatch's output wrote the outer
stage's PIPE_OUT.

The fix: `u19_expand`'s `$(` arm now refuses
`Err(U19ExpandErr::SubstNested)` when `PIPE_CAP || PIPE_IN_ACTIVE`
is armed — after the `SUBST_CAP` self-guard (a `$(` inside `$(…)`
still takes `subst: too deep`), before the capture arms. All three
expand-site callers (`u23_run_segment`, `u23_chain_node`'s for-words
path, the `for` head expander) map it to `u25_err(con, b"nested")`
→ `subst: nested`. Composition order note: a `$(` at the TOP of
`u23_run_segment` expands before any pipe statics arm, and an inner
pipeline arm refuses `pipe: nested` earlier — so this gate only ever
sees the nested-dispatch legs (xargs/eval/time/source/trap text).

## F-SS-4 (m) — interactive verbs ran blind prompts under capture — CLOSED

The defect: `cmd_edit`'s sub-REPL and `ShellConfirmGate::propose`'s
`confirm? [y/n]` prompt both `con_read_line` under capture — under
`$(edit tmp:x)` the prompt bytes landed in SUBST_OUT while the read
blocked on bytes that never come. `read` already carried the gate
(`PIPE_CAP || SUBST_CAP || SCRIPT_CAP` → `read: no-stdin`); the
interactive verb class didn't.

The fix extends `read`'s posture verbatim: `cmd_edit` refuses
`edit: no-stdin` before the REPL arms; `propose` writes
`confirm: no-stdin` into the capture (typed evidence, not a silent
deny) and returns `Deny`. `ask`/`tool`/`toolrep`/`toolseq` all route
through `propose`, so one gate covers the class.

## F-SS-5 (m) — quoted `$(` skipped the scan-time grammar check — CLOSED

The defect: `dispatch_line`'s quote arm consumed bytes verbatim until
the closing quote, so `'…$(x'` skipped `u25_subst_close` — the
`subst: unclosed` refusal fired only at expansion, after earlier
segments already dispatched. "A half-parsed line never runs" failed
quoted.

The fix: the quote arm now probes `b'$'` + `(` and runs the SAME
`u25_subst_close` judgment — `subst: unclosed`/`subst: too deep`
refuse the whole line at scan time; a closed span stores verbatim
(the cleared interior's `;`/`|`/`&&` are the inner line's connectors,
never this scan's — same as unquoted).

## N-notes — all seven dispositioned

- **F-SS-6** `u19_var_restore` lossy edges — CLOSED: a body that
  `unset` the name and filled the table makes the restore mint a
  slot; a full table refuses. The void exit-path restore can't
  surface a refusal, so a dropped store now journals
  `[SHELL] var restore dropped` instead of being silently discarded.
- **F-SS-7** single-NEXT stat drain — CLOSED: `fs_stat_typed` and
  `fs_stat_pair` drain one `next_word` per staged word through
  `d3_pull_word` (Data keeps draining, Sentinel/Lapsed ends) — an
  over-delivering provider's extra words drain too; bounded by the
  finite staged window.
- **F-SS-8** `push_*_lim` n>len panic precondition — CLOSED:
  `push_str_lim` clamps `n` to `buf.len()` (room 0, whole tail
  records in `clip`) instead of slicing out of bounds;
  `push_dec_lim` delegates, so both covered.
- **F-SS-9** `elif` stray-class miss + dead arms — CLOSED: `elif`
  joins `u23_delim` (top-level `elif` → `elif: stray` like every
  sibling) and the dispatch stray arm. The `u23_delim(h) ||
  h == b"elif"` sites keep their now-subsumed disjunct — pinned
  verbatim by r_u23.
- **F-SS-10** `exec_history`/`exec_vars` `rows -= 1` underflow → OOB —
  CLOSED: the `+N more` trade floor-guards `rows == 0` — nothing
  staged means nothing to drop for the marker; `starts[rows]` can't
  underflow-read.
- **F-SS-11** `$( )` live-state mutations unannounced — CLOSED by
  documentation, which is the honest disposition: the inner dispatch
  is the SAME shell, not a subshell. The U25 header now names the
  live-state rule explicitly (vars, positional frames, trap table,
  history `-c` all persist; `CMD_FAILED` is the one state restored).
  Changing the semantics would need a save/restore the audit's own
  model doesn't admit — named, not hidden.
- **F-SS-12** dispatch_line's silent LINE_CAP drop + stale U36
  getopts-class doc — CLOSED: an over-LINE_CAP byte arms `line_over`
  and the whole line refuses `line: too long` before any dispatch
  (unreachable today — every caller feeds ≤LINE_CAP — but the drop
  is now a typed refusal, never a silent truncation); the getopts
  `Class:` comment reads Mutating, matching `script_head_class`.

## Gates

Host suite + `check-abi-freeze.sh` + kernel check ×4 profiles +
shared/shell/userland_rt/assistant/init/registry/bootcheck/pm +
crate tests — verbatim tails in
`kernel/logs/solo-integration/shell-surface-r1-corr.cmd.txt`.
