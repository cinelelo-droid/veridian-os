# CONF-R2-CORRECTIVE — conf-r1-rev-1 findings closed

Lane `conf-r2-corr` (`corr/conf-r2`, branched off `rev/conf-r1` = `11174509`).
Closes all four findings of `docs/reviews/REVIEW-CONF-R1.md` (verdict
REVISE — 0c/0M/2m/2n) on the ABI-freeze conformance/proof machinery.
Scope: `tools/` + host-pin farm + docs only — zero `kernel/src` bytes,
zero frozen-ABI rows.

## Findings

| id | class | evidence | summary — reach / fix |
|----|-------|----------|----------------------|
| R-CONFR1-1 | m | `_trusted_bound`, `TRUSTED_REF_GLOBS`, `merge-base --is-ancestor` | trusted bound consulted ref CONTAINMENT only — a forged `refs/remotes/origin/hoplite/*` (or a push-failed side branch) collapsed the walk; live `FORGED_RC=0` |
| R-CONFR1-2 | m | `bad_citations` corpus = `cells[2]`; `row.split(" \| ")` | ghost `ADR-9999`/`ghost-file.md`/`| lane |` cites in the disposition cell (or past an internal ` \| ` inside backticks) rode a valid covering marker end-to-end; live `GHOST_DISP_RC=0` |
| R-CONFR1-3 | n | `key_hit` punctuation path | lost `re.IGNORECASE` vs the old `key.lower() in corpus.lower()` and blocked sentence-final `.`/`-` neighbours — fail-closed honest friction |
| R-CONFR1-4 | n | `r_conf_corr.rs:379` `!src.contains("fp_hit")` | `run-u17-tcg.sh`'s honest `fp_hit`→`overall_status` consumption stayed exempted from the fleet pin |

## Fixes

### R-CONFR1-1 — the bound now proves itself

`_trusted_bound` is restructured around three layers:

1. **The ref must have integrated into this checkout's own line** —
   `_tip_integrated` requires the candidate ref's tip to be an ancestor
   of `HEAD`. A pushed-but-failed side branch (whose tip was never
   merged) or a forged ref pointing outside `HEAD`'s ancestry mints
   nothing at all.
2. **Two trust tiers.** Tier 1 is the fetched integration tips this
   checkout actually tracks — `@{upstream}`, `refs/remotes/origin/HEAD`'s
   target, `origin/main`, `origin/master`. Tier 2 — the push-trigger
   glob set (`hoplite/*`, `p40/*`) — is consulted only when tier 1
   yields no candidate.
3. **Every bound candidate must prove its own transition clean** —
   the candidate's `commit^ -> commit` leg is run through the shared
   `_eval_transition` oracle (the same evaluator the walk uses);
   a dirty or unprovable candidate is rejected and the next-older
   tried, so the walk lands below the dirt and re-reports it instead
   of skipping it. And a candidate never binds AT a ref's own tip
   (`c != tip`): the tip's own leg belongs to the walk — a ref certifies
   states *below* what this run is checking, not itself.

`--replay-since`/`$ABI_FREEZE_REPLAY_BASE` precedence is unchanged (CI
keeps the env bound — immune to any local ref state), the no-git FAIL
and shallow-parent FAIL are unchanged, and the baseline-add fallback
still terminates the walk at the green-by-construction add commit.

### R-CONFR1-2 — citations scan the whole marker

`evaluate()` now carries a separate **citation corpus** next to the
coverage corpus: `cells[2][:CORPUS_CAP]` still defines what a marker
*names* (the naming contract), but `bad_citations` is fed the whole
§13 row (disposition cell included) and the whole decision file
(`decision_text`), so a ghost `ADR-N`, `*.md`, or `| label |` anywhere
in the marker demotes it to non-cover. Row splitting went through
`row_cells`, which never breaks a cell inside a backtick span — a
backticked `| label |` citation (or a literal pipe in prose) no longer
truncates the checked corpus.

### R-CONFR1-3 — `key_hit` punctuation path regained case + edges

The boundary-anchored path now runs `re.IGNORECASE` (parity with the
pre-hardening `key.lower() in corpus.lower()`) and the right boundary
blocks only `[A-Za-z0-9_]` outright plus `.`/`-` *when they lead
another name char* — `per ADR-0003.` (sentence-final period) and
`per adr-0003` (lowercase cite) hit, while `ADR-00030`, `xADR-0003`,
`ADR-0003-old.md`, and `foo.md` inside `foo.md.bak` stay blocked.

### R-CONFR1-4 — fp_hit consumption pinned, not exempted

The fleet pin's `!src.contains("fp_hit")` exemption is removed; a
runner carrying `fp_hit` must now show the counter increment
(`fp_hit=$((fp_hit + 1))`) in the loop AND the post-loop gate
(`"$fp_hit" -eq 0` … `overall_status=1`) — the shape
`run-u17-tcg.sh` honestly has at :931/:997-1007.

## Live red→green log (scratch worktrees, never committed)

| attack | before | after |
|--------|--------|-------|
| forged `origin/hoplite/evil-r2` at the dirty drift+regen commit | `FORGED_RC=0` (bound collapsed, laundered) | `FORGED_DIRTY_RC=1` — bound candidate's own leg dirty → rejected → bound fell to `c09a3912` → walk caught C1 |
| forged `origin/hoplite/evil-r2` at a clean-covered bake atop the dirt | `FORGED_C2P_RC=0` pre-fix shape | `FORGED_C2P_RC=1` — a ref can't mint its own tip; the bake's leg is walked |
| ghost cites in the disposition cell | `GHOST_DISP_RC=0` (PASS on real drift with fabricated authority) | `--amend` refuses: `ADR-9999`, `ghost-file.md`, `| ghost-lane-x |` all demoted → uncovered drift |
| ghost `ADR-9999` in a decision file's non-surface section | not scanned | `GHOST_OUTSIDE_SECTION_RC=1` — demoted at evaluate() |
| internal `` `| label |` `` inside the surface cell | corpus truncated before the cite | `row_cells` keeps the cell whole; the cite is validated |
| honest drift + marker + `--amend` (real cites) | `HONEST_RC=0` | `HONEST_AMEND_RC=0` — unchanged |
| `key_hit` probes | `per ADR-0003.`/`per adr-0003` missed | 12/12 probe rows green (hits restored, collisions still blocked) |
| honest gate on the corrective branch | PASS | PASS — `bound proof @ c09a3912` + empty walk |

### Known residual (narrower than the finding)

A forged ref still mints a bound if its tip is a **non-manifest-toucher
descendant** of a clean-covered bake that already sits inside HEAD's
ancestry — i.e., the dirt's own clean-covered bake commit must already
be in the victim's own line. That is strictly narrower than the filed
attack (forge at the dirty commit itself; any pushed `hoplite/*`
side ref; stale refs), and CI remains env-bound immune regardless.

## Files

- `tools/check_abi_scope.py` — `key_hit` boundary+case fix; `row_cells`
  backtick-aware splitter; per-marker `(label, cover, cite)` corpora;
  `evaluate()` `decision_text`; `_eval_transition` extracted; tiered,
  self-proving `_trusted_bound`.
- `kernel/tests/r01a-host/src/r_conf_corr.rs` — fp_hit exemption
  removed; consumption pinned.
- `kernel/tests/r01a-host/src/r_conf_r1_rev1.rs` — five pins re-aimed to
  the fixed shapes (`Re-aim (conf-r2-corr)`), equal-or-stronger.
- `kernel/tests/r01a-host/src/r_conf_r2_corr.rs` — new pin module.
- `kernel/tests/r01a-host/src/lib.rs` — MODS/ROWS sorted inserts +
  `pub mod r_conf_r2_corr;` at END.
- `TRACK-U-NATIVE-USERLAND.md` — `| conf-r2-corr |` row at `## U-ledger` END.
- `kernel/logs/solo-integration/conf-r2-corr.cmd.txt` — sidecar with the
  verbatim red→green transcripts and gate tails.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel`
- `cargo check -p veridian-shared -p shell -p userland_rt -p assistant`
