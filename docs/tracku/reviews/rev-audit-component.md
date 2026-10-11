# rev-audit-component -- hostile re-verification of the w25-audit-component merge

RECORD-ONLY hostile re-verification of merge `f69a382c6` (PR #858;
parents `27cc0336c` integration incl. integrator heals / `f0b276d4a`
lane tip; merge-base `f36095297` = the audit's own pinned base;
integrator heals inside the merge), reviewed at fused tip
`a61d633ea` (2 commits on: the w25-audit-virtio merge riding above
the reviewed merge). Nothing was trusted: every finding mechanism
was re-read on live sources at the review tip (kernel/src is
byte-identical `f36095297..a61d633ea` -- verified empty diff -- so
live re-derivation is base-exact), every file:line cite was
resolved against the same bytes the auditor walked, the merge
identity and union byte-honesty were re-derived from git objects,
the integrator's census re-aim was re-counted at the merge and at
this lane's fork, and all five defect pins were executed (not just
read) at the review tip.

**VERDICT: SOUND -- 0c/0M/0m/3n.** The audit's substantive claims
all re-derive TRUE and the merge is union-honest; three (n)
records-precision findings minted on the merged record's stale
site cites, the integrator's fused-leg re-aim comments, and the
armed pins' heal-coverage gaps.

## Merge identity + window honesty

- Two-parent merge, byte-clean identity: `f69a382c6` parents
  `27cc0336ca1f37abe126f0974ded3243de427edd` (wave1-integration +
  the two integrator-heal commits `64915d0e3` / `27cc0336c` curing
  F-SN-REV-1) and `f0b276d4a8d2dad9490fba04bed882f8b538efd4` (audit
  lane tip). `git merge-base` = `f36095297` exactly -- the audit's
  disclosed pinned base.
- Records-only window verified: `git diff f36095297..f69a382c6 --
  kernel/src/` EMPTY (0 lines), `shared/` EMPTY; extended to the
  review tip `git diff f36095297..a61d633ea -- kernel/src/ shared/`
  EMPTY -- kernel/src is byte-identical at base, merge, and this
  lane's fork, so every live cite check below is also the mint-time
  truth.
- The lane's authored window `f36095297..65e79b619` (LANE_HEAD)
  names exactly the declared record surfaces (AUDIT_COMPONENT.md,
  AUDIT_FINDINGS.md, TRACK-U, pin, lib.rs, .gitignore,
  `kernel/logs/w25-audit-component/*`, sidecar) -- the pin's own
  `window_diff_is_records_only` gate re-verified green at tip.

## Per-finding re-derivation (F-CMP-1..5 -- all REAL live)

corr-w25-component has NOT merged (no branch, no merge commits,
ledger rows still `| fix lane pending | OPEN |`) -- no heal
expected; every defect literal verified live at `a61d633ea`:

- **F-CMP-1 (n) -- order/phase machinery dead by construction.
  REAL.** `consumer.rs:1045-1054` synthesizes `is_root_task[i]`
  from `entry.abi.role()` (:1049) and `orders[i] = i as u32` from
  frame position (:1050); `walk_collection` hard-rejects
  `root_index != 0` at collection.rs:62-64, so the root is always
  frame 0 with order 0 and the `RootTaskNotLowestOrder` arm
  (validator.rs:210, inside the fn cited at :193) is unreachable on
  every production input. The dependency adjacency at :1063-1104 is
  consumed by `validate_acyclic` ALONE -- `dep_slices` occurs only
  at :1100/:1102/:1104, nowhere else in the file (grep-verified).
  The spawn loop `for (_, elf, entry) in resolved` at :1112
  iterates raw frame order; no `topo`/`launch_order`/declared-order
  step exists anywhere in consumer.rs. Unobservable today because
  the whole component leg (consume at main.rs:1916, install :1928,
  rollback :1945) runs before `sched::scheduler::start()` at
  main.rs:2059 (the doc's `~2059` cite is exact).
- **F-CMP-2 (n) -- registry write-once-read-never. REAL.**
  `BOOTED_COMPONENT_REGISTRY` (:147) is touched only by the
  install/count/by_name/by_thread bodies (:153/:163/:173/:184) --
  grep-verified file-wide. `teardown_booted_component` (:911-932)
  and `rollback_spawned` (:941-945) destroy thread/cspace/vspace
  and never touch it; no remove/retire API exists anywhere in
  kernel/src. All three readers + `booted_component_count` +
  `consume_and_spawn` have zero callers outside consumer.rs
  (call-site sweep verified). Cites: install body cited :152-158
  (fn spans :152-159), teardown cited :911-928 (fn spans :911-932),
  readers cited :171-178/:182-190 (fns span :172-179/:183-190) --
  +-1 line boundary drift, claims unaffected.
- **F-CMP-3 (n) -- ustar checksum + pax unhandled. REAL.**
  `find_file` gates on `&header[257..263] != USTAR_MAGIC` at
  ustar.rs:56-58 (exact cite); `header[148` / `checksum` appear
  NOWHERE in the file (grep-verified) -- the POSIX checksum field
  is never consulted. Typeflags 'x'/'g' never enter the name-match
  arm: only `typeflag == b'0' || typeflag == 0` members are matched
  (:67-68), every other typeflag falls through to the padded
  advance (:88-90); a pax-named member binds under its truncated
  100-byte `header[0..100]` name exactly as claimed. The cite
  `ustar.rs:121-125` for the pax-skip mechanism is WRONG -- those
  lines sit inside `mod tests` (the
  `rejects_non_ustar_and_end_marker` test); the true site is the
  :67-68 typeflag gate + :88-90 advance. Wrong at mint (file
  byte-identical base->tip); minted as F-AC-REV-1.
- **F-CMP-4 (n) -- BootSet no Drop guard. REAL.** `BootSet`
  (consumer.rs:117-139 exact cite) is a plain container; `impl Drop
  for BootSet` (and any `impl Drop`) absent file-wide. The F-LD2-4
  heal is call-site-local at main.rs:1945 (`rollback_spawned`
  inside the `install_booted_components` refusal arm at :1928-1948,
  verified incl. the `component registry install refused`
  diagnostic at :1948). The standing example caller
  `consume_and_spawn` (:952-986; cited :952-973) is dead -- zero
  callers, its own comment says so.
- **F-CMP-5 (n) -- diagnostic-class drift. REAL.**
  `validate_component_count(0)` returns `ManifestTruncated` at
  validator.rs:159-162 (exact cite) for a structurally complete
  empty manifest; production-dead anyway -- `walk_collection`
  rejects `count == 0` as `CountOverflow` at collection.rs:55-57
  before the consumer ever calls the validator (:1043), and the fn
  has no other production callers. A 4-5 byte frame is refused
  `BadMagic` at collection.rs:98-99 (`bytes.len() < 6 ||
  bytes[0..4] != MANIFEST_MAGIC`) -- the doc + ledger cite
  `:96-97`, which resolves to the `end > file.len()` brace + `let
  bytes` line, NOT the arm (off by +2, wrong at mint); minted as
  F-AC-REV-1.

## defect_cmp_1..5 armed-RED audit

All five pins executed at review tip `a61d633ea`: every
`defect_cmp_*` test FAILED with its healed-shape message -- armed
RED by real literals, none asserting a wrong line/visibility:

- `defect_cmp_1`: `topo`/`launch_order` absent, `orders[i] = i as
  u32` present -> red. Assert arms cover the declared-order heal
  (`!orders[i]=i`) and a topo/launch_order-named heal; a
  dependency-ordered spawn under another identifier escapes the
  literal set (weaker arm, folded into F-AC-REV-3).
- `defect_cmp_2`: 2_500-char window from `fn
  teardown_booted_component` spans :911 through `rollback_spawned`
  +consume_and_spawn's head (teardown->rollback interior = 1_646
  chars, measured) -- both declared heal sites inside the window;
  `BOOTED_COMPONENT_REGISTRY` absent from it -> red. No gap.
- `defect_cmp_3`: `header[148`/`checksum` absent and the typeflag
  literal present -> red. Coverage gap: the doc's second declared
  heal ("pax members refused explicitly") leaves `typeflag ==
  b'0' || typeflag == 0` alive -- a literal-preserving pax refusal
  can never flip this pin (minted F-AC-REV-3).
- `defect_cmp_4`: `impl Drop for BootSet` absent -> red. The
  alternate heal (type statically forces hand-off) is unpinned
  (weaker, folded into F-AC-REV-3).
- `defect_cmp_5`: 400-char window from `fn
  validate_component_count` contains `ManifestTruncated` (:161) ->
  red. Coverage gap: the finding declares TWO sites; the pin
  asserts only the validator arm -- collection.rs:98-99's BadMagic
  arm is unpinned, so a site-1-only heal flips it green with the
  second drift standing (minted F-AC-REV-3).

Suite receipt at tip (module run): 22 passed / 8 failed --
failures = the 5 armed `defect_cmp_*` + this pin's own
`census_re_derived_at_pin_point` (successor drift +1 row from
w25-audit-virtio; ambient re-aim class, its want verified exact at
the merge) + 2 pre-disclosed `r_audit_component_parser` ambient
census reds.

## Union honesty (junctions keep-both, zero base-only drops)

- P1->M (`27cc0336c..f69a382c6`): ZERO minus-lines on all four
  junction surfaces (TRACK-U / lib.rs / .gitignore /
  AUDIT_FINDINGS). The only two removals anywhere in the wider
  `8907de820..f69a382c6` window are inside the first-parent heal
  commits, both disclosed: the old `| corr-w25-sched-nits |` row
  and the old `| F-SN-REV-1 |` row, each re-added healed
  (F-SN-REV-1 cure -- Re-aim cell `9,385 -> 9,382` / `175,413 ->
  175,410` true literals; row now `| MERGED |`).
- P2->M on `r_audit_component.rs`: exactly the disclosed edits --
  `LANE_HEAD` fill + the three census re-aim hunks. No undisclosed
  grafts.
- END chronology verified on every ordered surface: TRACK-U tail
  `rev-corr-sched-nits` -> `w25-audit-component` (-> `w25-audit-virtio`
  at tip); lib.rs END decls `r_rev_corr_sched_nits` ->
  `r_audit_component` (-> `r_audit_virtio`); AUDIT_FINDINGS
  sections `### rev-corr-sched-nits` (:856) before
  `### w25-audit-component` (:866). rev-corr-sched-nits before
  w25-audit-component everywhere, as required.
- Seats: MODS `"r_audit_capspace" < "r_audit_component" <
  "r_audit_component_parser"` sorted (:11631-11633); ROWS
  `"| w25-audit-component |"` pair-adjacent after
  `"| audit-component-parser |"` (:13113-13114); .gitignore block
  (:3022-3028) carries the brace line + unbraced twins + sidecar
  negation, all live.

## Ledger

- `### w25-audit-component findings` section + F-CMP-1..5 rows
  byte-verbatim vs the lane tip (identical md5 at `f0b276d4a`,
  `f69a382c6`, and live `a61d633ea`); assignee `fix lane pending`,
  all `| OPEN |` (corr-w25-component not merged -- no flip
  expected).
- `### rev-corr-sched-nits findings` + F-SN-REV-1 row present and
  correctly `| MERGED |` after the integrator cure.
- Ledger stale-site-cite rows minted under `###
  rev-audit-component findings` (F-AC-REV-1..3 below).

## Census re-aim verified

- Asserted values byte-exact at the merge `f69a382c6`: TRACK-U
  `| ` rows 1_264, `pub mod ` decls 1_478, `fn defect_` sites 1_637
  (= 1_630 + the audit pin's own 7), kernel/src dir_loc 175_459,
  arch 21_661 -- all re-counted on merge blobs and all TRUE.
- The integrator's actual re-aim was +1 on each authored constant
  (1_263 -> 1_264 / 1_477 -> 1_478 / 1_629 -> 1_630), matching the
  ONE foreign leg fused after the lane's fork: rev-corr-sched-nits
  (+1 END row, +1 END decl, +1 defect site `defect_n_snrev1`). The
  `| corr-w25-sched-nits |` row delta is the F-SN-REV-1-cure
  rewrite (net 0), and rev-corr-ld2-residues fused BEFORE the fork
  -- its END row and pin file (6 defect fns) are already inside
  base `f36095297` (verified: row present, file present).
- The re-aim COMMENTS misattest all three legs: "rev-corr-ld2-residues
  + rev-corr-sched-nits END rows -> +2", "same two fused END decls
  -> +2", "+7 defect sites fused after fork (rev lanes)" vs the
  actual +1/+1/+1 -- minted as F-AC-REV-2 (values true, attribution
  false; the `+7` comment line is also mis-indented).
- Live recount at this lane's fork `a61d633ea`: rows 1_265, decls
  1_479, sites 1_644 -- exactly the merge's verified values +1/+1/+7
  from the w25-audit-virtio leg (consistent; the audit pin's frozen
  cells red at tip by that drift alone).

## Minted findings (3n)

### rev-audit-component findings

- **F-AC-REV-1 (n)** -- Stale file:line cites in the merged record:
  F-CMP-3's pax-skip site `ustar.rs:121-125` resolves inside `mod
  tests` (true site: the :67-68 typeflag gate + :88-90 advance);
  F-CMP-5's short-frame site `collection.rs:96-97` resolves to the
  `end > file.len()` brace + `let bytes` line (the `bytes.len() <
  6` BadMagic arm is :98-99). Both wrong at mint -- kernel/src is
  byte-identical base->tip -- and carried verbatim in
  AUDIT_COMPONENT.md, the F-CMP-3/F-CMP-5 ledger rows, and
  `kernel/logs/w25-audit-component/sites.txt`. Healed shape: the
  cites corrected on the live record surfaces (doc + ledger rows).
- **F-AC-REV-2 (n)** -- The integrator's three census re-aim
  comments in `r_audit_component.rs` misattest the fused legs:
  they name `rev-corr-ld2-residues` (fused before the fork, inside
  base) + claim `+2`/`+2`/`+7` foreign deltas; the measured deltas
  vs the authored constants are +1/+1/+1 via rev-corr-sched-nits
  alone (the sched-nits row is the net-0 F-SN-REV-1-cure rewrite;
  the lane's own row/decl/7 sites are authored, not fused). The
  asserted values are verified byte-exact at the merge -- the
  comments' arithmetic and lane names are false. Same
  healable-carrier class as F-SN-REV-1.
- **F-AC-REV-3 (n)** -- Armed defect pins under-cover the declared
  heal shapes: `defect_cmp_3` cannot flip under the doc's own
  "pax members refused explicitly" heal (a literal-preserving
  `b'x'`/`b'g'` refusal keeps `typeflag == b'0' || typeflag == 0`
  alive -- no `header[148`/`checksum` arm fires); `defect_cmp_5`
  pins only the validator arm of a two-site finding, leaving the
  collection.rs:98-99 BadMagic arm unpinned (a site-1-only heal
  flips it green early). Lesser instances folded in:
  `defect_cmp_1`'s literal set misses a dependency-ordered spawn
  not named topo/launch_order; `defect_cmp_4` misses the
  "statically forces hand-off" alternate.

## Ambient disclosures (verified, NOT minted)

- `r_audit_component::census_re_derived_at_pin_point` red at tip:
  wants 1_264 rows, live 1_265 -- exactly the w25-audit-virtio +1;
  the frozen want itself is verified correct at the merge.
  Successor-drift re-aim class.
- `r_audit_component_parser::lexical_spine_recount` +
  `census_re_derived_at_pin_point` reds: the same ambient class,
  already disclosed in this lane's own suite receipts.
- `docs/tracku/reviews/w25-fchmodat2.md:152-158` carries stale
  diff3 conflict markers -- ambient: blob identical at merge-base
  and tip, untouched by this window, previously noted in
  REV_CORR_LSR_REV1.
- Non-ASCII bytes on junction carriers (TRACK-U / lib.rs /
  .gitignore / AUDIT_FINDINGS) and `rev-corr-sched-nits` evidence:
  all pre-existing/sibling-surface, none on this lane's authored
  files (all < 0x80).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_audit_component` (own pins green; `defect_n_acrev*`
  armed-RED by design)
- `bash tools/check-abi-freeze.sh` PASS
- `rustfmt --edition 2021` on
  `kernel/tests/r01a-host/src/r_rev_audit_component.rs` only
- marker scan `^(<{7}|>{7}|\|{7})` empty over the reviewed window
  diff and this lane's authored files
- US-ASCII on all authored files

## Corrective addendum (corr-w25-acrev)

Corrective records lane `corr-w25-acrev` at `wave1-integration`
tip `3f52ba61b` closed all three minted findings; the armed pins
`defect_n_acrev1_stale_site_cites`,
`defect_n_acrev2_reaim_comment_misattribution`, and
`defect_n_acrev3_pin_heal_coverage_gap` flip green via real
record edits.
Per-finding closures:

| ID | Heal | Status |
|----|------|--------|
| F-AC-REV-1 | CLOSED | The stale site cites were re-derived live and re-pointed: F-CMP-3's ledger Site cell + audit doc cites + sites receipt now read `ustar.rs:127-136` (magic gate + POSIX checksum consult `header[148..156]`) + `:145-192` (typeflag dispatch: pax 'x'/'g' consumed via `pax_path_override`, '0' member gate, member_name binding, advance loop) and `validator.rs:167-170` + `collection.rs:103-108` (split frame gate `bytes.len() < 6` -> `ManifestTruncated` ahead of the magic compare -> `BadMagic`) -- the corr-w25-component heal had moved the sites past the positions this review verified at its own fork; each healed cell carries an in-place `Re-aim (corr-w25-acrev)` tag. |
| F-AC-REV-2 | CLOSED | The three census re-aim comments in `r_audit_component.rs` corrected to the honest +1/+1/+1 fused delta via rev-corr-sched-nits alone (rev-corr-ld2-residues already sat inside pinned base f36095297; corr-w25-sched-nits' END rewrite was the net-0 F-SN-REV-1 cure); the constants 1_264/1_478/1_630 verified byte-exact, kept verbatim. |
| F-AC-REV-3 | CLOSED | `defect_cmp_3_ustar_checksum_pax` now also discharges on an explicit pax consult (`b'x'`/`pax_path_override`) so a literal-preserving pax refusal flips it; `defect_cmp_5_diagnostic_class_drift` extended to consult COLLECTION's split gate (`if bytes.len() < 6` -> `ManifestError::ManifestTruncated` ahead of `bytes[0..4] != MANIFEST_MAGIC` -> `BadMagic`). Both green via real landed literals. |

Discipline kept: zero `kernel/src` edits; finding texts verbatim;
`r_rev_audit_component.rs` and every other frozen pin untouched.
Corr doc `docs/tracku/CORR_W25_ACREV.md`; pin
`kernel/tests/r01a-host/src/r_corr_w25_acrev.rs`; sidecar
`kernel/logs/solo-integration/corr-acrev.cmd.txt`; evidence
`kernel/logs/corr-w25-acrev/`.
