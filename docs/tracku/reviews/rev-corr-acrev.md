# rev-corr-acrev -- hostile re-verification of the corr-w25-acrev merge

**VERDICT: SOUND -- 0c/0M/0m/0n.** Merge identity byte-clean, all
three heals re-derived REAL against live surfaces (never trusted
records), union junctions keep-both with the strongest possible
witness (P2->merge tree delta EMPTY), ledger canonical with
cell-scoped MERGED flips and in-cell re-aim markers, markers empty,
ambient census drift fully attributable to the single fused
successor. Zero findings minted -- AUDIT_FINDINGS.md untouched.

- Merge under review: `eb0ea6805` (PR #864; parents `3f52ba61b`
  integration tip / `0c0e1764a` corr lane tip; merge-base
  `3f52ba61b` = the lane's own fork AND the first parent -- a
  trivial union, the merged tree is blob-identical to the lane
  tip).
- Review tip: `12e6bcd7c` (two commits on: `f41c3f2d8`
  rev-corr-component merge #865, `12e6bcd7c` integrator re-aim of
  that pin for the #864 successor heals).
- Scope: corrective RECORDS healing of F-AC-REV-1..3, the three
  `n` findings minted by rev-audit-component (PR #863, merge
  `3f52ba61b`, verdict SOUND 0c/0M/0m/3n). Verified by
  re-derivation against the live tree at `12e6bcd7c`.

## Merge identity

Two-parent graft, parents exactly as disclosed:

```
git rev-list --parents -n 1 eb0ea6805
  eb0ea6805162... 3f52ba61b7f4... 0c0e1764ad8a...
git merge-base 3f52ba61b 0c0e1764a -> 3f52ba61b7f4... (= P1 itself)
git merge-base --is-ancestor 3f52ba61b 0c0e1764a -> true
```

Since P1 is an ancestor of P2, the union is trivial: the merged
tree equals the lane tip byte-for-byte.

- P2 (`0c0e1764a`) -> merge: `git diff --name-only` EMPTY on the
  whole tree -- every authored surface landed byte-intact; zero
  dropped/duplicated lines by construction.
- P1 (`3f52ba61b`) -> merge: exactly the sixteen disclosed records
  files (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_COMPONENT.md`, `AUDIT_FINDINGS.md`, `CORR_W25_ACREV.md`,
  `rev-audit-component.md`, five `kernel/logs/corr-w25-acrev/`
  receipts, `corr-acrev.cmd.txt`, `sites.txt`, `lib.rs`,
  `r_audit_component.rs`, `r_corr_w25_acrev.rs`).
- Lane window (`3f52ba61b..0c0e1764a`): zero `kernel/src` bytes --
  records-only as mandated; the frozen surfaces
  (`r_rev_audit_component.rs`, defect pins, finding texts) are
  blob-identical lane==merge==live.

## F-AC-REV-1 (n) -- stale site cites re-pointed live -- REAL

The ledger Site cells now read:

- F-CMP-3: `kernel/src/component/ustar.rs:127-136,145-192
  <!-- Re-aim (corr-w25-acrev) -->` (was `ustar.rs:56-58,121-125`).
- F-CMP-5: `kernel/src/component/validator.rs:167-170 +
  kernel/src/component/collection.rs:103-108
  <!-- Re-aim (corr-w25-acrev) -->` (was `validator.rs:159-162 +
  collection.rs:96-97`).

Re-derived on the live tree: `ustar.rs:127-136` carries the magic
gate (`&header[257..263] != USTAR_MAGIC` :127) + the POSIX
checksum consult (`header_checksum` + `parse_octal(&header[148..156])`
:133-134); `ustar.rs:145-192` carries the typeflag dispatch (pax
'x'/'g' via `pax_path_override` :145-150, the '0' member gate
:159, the `member_name` binding :176-187, the advance loop
:190-192); `validator.rs:167-170` is `validate_component_count`
with `count == 0 -> CountOverflow`; `collection.rs:103-108` is
the split gate (`if bytes.len() < 6 -> ManifestTruncated` :103-104
ahead of `if bytes[0..4] != MANIFEST_MAGIC -> BadMagic` :106-107).

Marker discipline verified: exactly one `<!-- Re-aim
(corr-w25-acrev) -->` per healed row, inside the site cell only --
the finding-text, assignee and status cells carry none. The
`AUDIT_COMPONENT.md` cite lines moved identically with `Re-aim`
comment blocks, and `sites.txt` re-pointed with the minted
positions preserved inside the provenance tags (the armed pin
bans the stale literals on the pinned surfaces, so the sites
receipt is the only carrier of the old positions). The stale
positions are absent from the rows and the doc.

## F-AC-REV-2 (n) -- attribution comments corrected -- REAL

The three census re-aim comments in
`r_audit_component.rs::census_re_derived_at_pin_point` now attest
+1/+1/+1 via rev-corr-sched-nits alone; the misattributed strings
("rev-corr-ld2-residues + rev-corr-sched-nits", "same two fused
END decls", "+7 defect sites fused") are gone; the constants
1_264/1_478/1_630 stand verbatim.

Provenance re-checked against `git log`, not narrative:

- The audit pin's `BASE` literal is `f36095297` -- the
  rev-corr-ld2-residues merge itself (#856): the ld2-residues leg
  was already inside the pinned base, so it could not be a fused
  +1. TRUE.
- `185e6acc2` (corr-w25-sched-nits, #851) is an ancestor of
  `f36095297`: its END row/decl were likewise inside the base
  count; its in-window END rewrite was the net-0 F-SN-REV-1 cure
  (integrator heals `64915d0e3` + `27cc0336c` rewrote cells in
  place). TRUE.
- `8907de820` (rev-corr-sched-nits, #857) is the only lane merge
  in the `f36095297..f69a382c6` first-parent window, and its pin
  file contributes exactly one `fn defect_` site. So the honest
  authored->merge delta is +1 row / +1 decl / +1 site, via that
  leg alone. TRUE.

## F-AC-REV-3 (n) -- armed pins strengthened -- REAL

`defect_cmp_3_ustar_checksum_pax`'s disjunction now carries
`s.contains("b'x'")` and `s.contains("pax_path_override")`
alongside the checksum arm: a literal-preserving pax refusal can
no longer green it silently, and the landed heal (`header_checksum`
+ `pax_path_override`) flips it via real literals.

`defect_cmp_5_diagnostic_class_drift` now reads COLLECTION and
asserts the split-gate order -- `if bytes.len() < 6 {` precedes
`if bytes[0..4] != MANIFEST_MAGIC {` inside the frame window, and
the first arm refuses `ManifestError::ManifestTruncated`. A
site-1-only heal no longer greens it early.

Suite evidence at this review's fork: `defect_cmp_3`,
`defect_cmp_5`, and all three `defect_n_acrev*` are GREEN via real
literals (verbatim receipts in `kernel/logs/rev-corr-acrev/`).

## Union honesty

- P2 -> merge: whole-tree name diff EMPTY (checked), and
  line-wise `dropped_lines` on TRACK-U / lib.rs / .gitignore /
  AUDIT_FINDINGS empty; the ledger/doc/sites supersede-drops on
  the P1 edge are checked individually below.
- AUDIT_FINDINGS P1 -> merge drops exactly five lines -- the
  three `| fix lane pending | OPEN |` F-AC-REV rows (each landing
  `| corr-w25-acrev | MERGED |`, finding text + site cell
  verbatim; cell-wise diff confirms only assignee + status cells
  moved) and the two stale-site-cell F-CMP rows (each landing
  with the in-cell re-aim marker). AUDIT_COMPONENT.md drops
  exactly the four stale cite lines, sites.txt exactly the two
  stale cite lines -- every dropped line carries a stale position
  literal and the healed form at the merge carries the Re-aim
  marker.
- Zero duplicated adds on TRACK-U / lib.rs / .gitignore.

## Ledger hygiene

F-AC-REV-1..3 each appear exactly once, reading
`| corr-w25-acrev | MERGED |`; no `fix lane pending` or `OPEN`
residual remains for them. (Eight pre-existing `fix lane pending`
cells belong to the unrelated F-VXD-* family -- outside this
merge's window.)

## Census

- At the merge `eb0ea6805`: TRACK-U `| ` rows 1_270 / `pub mod `
  decls 1_484 / `fn defect_` sites 1_664 / kernel/src dir_loc
  175_763 / arch 21_661. Exact.
- Live at this lane's fork `12e6bcd7c`: 1_271 / 1_485 / 1_664 /
  175_763 / 21_661 -- drift +1/+1/+0/+0, exactly the
  rev-corr-component admits via #865 (its END row + END decl; its
  pin contributes zero defect sites; kernel/src untouched). The
  corr pin's own `live_census_cells` asserts its fork-time 1_270 /
  1_484 and is consequently red on the same +1/+1 -- the disclosed
  ambient successor-admit class, same as every predecessor pin.

## Ambient disclosures (expected-red, NOT minted)

- `r_corr_w25_acrev::live_census_cells` -- rows 1_271 vs asserted
  1_270 (+1 successor admit, #865).
- `r_rev_audit_component`: 6 reds, all disclosed classes --
  `defect_n_acrev*` healed (armed_pins_stay_red /
  audit_defects_real_at_fork / stale_cites_re_derived /
  ledger_rows_verbatim_at_merge / lane_records_admitted flip on
  the sanctioned heals) + `census_cells_live_at_tip` ambient drift.
- `r_audit_component` + `r_audit_component_parser`: 4 ambient
  census/lexical-spine reds (successor-admit drift, unrelated to
  this merge).

## Zero findings

No defect surfaced anywhere in the check list: merge identity,
heal re-derivations, union junctions, attribution provenance,
census cells, ledger hygiene, markers, byte-intactness, frozen
surfaces. This lane mints ZERO `F-CAV-REV-*` rows;
AUDIT_FINDINGS.md is untouched.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_acrev` -- own suite green.
- `cargo test --lib r_audit_component` -- defect_cmp_3/cmp_5 GREEN
  via strengthened literals (ambient census reds disclosed).
- `cargo test --lib r_rev_audit_component` -- defect_n_acrev1..3
  GREEN via real edits (disclosed flips + ambient drift).
- `cargo test --lib r_corr_w25_acrev` -- 7/8 green;
  `live_census_cells` red on the +1/+1 successor admit.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on this lane's pin only -- clean.
- Marker scan `^(<{7}|>{7}|\|{7})` -- empty over the reviewed
  window and this lane's authored files.
- US-ASCII on all authored files.

Verbatim tails in `kernel/logs/rev-corr-acrev/`; commands in
`kernel/logs/solo-integration/rev-corr-acrev.cmd.txt`.
