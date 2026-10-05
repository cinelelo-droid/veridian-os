# CORR-W25 EVENTFD -- corrective leg

Lane `corr-w25-eventfd` (corr/w25-eventfd off
origin/wave1/integration @df79c9ef7, the tip carrying the
review's own merge) closing the three findings of the
hostile review `rev-w25-eventfd`
(`docs/reviews/REVIEW-W25-EVENTFD.md`, verdict REVISE --
0c/0M/0m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke`/`tools` bytes anywhere in the
lane delta -- this leg is record-domain only.

No corrective carrier re-run is owed: every fix is
claim-text on the lane doc, the impl sidecar, or the
TRACK-U impl row -- no emitted wire byte changes. The
committed carrier
(`kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log`,
sha256
`09cca556d609381adc400f58442bb6a9e3b450b1b12b3aa6115e27144196044a`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_eventfd.rs`.

## Finding -> fix map

**F-W25EFD-REV-1 (n) -- three of four guarded stages emit
the counted mark before the fail check.** `w25ef efd fd=`
(:219), `w25ef sem fd=` (:347), `w25ef tfd fd=` (:457)
each precede their own fail branches (`if (efd < 0)` :224,
`if (mfd < 0)` :352, `if (tfd < 0)` :462), so an aborted
mint still posts census=1 -- the arm's
`!contains("<stage> fail")` excludes the fail line only;
`frk` alone is clean (`c < 0` :397 precedes the
`w25ef frk rc=` emit :404). CLOSED in
`docs/tracku/W25_EVENTFD.md`: the census paragraph is
re-scoped to the fail-mark level -- a `<stage> fail`
line is excluded from its stage's count -- and discloses
the emit-before-check order verbatim (on an abort path
the wire carries BOTH the stage mark and the fail line
and the stage still counts; the exclusion dedups the fail
line, not the stage mark; `frk` named as the clean
control). The persona code is unchanged. Re-derived in
`corr_rev1_fail_line_scope_disclosed` (all three
emit<check orders re-anchored in w25-eventfd-init.c, the
clean frk order re-anchored, the arm exclusions
re-counted at both scan sites, the corrected claim
re-read).

**F-W25EFD-REV-2 (n) -- the sibling censuses are NOT all
zero-fielded.** The impl sidecar's "(all-zero fields)"
parenthetical (:172-173) is falsified by this carrier's
own census block: the staged-feed consumers it cites pair
with nonzero `stq` (`w25fp done:` :114681 `stq=250`,
`w25fm done:` :114682 `stq=54`), plus `w25rtc` `drd=30`
(:114676), the `w25mf` U64_MAX sentinels (:114680), `w18`
`samples=1` (:114695), `w23` `ipi=28` (:114658), `w19sb`
`exits=19478` (:114672), `w21` `efer_ok=2` (:114673);
the phrase propagated into the `| w25-eventfd |` TRACK-U
impl row. CLOSED on both record surfaces: the claim is
scoped to the genuinely zero-fielded sets -- the
unstarted lanes' lines (w25tl/w25ud/w25sh/w25p/w25sig/
w25fx/w25mm/w25ux/w25fd/w25pt/w25ep) plus the fifo-shape
`w25fp done:` :114688 and w25lk/w25in/w25ss/w25mq/w25sp --
with the live siblings' nonzero counts named verbatim.
Re-derived in `corr_rev2_sibling_census_scoped` (the
nonzero + zero-fielded census sets re-read at their own
carrier line numbers, both corrected surfaces re-read).

**F-W25EFD-REV-3 (n) -- the `one` leg's spent-spec record
is half unasserted.** `one_ok` presets
`cur.it_interval = {1,1}` before `w25_timerfd_gettime`
(:495-496) but re-checks only `it_value` (:499-501); a
kernel regression returning nonzero it_interval on a
spent one-shot would still post ok=1. CLOSED on the
record surfaces: the impl sidecar and the lane doc now
say `timerfd_gettime` reports the spent spec's
`it_value` all-zero -- the asserted field -- and disclose
the preset-dirtied `it_interval` half as a silent-pass
guard `one_ok` does not re-check. (The `per` leg needs
no such check -- its record is exp/dis/dr/p0 only.)
Re-derived in `corr_rev3_interval_scoped_to_it_value`
(the preset < gettime < conjunct order re-anchored, the
conjunct's it_value-only shape re-derived, the scoped
record re-read on both surfaces).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_eventfd.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- All three defect pins flip green by real fixes, not
  by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- the lane delta is record
  surfaces only (`docs/tracku/W25_EVENTFD.md`,
  `kernel/logs/solo-integration/w25-eventfd.cmd.txt`,
  `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`, the review
  doc's addendum, and this lane's own files).
- No corrective carrier re-run owed -- the emitted wire
  bytes are byte-identical (no code changed at all).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-eventfd/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_n_w25efd_rev{1..3}` flip green on
  the committed tree; paired base-vs-head FAILED-name
  comm recorded verbatim in the sidecar; verbatim suite
  logs + sorted FAILED lists in
  `kernel/logs/corr-w25-eventfd/`.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- the tree still compiles clean
  (no vmm_smoke edits this lane).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is
  not rustfmt-clean at tip; authored hunks follow file
  house style).
- US-ASCII verified on all authored + corrected files.
