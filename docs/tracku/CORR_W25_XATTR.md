# CORR-W25 XATTR -- corrective leg

Lane `corr-w25-xattr` (corr/w25-xattr off
`origin/wave1/integration` tip `62ef731dd` -- the
review's own merge) closing the four findings of the
hostile review `rev-w25-xattr`
(`docs/tracku/reviews/w25-xattr.md`, verdict REVISE --
0C/0M/0m/4nn). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_xattr.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-xattr)`). The lane
delta is record surfaces only: the lane sidecar's
duplicated evidence block + two miscount clauses, the
lane doc's stage-marks miscount, the TRACK-U impl row's
marks enumeration, and the loader mega-line's clause
seat -- no emit loop, wire byte, kernel, init-logic, or
tools byte beyond the mega-line's comment text.

No corrective carrier re-run or persona re-pack is owed:
every finding is a record-surface falsity -- the
committed carrier
(`kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log`,
sha256
`4d3ecf983eec431841f82d16f055193cfab73e9fca7638e3937bbab053784d94`,
100,150 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The healed
states are re-derived host-side by
`r_corr_w25_xattr.rs`.

## Finding -> fix map

**F-W25XA-REV-1 (nn, record-only) -- the lane sidecar's
second GOAL-EVIDENCE block cites mark line numbers that
do not exist.** `kernel/logs/solo-integration/
w25-xattr.cmd.txt` carried a second slice of the marks
under positions :33068-:33136 -- every stage at a fixed
4-line stride starting 4 lines after the real `ini`
mark; in the committed carrier those line numbers
contain `[HYP]`/`[vmm_smoke]` lines, not `w25xa` marks
(the real marks sit at :33064-:54657, the true slice
directly above the bogus block). CLOSED: the duplicated
block (eighteen citation lines) is dropped; the
surviving slice cites exactly the nineteen true
positions and every `:NNNNN` `w25xa` citation left in
the sidecar resolves to a `w25xa` carrier line.
Re-derived in `corr_rev1_sidecar_citations_resolve`
(the nineteen true positions re-anchored in the
carrier + the bogus-stride lines confirmed non-marks +
the sidecar's citation set verified equal to the true
positions in wire order).

**F-W25XA-REV-2 (nn, record-only) -- the `Re-aim
(w25-xattr union)` clause was committed TWICE in the
loader mega-line.** The lane's own fuse grafted the
clause at both the stale pre-ext-virtq seat and the
chronological post-ext-virtq seat; the two copies
differed by one trailing-space byte. By this lane's
base, the union merges had already dropped the
chronological copy's text, leaving the stale copy plus
two orphaned `*/` closers (`aabcc*/ */` before the
bare ext-virtq-correctness clause, `f1eb13 */  */`
where the duplicate's tail was left). CLOSED: the
clause is a singleton restored to the chronological
seat -- after the integrator-ext-virtq clause, before
the w25-userfaultfd clause -- carrying the `aabcc */`
tail variant, with both orphan closers cleaned.
Re-derived in `corr_rev2_loader_clause_singleton`
(clause count == 1, ordering cap-prctl <
ext-virtq-correctness < integrator-ext-virtq < xattr <
userfaultfd verified by position, the union re-measure
body verbatim inside the surviving clause, zero `*/`
debris on the mega-line).

**F-W25XA-REV-3 (nn, record-only) -- the "twenty stage
marks" overcount on three surfaces.** The census
machinery arms twenty counter scans = the NINETEEN
stage marks ini/mnt/sd/set/get/up2/lst/eno/ndt/crp/
lsu/lnk/fds/rmv/lrm/frm/cls/cnt/all plus the `bnd`
refusal-door counter, which never emitted a mark
(bnd=0; zero `w25xa bnd ` lines on the wire). The lane
doc read "all twenty stage marks plus the refusal-door
counter" (21 for a 20-field census), the sidecar read
"All twenty stage counters are 1" while quoting a
census line carrying bnd=0 (nineteen are 1), and the
TRACK-U impl row glued `bnd` inside the marks
enumeration as if a `w25xa bnd` mark existed. CLOSED:
the lane doc records "all nineteen stage marks", the
sidecar records "All nineteen stage counters are 1",
and the impl row lists `+ bnd refusal door` outside
the enumeration -- the sibling convention. Re-derived
in `corr_rev3_nineteen_stage_marks` (40 arm scans = 19
stage needles x 2 drain sites + the bnd arm x 2 + zero
`w25xa bnd ` wire lines + bnd=0 on the census + all
three surfaces carry the healed wording and none carry
the miscount).

**F-W25XA-REV-4 (nn, record-only) -- "fifty zeroed"
sibling censuses.** The sidecar claimed fifty all-zero
sibling `w25* done:` lines; the committed carrier's
actual all-zero count is 56 of 59 (the nonzero three:
`w25rtc`'s always-on boot probes, `w25mf`'s u64::MAX
refusal sentinels, this lane's own `w25xa`). CLOSED:
the sidecar records 56. Re-derived in
`corr_rev4_zeroed_count_56` (the all-zero count
re-derived live from the carrier -- every `=<u64>`
field parses to 0 -- and the nonzero trio identified
verbatim).

## Discipline kept

- Record surfaces only: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, or `tools` bytes; the sole
  `init/` delta is the clause relocation inside the
  loader mega-line's comment text (one line rewritten).
  The scope pin `corr_scope_record_surfaces_only`
  asserts the committed delta name-list plus
  append-only on the review doc, impl-row + corr-row
  confinement on TRACKER, and fix-sites-only
  confinement on every healed surface.
- Frozen surfaces untouched: `r_rev_w25_xattr.rs` and
  `r_w25_xattr.rs` byte-identical; the review doc's
  findings stand (the addendum is END-appended); the
  persona sources, pack script, uart header, and the
  carrier log + cmd are byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records
  now hold), not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base detached at `62ef731dd`, head
  this branch); sorted FAILED-name comm = base-only
  exactly the four defect pins flipping green;
  head-only = sanctioned successor-scope classes only.
  Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-xattr/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo +nightly-2026-09-02 check -p vmm_smoke
  --target x86_64-unknown-none` and `--manifest-path
  init/Cargo.toml --target x86_64-unknown-none` -- both
  `dev` profiles finished, exit 0 (the loader clause
  relocation keeps init compiling; the future-incompat
  note on vendored core is ambient).
- `rustfmt --edition 2021` on `r_corr_w25_xattr.rs`;
  US-ASCII on every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-xattr.cmd.txt`.
