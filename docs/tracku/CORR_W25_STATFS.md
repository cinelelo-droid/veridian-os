# CORR-W25 STATFS -- the corrective lane closing the findings of rev-w25-statfs

`corr/w25-statfs` closes the three findings of the hostile
review `rev-w25-statfs`
(`docs/tracku/reviews/w25-statfs.md`, verdict REVISE --
0C/0M/0m/3nn; the review merged at `6f4871481` on
`wave1/integration`, and this lane branched off
`origin/wave1/integration` tip `eca5e3054` -- the tip
carrying that merge plus the integrator heal, so no fuse
was needed). All three findings are record-surface prose
drift -- nothing in the measured contract was falsified:
the pack script's header comment describes the mount
cutover with backwards magics plus invented blk/size
fields (F-W25ST-REV-1), the lane doc's mark-discipline
paragraph claims the stage mark is skipped on failure
where the persona emits it unconditionally with ok=0
before the fail line (F-W25ST-REV-2), and the impl pin's
cnt comment states the stale predicted ledger "15
namespace ops" where the wire proved dr=13
(F-W25ST-REV-3). The frozen `defect_n_w25st_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_statfs.rs` assert
the corrected states on the record surfaces; this lane's
fixes flip all three green, and the lane's own pins
re-derive each healed state independently -- the wire's
cut mark + the persona's mount call sites re-read
verbatim, the emit-then-fail order re-derived from the
flush/fail line order at all 18 abort sites in init.c,
and the true door ledger recomputed from the persona's
call sites (13 namespace ops -- cls's ffd/tfd closes ride
u_ok, not the dr ledger).

Scope: the declared record surfaces plus comment/prose
only on the three declared fix sites. Zero kernel/src,
shared, libveridian, vmm_smoke, pm, or init bytes; the
`tools` delta is exactly
`tools/linux-guest/pack-w25-statfs-initramfs.sh` and its
changed lines are all `#` comment text; the impl-pin
delta is exactly `kernel/tests/r01a-host/src/r_w25_statfs.rs`'s
`//` comment lines; the lane doc delta removes only the
falsified mark-skipped claim; the rev pin, carrier pair,
lane + rev sidecars, and both
`kernel/logs/{w25,rev-w25}-statfs/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-statfs)`; the TRACK-U
delta is the `| corr-w25-statfs |` END row only; the
lib.rs delta is add-only admits (sorted MODS insert +
pair-adjacent ROWS insert + END decl); the .gitignore
delta is add-only.

## Finding -> fix map

- **F-W25ST-REV-1 (nn)** -- `pack-w25-statfs-initramfs.sh`'s
  header comment described the /w25st.sw mount cutover as
  "tmpfs(size=2m) -> ramfs, pre=858458f6 post=01021994
  blk=512" -- magic bytes backwards (858458f6 is RAMFS =
  the POST mount; 01021994 is TMPFS = the pre state), an
  invented blk=512 (ramfs statfs reports zero blocks --
  the wire proves `blk=0`), and an invented size=2m (the
  persona's size= option is `4m` and rides the /w25st.t
  tmpfs mount; `w25st_mount_ramfs` takes no data at all).
  CLOSED: the comment now names the wire truth verbatim --
  `cut mrc=0 pre=01021994 post=858458f6 blk=0`, same-path
  remount tmpfs -> ramfs, size=4m on the /w25st.t tmpfs
  mount; all three falsified literals are gone.
- **F-W25ST-REV-2 (nn)** -- `W25_STATFS.md`'s
  mark-discipline paragraph claimed "on failure the stage
  mark is skipped" -- falsified by the persona's
  emit-then-fail structure (`w25_ln_flush(&ln)` precedes
  `if (!v_*) fail(&ln, ...)` at every stage, so the mark
  prints ok=0 and the census counts it; the first carrier
  pass's `w25st roo ... ok=0` mark emitted and was
  counted) and falsified by the doc's own carrier-log
  tail, which shows the mark flushed unconditionally.
  CLOSED: the paragraph now records the true emission
  order -- the mark emits unconditionally carrying ok=<v>
  (ok=0 on failure), then a `w25st fail <stage>` abort
  line emits and the persona parks; failure counters, any
  retained errno, and the emitted ledger index stay
  surface-readable. Both pre-pass claims stand: the
  io_uring pre-pass did emit a `w25st ini` mark under a
  distinct banner, and the first statfs pass's `w25st roo
  ... ok=0` mark emitted and was counted by the census.
- **F-W25ST-REV-3 (nn)** -- the impl pin's cnt comment
  stated flatly "15 namespace ops" -- the stale pre-wire
  predicted ledger -- while the pin's own asserts already
  required dr=13 and the lane's TRACK-U row already
  disclosed the 15 -> 13 correction. CLOSED: the comment
  now names the proved ledger `13 namespace ops` and
  marks 15 as the prediction it was (cls's ffd/tfd closes
  ride u_ok, not the dr ledger).

## What this lane did NOT do

- No edits to `kernel/tests/r01a-host/src/r_rev_w25_statfs.rs`
  -- the three `defect_n_w25st_rev*` pins stand verbatim
  and flip green by the record-surface fixes.
- No edits to the frozen carrier pair
  (`kernel/logs/w25-statfs/carrier-release.host-smp1-m768.{log,cmd.txt}`),
  the lane sidecar `w25-statfs.cmd.txt`, the review
  sidecar `rev-w25-statfs.cmd.txt`, or the
  `kernel/logs/{w25,rev-w25}-statfs/` evidence dirs.
- No edits to the review doc's findings -- the
  `## Corrective addendum (corr-w25-statfs)` section is
  append-only.
- No edits to `kernel/src`, `shared`, `libveridian`,
  `vmm_smoke`, `pm`, `init`, or `init.c` -- the persona
  and kernel behavior were never in question; all three
  findings are prose drift on record surfaces.

## Pins added (host, r01a-host)

`kernel/tests/r01a-host/src/r_corr_w25_statfs.rs` --
6 tests:

- `corr_rev1_pack_comment_wire_truth` -- re-reads the
  wire's `w25st cut` mark + the persona's mount call
  sites verbatim, then asserts the pack comment carries
  the wire truth and none of the falsified literals.
- `corr_rev2_doc_emit_then_fail` -- re-derives
  emit-then-fail from init.c source order (each of the
  18 `fail(&ln, ...)` sites is preceded by a fresh
  `w25_ln_flush(&ln)` after the previous abort site),
  then asserts the lane doc records the honest order.
- `corr_rev3_pin_cnt_comment_13` -- recomputes the door
  ledger from the persona's call sites (13) against the
  wire's `cnt sf=14 ff=7 dr=13 mt=4`, then asserts the
  impl pin comment names 13 and carries no stale 15.
- `corr_defect_pins_verbatim` -- the three defect pins +
  finding ids verbatim; the review doc append-only; the
  addendum's `| CLOSED |` count == 3; the corr doc
  marked.
- `corr_scope_declared_surfaces` -- the committed delta
  over the merge-base window: zero production bytes; the
  tools delta confined to the pack script's `#` comment
  lines; the impl-pin delta confined to `//` comment
  lines; frozen + evidence surfaces byte-identical; the
  review doc append-only; the pack/doc/pin removed lines
  confined to the falsified literals; the TRACKER delta
  row-confined; lib.rs + .gitignore add-only.
- `corr_bookkeeping` -- TRACK-U END row + lib.rs admits
  (sorted MODS insert between `r_corr_w25_splice` and
  `r_corr_w25_syncfs`, pair-adjacent ROWS after
  `| w25-statfs-rev |`, END decl append) + corr doc +
  sidecar + gate evidence + US-ASCII authored surfaces +
  `.gitignore` negations.
