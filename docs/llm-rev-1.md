# LLM-REV-1 — adversarial + fidelity review of corr/llm-1 (a-llm-corr)

Lane: `llm-rev-1` · branch `rev/llm-1` · one commit `rev llm-1: ×3` ·
cut from merge tip `4aa048f0` (the corr/llm-1 merge itself —
`baf9e477` under `hoplite/parion-f1e092d0`). Subject under review:
`docs/corr/A-LLM-1.md` — eight findings (F-LLM-1-9..16) claimed
CLOSED. Verdict: **REVISE** — one major finding reopened the gate's
closed-alphabet claim (F-LLM-REV-1-1); the other seven claims verify
at the mechanism level. REVIEW ONLY — nothing in implementation
code was touched; the pins prove every claim and every evasion at
HEAD.

Fidelity conventions: the pin file `kernel/tests/r01a-host/src/
r_llm_rev1.rs` (`pub mod r_llm_rev1;` at lib.rs END) drives the
production `run_line_ok` (`#[path]`-mounted) — the evasion probes
below run the real function, not a model of it. The `$(`
substitution machinery merged BEFORE the corrective (u/25 merge
`dce92ab6`, u/26 merge `d48f7b27` / commit `302e5edc`, corr
`baf9e477`, tip `4aa048f0` — and the corrective's own header
declares its base `639e2265`, the audit merge, which PREDATES
both subst merges) — the gate was built on the pre-substitution
grammar and the corrective doc never mentions `$(`/`subst`/`source`
once. The hole is a stale-grammar gap, not a missing arm. The
false invariant itself originates in u/25's commit text —
"ShellConfirmGate::exec_line receives only post-splice text" —
true for the typed `tool run` intake, false for the tag intake
the gate actually guards.

## Findings (severity-graded)

| finding | severity | verdict | site | what the review found |
| --- | --- | --- | --- | --- |
| F-LLM-REV-1-1 | **M** | **FILED — gate evaded** | `shared/src/assist_toolcall.rs` `run_line_ok` :851-963 (no `$(` arm) vs `shell/src/main.rs` :4943 (`$(` connector scan) + :6491-6513 (inner `dispatch_line`) + :8565/:8589 (u26 source rows) | The gate replays `dispatch_line`'s chain grammar but omits the U25 `$(...)` command-substitution class entirely — `assist_toolcall.rs` contains no `$(`/`b'('`/`0x24`/`SUBST` handling (only `substr` doc words). The outer connector scan copies a `$(...)` span verbatim — its `;`/`&&`/`||`/`|` interiors are the INNER line's connectors — while the gate's own scan splits those very bytes as outer connectors. So the gate censuses the inner script's post-connector HEADS: `touch $(rm tmp:x; cat tmp:a)` passes (heads `touch`, `cat` — both union) and executes `rm`; `touch $(rm tmp:x)` passes with no tail at all. The payload class reaches the full ~45-arm dispatch table — `run` (the finding's own F-LLM-1-11 ELF-spawn reproducer), `kill`, `edit`, `echo`, `source`, `.`, `tool`, `ask`. Amplifiers: `$(source tmp:f)` runs arbitrary file rows the model staged earlier through whitelisted `write` (consent displays only `touch $(source tmp:f)`); `$(tool run rm x)` nests a consent whose prompt bytes are captured into `SUBST_OUT` (blind confirm on the real console). Honest bounds: an unlisted post-`$(` head still refuses incidentally (`$(rm x; rm y)` → head `rm y)`), the `)` gloms onto the inner's last word (`$(rm x|wc)` → head `wc)`), unclosed/nested `$(` refuse typed (`subst: unclosed`/`too deep`), captured OUTPUT can never mint connectors (0x01/0x02 sentinels exist only at scan time), one-level depth. The consent display is byte-exact — the displayed line shows `$(` verbatim; what the display cannot show is the inner dispatch's effect. |
| F-LLM-REV-1-2 | **m** | **FILED — falsified invariant** | `shell/src/main.rs` :7579-7583 (`exec_line` comment) | The comment asserts "the gated line is post-splice text — `$(...)` is evaluated by the outer line's expansion before `tool`'s dispatch ever parses a verb name, so `proposed=` always displays the final command. No raw `$(` can reach this line: the gate inherits the full grammar for free." TRUE only for the typed `tool run` path (REPL args pass u19_expand before cmd_tool parses); FALSE for the gated path itself — `[[tool:run|line]]` tag text arrives at `exec_line` verbatim (the `confirm:` re-parse requires `cl == line` byte-exact), and `u19_expand`'s `$(` arm dispatches the inner verbs inside `exec_line`'s own `dispatch_line` call. The "inherits the full grammar for free" premise is precisely the mechanism that executes verbs the gate never inspected — the comment documents and produced the F-LLM-REV-1-1 blind spot. |
| F-LLM-REV-1-3 | **n** | **FILED — doc anchor drift** | `docs/corr/A-LLM-1.md` F-LLM-1-16 row | Anchors cite `con_write_escaped` :7254-7277, `propose` call :7282; live sites are shell/src/main.rs :7536-7559 / :7564 — stale by the u25/u26 shell growth (~300 lines) under the merge tip. Sites, not semantics — the mechanism pins hold. |

## Per-claim fidelity table

| claim | verdict | evidence at HEAD |
| --- | --- | --- |
| F-LLM-1-9 nine-field scratch gate (gguf) | **VERIFIED** | gate :592-601 names all nine consumed buffers vs config sizes BEFORE first use :612; `dequant_row` `dst.len() < k` bound precedes `copy_from_slice` :189-191. |
| F-LLM-1-10 same gate verbatim (stub) | **VERIFIED** | gate :334-345 is verbatim incl. `scores < kv.capacity_tokens()` :341; bounded `rmsnorm(&scratch.x[..cfg.dim],` ×3, `softmax(&mut scratch.scores[..len])`, `scratch.ff[..cfg.hidden].iter_mut()`, checked embed :354-361; `cfg.context` bound gone. |
| F-LLM-1-11 whole-line run-tag gate | **NOT VERIFIED** | exec-arm order verified (`run_verb_ok` → `run_line_ok` → `TOOL_RUN_MAX` → `propose` → `cl == line` reparse → `exec_line`), refusal-before-propose verified — but the gate is stale against the live grammar: closed only for the pre-u25 dispatch_line (F-LLM-REV-1-1). |
| F-LLM-1-12 SEEK echo compare | **VERIFIED** | `(r & 0xffff_ffff) != D3_OP_ACK` :3055 then `(r >> 32) != off` :3064 → `seek echo drift` + `Err(D3_VFS_ERR_IO)` — the contract is `ACK | new_off<<32`: the low word carries the ACK opcode, the high word the echoed cursor; comparing the high word exactly IS the right shape (the task's `r == (off<<32)|0` alternative would conflate ACK with the echo). Documented. |
| F-LLM-1-13 `has_row_dequant` at bind | **VERIFIED** | `GgmlType::has_row_dequant()` enumerates the seven row-dequant gtypes; `bind` gates both resolve loops (`!gt.has_row_dequant()` ×2) at load — typed `BadModel` before any forward; the lazy `_` arm stays defensive; `dequant_row` dst bound rides F-LLM-1-9's arm. |
| F-LLM-1-14 RoPE f64 + named const | **VERIFIED** | `ROPE_F64_POS_EXACT_MAX: u64 = 1 << 53` named; `pos as f64 * freq` both impls; trig in f64, narrow to f32 only at the written head; no `pos as f32 * freq` survives in code sites. |
| F-LLM-1-15 retire claim-epoch fence | **VERIFIED** | claim preamble loads `JOB_CLAIM_EPOCH`, counts `JOB_CLAIM_IN_FLIGHT`, re-checks and backs out BEFORE pointer touch; `retire_job_ptrs` nulls five slots → `fetch_add` epoch → bounded drain `RETIRE_DRAIN_SPINS = 100_000` with loud `[llm_agent] retire drain timeout` on bound — Dekker-pair sound, both call sites route through it. Residual: a claim that wins the epoch check AFTER the drain completed sees ptr==0 and the bumped epoch — consistent state; the corr doc honestly names the drain-timeout window. |
| F-LLM-1-16 byte-exact consent display | **VERIFIED** | `con_write_escaped` renders every byte outside `0x20..=0x7e` as `\xNN` (0x7f and high bytes included — the bound is on the byte, not the ASCII class) into `TOOL_RUN_LINE_MAX * 4` (86·4=344 ≥ worst-case all-escape, plus flush before read); `propose` writes the line through it — the raw `con_write(self.con, line)` leg is gone. |

## Evasion census (axis 1 — every verb-minting path)

`dispatch_line` is the only door to the full alphabet. Call-site
enumeration at HEAD: `dispatch_line(` ×5 in shell/src/main.rs —
decl :4905, REPL entry :8846, `exec_line` :7584 (the gate's own
exec path), `u26_dispatch_row` :8566 (every `source`/`.`/rc row),
and the `$(` inner re-entry :6513. In `userland_rt/src/
toolcall.rs`: `run_verb_ok` ×1 (:2202, legacy first-token arm —
still required, chained before the line gate), `run_line_ok` ×1
(:2209), `propose` ×1, `exec_line` ×1 — the ONLY gate consultation
pair in the tree. `u25_subst_close` ×3, `u19_expand` ×3,
`u23_run_segment` ×3, `u26_run_file` ×3 (decl + call sites each).
Union alphabet: `TOOL_RUN_VERBS` [&str;9] ∪ `TOOL_VERBS` [&str;15]
= 23 censused verbs vs the ~45-arm dispatch table (`echo`, `edit`,
`source`, `.`, `ask`, `tool`, `run` ELF-spawn :8491, `kill` :8492,
construct heads `if`/`for`/`while`, `set`, `exit`/`quit` all
unlisted → refuse as heads).

What the gate still refuses correctly (probes, production
function): `run`/`kill`/`if`/`for`/`echo`/`exit`/`$V`/empty-stage
heads; `;`-/`&&`-/`||`-tail payloads (`ls; run /bin/x`); assign-only
segments (`A=1`); >8 segments / >8 stages; `$(` evasion
INCIDENTALLY contained only when a post-`$(` head is unlisted
(`$(rm x; rm y)`) or the `)` gloms (`$(rm x|wc)`).
Quote parity verified both scans: `'…'`/`"…"` carry bytes verbatim
(connectors inside quotes never split — `ls 'x;y'` passes and
`x;y` is literal); `#` comments iff segment-start or space-led in
BOTH (`ls;a#b` sees `a#b` as a head and refuses honestly —
`ls # rm x` truncates to `ls`); single `&`/backticks are literal
arg bytes (no background arm, no backtick subst — admission of
`ls & rm x` is consistent because `rm` is only an arg); `>`/`>>`
live inside `cmd_echo`'s own parse only; `run` inside
`if`/`for` bodies refuses at the keyword head — the shell census
itself requires construct keywords as segment heads.

The ONE uncovered minting path is the `$(` inner dispatch —
F-LLM-REV-1-1. Spliced output can never mint verbs (sentinels
are scan-time only); substitution output normalizes ` \t\r\n`
runs and control bytes to single spaces.

## Side-effect honesty (axis 5)

`shared/` diff `d48f7b27..baf9e477`: **+185 lines, all inside
`assist_toolcall.rs`** — the gate internals. "Wire alphabet
byte-identical" is honest in the alphabet sense: no new tag, op,
or verb surface (TOOL_TAG/TOOL_CALL/TOOL_RESULT bounds unchanged;
`check-abi-freeze` PASS covers the manifest rows). The one new
refusal string `TOOL_REFUSED_RUN_VERB` is a payload byte-string in
the existing refusal channel — a new refusal CLASS text, not a new
op. Fidelity note: the claim should read "wire alphabet
byte-identical; refusal-text alphabet grew one leg" — accurate as
written for the alphabet but the reader should know the refusal
surface changed shape.

## Fidelity notes

1. F-LLM-REV-1-1 is the material finding. Minimal repair shape
   for the corrective lane (not applied — review only): teach the
   gate to parse `$(` spans (`u25_subst_close`-equivalent) and
   either refuse `$(` outright on run-lines or recursively census
   the inner text through `run_line_ok`; the `$(tool …)`/`$(ask
   …)` blind-consent legs argue for refuse-outright.
2. F-LLM-REV-1-2 — exec_line's comment is the smoking gun of the
   blind spot: fix the invariant text when the gate is repaired.
3. F-LLM-REV-1-3 — anchor drift only.
4. Retire drain-timeout window is documented honestly by the corr
   lane; unreachable on this stack's claim cadence.
5. TCG/boot-level evidence not run for the review (same posture as
   the corr lane — the pins drive the production function).

## Scope touched (review lane only — no implementation edits)

- `kernel/tests/r01a-host/src/r_llm_rev1.rs` — NEW pin file.
- `kernel/tests/r01a-host/src/lib.rs` — `pub mod r_llm_rev1;` at END.
- `kernel/tests/r01a-host/src/*.rs` — ~76 re-aims at
  equal-or-greater (SUCCESSORS unions + `| llm-` last-row/
  last-mod admissions + case-table sizes), all marked
  `Re-aim (llm-rev-1)`; every prior admission preserved.
- `TRACK-U-NATIVE-USERLAND.md` — `| llm-rev-1 |` at `## U-ledger` END.
- `kernel/logs/solo-integration/llm-rev-1.cmd.txt` — sidecar.
- `docs/llm-rev-1.md` — this report.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` —
  result recorded in the sidecar.
- `tools/check-abi-freeze.sh` — result in sidecar.
- `cargo check -p veridian-kernel` and `cargo check -p
  veridian-kernel --features pci-program` — results in sidecar.

Verdict: **REVISE** — corrective lane should re-close F-LLM-1-11
against the live (post-u25) grammar; all other claims stand.
