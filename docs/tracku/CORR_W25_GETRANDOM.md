# CORR-W25 GETRANDOM -- corrective leg

Lane `corr-w25-getrandom` (corr/w25-getrandom off
origin/wave1/integration tip `dba49d0ce` -- the merge
that landed the review) closing the two findings of the
hostile review `rev-w25-getrandom`
(`docs/tracku/reviews/w25-getrandom.md`, verdict REVISE
-- 0C/0M/1m/1nn). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_getrandom.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-getrandom)`). The lane
delta is record surfaces plus ONE comment-line wording
fix: the lane sidecar's ini gloss, the loader prov
mega-line's causal clause, and the lane's own
doc/sidecar/pin/admit surfaces -- no persona, leg,
kernel, or tools bytes; the loader change is inside a
`/* ... */` comment, zero emitted-byte change.

No corrective carrier re-run or persona re-pack is owed:
both findings are record-surface falsities (a field
gloss and a prov-chain causal attribution) -- the
recorded bytes the review re-derived are honest and
stand verbatim, so the committed carrier
(`kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log`,
sha256
`20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6`,
114,545 lines) stays the runtime evidence under the
frozen pins, and each fix's obligation is re-derived
host-side by `r_corr_w25_getrandom.rs`.

## Finding -> fix map

**F-W25GR-REV-1 (nn) -- the sidecar's ini gloss
mislabels `clk=` as a clock reading.**
`kernel/logs/solo-integration/w25-getrandom.cmd.txt`
glossed the ini mark "clock_gettime(CLOCK_MONOTONIC)
reads 0 ms at wire time (clk=0 -- guest monotonic clock
epoch; recorded, never asserted)". The `clk=` field
carries the syscall RETURN CODE, not a time value:
`tools/linux-guest/src/w25-getrandom-init.c` binds
`long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0)`
(:197) and prints `clk=` + `crc` (:202-203) under its
own comment "a CLOCK_MONOTONIC read rc"; the impl pin
decodes the field as `clock_gettime rc` and the carrier
:46792 carries `clk=0` (rc 0 -- the syscall answered).
CLOSED: the ini gloss now reads "clock_gettime
(CLOCK_MONOTONIC) answered at wire time -- clk=0
carries the syscall return code (rc=0, a
CLOCK_MONOTONIC read rc, not a clock reading --
recorded, never asserted)". The recorded byte is
unchanged. Re-derived in
`corr_rev1_sidecar_clk_rc` (.c binding + print site +
comment verbatim, carrier :46792 singleton, the gloss
window names the return code, the "reads 0 ms" wording
absent).

**F-W25GR-REV-2 (m) -- the union prov clause
misattributes the first-LOAD growth to this lane.** The
`init/src/loader.rs` prov mega-line's w25gr union clause
read "the thirteen w25gr census arms + `w25gr done`
print unioned on top of the openat2 union grew the
first LOAD one more page (123 -> 124)". Falsified: the
openat2 union (`e0c18f769`, inside the rev-w25-landlock
merge `d17523acd`) was ALREADY 124 first-LOAD /
150 PT_LOAD / demand 167 (rev-w25-openat2 measured
exactly that, sha `ed3951da..`); the w25gr union added
ZERO pages -- the merged tip is `124 -> 124` vs its
real parent union, and the +1 vs the lane tip's 123
pre-image is the openat2 merge's own growth. CLOSED:
the same mega-line clause now records "added ZERO
first-LOAD pages -- the w25gr union's real delta is
124 -> 124 (...)" naming `e0c18f769`/`d17523acd` and
the openat2 merge's own growth, with the correction
marked as this lane's wording fix; every operative
number stands verbatim (`150 PT_LOAD` = `124+15+11`,
`demand 167`, `limit 4054 -> 4055`, merged-tip sha
`763ea17a..a0`), the armed `limit: 4056` spec is
untouched, and the loader's line count is unchanged.
Re-derived in `corr_rev2_union_prov_zero_delta` (git
ancestry `e0c18f769` in `d17523acd`, the clause's real
delta + named growth, the false attribution absent,
the operative record verbatim, the lane-tip clause
still preceding, line-count invariance).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `tools` bytes; the `init`
  delta is exactly `init/src/loader.rs` and only the
  prov mega-line (every changed line carries the armed
  `limit: 4056` spec literal; the file's line count is
  unchanged) -- the scope pin
  `corr_scope_records_domain_only` asserts the
  committed delta name-list, the loader mega-line
  confinement, the sidecar gloss confinement (the three
  removed lines named verbatim), append-only on the
  review doc, and row-confinement on TRACK-U.
- Frozen surfaces untouched: `r_rev_w25_getrandom.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, lane doc,
  persona source, and carrier log are byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause, not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` --
  paired base-vs-head run (base `/tmp/corr-w25gr-base`
  detached at `dba49d0ce`, head this branch); sorted
  FAILED-name comm = base-only exactly the two defect
  pins (`defect_n_w25gr_rev1_sidecar_clk_gloss`,
  `defect_m_w25gr_rev2_union_prov_growth`) flipping
  green; head-only = sanctioned successor-scope classes
  only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-getrandom/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- clean (this lane authors zero
  vmm_smoke bytes; the loader edit is comment text).
- `rustfmt` on `r_corr_w25_getrandom.rs`; US-ASCII on
  every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-getrandom.cmd.txt`.
