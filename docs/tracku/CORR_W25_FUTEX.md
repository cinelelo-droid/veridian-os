# CORR-W25 FUTEX -- the corrective lane closing the finding of rev-w25-futex

`corr/w25-futex` closes the single finding of the hostile
review `rev-w25-futex` (`docs/tracku/reviews/w25-futex.md`,
verdict REVISE -- 0C/0M/0m/1nn; the review merged at
`da24abf2e` on `wave1/integration`, and this lane branched
off `origin/wave1/integration` tip `287bcffe5` -- the tip
carrying that merge, so no fuse was needed). The finding is
a prose-only defect on two record surfaces: the lane doc's
emit-discipline paragraph and the impl sidecar's GATES
emit-gate paragraph both claimed a failed stage's mark is
skipped (the fail line framed as the stage's terminal
line), when `tools/linux-guest/src/w25-futex-init.c` shows
the mark flushes unconditionally with ok=0 BEFORE any fail
line, and only three of thirteen stages carry an abort at
all. The frozen `defect_n_w25fu_rev1_fail_mark_not_skipped`
pin in `kernel/tests/r01a-host/src/r_rev_w25_futex.rs`
asserts the corrected state; this lane's fix flips it
green, and this lane's own pins re-derive the healed state
independently (the emit-after-check order + the three real
abort sites re-read from the persona source, and the
census-alias double count re-derived from the 26 unguarded
`contains("w25fu <stage> ")` arms in
`vmm_smoke/src/linux_leg.rs`).

Scope: the declared record surfaces only. Zero kernel/src,
shared, libveridian, vmm_smoke, pm, init, or tools bytes;
the lane doc delta is exactly the failure-path clause of
the emit-discipline paragraph re-stated; the impl sidecar
delta is exactly the GATES fail-mark parenthetical
re-stated; the rev pin, impl pin, carrier pair, rev
sidecar, and both `kernel/logs/{w25,rev-w25}-futex/`
evidence dirs are byte-identical; the review doc delta is
an append-only `## Corrective addendum (corr-w25-futex)`;
the TRACK-U delta is exactly the `| corr-w25-futex |` END
row; the lib.rs delta is add-only admits (sorted MODS
insert + pair-adjacent ROWS insert + END decl); the
.gitignore delta is add-only.

## Finding -> fix map

- **F-W25FU-REV-1 (nn)** -- the lane doc claimed "on
  failure the stage mark is skipped, a `w25fu <stage>
  fail` abort line emits, and the persona parks; every
  counted mark is a singleton on the wire", and the
  sidecar's GATES claimed a fail line "IS the stage's
  terminal line". Falsified three ways by the persona
  source: (a) every stage mark flushes unconditionally
  carrying the verdict field (ok=0 on failure) BEFORE any
  fail emit -- the three abort sites sit at
  w25-futex-init.c :333 (map), :368 (crt), :516 (unm),
  each AFTER its stage mark flush; (b) only map/crt/unm
  carry a fail + park at all -- the other ten stages have
  no abort site and continue past a failed check (the
  `all` aggregate carries the 0); (c) the unguarded
  `contains("w25fu <stage> ")` census arm fires on the
  fail line's shared stage prefix AND on the
  already-emitted ok=0 mark, so an aborted stage counts
  TWICE and the singleton/each-once rationale holds only
  on the green wire. CLOSED: both surfaces now describe
  mark-then-fail (the ok=0 mark first), the three-stage
  abort scope (map/crt/unm only), and the alias double
  count scoping the each-once claim to the green wire.
  `corr_rev1_emit_shape_re_derived` re-reads the persona
  source for the verdict-then-emit order and the exact
  three abort sites;
  `corr_rev1_census_alias_double_counts` re-derives the
  double count from the 26 unguarded arms (each arm's
  needle is a literal substring of the corresponding
  fail line);
  `corr_rev1_doc_prose_healed` /
  `corr_rev1_sidecar_prose_healed` assert the healed
  clauses stand and the falsified literals are gone.

## Discipline kept

- RECORD-SURFACE-ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `pm`, `init`, `tools`
  bytes. The whole delta is the two healed prose
  windows, the review doc's append-only addendum, this
  corr doc, the corr sidecar, the corr pin file, the
  lib.rs x3 admits, the TRACK-U END row, the .gitignore
  negation pair, and the paired gate logs under
  `kernel/logs/corr-w25-futex/`. The scope pin
  `corr_scope_declared_surfaces` asserts the committed
  delta name-list plus append-only on the review doc,
  row-confinement on TRACKER, add-only on lib.rs +
  .gitignore, and falsified-literal-window confinement
  on both healed surfaces.
- Frozen surfaces untouched: `r_rev_w25_futex.rs`
  byte-identical (the defect pin stands verbatim); the
  impl pin `r_w25_futex.rs`, the carrier log + cmd, the
  rev sidecar, and both lane evidence dirs
  byte-identical; the review doc's findings stand (the
  addendum is END-appended, zero deletions).
- The defect pin flips green by the real fix named in
  the finding's FIXED clause (the surfaces now describe
  mark-then-fail + the three-stage abort scope + the
  fail-path double count), not by editing the pin.

## Gates

- Own module: `r_corr_w25_futex::tests::*` -- 7 pins, all
  green at head (per-finding healed-state re-derivations
  + defect pin/finding id verbatim + addendum CLOSED == 1
  + scope guard + bookkeeping).
- Paired suite base-vs-head
  (`kernel/logs/corr-w25-futex/`):
  `r_rev_w25_futex::tests::defect_n_w25fu_rev1_fail_mark_not_skipped`
  FAILED at base -> ok at head; the only head-only reds
  are the sanctioned integrator-owned classes (frozen
  sibling scopes reading this lane's committed bytes and
  the END-row census cascades this lane's own +1 row
  re-arms), named verbatim in
  `kernel/logs/solo-integration/corr-w25-futex.cmd.txt`.
- `bash tools/check-abi-freeze.sh`: PASS expected
  (record surfaces only -- prose edits carry no ABI
  bytes).
- `rustfmt --edition 2021` on the pin file; US-ASCII
  clean on every authored/appended surface.
