# CORR-W25-ACREV -- corrective records leg closing F-AC-REV-1..3

Lane `corr-w25-acrev` at `wave1-integration` tip `3f52ba61b`
(the `rev-audit-component` merge tip, PR #863) healing the three
`n` OPEN findings of the hostile records-only re-verification of
the w25-audit-component merge -- report
`docs/tracku/reviews/rev-audit-component.md`, verdict SOUND --
0c/0M/0m/3n, ledger rows `docs/tracku/AUDIT_FINDINGS.md`
`### rev-audit-component findings`. RECORDS-ONLY heal: zero
`kernel/src` production bytes; the record surfaces carry the
corrected state and the armed defect pins
`r_rev_audit_component::defect_n_acrev1..3` flip green via real
edits. The cited mechanisms were re-derived live at this lane's
fork -- the corr-w25-component heal (PR #861) had already moved
them past the positions the rev verified at its own fork.

## F-AC-REV-1 (n) -- stale site cites re-pointed live -- CLOSED

The minted record cited `ustar.rs:56-58,121-125` for F-CMP-3
(the `:121-125` window sits inside `mod tests`) and
`collection.rs:96-97` for F-CMP-5's short-frame arm (the arm was
at `:98-99`). Both were wrong at mint; the corr-w25-component
heal then moved the underlying sites, so a verbatim `:67-68` /
`:88-90` / `:98-99` correction would itself have been stale at
this lane's fork. The cites were re-derived on the live tree:

- F-CMP-3: the magic gate + POSIX checksum consult lives at
  `ustar.rs:127-136` (`header[257..263] != USTAR_MAGIC` at :127,
  `header_checksum` + `parse_octal(&header[148..156])` at
  :133-134); the typeflag dispatch -- pax 'x'/'g' consumed via
  `pax_path_override`, the '0' member gate, the `member_name`
  binding consult, and the advance loop -- spans
  `ustar.rs:145-192`.
- F-CMP-5: `validate_component_count`'s count==0 arm sits at
  `validator.rs:167-170` (now refusing `CountOverflow`, matching
  `collection.rs:55`), and the split frame gate --
  `bytes.len() < 6` -> `ManifestTruncated` ahead of
  `bytes[0..4] != MANIFEST_MAGIC` -> `BadMagic` -- sits at
  `collection.rs:103-108`.

Corrected surfaces: the F-CMP-3 and F-CMP-5 ledger Site cells
(the healable cell; the finding texts and the assignee/status
cells stay verbatim), the two cite spans in
`docs/tracku/AUDIT_COMPONENT.md`, and the
`kernel/logs/w25-audit-component/sites.txt` receipt (positions
re-derived, mechanism descriptions updated to the healed truth,
the minted positions preserved in the `Re-aim` provenance tags).
Each healed cell carries an in-place `Re-aim (corr-w25-acrev)`
tag per convention. The validator.rs cite drifted too -- the
finding only named the collection arm, but the heal's doc
comments moved `validate_component_count` to :167-170, so the
same re-derivation covered it.

## F-AC-REV-2 (n) -- attribution comments corrected -- CLOSED

The integrator's three census re-aim comments in
`r_audit_component.rs::census_re_derived_at_pin_point` attested
"rev-corr-ld2-residues + rev-corr-sched-nits END rows -> +2
live", "same two fused END decls -> +2 live", and "+7 defect
sites fused after fork (rev lanes)". The honest
authored->merge delta is +1/+1/+1 via the rev-corr-sched-nits
leg alone: rev-corr-ld2-residues (TRACK-U row + pin file)
already sat inside the audit's pinned base `f36095297`, and
corr-w25-sched-nits' END rewrite was the net-0 F-SN-REV-1 cure
inside the integration leg. The comments were corrected in
place to the single-leg +1 attribution, each carrying a
`Re-aim (corr-w25-acrev)` note; the re-aimed constants
`1_264` / `1_478` / `1_630` are verified byte-exact at the
merge and stay verbatim.

## F-AC-REV-3 (n) -- armed pins strengthened to the declared heals -- CLOSED

Two armed defect fns under-covered their declared healed shapes:

- `defect_cmp_3_ustar_checksum_pax` still greened on a heal that
  keeps the literal typeflag gate but merely refuses pax
  members -- the finding's declared "pax members are refused
  explicitly" never flipped it. The assert now also discharges
  on an explicit pax consult (`s.contains("b'x'")` /
  `pax_path_override`), matching the landed heal: `header_checksum`
  verifies the POSIX sum over `header[148..156]` and pax 'x'/'g'
  `path=` records resolve member names via `pax_path_override`.
- `defect_cmp_5_diagnostic_class_drift` read only VALIDATOR --
  the collection.rs short-frame arm the finding spans was
  consulted by no pin. The assert now also requires the
  collection window (from `let bytes = &file[start..end];`) to
  carry the healed split gate: `if bytes.len() < 6` ->
  `ManifestError::ManifestTruncated` ahead of
  `if bytes[0..4] != MANIFEST_MAGIC` -> `BadMagic`. A
  site-1-only heal no longer greens it early.

Both defect fns flip green via the real landed literals (the
strengthened arms hold on the live tree); the F-SAS-REV-1
precedent sanctions repairing a mis-constructed pin.

## Discipline kept

Zero `kernel/src` edits. Touches: the F-CMP-3/F-CMP-5 ledger
Site cells (healable cells; assignee + status cells verbatim),
`docs/tracku/AUDIT_COMPONENT.md` cite lines + `Re-aim` comments,
`kernel/logs/w25-audit-component/sites.txt`,
`r_audit_component.rs` (3 re-aim comments + 2 defect fns per the
armed pins' wants), the F-AC-REV-1..3 ledger rows
`| fix lane pending | OPEN |` -> `| corr-w25-acrev | MERGED |`,
TRACK-U +1 END row, lib.rs x3 admits, `.gitignore` negations,
this corr doc, and the append-only
`## Corrective addendum (corr-w25-acrev)` in
`docs/tracku/reviews/rev-audit-component.md`. Frozen surfaces
untouched: `r_rev_audit_component.rs` and every other pin file,
all finding texts, production `kernel/src`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_corr_w25_acrev`
- `cargo test --lib r_rev_audit_component` -- defect_n_acrev1..3
  GREEN via real edits; non-defect suite state unchanged
  (pre-existing ambient census/verbatim reds disclosed, not
  introduced).
- `cargo test --lib r_audit_component` -- defect_cmp_3 +
  defect_cmp_5 GREEN via the strengthened literals; the rest of
  the suite unchanged.
- `bash tools/check-abi-freeze.sh` PASS
- `rustfmt --edition 2021` on this lane's own pin only
- marker scan `^(<{7}|>{7}|\|{7})` empty over the lane window
- US-ASCII on every authored file
