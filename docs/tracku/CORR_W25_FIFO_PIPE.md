# CORR-W25 FIFO-PIPE -- corrective leg

Lane `corr-w25-fifo-pipe` (corr/w25-fifo-pipe off the rev
head `245d0b7ba`, fused to `origin/wave1/integration`
@a75b429b9 -- the tip IS the review's merge) closing the
four findings of the hostile review `rev-w25-fifo-pipe`
(`docs/reviews/REVIEW-W25-FIFO-PIPE.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes and zero `vmm_smoke` bytes; the `tools`
delta is exactly the w25-fifo-init.c header-comment fix.

No corrective carrier re-run is owed: every fix is a
record-text correction (the persona's header comments, the
lane doc's staged-feed disclosure, the impl sidecar's feed
block, the TRACK-U impl row's stale literals), so the
emitted wire bytes on every exercised path are unchanged
and the committed carrier
(`kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log`,
sha256
`f0fb97727b94dc86f24d519bff562c2137614c1bef9f1c9c8a02331327cde966`,
115,994 lines) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w25_fifo_pipe.rs`.

## Finding -> fix map

**F-W25FP-REV-1 (m) -- the persona header's wire-order
comment inverted `w2r`/`pol`.** `w25-fifo-init.c` :44-46
listed `nbb(-EAGAIN) < w2r < pol(POLLIN) < b2a` -- the
persona's rev-1 emit order, never re-gated after `w2r`
moved behind the second `go` byte (the committed carrier
records `w25fp pol pre=0 n=1 ev=1` :64486 strictly before
`w25fc w2r n=9` :65484, and the lane's own pin asserts
`polp < w2r`). CLOSED: the header's wire-order list now
reads `nbb(-EAGAIN) < pol(POLLIN) < w2r < b2a < rep < all`
-- matching the carrier and the pin. Re-derived in
`corr_rev1_header_wire_order` (the carrier mark positions
re-read, the child's gated emit re-anchored, the corrected
ordering asserted verbatim).

**F-W25FP-REV-2 (n) -- the header's namespace note cited
`w25fp done: pw=`.** The same header (:33-35) called this
lane's census `w25fp done: pw=`; the leg's print is `w25fp
done: ini=` (linux_leg.rs :20110; `pw` is the second
field). CLOSED: the note now names `w25fp done: ini=`.
Re-derived in `corr_rev2_header_census_name` (the leg's
print literal and the carrier's `ini=1 pw=1` line
re-anchored, the corrected name asserted, the stale form
asserted absent).

**F-W25FP-REV-3 (n) -- fileio's gen-0 staged feed was
undisclosed on every record surface.** This union carrier
carries fileio-persist's entire gen-0 staged script on this
guest's COM1 RX: `w25fp fed gen=0 @exits=18167` (:107744)
and `stq=250` on fileio's own `w25fp done: img=` census
(:115983) -- 250 bytes of the gen-0 slice
(mkdir/mount-fallback/`W25FP-FILE-MARKER`/sync) paced
one-per-exit by `W25FP_GEN_SCRIPTS[0]`; sibling carriers
read `stq=0`. Inert by construction: the persona opens
/dev/ttyS0 only for the ECHO-off ioctl and never reads the
console, so the staged bytes sat unread to teardown.
CLOSED: all three record surfaces the finding named now
carry the disclosure -- the lane doc's census section
(`docs/tracku/W25_FIFO_PIPE.md`), the impl sidecar's new
FOREIGN STAGED FEED block
(`kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt`), and
the TRACK-U `| w25-fifo-pipe |` row. Re-derived in
`corr_rev3_fileio_feed_disclosed` (the carrier markers
re-read verbatim, the leg's feed machinery re-anchored, the
persona's no-console-read invariant re-checked, each
surface asserted to name the feed).

**F-W25FP-REV-4 (n) -- the TRACK-U impl row's pins-cell
carried stale literals.** The narrative cell records the
merged union re-measure (`limit: 4033`, 128 PT_LOAD
(104+13+11), demand 145) while the pins-cell cited the
pre-union lane measure `4031/143/126 PT_LOAD` and the count
"all 21 marks" (the carrier carries 20 stage marks; the pin
needles 22 lines once census + teardown are counted).
CLOSED: the pins-cell now cites the merged literals
`4033/145/128 PT_LOAD` and "all 20 stage marks". Re-derived
in `corr_rev4_tracker_row_literals` (the loader's merged
literals re-read, the carrier's 20 exactly-once marks
recounted, the row's stale forms asserted absent and the
merged forms asserted present).

## Discipline kept

- Zero edits to
  `kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs` and
  zero edits to the review doc's findings -- the corrective
  addendum is append-only at file END.
- All four defect pins flip green by real fixes on the
  declared surfaces, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; zero `vmm_smoke` bytes (the leg's
  census machinery was already correct -- every finding
  was record class); `tools` delta is exactly
  `tools/linux-guest/src/w25-fifo-init.c` (comment text
  only).
- No corrective carrier re-run owed -- the fixes are
  record-text only, so the exercised wire bytes are
  byte-identical.
- Zero impl-pin edits -- no finding touched the impl pin
  file.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-fifo-pipe/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_*_w25fp_rev{1..4}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-fifo-pipe/`.
- `bash tools/check-abi-freeze.sh` -- run fresh at head;
  result recorded in the sidecar.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.
