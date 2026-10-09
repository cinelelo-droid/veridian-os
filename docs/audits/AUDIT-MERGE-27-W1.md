# AUDIT-MERGE-27-W1 -- first-parent merge-fidelity audit

Lane `w25-audit-merge-27` (TRACK-U `| audit-merge-27-w1 |`),
record-only: zero `kernel/src`, `shared/`, `init/`,
`vmm_smoke`, `tools` bytes authored. The `-w1` suffix
disambiguates this lane's artifacts from the parion-line
audit-merge-27 family (`r_audit_merge27.rs`,
`| audit-merge-27 |`, `audit-merge-27.cmd.txt` -- all
taken). Findings doc: `docs/tracku/reviews/w25-merge-27.md`;
lane card: `docs/tracku/AUDIT_MERGE_27_W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge27_w1.rs`; evidence:
`kernel/logs/audit-merge-27-w1/`; sidecar:
`kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt`.

## Bounds

- Window: `0e07b96d4..8d5a223d3` -- audit-merge-26-w1's
  audited head commit (the closing integrator heal of that
  window) to the wave1/integration tip.
- `origin/wave1/integration` and `origin/wave1-integration`
  name the same tip this window -- the historical
  slash/dash divergence trap does not apply.
- First-parent merges in the window: **10** (the dispatch's
  "~9" enumeration missed `7c88d58f1` PR #725
  w25-heal-ambient20, which lands in-window because the
  bound `0e07b96d4` precedes it). Recorded as F-AM27-1.
- Spine (non-merge) commits inside the window, in order:
  `a66675692` (AUDIT_FINDINGS F-BDB-REV-1 site-cell heal,
  closes F-M26-1), `4acb0718e` (r_audit_merge26_w1 census
  re-anchors + defect-pin flips), `c64338e53`
  (r_audit_virtio_dev defect pins flipped to healed state),
  `56bb0c814` (NEEDS_RESET lexical recount 50->51 +
  defect flips), `875fdaec6` (AUDIT_FINDINGS F-VD-1..4 ->
  MERGED #727), `d287f7a23` (F-CS-1..3 row record),
  `c5583a0a1` (r_corr_w25_mega2_rev ROWS pair-adjacency
  relaxed to chronological), `d41e6646e` (F-MG2-REV-1..5 ->
  MERGED #729), `a98ea2543` (F-HA20-1..4 row record),
  `1054b35f2` (post-#731 re-aims: cap census, ledger
  asserts, R0_14 re-derivation), `8d5a223d3` (F-HA20-1..4 ->
  MERGED #732).

## Method

For each merge M with parents P1 (first-parent spine) and
P2 (landed lane tip), merge-base B:

- `git diff --name-status P1..M` enumerates written files;
  contested = files modified relative to B on both sides.
- Added-line survival both directions: per-file multiset
  subtraction `Counter(M) - Counter(B)` vs each parent's
  own added multiset, with the union-fidelity model:
  for every line, expected(M) lies in
  `[count_B + max(d1, d2), count_B + d1 + d2]` when both
  parents added it vs base (keep-both vs dedup), else
  exactly `count_B + d1 + d2`. Below the lower bound =
  lost; above the upper = surplus (born-at-merge when
  neither parent ever had it).
- File drops: every file present at P1 or P2 must be
  present at M; born files must be disclosed.
- Junction marker sweep: zero real line-start
  `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||` on every
  merge-written file, and a full-tree anchored sweep at
  the tip.
- Census walk: TRACK-U `| ` rows and `pub mod` decls at
  every merge commit (+1 per landing expected).
- Every `heal (integrator)` / `Re-aim` claim re-derived on
  the merged tree (census numbers, pin needle flips,
  seat orderings, ledger status flips).

## Merge-survival table

| `merge` | lane (PR) | contested files | drops | born files | lost | surplus | born-lines | markers | verdict |
|---|---|---|---|---|---|---|---|---|---|
| `a952a1cc1` | rev-w25-audit-mega2 (#723) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `7c88d58f1` | w25-heal-ambient20 (#725) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `6dde870e8` | w25-audit-virtio-dev (#724) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `6542814cf` | audit-merge-26-w1 (#726) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `00b80bb9e` | fix-w25-virtio-dev (#727) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `eeea8054d` | w25-audit-capspace (#728) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `6d399505d` | corr-w25-mega2-rev (#729) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `ba99f7d53` | rev-w25-heal-ambient20 (#730) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `d0f244482` | fix-w25-capspace (#731) | 4 | 0 | 0 | 3* | 0 | 3* | 0 | clean |
| `a1d04d1e0` | corr-w25-heal-ambient20-rev (#732) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |

Contested-file set is `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`kernel/tests/r01a-host/src/lib.rs` on every merge;
`docs/tracku/AUDIT_FINDINGS.md` joins at `d0f244482` only.
The 3 lost + 3 born-lines at `d0f244482` are the disclosed
`| F-CS-1..3 | ... | fix-w25-capspace | OPEN |` ->
`| MERGED (PR #731) |` status flips rewritten by the union
resolution -- the merge message discloses "ledger
F-CS-1..3 -> MERGED". Row tails verified P2 vs M.

Per-merge census (TRACK-U `| ` rows / `pub mod` decls at
each merge commit; bound `0e07b96d4` = 1,137 / 1,350):

| `a952a1cc1` | 1,138 | 1,351 |
| `7c88d58f1` | 1,139 | 1,352 |
| `6dde870e8` | 1,140 | 1,353 |
| `6542814cf` | 1,141 | 1,354 |
| `00b80bb9e` | 1,142 | 1,355 |
| `eeea8054d` | 1,143 | 1,356 |
| `6d399505d` | 1,144 | 1,357 |
| `ba99f7d53` | 1,145 | 1,358 |
| `d0f244482` | 1,146 | 1,359 |
| `a1d04d1e0` | 1,147 | 1,360 |

The +1 row / +1 decl walk holds on every landing; each
lane's TRACK-U row is a singleton END-admit and each pin
file carries exactly one `pub mod` decl + one MODS admit.
The fix lanes' TRACK-U labels are impl-name rows
(`| w25-virtio-dev |`, `| w25-capspace |`), matching the
established fix-lane convention.

## Disclosed heals verified

Every `heal (integrator)` / `Re-aim` claim in the window
re-derived TRUE at its stated reason on the merged tree:

- `a66675692`: AUDIT_FINDINGS F-BDB-REV-1 site cell now
  names `r_fix_w25_broker_dropbomb.rs` (F-M26-1 closed);
  the merged tree carries the corrected cell.
- `4acb0718e`: r_audit_merge26_w1 census literals re-anchored
  (rows 1,138->1,141, decls 1,351->1,354, defect-site base
  1,104->1,110) -- each matches the tree at that commit.
- `c64338e53`: r_audit_virtio_dev defect pins flipped to
  healed asserts (F-VD-1 bound enforced, F-VD-3 engine-gate
  ordering, F-VD-4 bus-master gate); scope line
  60,685->60,737 consistent with the +52 fix text.
- `56bb0c814`: NEEDS_RESET lexical recount 50->51 --
  the F-VD-3 gate emits it on bail (console.rs).
- `c5583a0a1`: r_corr_w25_mega2_rev ROWS pin relaxed from
  pair-adjacency to chronological -- TRUE at merged tip:
  `| w25-audit-virtio-dev |` seats between the rev/corr
  rows; the pin's chronological assert is the live seat
  order (:598-606).
- `d287f7a23`/`a98ea2543`/`875fdaec6`/`d41e6646e`/
  `8d5a223d3`: ledger status flips all carry their stated
  status + PR attribution (F-VD-1..4 MERGED #727,
  F-CS-1..3 MERGED (PR #731), F-MG2-REV-1..5 MERGED #729,
  F-HA20-1..4 MERGED (PR #732)).
- `1054b35f2` re-aims: cap census 19,119 -> 19,162 (live
  `kernel/src/cap` = 19,162), TRACK-U rows 1,141->1,146,
  decls 1,354->1,359, defect sites 1,110->1,115, R0_14
  total cell 167,177->167,220 -- all re-derived TRUE at
  that commit (see F-AM27-2 for the residual drift at tip).
- `7c88d58f1` (#725) union: 20 `corr_scope_*` re-scopes,
  AMBIENT_RED addendum, HEAL_AMBIENT20_LOG, and the
  frozen-window BASE_FAILED/LANE_HEAD consts all landed
  byte-clean through the junction files.

Claimed production heals present at the merged tip:

- F-CS-1 (cdt.rs:401-431): `alloc_node` skips
  NODE_GEN_RETIRED free nodes before the exhaustion
  check -- the skip loop carries the F-CS-1 comment.
- F-CS-2 (space.rs:2530, :12192): rollback of the
  freshly-minted root edge on refused insert; the fallible
  insert commits before the destructive move path.
- F-CS-3 (space.rs:5676, :5682, :5837-5840, :8713-8714):
  `dma_ref_count` increments are `saturating_add` with
  F-CS-3 comments; matching `saturating_sub` on the
  decrement legs.
- F-VD-1: `SPEC_MAX_TOTAL_BYTES` enforced on both
  chain-walk legs (queue/chain.rs:255,
  queue/packed/chain.rs:402); the VMM mirror sites
  asserted by the flipped pins.
- F-VD-3: console `service_rx` engine-check precedes the
  empty-wire early-out (console.rs:365-371), NEEDS_RESET
  bail path wired.
- #732 re-seat: MODS sorted placement holds --
  `r_w25_heal_ambient20` seats before
  `r_w25_heal_mechanical` at tip with the Re-aim comment.

## Marker sweep

Zero line-start conflict markers on every merge-written
file at every merge tip (10/10 merges). Full-tree anchored
sweep at tip `8d5a223d3`: 5,147 hits across 148 files, all
in the sanctioned classes -- carrier serial/evidence logs,
fenced doc quotes, verbatim marker-record evidence, and
sidecar gate tails. Same classification as the
audit-merge-26 sweep (23 hits then; the corpus grows with
every landed lane's evidence). Zero hits on kernel/src,
shared/, init/, vmm_smoke, or any junction file.
Evidence: `kernel/logs/audit-merge-27-w1/marker-sweep.txt`.

## Findings

- **F-AM27-1 | n |** the dispatch's enumeration expected
  "~9" merges; the window carries **10** -- `7c88d58f1`
  PR #725 w25-heal-ambient20 lands in-window because the
  audit-merge-26 bound `0e07b96d4` precedes it. It is a
  heal-landing merge (P1 `0ca9b8157`, P2 `393bac8f3`),
  fully clean under the fidelity model. | evidence:
  `git log --first-parent --merges 0e07b96d4..8d5a223d3`;
  union-fidelity.txt | verdict: record observation --
  audit bound misalignment in the dispatch text, not an
  integrator defect; the merge is byte-honest.
- **F-AM27-2 | n |** ambient verbatim-admit-drift:
  r_audit_merge26_w1's post-heal literal asserts (TRACK-U
  rows `1_146`, decls `1_359`) are stale by +1 at this tip
  (live 1,147 / 1,360) via #732's landing after the
  `1054b35f2` re-anchor; its defect-site assert
  (`1_115 + OWN`) and kernel/src cells happen to stay
  green. | evidence: `kernel/tests/r01a-host/src/
  r_audit_merge26_w1.rs` asserts vs live counts at tip |
  verdict: disclosed class, integrator-owned ambient
  re-anchor cadence (same class as F-M26-3); records
  lanes do not re-anchor sibling pins. No action.

## Census at the audited tip

At `8d5a223d3` (before this lane's own landings):

- TRACK-U `| ` rows: **1,147** (bound 1,137 + 10 landings).
- `pub mod` decls: **1,360** (bound 1,350 + 10).
- `fn defect_` text sites under `kernel/tests/r01a-host/src`:
  **1,119**.
- kernel/src (.rs only, wc-convention): **167,220** --
  matches the `1054b35f2` re-anchored R0_14 cell; arch
  20,180 / mm 6,804; `.expect(` 215; `unsafe {` 657.

## Verdict

**0c/0M/0m/2n** -- every first-parent merge in the window
is byte-honest: added-line survival holds both directions
under the keep-both/dedup union model on every contested
file; zero file drops, zero undisclosed born files, zero
conflict markers, +1/+1 census walk intact, and every
integrator heal/Re-aim claim re-derived TRUE at its stated
reason. The only born/lost line deltas in the window are
the disclosed F-CS-1..3 `OPEN -> MERGED (PR #731)` ledger
flips at `d0f244482`. Both findings are n-class record
observations (one dispatch enumeration delta, one ambient
verbatim-admit-drift class), not integrator defects.

## Records

- Findings: `docs/tracku/reviews/w25-merge-27.md`
- Lane card: `docs/tracku/AUDIT_MERGE_27_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge27_w1.rs`
- TRACK-U: `| audit-merge-27-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-27-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)
