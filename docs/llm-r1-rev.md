# LLM-R1-REV — adversarial + fidelity review of corr/llm-r1 (llm-r1-corr)

Lane: `llm-r1-rev` · branch `rev/llm-r1` · one commit `rev llm-r1: ×3` ·
cut from merge tip `0d41254d` (the corr/llm-r1 merge itself —
`40415ac6` under `hoplite/parion-f1e092d0`). Subject under review:
`docs/llm-rev-1.md` — the three findings the corrective claimed
CLOSED (F-LLM-REV-1-1 the missing `$(` arm, F-LLM-REV-1-2 the
falsified `exec_line` invariant, F-LLM-REV-1-3 the anchor drift).
Verdict: **REVISE — 0c/1M/1m/1n** — all seven lane claims verify at
the mechanism level and the `$(` span machinery is a verbatim twin of
dispatch's, but the inner census's own invariant ("no mutation rides
inside a span") is falsified by an admitted verb's write arm and by
admitted assigns, and the "admits iff the grammar admits" claim fails
refuse-direction. REVIEW ONLY — nothing in implementation code was
touched; every probe below drives the real `#[path]`-mounted
`run_line_ok`.

Fidelity conventions: the pin file `kernel/tests/r01a-host/src/
r_llm_r1_rev.rs` (`pub mod r_llm_r1_rev;` at lib.rs END) drives the
production `run_line_ok`, extracts `run_subst_close` and
`u25_subst_close` bodies and compares them byte-for-byte modulo the
enum name, and re-pins the corr's own mechanism needles on merged
source. Honest bounds noted where a divergence is safe-direction or
dies typed inside dispatch.

## Findings (severity-graded)

| finding | severity | verdict | site | what the review found |
| --- | --- | --- | --- | --- |
| F-LLM-R1-REV-1 | **M** | **FILED — inner-census invariant falsified** | `shared/src/assist_toolcall.rs` `run_subst_verb_ok` :991 + `run_line_gate` :1023-1170 (no `>` arm) vs `shell/src/main.rs` `cmd_echo` :4130-4249 (`>`/`>>` → `u14_write_gate` → fs) + `u19_assign`/`u19_store` :6249 (`SHELL_VAR_*` static tables) | The inner alphabet's doc claims "no mutation rides inside a span" — false on two legs, both ADMITTED live: (a) `echo`'s redirect arm — `>`/`>>` are never censused connectors at any depth (the gate's scan has no `>` arm; they copy as ordinary bytes), so `touch $(echo hi > tmp:x)` and `touch $(echo hi >> tmp:x)` pass the census and the inner dispatch writes/appends real files through `u14_write_gate` (`tmp:`/`blk:` names, ≤32B wire cap — `>>` appends, so `>> tmp:rc` is a persistence-shaped leg). The consent display shows `$(echo hi > tmp:x)` verbatim — but that was true of `$(rm tmp:x)` too: the census exists precisely because displayed text isn't evaluated effect. The alphabet excluded the nine mutate heads and `write`, then re-admitted `echo` without modeling its file-write arm. (b) leading `NAME=VAL` assigns — `run_stage_verb` skips them verbatim to `u21_stage_verb`, so `touch $(X=1 cat tmp:x)` admits (the corr's own probe table pinned this at r_llm_r1_corr.rs:246 without naming it a mutation) — and the inner `u19_assign` writes the persistent `SHELL_VAR_NAMES`/`SHELL_VAR_VALS` statics (session-visible, shared with `for` variables). The named mutate heads still refuse — `$(rm …)`, `$(write …)`, `$(sed …)`, `$(source …)`/`$(. …)`, `$(edit)`, `$(tool run …)`, `$(ask …)`, `$(run …)`, `$(kill …)` all refuse, and `$(X=1 rm tmp:x)` refuses — the hole is `echo` + assigns, not a census collapse. |
| F-LLM-R1-REV-2 | **m** | **FILED — "admits iff" falsified refuse-direction** | `run_line_gate` :1128-1168 (census on `nbuf` raw bytes) + `run_subst_arm` :1193-1204 (verbatim span copy) vs `u19_expand` `$(` arm :6490-6547 (expansion BEFORE word-split) | The corr row claims "the gate admits iff the live grammar admits". The gate censuses RAW bytes while dispatch censuses post-expansion text, so `$(` spans inside leading assign-words shift the head out of the gate's view: `x=$(echo 1) cat tmp:f` refuses (the span copies verbatim; `x=$(echo` parses `NAME=…` → skipped; the next raw word `1)` becomes the verb → union miss) while the grammar expands `$(echo 1)` → `x=1` + `cat tmp:f` and runs it. `X=$(cat tmp:f)` and head-position spans (`$(echo cat) tmp:f`, `$(echo cat)$(echo tmp:x)`) refuse likewise — the latter for the honest reason that a substituted head is uncensusable at scan time. All four are refuse-direction (a grammar-admitted class refused — never the dangerous direction), but the bidirectional "iff" is false. |
| F-LLM-R1-REV-3 | **n** | **FILED — census is name-membership only** | `run_subst_verb_ok` :991-994 vs dispatch table `shell/src/main.rs` :8437-8529 + u21 role census :5595-5613 | The inner census admits heads the grammar's own table refuses: `touch $(mem)` and `touch $(lookup x)` admit (`mem`/`lookup` ∈ TOOL_VERBS but carry no dispatch arm — `unknown command` types inside the capture), and `touch $(wc | echo)`/`touch $(cat | cat)` admit though the inner line fails the u21 pipe-role census (produce-first/consume-last — `pipe unsupported` types inside the capture). The same name-only gap is pre-existing at depth 0 — `touch tmp:x | cat` admits and dies typed — the inner census inherits it. Harmless admits: every divergence dies typed inside dispatch, captured output never mints connectors, no effect escapes. |

## Per-claim fidelity table (the lane prompt's seven claims)

| claim | verdict | evidence at HEAD |
| --- | --- | --- |
| 1. `run_subst_close` twin of `u25_subst_close` | **VERIFIED** | bodies extracted and compared byte-for-byte modulo the enum name (`twin_close_scan_byte_parity`); no escape/`'`/`"`/backtick/paren/boundary divergence found — the scans are identical, all divergence lives in call context (F-LLM-R1-REV-2). |
| 2. inner alphabet = `(TOOL_VERBS ∖ write) ∪ echo` | **VERIFIED, with F-1 filed** | `run_subst_verb_ok` :991 admits `echo` or a `TOOL_VERBS` member ≠ `write`; `source`/`.`/`edit`/`ask`/`tool`/`write`/`sed`/`rm`/`run`/`kill` all refuse — `.` IS censused (unlisted → refuse); `cat $(echo tmp:x)` admits end-to-end (live-probe pinned); but `echo` carries `>`/`>>` file writes and `NAME=VAL` prefixes assign — mutation legs the invariant excludes ride the admitted alphabet. |
| 3. recursion bound exactly one level | **VERIFIED** | `run_subst_arm` :1186 `depth != 0 → None`, `run_subst_close` `$(` inside → `TooDeep`, inner census recursed at `depth + 1` only; `touch $(echo $(ls))`/`cat $(echo $(cat x))` refuse; dispatch's `SUBST_CAP`/`SubstTooDeep` machinery is the identical shape. |
| 4. consent display verbatim `$(` incl. escape paths | **VERIFIED** | `con_write_escaped` :7536-7559 writes every byte, non-printables as `\xNN` into a `TOOL_RUN_LINE_MAX·4` buffer (86·4=344 ≥ worst-case all-escape, flush-before-overflow); `propose` :7562 routes through it; `cl == line` byte-parity reparse holds — no path hides the inner verb from the human (a control byte inside the span shows as `\xNN` and the raw-byte census sees it). |
| 5. consumer ordering on every path | **VERIFIED** | `userland_rt/src/toolcall.rs` :2241-2367 — ONE `ToolCall::Run` consumer shared by solo and seq: `run_verb` → `run_verb_ok` → `run_line_ok` → `TOOL_RUN_MAX` → `gate.propose` → `cl == line` reparse → `gate.exec_line`; call-site counts are 1× each, the arm runs before `propose`, `confirm:`-in-raw refuses `confirm-required`. |
| 6. purity — no state bleeding | **VERIFIED** | `run_line_gate` carries only locals (`nbuf`, `quote`, `seg_bytes`, `last_b`); `static`/`unsafe`/`&raw` pinned absent from the body; identical verdicts under repeated and interleaved probes. |
| 7. fidelity — `cl == line`, real pins, ledger truth | **VERIFIED** | `cl == line` reparses byte-parity on the same `find_tag`+`confirm:` grammar; `r_llm_r1_corr` pins mount the REAL `assist_toolcall.rs` (lib.rs `#[path]` mount — host tests import `crate::assist_toolcall`); the corr's admitted `cat $(echo tmp:x)` is a live-probe pin, not an assertion; `RunSubst`/`run_subst_close`/`run_subst_verb_ok`/`run_subst_arm`/depth-tagged `run_line_gate` all verified verbatim in merged source (`corr_mechanism_still_verbatim`). |

## Adversarial census (axes run, verdicts)

- **Escape/`'`/`"` toggling inside the span**: the two scans are
  byte-twins — no divergence possible inside `run_subst_close` itself.
  Quote-toggled bytes inside a span can't desync because dispatch's
  rescan sees the identical bytes (the delimiters strip identically
  since both scans suppress them symmetrically). CLOSED — twin-compare
  pin.
- **Backtick/`)`-glomming**: backticks are ordinary bytes to both
  scans (no backtick arm in either grammar); a `)` inside a quoted
  run is quote-suppressed in both. CLOSED.
- **`>` as a censused connector**: the gate never had a `>` arm —
  correct at depth 0 (no admitted head redirects except `write`'s own
  grammar which is name-checked separately) but F-LLM-R1-REV-1 at
  depth 1 (echo's redirect is invisible to a name census). FILED.
- **Raw-vs-expanded heads**: F-LLM-R1-REV-2. FILED.
- **Pipe-role census**: F-LLM-R1-REV-3 — name-only at both depths;
  `touch tmp:x | cat` notes the depth-0 gap predates the corrective.
  FILED.
- **`mem`/`lookup` non-verbs**: F-LLM-R1-REV-3 — admitted, die typed
  inside the capture. FILED.
- **`nbuf` truncation**: the `run` arm refuses `rest.len() >
  TOOL_RUN_LINE_MAX` at parse (:515) — the normalized buffer can never
  truncate a parsed line; bytes past 86 are unreachable. CLOSED
  (dead-by-construction, defensive guard).
- **`cl == line` reparse bound**: `confirm:` re-wrap fits the
  `TOOL_TAG_INNER_MAX` window exactly because `run`'s inner bound is
  `TOOL_RUN_LINE_MAX` — the re-entry re-parses by construction.
  VERIFIED.
- **State bleeding**: none — pure locals, verdict-stable under
  interleaved calls. VERIFIED.

## Re-aims applied (equal-or-greater, `Re-aim (llm-r1-rev)` markers)

14 SUCCESSORS unions admit `pub mod r_llm_r1_rev;` beside the corr's
admission + their `const SUCCESSORS: [&str; N]` sizes grew +1 each;
r_plat_wire2_rev's size table grew +1 per file; 9 last-mod
disjunctions admit it (r_u22, r_u24, r_u25, r_u26, r_g18,
r_g18_rev1, r_llm_corr1, r_llm_rev1, r_llm_audit1); r_llm_r1_corr's
own cells re-aimed to own-or-successor (`own_mod_at_lib_end`,
`u_ledger_row_at_end`). No admission was removed; every marker reads
`Re-aim (llm-r1-rev)`. The `| llm-r1-rev |` row lands inside the
existing `| llm-` prefix whitelists.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — verbatim tails in the
  sidecar
- `tools/check-abi-freeze.sh` — verbatim in sidecar
- `cargo check -p veridian-kernel` — verbatim in sidecar
- `cargo check -p veridian-kernel --features pci-program` — verbatim
  in sidecar
