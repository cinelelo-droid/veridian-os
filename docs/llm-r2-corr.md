# LLM-R2-CORR — corrective for docs/llm-r1-rev.md (REVISE — 0c/1M/1m/1n)

Lane: `llm-r2-corr` · branch `corr/llm-r2` · one commit `llm r2 corr: ×1` ·
cut from merge tip `a453befd` on `hoplite/parion-f1e092d0`. Subject:
the three findings `docs/llm-r1-rev.md` filed against the `run_line_ok`
`$(` arm — **F-LLM-R1-REV-1 (M)** mutation riding inside spans through
non-censused arms, **F-LLM-R1-REV-2 (m)** the raw-bytes-vs-post-expansion
refuse-side divergence, **F-LLM-R1-REV-3 (n)** name-membership census at
both depths. Verdict: **FIXED ×2, NAMED ×1** — the two census holes are
closed on the sanctioned shapes (full connector alphabet + dispatchable
membership, both depths), and the can't-know bound is named honestly at
the gate and pinned refuse-side. Scope: `shared/src/assist_toolcall.rs`
only — kernel/src untouched, wire shape unchanged, no new pub surface,
every refusal typed (`run: verb not allowed`).

## Dispositions

| finding | severity | disposition | what changed |
| --- | --- | --- | --- |
| F-LLM-R1-REV-1 | **M** | **FIXED** | `run_line_gate` now censuses the FULL connector alphabet inside `$(`: `if depth != 0 && b == b'>' → return false` at the raw byte (fires inside quotes too — `cmd_echo`'s `arg.find('>')` runs on the quote-stripped arg, so a quoted `>` redirects identically in production), and a leading `NAME=VAL` word per stage refuses at depth≠0 through the same `run_assign_shape` membership dispatch's `u19_assign_shape` implements. The union alphabet at depth 0 keeps `>` uncensused — its only write arms are the named mutate heads, censused at the stage census. |
| F-LLM-R1-REV-2 | **m** | **NAMED — can't-know bound, pinned refuse-side** | The gate censuses the line as written; dispatch re-censuses post-expansion — a `$(` inside a leading assign-word or in head position moves the post-expansion head out of the census's view, so `x=$(echo 1) cat tmp:f` and `$(echo cat) tmp:f` refuse though the grammar would run them. The doc on `run_line_gate` names this `F-LLM-R1-REV-2` deliberate: the divergence is refuse-side only — never the admit direction — the safe direction for a gate whose display must bound what exec can do. NOT weakened to admit: the census can't see substitution results. `r_llm_r1_rev`'s refuse legs still refuse, its arg-position admits still admit, and the pin now asserts the bound is named in the gate doc. |
| F-LLM-R1-REV-3 | **n** | **FIXED** | Dispatchability replaces name-membership: `lookup`/`mem` (TOOL_VERBS members carrying no dispatch arm — `unknown command` inside the confirmed exec) refuse at BOTH depths — at depth 1 `run_subst_verb_ok` drops them, at depth 0 `run_line_gate` excludes them on the same code path; and the u21 produce-first/consume-last pipe census applies at BOTH depths when a segment holds `nstages > 1` — `RUN_PIPE_CONSUME`/`RUN_PIPE_PRODUCE_ONLY` mirror `U21_CONSUME`/`U21_PRODUCE_ONLY` verbatim, middles must carry the consume seat exactly as `u21_consumes && u21_produces` requires (consume ⊂ produce, so consume-membership is the joint test). The pre-existing depth-0 gap (`touch tmp:x | cat`, `rm tmp:a | wc`, `ls | ls | ls`) refuses on the same code path, as sanctioned. |

## Live-probe evidence (the REAL `#[path]`-mounted `run_line_ok`)

Refuse legs — all typed (`run: verb not allowed` through the same
`!tc::run_line_ok` → `TOOL_REFUSED_RUN_VERB` path):

```
touch $(echo hi > tmp:x)        touch $(echo hi >> tmp:x)
touch $(echo a > tmp:x >> tmp:y)   cat $(echo hi > tmp:x)
touch "$(echo hi > tmp:x)"      touch $(echo "hi > tmp:x")
touch $(echo a > tmp:x && cat tmp:a)
touch $(X=1 cat tmp:x)          touch $(X=1 Y=2 cat tmp:x)
touch $(X=1)                    cat $(X=1 cat tmp:x)
touch $(mem)                    touch $(lookup x)
touch $(wc | echo)              touch $(cat | cat)
touch tmp:x | cat               rm tmp:a | wc
ls | ls | ls                    touch tmp:x | wc
ls | cat | wc                   lookup x   mem
x=$(echo 1) cat tmp:f           $(echo cat) tmp:f
$(echo cat)$(echo tmp:x)        X=$(cat tmp:f)
```

Admit legs — the read-side class and the sanctioned pipes hold at both
depths:

```
cat $(echo tmp:x)   touch $(echo hi)   ls $(cat tmp:x)
cat $(ls; cat tmp:x)   cat $(ls | grep x)   touch $(ls tmp:)
touch $(find tmp:a | wc)   cat $(find tmp:a | wc)
cat $(ps | head)   cat $(grep x tmp:f | wc)
find tmp:a | wc    ls | grep x    ls | grep x | wc
cat $(echo tmp:x | head)
```

The mutate heads still refuse inside spans (`$(rm …)`, `$(write …)`,
`$(sed …)`, `$(cp/mv/mkdir/touch/rmdir)`, `$(source …)`, `$(ask …)`,
`$(run …)`, `$(kill …)`, nested `$(`, unclosed spans, bounds arms),
and the span machinery is untouched: verbatim span copy,
`depth != 0 → None`, `run_subst_close` still the byte-twin of
`u25_subst_close`.

## Refusal census (what the gate now refuses, by class)

| class | surface | dispatch's own verdict |
| --- | --- | --- |
| named mutate head (any depth) | `$(rm …)`, `rm tmp:x; run …` | `unknown command` — never dispatched |
| `>`/`>>` inside `$(` | `$(echo hi > tmp:x)` | `u14_write_gate` fs write — now gated |
| leading `NAME=VAL` inside `$(` | `$(X=1 cat …)`, `$(X=1)` | `u19_store` persistent `SHELL_VAR_*` — now gated |
| undispatchable verb | `$(mem)`, `$(lookup x)`, `lookup x` | `unknown command` — name-membership was loose |
| pipe-role violation | `$(wc | echo)`, `touch x | cat` | `pipe: err unsupported` |
| assign-only stage | `X=1 | wc` | `pipe: err malformed` |
| bound overflow | `>8` segs/stages, `>86` bytes | typed bounds arms |
| unclosed/nested span | `$(echo hi`, `$(a $(b))` | `SubstTooDeep`/unclosed classes |

## Honest bounds (named, safe-direction)

- **F-LLM-R1-REV-2** (deliberate): raw-bytes census vs post-expansion
  dispatch — refuse-side divergence only. The gate cannot see what
  `$(...)` expands to, so head-position and assign-word spans refuse
  while arg-position spans admit exactly.
- **Quoted `>` inside `$(` refuses**: `cmd_echo` strips the delimiter
  then `find('>')`s — a quoted `>` redirects identically, so the
  raw-byte refusal is dispatch-faithful, not over-strict.
- **Middle stages require the consume seat**: `grep`/`wc`/… produce
  AND consume; produce-only middles (`cat`, `ls`, `echo`, `find`)
  refuse — dispatch's `u21` test verbatim.
- **`status`-class single-stages admit**: dispatchable, not in U21
  membership — pipes only census when `nstages > 1`, matching
  dispatch's own guard.

## Re-aims (equal-or-greater, marker `Re-aim (llm-r2-corr)`)

27 files touched — `pub mod r_llm_r2_corr;` admitted beside the prior
`r_llm_r1_rev` admission in every union (15) and disjunction (11),
`r_plat_wire2_rev`'s size table +1 each (`35/28/26/23/22/19/29/31/18`),
census cells re-derived at this head (`assist_toolcall` 1,426 → 1,526
in `r_urt_audit1`, `r_llm_audit1`, `r_g18_r1_corr`), and the findings'
admit-pins flipped to post-fix refusals in `r_llm_r1_rev`, `r_llm_r1_corr`,
`r_llm_rev1`, `r_llm_corr1`. No admission was removed — every re-aim is
an append or an honestly-marked truth restatement.

New pin file `kernel/tests/r01a-host/src/r_llm_r2_corr.rs` —
`pub mod r_llm_r2_corr;` at lib.rs END, 13 tests: own row/sidecar/
mod/report cells, the three findings' post-fix probe tables +
mechanism needles, gate purity, consumer-order invariance, the
equal-or-greater re-aim census, merged recount cells.

## Gates (verbatim tails — sidecar `kernel/logs/solo-integration/llm-r2-corr.cmd.txt` carries the full runs)

- `RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (from `/tmp`): **4,391 passed; 0 failed; 19 ignored**
- `bash tools/check-abi-freeze.sh`: **PASS — frozen surface identical to committed manifest**
- `cargo check -p veridian-kernel`: **clean**
- `cargo check -p veridian-kernel --features pci-program`: **clean**
- `cargo check --manifest-path shell/Cargo.toml`: **clean**
- `cargo check -p veridian-shared`, `cargo check -p userland_rt`: **clean**

TCG legs: not run this lane — host pins on the REAL `#[path]`-mounted
gate are the stronger class for this stack (the sanctioned fix class is
census logic, and every probe drives production bytes verbatim).
Disclosed honestly per the lane prompt.
