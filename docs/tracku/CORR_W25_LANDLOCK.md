# CORR-W25 LANDLOCK -- corrective leg

Lane `corr-w25-landlock` (corr/w25-landlock off
origin/wave1/integration tip `d17523acd` -- the merge that
landed the review) closing the three findings of the
hostile review `rev-w25-landlock`
(`docs/tracku/reviews/w25-landlock.md`, verdict REVISE --
0C/0M/1m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_landlock.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-landlock)`). The lane
delta is record surfaces only: one byte inside a TRACK-U
quote, one doc sentence, plus the lane's own doc/sidecar/
pin/admit surfaces -- no persona, leg, kernel, init, or
tools bytes.

No corrective carrier re-run or persona re-pack is owed:
all three findings are record/merge-resolve class -- the
quote slip and the doc wording contradict literals the
committed carrier already holds; the union-loss was the
integrator's resolve, healed integrator-side before this
lane branched -- so the committed carrier
(`kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log`,
sha256
`6344079c39af5f5d96f1930191727336389d9ef05f3043cdfb7b689b22ee70f8`,
103,447 lines) stays the runtime evidence under the frozen
pins, and each fix's obligation is re-derived host-side by
`r_corr_w25_landlock.rs`.

## Finding -> fix map

**F-W25LL-REV-1 (m, integrator-owned union-loss) -- prov
clause opener dropped at the merge.** The `3c05ad877`
resolve dropped the landlock prov clause's `/* Re-aim
(w25-` opener at `init/src/loader.rs:2804`, leaving the
bare tail ` landlock, FEATURED re-measure):` and the impl
pin `stage_span_reaimed` red at tip. CLOSED-verified, not
edited: at the merge result this lane branched from, the
clause already reads `/* Re-aim (w25-landlock, FEATURED
re-measure): the eleven w25ll census arms ...` verbatim
after the `(integrator, w25-clone3 union)` clause's `*/`,
so the pinned substring stands and `stage_span_reaimed`
reads green again. The heal is the integrator's -- this
lane's committed delta touches zero `init/` bytes.
Re-derived in `corr_rev1_prov_clause_healed` (opener
verbatim + position after the clone3 clause's `*/` +
armed-band re-anchors + zero lane-side init diff).

**F-W25LL-REV-2 (n) -- TRACK-U garble quote spacing.** The
`| w25-landlock |` row quoted the :42952 garble as
`prhintk-omute rc=1w` (single space); the carrier's
verbatim bytes are `prhintk-omute  rc=1w` (two spaces --
the byte-loss situs mid-word is part of the record's
evidentiary value). CLOSED: the row's backtick quote now
carries the two spaces byte-exact, matching the lane
sidecar's already-correct quote
(`kernel/logs/solo-integration/w25-landlock.cmd.txt`
:188). Re-derived in `corr_rev2_tracku_garble_byte_exact`
(carrier :42952 verbatim + singleton count, the row's
byte-exact quote, the single-space form gone from the
row, the sidecar's correct quote re-anchored).

**F-W25LL-REV-3 (n) -- doc names the unfired `w25fp fed`
latch.** `W25_LANDLOCK.md` :122 listed `w25fp fed` among
the marks the union leg paces "onto COM1 RX during the
run"; the committed carrier carries zero `w25fp fed` --
the w25fp script's 220 bytes were staged (`stq=220` in the
zero-fielded `w25fp done:` census :103409) but the fed
latch never fired this run; only `w24 m fed gen=0
@exits=1` printed (:9589). CLOSED: the feed sentence now
names `w24 m fed` verbatim as this run's fed mark and
discloses the w25fp latch staged-but-unfired with its
`stq=220` staged-byte count. Re-derived in
`corr_rev3_doc_feed_latch_honest` (carrier singletons +
:9589/:103409 re-anchors, the corrected sentence, the
finding's phrase absent).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `init`, `tools` bytes -- the
  scope pin `corr_scope_records_domain_only` asserts the
  committed delta name-list plus append-only on the
  review doc and row-confinement on TRACK-U + single-hunk
  on the lane doc.
- Frozen surfaces untouched: `r_rev_w25_landlock.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, impl sidecar,
  and carrier log are byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause, not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base `/tmp/corr-w25ll-base` detached at
  `d17523acd`, head this branch); sorted FAILED-name comm
  = base-only exactly the two lane-side defect pins
  (`defect_n_w25ll_rev2_tracku_garble_quote_spacing`,
  `defect_n_w25ll_rev3_doc_feed_latch_unfired`) flipping
  green; head-only = sanctioned successor-scope classes
  only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-landlock/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- clean (this
  lane authors zero vmm_smoke bytes).
- `rustfmt` on `r_corr_w25_landlock.rs`; US-ASCII on every
  authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-landlock.cmd.txt`.
