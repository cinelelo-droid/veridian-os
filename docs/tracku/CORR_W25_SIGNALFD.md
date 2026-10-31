# CORR-W25 SIGNALFD -- corrective leg

Lane `corr-w25-signalfd` (corr/w25-signalfd off
origin/wave1/integration @7ea45303e, the tip carrying the
review's own merge `d66e4f3cd` plus the integrator's heal)
closing the five findings of the hostile review
`rev-w25-signalfd`
(`docs/reviews/REVIEW-W25-SIGNALFD.md`, verdict REVISE --
0c/0M/0m/5n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke`/`tools` bytes anywhere in the
lane delta -- this leg is record-domain only.

No corrective carrier re-run is owed: every fix is
claim-text on the lane doc, the impl sidecar, the TRACK-U
impl row, or the lib.rs admit order -- no emitted wire
byte changes. The committed carrier
(`kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log`,
sha256 `7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_signalfd.rs`.

## Finding -> fix map

**F-W25SF-REV-1 (n) -- the four guarded stages emit the
counted mark before the fail check.** `w25sf sbk rc=`
(:184), `ins rc=` (:207), `sfd fd=` (:222), `kil rc=`
(:258) each precede their own `fail` branches (:190/:213/
:228/:262), so an aborted stage still posts census=1 --
the arm's `!contains("<stage> fail")` excludes the fail
line only. CLOSED in `docs/tracku/W25_SIGNALFD.md`: the
census paragraph is re-scoped to the fail-mark level -- a
`<stage> fail` line is excluded from its stage's count --
and discloses the emit-before-check order (on an abort
path the wire carries BOTH the stage mark and the fail
line; the exclusion dedups the fail line, not the stage
mark). The persona code is unchanged. Re-derived in
`corr_rev1_fail_line_scope_disclosed` (all four
emit<check orders re-anchored in init.c, the arm
exclusions re-counted at both scan sites, the corrected
claim re-read).

**F-W25SF-REV-2 (n) -- the `w25qz` prefix is NOT
lane-unique.** The sidecar claimed the `w25sf`/`w25qz`
prefixes unused elsewhere; `w25qz` is the w25-posix-mq
persona's own hush prefix (the verbatim-identical emit
sites in `w25-mq-init.c`: printk-mute :90, echo-off
:103/:107, mounts= :112). CLOSED in the same sidecar: the
claim now scopes lane-uniqueness to `w25sf` and names
`w25qz` as shared with the w25-posix-mq persona's own
hush marks -- the uncounted garble-tolerant hush channel
both lanes ride. Re-derived in
`corr_rev2_w25sf_unique_w25qz_shared` (the posix-mq emit
sites re-anchored, this lane's own w25qz emit re-anchored,
the scoped claim re-read).

**F-W25SF-REV-3 (n) -- the sibling censuses are NOT all
zero-fielded.** The TRACK-U impl row's "all-zero fields"
parenthetical is falsified by this carrier's own census
block: the fileio-shape `w25fp done:` at :109318 reports
`stq=250` and `w25fm done:` at :109319 reports `stq=14`
(the very staged feeds the same row cites). CLOSED in
`TRACK-U-NATIVE-USERLAND.md`: the `| w25-signalfd |` impl
row now names the zero-fielded sets -- the fifo-shape
`w25fp done:` :109325 plus w25lk/w25in/w25ss/w25mq -- and
names the nonzero `stq` values on the staged-feed
consumers. Re-derived in
`corr_rev3_sibling_census_named_by_shape` (both w25fp
census shapes + the w25fm census re-read verbatim on the
carrier, the corrected row re-read).

**F-W25SF-REV-4 (n) -- the sidecar's BUG grep records a
count that does not reproduce.** The record said
`grep -ci "BUG"` over the whole log = 0 hits; the
committed log yields 3 -- the `[TIMER DEBUG] cpu=0 tick=`
lines at :208/:210/:212 (substring noise, no kernel BUG
report). CLOSED in the same sidecar: the gate record now
names the real count 3 with the `[TIMER DEBUG]`
attribution; the safety conclusion (zero real BUG
reports, zero vec=0xd) stands. Re-derived in
`corr_rev4_bug_grep_count_real` (the three lines + the
total count re-read on the committed log, the corrected
record re-read).

**F-W25SF-REV-5 (n) -- the lib.rs MODS/ROWS admits were
unsorted at the merge tip.** `r_w25_signalfd` sat after
`r_w25_splice` in MODS and the `| w25-signalfd |` +
`| w25-signalfd-rev |` pair after the splice pair in ROWS
(signalfd sorts before splice lexically) -- the union-fold
attribution class (the lane's own tree was sorted).
CLOSED healed-by-integrator: the integrator's heal
`7ea45303e` already resorted the sibling
`r_corr_w25_fileio_persist`/`r_corr_w25_fifo_pipe` MODS
pair flagged under this finding's class, and this lane
reseats the named signalfd admits to sorted position --
`r_w25_signalfd` between `r_w25_signal_delivery` and
`r_w25_splice` in MODS, the signalfd impl+rev ROWS pair
between `| w25-signal-delivery-rev |` and
`| w25-splice |`. Re-derived in
`corr_rev5_admits_reseated_sorted` (the positional
re-derivation on the committed lib.rs).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_signalfd.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- All five defect pins flip green by real fixes, not by
  re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- the lane delta is record
  surfaces only (`docs/tracku/W25_SIGNALFD.md`,
  `kernel/logs/solo-integration/w25-signalfd.cmd.txt`,
  `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`, the review
  doc's addendum, and this lane's own files).
- No corrective carrier re-run owed -- the emitted wire
  bytes are byte-identical (no code changed at all).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-signalfd/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_n_w25sf_rev{1..5}` flip green on
  the committed tree; paired base-vs-head FAILED-name
  comm recorded verbatim in the sidecar; verbatim suite
  logs + sorted FAILED lists in
  `kernel/logs/corr-w25-signalfd/`.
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
