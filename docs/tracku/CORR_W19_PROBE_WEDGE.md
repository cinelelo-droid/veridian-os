# CORR-W19-PROBE-WEDGE -- corrective leg for REVIEW-W19-PROBE-WEDGE

Lane `corr/w19-probe-wedge` (branched off the wave1/integration tip
`f9578c0e2` -- the merge carrying the hostile review of
`w19-probe-wedge`, PR #269 -- and rebased onto `08ea6073a` once
corr/w19-rng-bind merged ahead). Review:
`docs/review/REVIEW-W19-PROBE-WEDGE.md` (verdict REVISE --
0c/1M/2m/2n). Pin file `kernel/tests/r01a-host/src/
r_corr_w19_probe_wedge.rs`; sidecar `kernel/logs/solo-integration/
corr-w19-probe-wedge.cmd.txt`.

All five findings closed. Zero edits to the review pin file and zero
edits to the review doc's findings -- closure is the append-only
"## Corrective addendum (corr-w19-probe-wedge)" on the review doc.
The only production bytes are in `vmm_smoke/src/boot/acpi.rs` (the
REV-1/REV-4 production fix); zero `kernel/src`/`shared`/`tools`/
`init` bytes.

## Per-finding closure

### F-W19PW-REV-1 (M) -- the union silently voids the lane's suite claims

The review names the discharge: re-aim the two newly-red pins to
decode semantics (not a new floor constant, not template
byte-equality). Done:

- `r_w19_probe_wedge::emitted_window_tracks_the_floor` no longer
  asserts `&dsdt[36..] == &acpi::DSDT_AML` (unreachable under the
  union at ANY floor: the emitted `_LEN` is always
  `0x40000000 - floor`, never the template's stored 0xB0000000). It
  now drives `emit_all` at floors 0x10_0000 and 0x1000_0000 and
  asserts the emitted decode semantics: `_MIN` = emit arg, `_LEN` =
  `0x40000000 - arg`, `_MAX` = 0x3FFFFFFF, and `_MIN+_LEN-1 == _MAX`.
- `r30_3::acpi_tables_signatures_checksums_structure` drops the same
  `&dsdt[36..] == &acpi::DSDT_AML` assert for the same decode-
  semantics binding (marked `/* Re-aim (corr-w19-probe-wedge): ... */`
  in both files).
- The impl sidecar's stale `6/6 GREEN` claim is kept verbatim on the
  record (the review file's green `review_bookkeeping` pin binds the
  string) and qualified by an appended CORRECTIVE NOTE: the module
  stood 5/6 at the merge tip and is again 6/6 on this branch.
- The impl doc's "emit with floor=0x100000 round-trips
  byte-identical" clause is replaced by the union truth (stored
  template window `[0x40000000,0xEFFFFFFF]` unreachable at any floor;
  emitted bytes bound by decode semantics).

Re-derived live in `corr_rev1_decode_semantics_reaimed` (real emit
path at three floors + per-floor self-consistency + template-
equality unreachability + the re-aim marks on both files + the
restated claims).

### F-W19PW-REV-2 (m) -- `w17r done: reqs=0` misattributed to the wedged log

Both citations corrected in `docs/tracku/W19_PROBE_WEDGE.md`: the
wedged log (`kernel/logs/w19-net-traffic/`, 84,691 lines) carries
zero `w17r` census lines -- the run parked at the w4 halt before
that census point -- and `w17r done: reqs=0` is now attributed to
the post-fix canonical only. Re-derived live in
`corr_rev2_w17r_attribution_fixed` (zero `w17r` lines in the wedged
log, the line present in the post-fix log, both doc legs of the
defect pin re-run).

### F-W19PW-REV-3 (m) -- the load-bearing guest line IS on committed record

The review's premise -- "zero hits for `ignoring host bridge`
under `kernel/logs/**/*.log`" -- is falsified by the tree at the
review's own base: `kernel/logs/rev-w19-net-traffic/
carrier-f4cf74778-netdiag.log` (a committed diag re-run landed by
the rev-w19-net-traffic lane, 90bc44a35) carries the verbatim
guest line `acpi PNP0A03:00: ignoring host bridge window [mem
0x00100000-0x3fffffff window] (conflicts with Reserved [mem
0x000f0000-0x00ad9fff]` from the `veridian-ldd` guest ring. The
defect pin's `found_in_log` leg was therefore green at base --
the pin never went red.

The doc now cites the committed record at its path (the
`commit the diag log` leg, satisfied by existing committed
evidence -- no new run needed) and stays honest about the lane's
own tooling: the w19p diag ring print was never committed (zero
`w19p` hits across committed `.log`). The wedged-log
corroboration keeps its place: the e820 Reserved span quoted in
the message is byte-identical there (`BIOS-e820: [mem
0x00000000000f0000-0x0000000000ed2fff]  device reserved`) and the
zero-BAR3 / io=0,0 census is the dropped-window shape.
Re-derived live in `corr_rev3_claim_on_committed_record` (the
defect pin's own scan re-run, the carrier enumerated, the doc
citation + uncommitted-w19p note + corroboration on record).

### F-W19PW-REV-4 (n) -- emitted descriptor internally inconsistent

`emit_dsdt` now also writes `_MAX` = `CRS_MEM_WIN_MAX` =
0x3FFFFFFF at the new `CRS_MEM_WIN_MAX_OFF` = 141 (the offset is
re-derived by walking the AML template, matching the review's own
parse). The emitted descriptor is self-consistent --
`_MIN + _LEN - 1 == _MAX` -- for every floor, not just this
profile's, and the stale `matches the byte template's _MAX` comment
is corrected (the template's stored `_MAX` is rng's 0xEFFFFFFF and
still never reaches a guest -- no path emits the template
unpatched). Re-derived live in `corr_rev4_emitted_max_consistent`
(driving `emit_dsdt` at three floors).

### F-W19PW-REV-5 (n) -- vec-14 inject count miscited

The doc now cites the committed count: `w16 inj v=0xe` x48 (56 `w16
inj` lines total on the wedged log, of which 8 are the `v=0x40`
contract-probe defers the x8 was taken from; `w16 ref` stays zero as
claimed). Re-derived live in `corr_rev5_inj_count_recited` (all
counts re-grepped off the committed wedged log).

## Discipline kept

- Zero edits to `r_rev_w19_probe_wedge.rs` and zero edits to the
  review doc's findings -- the addendum is append-only.
- The corr pin file carries NO census-table tokens
  (`current_value`/`expected_count`/`expected_str_len`/
  `SUCCESSORS_SIZES`) -- the review file's green `users`-count pins
  cannot be re-aimed, so the file stays out of the central table.
- Re-aims on the two affected pin asserts are tagged
  `/* Re-aim (corr-w19-probe-wedge): ... */`.
- All authored lines US-ASCII.
- Scope: `vmm_smoke/src/boot/acpi.rs` + the wedge lane's docs/pins
  (`r_w19_probe_wedge.rs`, `W19_PROBE_WEDGE.md`, the impl sidecar)
  + one sibling pin assert (`r30_3.rs`) the review names + census
  bookkeeping (TRACK-U END row, lib.rs x3 admits, `.gitignore`
  negation, corr doc, this sidecar's sibling).
  `vmm_smoke` is test-domain: zero `kernel/src`/`shared`/`tools`/
  `init` bytes.

## Gates

- Serial suite r01a-host -- the five `defect_*_w19pw_rev*` pins
  flip green; `emitted_window_tracks_the_floor` +
  `acpi_tables_signatures_checksums_structure` green on the re-aim;
  own module 7/7 green. Paired FAILED-name diff vs the base
  worktree recorded in the sidecar's EXPECTED-RED.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated surface
  touched; `vmm_smoke` is test-domain).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` -- clean.
- rustfmt on own file only (`r_corr_w19_probe_wedge.rs`); the
  hand-wrapped production file keeps its style (hunks conformed,
  no wholesale reformat).
