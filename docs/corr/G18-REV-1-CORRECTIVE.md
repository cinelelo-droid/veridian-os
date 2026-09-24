# REV-G18-1 Corrective — g18-rev-1 findings discharge

Lane: `g18-r1-corr` · branch `corr/g18-r1` · cut from
`hoplite/parion-f1e092d0` tip `e4121341` (the g18-rev-1 review
merge). Both findings of `docs/g18-rev-1.md` (verdict
findings-filed 0c/0M/2m/8n — all eight mission claims verified on
merged source, these are the escapees) are discharged here on the
sanctioned fixes. Small lane — `shared/` + `userland_rt/` + the
lane's own pins/report/row/sidecar only: kernel/src untouched,
`shell/` + `assistant/` untouched; zero wire-shape changes, zero
new refusal texts (the `refused multi: ctx bound` text is
byte-identical — its semantics gained a row prefix, not a new
word).

## Dispositions

| finding | verdict | what landed |
| --- | --- | --- |
| F-G18-REV-1-1 (minor) — `multi_turn_within_prompt` under-bounds ~92B | **FIXED** — the bound is restated as the true accounting (the review's second sanctioned option): the ctx accumulator covers calls 2..N only — call 1's result rides the `TOOL_RESULT_MAX` exempt leg (`build_tool_turn` saturates at the buffer, never the ctx bound) — so composed result bytes bound at `TOOL_RESULT_MAX + MULTI_CTX_MAX` and the claimed worst is `min(composed, stage)`. The formula now sums `t\n` + `MULTI_MAX`·(`TOOL_CALL_MAX` + `\n`) + `(MULTI_MAX - 1)` joins + `TOOL_RESULT_MAX + MULTI_CTX_MAX` result bytes + the LONGEST named stop row (`refused multi: bad tool at ` + the position digit = 27+2) = **1830 ≥ 1024** and asserts `>= ASSIST_MAX_PROMPT_BYTES` — the assembled turn binds AT the stage exactly. Zero slack is provably an upper bound, not a floor: `turn_buf` IS the stage (sized `ASSIST_MAX_PROMPT_BYTES` at every call site — shell ×2, ask) and every append saturates at `buf.len()`, so `worst <= 1024` holds by construction, and any dropped byte class shrinks the sum and trips the pin (under-counting is now structurally impossible to hide). | `shared/src/assist_toolcall.rs` — `multi_turn_within_prompt` restated (`.min`-free form for the const gate: `composed_worst >= stage`); `MULTI_CTX_MAX`'s doc, `TOOL_REFUSED_MULTI_CTX`'s doc, and the module doc restated to the honest accounting. Stale `933 ≤ 1024`/`~930` claims gone. |
| F-G18-REV-1-2 (minor) — `ctx bound` stop drops an already-executed call's row | **FIXED** — the sanctioned row-prefix option: on `seq >= 2 && ctx + rlen > MULTI_CTX_MAX`, the triggering call's `\n<call>\n<result>` row lands as a bounded PREFIX — the `\n<call>\n` framing verbatim plus `res_buf[..keep]` where `keep = (MULTI_CTX_MAX - ctx).min(rlen)` — then `\n` + `refused multi: ctx bound` and `break 'seq`. An approved mutation's `applied` (or a Deny's `refused confirm-denied`) leads the row, so the verdict reaches the model; the stop row self-describes the cut; the prefix is one well-formed row — a truncated result still parses as one row, never mid-row bytes leaking into the next turn; appended result bytes still bind at `MULTI_CTX_MAX` (`ctx + keep <= MULTI_CTX_MAX` by construction). | `userland_rt/src/toolcall.rs` — the ctx-bound arm splices the prefix row before the stop row. The composed worst-case accounting is unchanged (the prefix's framing and result bytes were already inside the `MULTI_MAX`(call+`\n`) and `MULTI_CTX_MAX` terms). |

## Note dispositions (the report's 8 fidelity notes)

| note | disposition |
| --- | --- |
| **N1** (claim-4 example precision — `ls; rm` refuses `tool-unsupported`, one arm earlier than claimed) | **Recorded, no code change** — doc-precision note on the review's own phrasing; the ordering claim itself verified. The corr doc restates the correct arm (`run_verb_ok` heads refuse `tool-unsupported`; `run-verb` needs a mutate head with a bad segment). |
| **N2** (solo-parity is clean-emission-scoped — a `tag + malformed-tail` splices `bad tool at 2`) | **Recorded, no code change** — the typed surfacing is designed; the "byte-identical" claim stays scoped to clean emissions (r_g18's pins already assert the seq==1 path splices through `build_tool_turn` unchanged). |
| **N3** (toolseq's 120B stage can't mint a maximal 4-tag run — TCG legs ride short tags) | **Recorded, no code change** — documented coverage limitation; the gates are length-independent (the same grammar + bound arms walk any tag length), so the coverage claim is honest as scoped. |
| **N4** (Emit::Every re-walks the script each round; TOOL_BUDGET binds across rounds) | **Recorded, no code change** — documented budget semantics: `out.calls`/`out.run_exhausted` accumulate across the emission's whole walk and the run family's typed bound ends the turn the same way each round. |
| **N5** (buffer census — no undersized staging buffer) | **Re-verified on this tree** — `turn=[0u8;1024]`=ASSIST_MAX_PROMPT_BYTES, `res=[0u8;896]`=TOOL_RESULT_MAX, `callb=[0u8;96]`=TOOL_CALL_MAX at every tool_loop call site (shell ×2, ask) — the stage-saturation premise F-1's proof stands on. No new undersized buffer. |
| **N6** (near-max turn evicts the `[memory]` inject block — honest bound interplay) | **Recorded, no code change** — the interplay is now load-bearing by design: F-1 proves the assembled turn can bind AT 1024, so `compose_prompt`'s memory-eviction leg (history/memory pay first, `MEM_INJECT_EVICT` marks console) is the designed consequence of a stage-tight bound, not an accident of slack. |
| **N7** (inter-tag junk dropped from context — consistent with solo prose semantics) | **Recorded, no code change** — `parse_seq_at`'s `Done`/`Bad` arms end the walk on non-tag text; junk between tags never reaches a gate or the context, matching solo prose handling. |
| **N8** (ctx leg TCG coverage gap — `stop_ctx=0` in the TCG run) | **Partially addressed** — the row-prefix arm is pinned by host source-shape probes (`r_g18_r1_corr`: the `keep` bound, the `\n<call>\n<result[..keep]>` order, the stop row last); the TCG coverage gap is disclosed honestly — `stop_ctx=0` stands as the honest record that no TCG emission drove that arm (a TCG leg for the prefix would need a >512B scripted result inside a 120B toolseq stage — N3's stage bound makes it unreachable there too). |

## Host pins

`kernel/tests/r01a-host/src/r_g18_r1_corr.rs` (+`pub mod
r_g18_r1_corr;` at lib.rs END): the bound-arithmetic probes run the
production `assist_toolcall` consts (`#[path]`-mounted) — composed
worst = 1830 ≥ 1024, `multi_turn_within_prompt()` true, assembled
worst = min(composed, stage) = stage exactly; the stale
`<=`-floor formula's absence pinned in the fn body; the URT ctx arm
pinned in-order (`keep` bound → `\n`+call+`\n`+`res_buf[..keep]` →
`\n`+`ctx bound` → `break` → `ctx+=rlen` → `if denied`); lane
artifacts (corr doc + `| g18-r1-corr |` at END + sidecar fields +
own-mod-at-END); re-aim census (every whitelist admits
`r_g18_r1_corr`, every `Re-aim (g18-r1-corr)` marker present);
merged recount cells.

## Re-aims (equal-or-greater, all `Re-aim (g18-r1-corr)` marked)

- `r_g18::bounds_and_refusals_verbatim` — the stale
  `TOOL_REFUSED_MULTI_DENIED.len()` + `<= ASSIST_MAX_PROMPT_BYTES`
  needles replaced by the honest-accounting needles
  (`+TOOL_RESULT_MAX+MULTI_CTX_MAX`, `TOOL_REFUSED_MULTI_BAD.len()`,
  `>=ASSIST_MAX_PROMPT_BYTESasusize`) — strictly stronger.
- `r_g18_rev1::findings_filed` — the buggy-shape needles re-aimed
  at the post-fix shapes (F-1: the exempt-leg formula + `>=` claim;
  F-2: `TOOL_MULTI stop=ctx` → `keep` bound → `res_buf[..keep]` →
  stop row ordering) with `RESOLVED (g18-r1-corr)` doc cells.
- `r_g18_rev1` own-row pin widened `| g18-rev-1` → the `| g18-`
  family; `own_mod_at_lib_end` admits `r_g18_r1_corr` at END.
- 14 `SUCCESSORS` unions +1 admit `pub mod r_g18_r1_corr;`
  (r_iommu_r1_corr 30→31, r_lo_rev1 23→24, r_pci_rev1 21→22,
  r_pci_rev1_corr 18→19, r_plat_rev1 17→18, r_plat_wire2_rev 8→9,
  r_plat_wire2 9→10, r_plat_wire_rev1 14→15, r_plat_wire_r1_corr
  13→14, r_urt_r1_corr 24→25, r_urt_rev1 26→27, r_u22 12→13,
  r_u23 7→8, r_g17 11→12); r_llm_audit1 `LAST_OK` 6→7; last-mod
  disjunctions in r_g18/r_llm_corr1/r_llm_rev1/r_u22/r_u24/r_u25/
  r_u26; `r_plat_wire2_rev` SUCCESSORS-size table +1 ×9 +
  membership assert; `r_llm_corr1` mirror table +1 ×9.
- Census cells re-derived at merged truth: `assist_toolcall` 1,259
  → **1,285** (+26 — the honest-bound restatement + docs),
  `toolcall` 2,461 → **2,477** (+16 — the row-prefix arm);
  `shell` 8,888 and `assistant` 3,505 untouched (cells restated).
- kernel/src recount carried verbatim (no kernel/src bytes):
  246 .rs / 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
