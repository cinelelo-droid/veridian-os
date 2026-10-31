# REVIEW-CONF-R2 — adversarial review of conf-r2-corr

**Reviewer lane:** `conf-r2-rev-1` (read-only; all attacks staged in throwaway
worktrees, refs deleted after — nothing from the battery is committed)
**Subject:** corrective `conf-r2-corr` `60f38349` as merged into
`hoplite/parion-f1e092d0` at `a27754f6` (reviewed merge of `corr/conf-r2`,
which carries `rev/conf-r1`).
**Prior chain:** audit-conformance-1 → a-conf-corr → conf-corr-rev-1 →
conf-r1-corr → conf-r1-rev-1 (0c/0M/2m/2n) → conf-r2-corr → **this review**.

## Verdict: **SOUND — 0c / 0M / 0m / 2n**

All four fixes were re-verified at mechanism level, then attacked live from a
fresh hostile posture. The only live residue is the residual the corrective
already documented (quantified below) plus a citation-shape cosmetic. Every
forgery vector tried — merge-commit second-parent drift, `git replace` object
masking, `git replace --graft` parentage rewriting, packed-refs, forged
`origin/HEAD` symref, detached HEAD, depth-1 shallow clone — fails closed or
cannot carry uncovered drift.

### Mechanism verification (not by report-read)

- **R-CONFR1-1 fix** — `_trusted_bound(root, names_cache)` builds tier-1
  (`@{upstream}` symbolic name → `refs/remotes/origin/HEAD` target →
  `origin/main`/`origin/master`) then tier-2 (`TRUSTED_REF_GLOBS`) ref lists;
  every ref is gated by `_tip_integrated` (tip ∈ anc(HEAD)); `contained()` is
  strict-below-tip (`c != tip`); each candidate must self-prove via the shared
  `_eval_transition` (`bound proof @ <sha12>`, rejections logged `rejected —
  its own`). Live: `PASS (bound proof @ 14630f958b8c) (amendment-backed drift):
  2 drifted row(s) covered by 1 new marker(s)` on every honest run — wave4-r2's
  own ENABLE-arm bake is the current bound.
- **R-CONFR1-2 fix** — `row_cells(row)` is a backtick-state ` | ` splitter;
  the citation corpus is the whole row / whole decision file, split off from
  the unchanged coverage corpus (`cells[2][:CORPUS_CAP]`).
- **R-CONFR1-3 fix** — punctuation `key_hit` carries `re.IGNORECASE` and a
  two-part right boundary (`(?![A-Za-z0-9_]|\.[A-Za-z0-9_.-]|-[A-Za-z0-9_.-])`).
- **R-CONFR1-4 fix** — `r_conf_corr.rs` keeps `!src.contains("fp_hit")` only as
  the `for failpat in` branch discriminator and adds the consumption pin block
  (`fp_hit=$((fp_hit + 1))`, `"$fp_hit" -eq 0`, `overall_status=1`).

## Attack results

### (1) Forged-ref residual — reachable but content-safe (n-CONFR2-1)

Documented residual re-proven end-to-end on `residual-test` in
`/tmp/rv-replace`: drift `SYS_ERR_IPC_CANCELLED 19→66`, honest marker row
(`| rv-r2 | … | \`SYS_ERR_IPC_CANCELLED\` … |`), `--amend`-equivalent regen,
non-toucher on top, `git update-ref refs/remotes/origin/hoplite/evil-resid
HEAD` → `bound proof @ 420160390d71` minted, walk empty, `RESIDUAL_RC=0`.

Quantification: the forged ref can only mint a bound whose own transition
evaluates clean — i.e. it retro-certifies a *landing* that never passed the
push gate **iff the bake honestly covered its drift anyway**. It cannot carry
uncovered drift: an unamended bake fails its own leg (`bound candidate
b6210021b3b7 rejected — its own transition is not proven clean`, live) and is
then walked and flagged (`FAIL (regen provenance @ b6210021b3b7)`). Reach is
exactly "an ungated landing of self-consistent content looks gated"; CI is
immune (`ABI_FREEZE_REPLAY_BASE`/`--replay-since` merge-base bound, verified
`ENVBOUND_RC=0` on the real checkout). The residual stands as documented —
closing it needs a manifest-recorded or signed bound stamp, which no lane in
this chain has claimed to build.

Sibling probes, all dead ends: packed-refs forge at the dirty tip
(`PACKED_FORGE_RC=1` — the candidate at the ref's own tip is walked, not
bound); forged `origin/HEAD` symref → `evil-resid` gains only tier-1 ordering
for an already-integrated tip, same content-safe bound; detached HEAD keeps
the honest bound path; depth-1 shallow clone FAILs *harder* than the docstring
claims — the shallow boundary commit itself registers as a manifest toucher
with an absent parent → rc=2 (`SHALLOW1_RC=1`, "parent commit absent").

### (2) Merge-commit second-parent evasion — none

Two live shapes on `/tmp/rv-merge` (side branch `evil-side` carrying dirty
`SYS_ERR_IPC_CANCELLED 19→77` + ungated dirty bake `b1f3ca0f`):

- merge adopts the side branch's manifest (`c8540b4b`): `MERGE_EVIL_RC=1` —
  the side commit is enumerated in `bound..HEAD` and its own leg fails
  (`FAIL (regen provenance @ b1f3ca0f77bc)`). The merge itself is TREESAME to
  the dirty parent and pruned from `-- MANIFEST_REL` enumeration, but each
  enumerated commit's transition still sees the byte change.
- merge keeps the first parent's manifest while keeping side branch source
  drift (`2baa99d5`): `MERGE2_RC=1` — committed-vs-derived identical leg
  FAILs (`committed manifest is stale`). The drift bytes and the baked
  manifest can never both be adopted without a toucher transition surfacing.

General reason: the first appearance of any changed manifest byte is a
touching transition *somewhere* in anc(HEAD) — parentage tricks relocate that
transition, they cannot erase it.

- `git replace` object masking (`/tmp/rv-replace`): dirty commit
  `C1=765e37a2` replaced by `F=902fd3f6` (same parent, manifest restored to
  the parent's clean bytes) — `git log` shows `C1-fake`, C1 vanishes from the
  toucher walk, but the HEAD committed-vs-derived identical leg reads real
  bytes: `REPLACE_LAUNDER_RC=1` ("committed manifest is stale"). Retried with
  a tools-only descendant `D=ae3b1ccd` on top: masking makes D appear as the
  dirty transition (`REPLACE2_RC=1`) — the drift is still caught, only the
  *attribution* shifts. This misreporting is folded into n-CONFR2-2.
- `git replace --graft` parentage rewriting: `G1=9a15a5ab` grafted onto a
  fabricated parent `5561a406` carrying the dirty manifest, so G1's own
  transition is TREESAME — `GRAFT_RC=1`: the grafted parent itself becomes
  the visible toucher (`FAIL (regen provenance @ 5561a406ab75)`). The
  first-appearance invariant holds end-to-end.

### (3) `row_cells` / `bad_citations` edges — all fail-closed (n-CONFR2-2)

Nine-shape `row_cells` battery: backticked `| ghost-file.md |` does not split
(4 cells); unbalanced backtick keeps the tail inside the last cell (cites
still scanned whole-row → ghost demotes); escaped `\|` does not split; CRLF
rides inside the last cell; fullwidth `｜` and NBSP separators yield a single
cell → `cells<3` → coverage corpus `""` → nothing covered; empty cells →
`cells[2]=""` → uncovered; `|l|b|…` no-space pipes → 2 cells → closed.
`bad_citations` corpus probes: ghost `ghost-file.md`/`ADR-9999`/`|
not-a-lane |` all named; real `ADR-0001`/`| conf-r2-corr |`/`docs/ring0/
REAL.md` clean.

Cosmetic evasions (the n): `adr-9999` lowercase escapes `CITE_ADR_RE`
(`\bADR-(\d+)\b` is case-sensitive — note `key_hit`'s punct path is
IGNORECASE, so the asymmetry is visible), and `｜ label ｜` / `\| label \|`
escape `CITE_ROW_RE`. Reach: none — citations only *demote* markers; coverage
is keyed on drift tokens in `cells[2]`, which no cite shape supplies. An
unchecked ghost cite is inert dressing on a marker that must still name the
real touched rows. Pre-existing (unchanged by conf-r2), flagged for symmetry
with the new IGNORECASE behavior.

### (4) `key_hit` IGNORECASE collisions — none

17-probe battery: `MsiRoute` vs `MsiRouteX`/`MsiRoute_V2`/`msiroute`/
`MSIROUTE` → no hit (simple-token path is case-sensitive — **pre-existing
design**, verified at `c09a3912` where it already lacked IGNORECASE; only the
punctuation path regained it); `the MsiRoute.`/`MsiRoute-Z` hit;
`SYS_ERR_IPC_CANCELLED2` blocked; `740`/`74x` blocked, `the 74.` hits;
`ADR-00030`/`xADR-0003` blocked, `(ADR-0003)`/`per adr-0003.` hit;
`dir/ADR-0003.md.bak` blocked, `dir/adr-0003.MD` hits. No substring collision
reintroduced.

### (5) Honest amendments + CI path — green

Real checkout at `a27754f6`: `check-abi-freeze.sh` PASS — `bound proof @
14630f958b8c` (the live evaluation of wave4-r2's honest ENABLE-arm amendment
transition, 2 rows/1 marker) → empty walk → identical PASS. `ABI_FREEZE_
REPLAY_BASE=<merge-base>` env-bound run: PASS, `merge-base a27754f6431d`.
Honest drift+marker+regen self-proves as a bound candidate (the residual
probe's own bake). `cargo check -p veridian-kernel` clean; host suite green.

## Findings

- **n-CONFR2-1 (n)** — documented residual confirmed live: a forged
  `refs/remotes/origin/hoplite/*` ref whose tip is a non-manifest-toucher
  descendant of a clean-covered bake inside anc(HEAD) mints the bound
  (`RESIDUAL_RC=0`). Strictly content-safe — the minted bound's own
  transition is re-evaluated, so no uncovered drift rides it; the hole is
  attestation-only ("was gated" claim on an ungated landing). CI-immune. Fix
  direction (no lane has claimed it): a manifest-recorded bound stamp or
  signed refs.
- **n-CONFR2-2 (n)** — citation shapes are evadable in ways that skip
  demotion: lowercase `adr-<n>`, fullwidth `｜ label ｜`, escaped `\| label \|`.
  Cosmetic only — cites never supply coverage. Bonus hygiene note in the same
  vein: `git replace`/`--graft` refs are honored by every git read here —
  they cannot launder (the dirty bytes always surface in some evaluated
  transition, and the HEAD identical leg is unmaskable) but they *misattribute
  blame* (a tools-only descendant appears as the dirty commit). `GIT_NO_
  REPLACE_OBJECTS=1` on every subprocess call would make the report honest;
  refs/replace never transfer on fetch/clone, so CI is immune.

No c/M/m findings. The corrective stands.
