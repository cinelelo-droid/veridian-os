# CORR-W25-HEAL-AMBIENT20-REV -- corrective leg for rev-w25-heal-ambient20

Lane `corr-w25-heal-ambient20-rev`, branch
`corr/w25-heal-ambient20-rev`, PR base `wave1/integration`.
Forked from `origin/wave1-integration` tip
`a98ea2543d233031a58caedf7c68d1422f0129c7` (BASE) -- the tip
carrying the AUDIT_FINDINGS record of F-HA20-1..4, so the
review merge `ba99f7d53` (PR #730) is an ancestor and no fuse
is needed.

Review under heal: `docs/tracku/reviews/w25-heal-ambient20.md`
(rev-w25-heal-ambient20, PR #730) -- REVISE 0C/0M/0m/2n/2nn
against the w25-heal-ambient20 pin-heal merge `7c88d58f1` (PR
#725). All four findings are RECORD/test-file defects: two
self-expiring merge-base asserts, one mis-seated MODS admit,
one wrong class partition, one unarchived failure-site table.
This lane closes all four -- zero `kernel/src` production
bytes.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_heal_ambient20_rev.rs`
(7 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-heal-ambient20-rev.cmd.txt`;
evidence `kernel/logs/corr-w25-heal-ambient20-rev/`.

## F-HA20-1 (n) -- self-expiring live-resolving merge-base asserts

The heal-ambient20 re-anchors pinned live-resolving asserts to
the heal fork tip `0e07b96d4`:
`r_corr_w25_pidfd::corr_scope_declared_surfaces` asserted
`merge_base() == MERGE_BASE` (live `git merge-base HEAD
origin/wave1/integration`) and
`r_corr_w25_fix_vspace_ucv::corr_window_identity` asserted
`merge_base().starts_with(BASE_SHA)`. The live merge-base
resolves to each new merged tip, so both were born red at the
lane's own merge -- verified red at `4e2ff5df8` by the review.

Heal: the durable frozen-endpoint form, per the review's own
prescription (`merge-base bae339c7d 59ce97049` = bae339c7d):

- `r_corr_w25_pidfd.rs`: `merge_base()` ->
  `merge_base_of(a, b)`; the scope guard now asserts
  `merge_base_of(BASE_SHA, LANE_HEAD) == BASE_SHA` -- the
  merge-base of the frozen window's own endpoints is the fork
  base `a4483279b` itself. `MERGE_BASE` (0e07b96d4...) is
  retained verbatim as provenance -- the frozen
  `reanchors_pinned_to_heal_fork_tip` pin requires the sha in
  the file -- marked `#[allow(dead_code)]` with an F-HA20-1
  heal note.
- `r_corr_w25_fix_vspace_ucv.rs`: same re-anchor --
  `corr_window_identity` now asserts
  `merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK)`
  (bae339c7d is the merge-base of bae339c7d..59ce97049);
  `BASE_SHA` (0e07b96d4) retained verbatim as provenance,
  `#[allow(dead_code)]`; the stale "live merge-base still
  matches" doc lines corrected.

Both re-derivations re-verified by git in this lane:
`git merge-base a4483279b e11b33b2e` = a4483279b and
`git merge-base bae339c7d 59ce97049` = bae339c7d (evidence
`reanchor-rederiv.txt`). No live-resolving anchor remains.

## F-HA20-2 (n) -- `r_w25_heal_ambient20` MODS admit mis-seated

The heal lane admitted `r_w25_heal_ambient20` after
`r_w25_heal_mechanical` in the lib.rs MODS block though
ambient20 < mechanical -- the "admitted sorted" arm comment
was falsified on the bytes.

Heal: the admit is re-seated sorted between `r_w25_handle_at`
and `r_w25_heal_mechanical`; the seat carries a
`Re-aim (corr-w25-heal-ambient20-rev): F-HA20-2` disclosure.
The pre-existing `r_w25_heal_mechanical` > `r_w25_heal_derived`
disorder is the mechanical lane's record, untouched. The ROWS
admit `| w25-heal-ambient20 |` was already correctly sorted
and is unchanged.

## F-HA20-3 (nn) -- fold partition 17+1+2 recorded, true is 16+2+2

The AMBIENT_RED.md addendum fold and the HEAL_AMBIENT20_LOG.md
preamble both claimed "17 verbatim-admit-drift + 1
merge-base-drift + 2 ledger-count". The true partition is
16+2+2: the pidfd row's red was its :365 live
`merge_base()==MERGE_BASE` tracker -- merge-base-drift -- not
the foreign-bytes signature a frozen window cannot produce
that the (deleted) table recorded against it.

Heal: both surfaces now record `16 verbatim-admit-drift + 2
merge-base-drift + 2 ledger-count` and state the pidfd
reclassification inline; the archived table keeps the
historical row byte-exact with the F-HA20-3 note marking the
mislabel. The fold's honest disclosures (0e07b96d4 anchor,
"Verified green at lane head", the 5 disclosed left-reds)
are all preserved.

## F-HA20-4 (nn) -- deleted failure sites archived only in git history

The heal lane's fold deleted the 20-row addendum table whose
`site` column recorded each ambient red's
`r_corr_w25_*.rs:<line>` assert location; after the fold the
sites lived only at `7c88d58f1^1`.

Heal: the table is carried forward verbatim into
`docs/tracku/HEAL_AMBIENT20_LOG.md` under `## Archived
failure-site table (corr-w25-heal-ambient20-rev, F-HA20-4)`
with the provenance line (source commit, column semantics,
the F-HA20-3 mislabel note). All 20 sites are in-tree.

## Records

- Append-only `## Corrective addendum (corr-w25-heal-ambient20-rev)`
  in the review doc with one `| CLOSED |` row per finding and
  the defect-pin paragraph (the findings text is untouched --
  append-only discipline).
- TRACK-U +1 END row `| corr-w25-heal-ambient20-rev |`.
- lib.rs x3: sorted MODS `r_corr_w25_heal_ambient20_rev`,
  pair-adjacent ROWS `| corr-w25-heal-ambient20-rev |` after
  `| w25-heal-ambient20-rev |`, END decl with the lane comment
  block.
- `.gitignore`: the lane's brace negation + unbraced twins +
  sidecar negation.
- AUDIT_FINDINGS.md rows stay `OPEN` -- the integrator's
  bookkeeping commit flips them to `MERGED` at merge time
  (convention: lanes never flip their own ledger rows).
