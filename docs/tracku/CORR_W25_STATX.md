# CORR-W25 STATX -- the corrective lane closing the findings of rev-w25-statx

`corr/w25-statx` closes the five findings of the hostile
review `rev-w25-statx` (`docs/tracku/reviews/w25-statx.md`,
verdict REVISE -- 0C/0M/0m/5nn; the review merged at
`bafeafc4a` on `wave1/integration`, and this lane branched
off `origin/wave1/integration` tip `4434f9cef` -- the tip
carrying that merge plus the integrator heals, so no fuse
was needed). All five findings are record-surface prose
drift -- nothing in the measured contract was falsified:
the lane doc's mark-discipline paragraph claims the stage
mark is skipped on failure where the persona emits it
unconditionally with ok=<v> before the fail line
(F-W25TX-REV-1, the F-W25ST-REV-2 class recurring); the
twenty-six miscount prose spans the doc x2 + the impl
sidecar + the impl pin's own comments where machinery and
wire both count 27 (F-W25TX-REV-2); the impl pin's mkd
asserts mislabel their doors (F-W25TX-REV-3); the doc's
dr ledger gloss invents readlink/pipe ops
(F-W25TX-REV-4); and the pack header records a TYPE-only
narrowing to "full mask" where the wire records the
BASIC_STATS|MNT_ID floor `msk=17ff` (F-W25TX-REV-5).
The frozen `defect_n_w25tx_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_statx.rs` assert the
corrected states on the record surfaces; this lane's fixes
flip all five green, and the lane's own pins re-derive
each healed state independently -- the emit-then-fail
order re-derived from the flush/fail source order at all
25 abort sites in init.c, the 27 census arms re-counted
in linux_leg.rs (x2 sites = 54), the mkd door labels
re-read against init.c's bindings, the dr=18
decomposition recomputed from the persona's call sites,
and the nrm floor mark re-read off the committed carrier.

Scope: the declared record surfaces plus comment/prose or
assert-label-string text on the declared fix sites. Zero
kernel/src, shared, libveridian, vmm_smoke, pm, or init
bytes; the `tools` delta is exactly
`tools/linux-guest/pack-w25-statx-initramfs.sh` and its
changed lines are all `#` comment text; the impl-pin
delta is confined to the mkd assert-label lines and
`//`/`//!` comment lines; the impl sidecar's removed
lines are confined to the falsified count literal; the
lane doc delta removes only the falsified claims; the
rev pin, carrier pair, rev sidecar, and both
`kernel/logs/{w25,rev-w25}-statx/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-statx)`; the TRACK-U
delta is the `| corr-w25-statx |` END row only; the
lib.rs delta is add-only admits (sorted MODS insert +
pair-adjacent ROWS insert + END decl); the .gitignore
delta is add-only.

## Finding -> fix map

- **F-W25TX-REV-1 (nn)** -- `W25_STATX.md`'s
  mark-discipline paragraph claimed "on failure the stage
  mark is skipped" -- falsified by the persona's
  emit-then-fail structure (`w25_ln_flush(&ln)` precedes
  `if (!v_*) fail(&ln, ...)` at every stage, so the mark
  prints ok=<v> unconditionally -- ok=0 on failure -- and
  the census counts it; the `w25tx fail <stage>` line is
  additional, then the persona parks). CLOSED: the
  paragraph now records the true emission order verbatim
  in the healed statfs phrasing -- the stage mark emits
  unconditionally carrying ok=<v> (on failure it prints
  ok=0), then a `w25tx fail <stage>` abort line emits
  and the persona parks; re-derived host-side at all 25
  `fail(&ln, ...)` sites in `w25-statx-init.c` (27
  flushes = 25 stage marks + cnt + all).
- **F-W25TX-REV-2 (nn)** -- "twenty-six" miscounted the
  27 census arms across `W25_STATX.md` x2 ("the
  twenty-six stage markers" census lead-in, "the
  twenty-six w25tx census arms" stage_span clause), the
  impl sidecar ("all 26 stage marks + cnt/all"), and the
  merged commit body ("green on all 26 stages" -- merged
  history, stands unfixable as the review itself
  records); the machinery + wire count 27 counted marks
  (25 stage verdicts + cnt + all; 30 decls incl. ledger).
  CLOSED: the doc names the twenty-seven stage markers +
  the twenty-seven w25tx census arms, the impl sidecar
  names all 25 stage marks + cnt/all (=27 marks on the
  wire), and the impl pin's own miscount comments (the
  same F-2 class on a pinned surface -- the `//!`/`//`
  prose at its header, census comment, and stage_span
  comment) name twenty-seven.
- **F-W25TX-REV-3 (nn)** -- the impl pin's mkd asserts
  swapped the labels: `rc3` was named "symlink rc" where
  it binds the THIRD mkdir's return (`long r3 =
  w25tx_mkdir("/w25tx.sw")`, init.c), and `lr` was named
  "readlink rc" where it binds `w25tx_symlink()`'s
  return -- no readlink door exists in this lane at all.
  CLOSED: each assert names the door it actually checks
  -- rc2 "mkdir2" (the /w25tx.t mkdir, the adjacent
  same-class mislabel healed under the same FIXED
  clause: it was named "open rc"), rc3 "mkdir3", lr
  "symlink rc".
- **F-W25TX-REV-4 (nn)** -- `W25_STATX.md`'s dr gloss
  read "eighteen fd/dir ops: open/close/readlink/pipe
  legs" -- the real dr=18 decomposes mkdir x3 + symlink
  x1 + open x5 + close x4 + unlink x2 + rmdir x3; no
  readlink call exists and no pipe op rides the dr
  ledger (the pip leg is a statx door, and cls's dfd
  close rides u_ok -- init.c's own ledger comment
  enumerates honestly). CLOSED: the gloss names the real
  decomposition verbatim.
- **F-W25TX-REV-5 (nn)** -- `pack-w25-statx-initramfs.sh`'s
  header comment recorded "the narrow-request advisory
  (TYPE-only -> full mask)" -- the wire records `w25tx
  nrm req=0001 msk=17ff`: a TYPE-only ask narrows to the
  BASIC_STATS|MNT_ID floor (0x17ff), not the full 1fff
  capability mask the lane's vocabulary uses ("full mask
  1fff" on rootfs). CLOSED: the comment names the floor
  -- "(TYPE-only -> the BASIC_STATS|MNT_ID floor
  0x17ff)".

## What this lane did NOT do

- No edits to `kernel/tests/r01a-host/src/r_rev_w25_statx.rs`
  -- the five `defect_n_w25tx_rev*` pins stand verbatim
  and flip green by the record-surface fixes.
- No edits to the frozen carrier pair
  (`kernel/logs/w25-statx/carrier-release.host-smp1-m768.{log,cmd.txt}`),
  the review sidecar `rev-w25-statx.cmd.txt`, or the
  `kernel/logs/{w25,rev-w25}-statx/` evidence dirs.
- No edits to the review doc's findings -- the
  `## Corrective addendum (corr-w25-statx)` section is
  append-only.
- No edits to `kernel/src`, `shared`, `libveridian`,
  `vmm_smoke`, `pm`, `init`, or `init.c` -- the persona
  and kernel behavior were never in question; all five
  findings are prose drift on record surfaces.

## Pins added (host, r01a-host)

`kernel/tests/r01a-host/src/r_corr_w25_statx.rs` --
8 tests:

- `corr_rev1_doc_emit_then_fail` -- re-derives
  emit-then-fail from init.c source order (each of the
  25 `fail(&ln, ...)` abort sites is preceded by a fresh
  `w25_ln_flush(&ln)` after the previous abort site; 27
  flushes = 25 stage marks + cnt + all), then asserts the
  doc records the honest order.
- `corr_rev2_stage_count_27` -- re-counts the 27
  `contains("w25tx <stage> ")` census arms x2 sites (54)
  in linux_leg.rs + the 27 counted `guest: w25tx ` marks
  on the wire, then asserts the doc/impl sidecar/impl pin
  carry no twenty-six miscount and name the true counts.
- `corr_rev3_mkd_labels` -- re-reads init.c's bindings
  (r = mkdir /w25tx.d, r2 = mkdir /w25tx.t, r3 = mkdir
  /w25tx.sw, lr = w25tx_symlink; zero readlink), then
  asserts the impl pin's assert labels name exactly
  those doors (mkdir / mkdir2 / mkdir3 / write /
  symlink / pre-mount mask).
- `corr_rev4_ledger_gloss` -- recomputes the dr ledger
  from the persona's call sites (18 `n_dr++` = mkdir x3
  + symlink x1 + open x5 + close x4 + unlink x2 +
  rmdir x3; cls's dfd close on u_ok), then asserts the
  doc's gloss names that decomposition.
- `corr_rev5_pack_floor` -- re-reads the wire's `w25tx
  nrm req=0001 msk=17ff` off the committed carrier, then
  asserts the pack header names the BASIC_STATS|MNT_ID
  floor and the falsified "full mask" wrap is gone.
- `corr_defect_pins_verbatim` -- the five defect pin
  names verbatim in the frozen rev file (zero diff over
  the merge base), the finding ids verbatim in the
  review doc, the doc delta append-only, the addendum's
  CLOSED count == 5, and the corr doc marked.
- `corr_scope_declared_surfaces` -- the lane delta over
  `4434f9cef..LANE_HEAD` is confined to the declared
  surfaces; zero kernel/src/shared/libveridian/
  vmm_smoke/pm/init bytes; tools delta == the pack
  script's `#` comments; impl-pin delta confined to
  comment + mkd assert-label lines; doc/impl-sidecar/
  pack/impl-pin removed lines confined to the falsified
  literals; TRACKER row-confined; lib.rs + .gitignore
  add-only.
- `corr_bookkeeping` -- TRACK-U END row, lib.rs sorted
  MODS seat (`r_corr_w25_statfs` < `r_corr_w25_statx` <
  `r_corr_w25_syncfs`) + pair-adjacent ROWS (after
  `| w25-statx-rev |`) + END decl, corr doc + sidecar
  exist, gate evidence files exist, .gitignore
  negations, US-ASCII.

## Bookkeeping

- TRACK-U: +1 END row `| corr-w25-statx |`.
- lib.rs x3: sorted MODS `"r_corr_w25_statx"`,
  pair-adjacent ROWS `"| corr-w25-statx |"` (directly
  after `"| w25-statx-rev |"`), END decl
  `pub mod r_corr_w25_statx;` + lane comment.
- `.gitignore`: +2 negations
  `!kernel/logs/corr-w25-statx/**/*.{log,txt}`.
- Review doc: append-only `## Corrective addendum
  (corr-w25-statx)` -- 5 CLOSED rows + defect-pin list.
- Sidecar: `kernel/logs/solo-integration/corr-w25-statx.cmd.txt`.
- Gate evidence: `kernel/logs/corr-w25-statx/` (paired
  base-vs-head suite logs + comm attribution).
- This lane's own +1 END row re-arms the live w10
  census pin (rows==1006 -> 1007) expected-red at head
  -- the same END-row cascade class every lane records;
  the integrator re-heals at this lane's merge.

## Gates

See the sidecar for verbatim tails: `cargo
+nightly-2026-09-02 check -p vmm_smoke --target
x86_64-unknown-none --features w22-virtio-console`, the
paired base-vs-head r01a-host `--lib` suite comm diff
(the five `defect_n_w25tx_rev*` pins flip green),
`bash tools/check-abi-freeze.sh`, `rustfmt --edition
2021` on the pin file, and the US-ASCII scan on every
authored/appended surface.
