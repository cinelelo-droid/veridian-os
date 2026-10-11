# rev-corr-cvrev -- hostile re-verification of the corr-cvrev merge

**VERDICT: SOUND -- 0c/0M/0m/0n.** Merge identity byte-clean, the
F-CV-REV-1 heal re-derived REAL against the live surface (never
trusted records), union junctions keep-both with the strongest
possible witness (P2->merge tree delta EMPTY), ledger canonical
with a cell-scoped MERGED flip, integrator re-aims honest against
live truth, markers empty, zero ambient drift merge->tip. Zero
findings minted -- AUDIT_FINDINGS.md untouched.

- Merge under review: `98fcdc53a` (PR #868; parents `b2d2c0c80`
  integration tip / `58fc8b1a7` corr lane tip; merge-base
  `b2d2c0c80` = the lane's own fork AND the first parent -- a
  trivial union, the merged tree is blob-identical to the lane
  tip).
- Review tip: `01b2439a6` (one commit on: the integrator's
  re-aim of `r_rev_corr_virtio.rs` for the #868 successor heal --
  F-CV-REV-1 MERGED, census +1/+1).
- Scope: corrective RECORDS healing of F-CV-REV-1, the single
  `n` finding minted by rev-corr-virtio (PR #867, merge
  `9fac81416`, verdict SOUND 0c/0M/0m/1n). Verified by
  re-derivation against the live tree at `01b2439a6`.

## Merge identity

Two-parent graft, parents exactly as disclosed:

```
git rev-list --parents -n 1 98fcdc53a
  98fcdc53a028... b2d2c0c808dd... 58fc8b1a7108...
git merge-base b2d2c0c80 58fc8b1a7 -> b2d2c0c808dd... (= P1 itself)
git merge-base --is-ancestor b2d2c0c80 58fc8b1a7 -> true
```

Since P1 is an ancestor of P2, the union is trivial: the merged
tree equals the lane tip byte-for-byte.

- P2 (`58fc8b1a7`) -> merge: `git diff --name-only` EMPTY on the
  whole tree -- every authored surface landed byte-intact; zero
  dropped/duplicated lines by construction.
- P1 (`b2d2c0c80`) -> merge: exactly the sixteen disclosed records
  files (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `CORR_CVREV.md`, `rev-corr-virtio.md`,
  seven `kernel/logs/corr-cvrev/` receipts, `corr-cvrev.cmd.txt`,
  `lib.rs`, `r_audit_virtio.rs`, `r_corr_cvrev.rs`).
- Lane window (`b2d2c0c80..58fc8b1a7`): zero `kernel/src` bytes --
  records-only as mandated; the frozen surfaces
  (`r_rev_corr_virtio.rs`, defect pins, finding texts) are
  blob-identical fork==lane==merge.

## F-CV-REV-1 (n) -- fused-attribution comment corrected -- REAL

The healed comment in
`r_audit_virtio.rs::census_re_derived_at_pin_point` now reads the
honest decomposition:

```
// Re-aim (corr-w25-virtio): 1_644 -> 1_654 (+9 defect sites fused
// after fork left unreaimed at the lane fork, +1 self-authored:
// this comment's own backticked `fn defect_` needle raised this
// file's counted occurrences 7 -> 8; the lane's own pin adds zero
// via its concat! dodge).
// Re-aim (corr-cvrev): F-CV-REV-1 -- fused attribution corrected
// to the honest +9/+1 decomposition; constant 1_654 verbatim.
```

Re-derived on the live tree:

- `+9 defect sites fused ... left unreaimed at the lane fork`
  TRUE: the defect-site census at the corr-w25-virtio lane fork
  counts 1_653 live vs the 1_644 asserted (the rev-corr-virtio
  pin's own `reaims_match_real_counts` re-derives the same
  numbers).
- `+1 self-authored` TRUE: the comment's backticked `fn defect_`
  needle is the +1 the constant needed -- the file counts exactly
  8 occurrences live (6 `defect_vio_*` fns + the census
  code-string `.matches("fn defect_")` needle + the comment
  needle).
- `the lane's own pin adds zero via its concat! dodge` TRUE:
  `r_corr_w25_virtio.rs` and this heal's `r_corr_cvrev.rs` both
  carry zero `fn defect_` occurrences (assembled needles).
- The needle is KEPT, not dodged: counted occurrences stay 8, the
  constant `assert_eq!(defect_sites, 1_654, "defect-site census
  drifted")` stands byte-exact, and the merge-base -> merge delta
  on the file is comment-lines only (7 moved lines, all `//`) --
  every `fn defect_`/`defect_vio_*` body byte-identical.
- `defect_n_cvrev1_reaim_comment_overclaims_fused` in
  `r_rev_corr_virtio.rs` flips GREEN via the real literal:
  `!audit_pin.contains("+10 defect sites fused")` holds live
  (suite receipt: 12/12 green at `01b2439a6`).

## Union honesty

- P2 -> merge: whole-tree name diff EMPTY (checked), and
  line-wise `dropped_lines` on TRACK-U / lib.rs / .gitignore /
  AUDIT_FINDINGS / audit pin / review doc / corr doc / sidecar
  empty.
- AUDIT_FINDINGS P1 -> merge drops exactly ONE line -- the
  superseded `| fix lane pending | OPEN |` F-CV-REV-1 row, landing
  `| corr-cvrev | MERGED |` (cell-wise diff: only assignee +
  status cells moved; finding text + site cell verbatim).
- `r_audit_virtio.rs` P1 -> merge drops exactly the two
  superseded comment lines carrying the overclaim.
- Merge -> tip drops exactly the three superseded assert forms on
  `r_rev_corr_virtio.rs` (the pre-heal OPEN-row want + the two
  pre-#868 census cells).
- Zero drops anywhere else; zero duplicated adds on TRACK-U /
  lib.rs / .gitignore.

## Integrator re-aims (01b2439a6)

- Name delta merge->tip: exactly `r_rev_corr_virtio.rs`.
- `tracker_rows` 1_273 -> 1_274 and `lib_decls` 1_487 -> 1_488:
  both match the live recount; the appended comments honestly
  attribute the successor (`+1 corr-cvrev END row`, `+1
  r_corr_cvrev decl` -- the TRACK-U END row at merge IS
  `| corr-cvrev |`; the END decl at merge IS `pub mod
  r_corr_cvrev;`).
- The F-CV-REV-1 row want flipped `| OPEN |` -> `corr-cvrev |
  MERGED` with a `Re-aim (integrator, PR #868 merge)` tag -- the
  live row satisfies it.
- `sites = 1_664 + mine` untouched and true (`mine` = 12 `fn
  defect_` occurrences in the pin itself, unchanged across the
  re-aim).

## Ledger hygiene

F-CV-REV-1 appears exactly once, reading `| corr-cvrev | MERGED
|`; no `fix lane pending` or `OPEN` residual remains for it.
(Eight pre-existing `fix lane pending` cells belong to the
unrelated F-VXD-* family -- outside this merge's window.)

## Census

- At the merge `98fcdc53a`: TRACK-U `| ` rows 1_274 / `pub mod `
  decls 1_488 / `fn defect_` sites 1_676 / kernel/src dir_loc
  175_763 / arch 21_661. Exact.
- Live at this lane's fork `01b2439a6`: identical cells -- drift
  +0/+0/+0/+0/+0; the integrator commit re-aimed pin internals
  only (no new rows, decls, defect sites, or kernel/src bytes;
  the rev pin's own `fn defect_` count stable at 12).

## Ambient disclosures (expected-red, NOT minted)

- `r_corr_cvrev::armed_pin_flips_via_heal` -- red at this tip:
  its `frozen == read_anchor(REV_PIN)` live-compare went stale
  when the integrator's sanctioned post-merge re-aim edited the
  frozen review pin (the sibling `corr_window_scope`
  committed-window formulation of the same invariant stays
  green -- the lane truly never touched the pin). Same
  post-freeze successor class as census-cell staleness; the
  integrator's edit is verified honest above.
- `r_audit_virtio::census_re_derived_at_pin_point` -- ambient-red
  (frozen-at-pin-point constants 1_267/1_481/1_654/175_538 vs
  live; successor-admit drift, disclosed in the reviewed lane's
  own receipts).
- `r_audit_virtio_dev::lexical_recount_matches_doc` --
  ambient-red (61_927 vs 60_771, pre-existing, zero window
  bytes).
- `r_rev_corr_virtio::census_cells_live_at_tip` and
  `r_corr_cvrev::live_census_cells` ride the usual +1/+1
  successor-admit drift from THIS lane's own END row/decl
  admits once they land (live 1_275/1_489 vs asserted
  1_274/1_488) -- integrator re-aim class, not a defect;
  verified red on this lane's working tree with 11/4 greens
  respectively.

## Zero findings

No defect surfaced anywhere in the check list: merge identity,
heal re-derivation, union junctions, integrator re-aim honesty,
census cells, ledger hygiene, markers, byte-intactness, frozen
surfaces. This lane mints ZERO `F-CCV-REV-*` rows;
AUDIT_FINDINGS.md is untouched.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_cvrev` -- own suite green.
- `cargo test --lib r_rev_corr_virtio` -- 12/12 green at
  `01b2439a6` (defect_n_cvrev1 GREEN via the real literal;
  integrator re-aim consistent).
- `cargo test --lib r_corr_cvrev` -- 5 green + the one ambient
  red disclosed above.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on this lane's pin only -- clean.
- Marker scan `^(<{7}|>{7}|\|{7})` -- empty over the reviewed
  window and this lane's authored files.
- US-ASCII on all authored files.

Verbatim tails in `kernel/logs/rev-corr-cvrev/`; commands in
`kernel/logs/solo-integration/rev-corr-cvrev.cmd.txt`.
