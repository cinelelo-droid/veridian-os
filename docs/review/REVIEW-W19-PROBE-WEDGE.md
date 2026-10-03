# REVIEW-W19-PROBE-WEDGE -- hostile review of the w19-probe-wedge delivery

Lane `rev/w19-probe-wedge` (cut from `origin/wave1/integration` tip
`4a02bf576` -- the merge carrying w19-probe-wedge lane head
`c2c9096fc` into the w19-rng-bind tip `8c47187e5`, PR #265).
Reviewed delivery: `docs/tracku/W19_PROBE_WEDGE.md` +
`kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`
(100,583 lines, sha256 `a511a46e...f8`) +
`kernel/logs/solo-integration/w19-probe-wedge.cmd.txt`. Two lanes
independently fixed the same root defect differently: rng-bind
(`8c47187e5`) moved the `_CRS` DWordMemory template to the static
`[0x40000000,0xEFFFFFFF]`; probe-wedge (`4a02bf576`) makes
`emit_dsdt` patch `_MIN`/`_LEN` to `[plan.ram_size,0x3FFFFFFF]` per
boot. The union keeps rng's template bytes plus wedge's patcher --
this review re-derives whether that union is coherent and whether
the docs/pins honestly describe it. Review lanes are read-only on
production: the only bytes here are this review, the evidence
slices, the lane's own pin file
(`kernel/tests/r01a-host/src/r_rev_w19_probe_wedge.rs`), the
TRACK-U END row, the lib.rs admits, the sidecar, and the
.gitignore negation.

Verdict: **REVISE** -- 0c/1M/2m/2n (0 critical / 1 major / 2 minor /
2 nits)

The mechanism, the fix, and the union are SOUND on every axis the
delivery claims. What fails is the bookkeeping around it: the
union silently kills the lane's own suite claims, the doc cites
evidence that is not in the artifact it names (twice), evidence
that is not committed at all, and a count that is off by 6x, and
the emitted descriptor's `_MAX` byte field contradicts its
`_MIN`+`_LEN` on every boot.

## What re-derives clean

- **The wedge signature is verbatim.** Wedged tip:
  `cfg=172,18 io=0,0 ... b1=0x0 cmd=0x1` on all three virtio fns,
  zero `bar3 committed` lines, `w4 guest halt after exits=4809`.
  Post-fix: bar3 x3 at `0x10003000/0x10004000/0x10006000`,
  `io=57,113` net + `io=21,34` blk, `b1=0x10000000`, `cmd=0x7`,
  `dok=1`+`bell=1`, `w17r done: reqs=0`, `w4 run done:
  exits=16293`, `SYS_PROCESS_EXIT` teardown. (Evidence doc
  VERIFY-2.)
- **The fix is correct and the offsets are right.** The last
  `_CRS` DWordMemory descriptor sits at template offset 127
  (`0x87`, len 23): `_MIN` u32 at absolute 137, `_LEN` u32 at 149 --
  `CRS_MEM_WIN_MIN_OFF`/`CRS_MEM_WIN_LEN_OFF` hit the right fields.
  Emitted at `plan.ram_size`=0x10000000, the window is
  `[0x10000000,0x3FFFFFFF]` via `_LEN`, above every e820 Reserved
  span. (VERIFY-4.)
- **The union emits only the patched window.** `emit_dsdt` is
  reachable only through `emit_all`; `emit_all` has exactly two
  call sites (`linux_leg.rs:5197`, `:6095`), both passing
  `plan.ram_size`; `DSDT_AML` is never read outside `acpi.rs`; no
  other DSDT emitter exists. The rng template window can never
  reach a guest -- and in fact the template can never be emitted
  verbatim at any floor (`LEN=0x40000000-floor` can never equal
  the stored `0xB0000000`). (VERIFY-5.)
- **The exoneration's substance holds.** The wedged guest reached
  userspace (`w16 pfprobe continued` :50941), enumerated the bus
  (`cfc_rd=675`), and every probe stopped at `io=0,0` -- an
  errored probe, not a sleeping context; no reset door ever fired
  on either run. (VERIFY-3.)
- **abi-freeze PASS** at the union tip.

## Findings

### F-W19PW-REV-1 (M) -- the union silently voids the lane's suite claims

Paired serial suite diff, base `8c47187e5` vs union `4a02bf576`,
identical invocation: **exactly two newly-red pins, zero
newly-green**:

- `r_w19_probe_wedge::tests::emitted_window_tracks_the_floor`
- `r30_3::tests::acpi_tables_signatures_checksums_structure`

Both assert `&dsdt[36..] == &acpi::DSDT_AML` after emitting at
floor `0x10_0000` -- a round-trip that held only against the wedge
branch's own template (whose `_MIN` was `0x100000`). Under the
union the template carries rng's `[0x40000000,0xEFFFFFFF]`, so
**no floor can reproduce the template** (matching `_MIN` needs
floor 0x40000000, which forces `_LEN=0`, not `0xB0000000`). The
lane's pin additionally asserts emitted `_MAX == 0x3FFF_FFFF`,
also un-satisfiable: `_MAX` is never patched. The committed
sidecar still claims "Lane module r_w19_probe_wedge::* -- 6/6
GREEN" and the doc still claims "emit with floor=0x100000
round-trips byte-identical; the r_rev_w17 decode pins are
untouched" -- the first is false at the merge tip (5/6), the
second unreachable, and the third is red beside them (already
classified expected-red by rng's own sidecar; the union itself
carries no classification for these two reds). Merge drift of
this class is normally integrator-owned; this is charged to the
delivery because the lane authored pins that bind a property the
conflicting fix was *known* to destroy -- the hostile-review lane
counted it, the fix must now be a decode-semantics re-aim, not a
new floor constant.

Fixed shape: the two pins stop asserting byte-equality with
`DSDT_AML` and instead bind the emitted semantics (patched
`_MIN`=arg, `_LEN`=`0x40000000`-arg, decoded end = `0x3FFFFFFF`),
or an equivalent honest assertion; the sidecar/doc claims get
re-stated for the union truth.

### F-W19PW-REV-2 (m) -- `w17r done: reqs=0` is misattributed to the wedged log

The lane doc cites the line against the wedged tip twice:
`W19_PROBE_WEDGE.md:62-63` "the wedge log records `w17r done:
reqs=0`" and :99-101 "vs the wedged tip ... `w17r done: reqs=0`".
The committed wedged log (`kernel/logs/w19-net-traffic/`,
84,691 lines) contains **zero** `w17r` census lines -- the run
parked at the w4 halt before that census point. `reqs=0` exists
only in the post-fix log (:100573). The exoneration conclusion
survives on other committed evidence (VERIFY-3), but the cited
artifact does not carry the line -- two wrong citations on the
delivery's own "evidence" heading.

Fixed shape: the doc stops attributing `reqs=0` to the wedged log
(cite the post-fix census, or the wedged log's *absence* of any
reset-commit markers, which is the honest form of the same point).

### F-W19PW-REV-3 (m) -- the load-bearing guest line is uncommitted evidence

The mechanism's headline quote -- `acpi PNP0A03:00: ignoring host
bridge window [mem 0x00100000-0x3fffffff window] (conflicts with
Reserved [mem 0x000f0000-0x00ed2fff])` -- is claimed "observed
verbatim in the guest ring (w19p diag initramfs, klogctl(3))" and
is **not in any committed artifact**: zero hits for `ignoring
host bridge` under `kernel/logs/**/*.log`; the only committed
copies are the lane's own prose (doc, sidecar, pin comments).
`tools/linux-guest/src/w19p-init.c` (the tool) is committed; its
output is not. The claim is corroborated -- the quoted Reserved
span matches the committed e820 print byte-for-byte and the
io=0,0/zero-bar3 census is consistent with a dropped window -- but
the standard this repo holds evidence to is a committed log, and
the single most load-bearing sentence of the root-cause writeup
does not meet it.

Fixed shape: the w19p diag run's serial output (or its klogctl
ring dump) committed as evidence under `kernel/logs/`; or the doc
re-scoped to what committed bytes actually show (e820 Reserved
span + cf8/cfc census + io=0,0 shape + upstream kernel message
provenance).

### F-W19PW-REV-4 (n) -- the emitted descriptor is internally inconsistent at the union

`emit_dsdt` patches `_MIN` and `_LEN` but leaves `_MAX` at the
union template's `0xEFFFFFFF`, so every emitted DSDT carries a
DWordMemory whose stored `_MAX` contradicts `_MIN+_LEN-1`
(`0x3FFFFFFF`) -- for **every** floor, not just this profile's.
Linux decodes the window end from `address_length` (`_LEN`), so
the guest sees the intended `[ram_size,0x3FFFFFFF]` and the
behavior is verified correct (the committed BAR/BAR3 commits land
inside either interpretation); but the bytes lie about their own
`_MAX`, and the code comment `// The window's fixed ceiling --
matches the byte template's _MAX.` is stale for the same reason
(the template's `_MAX` is 0xEFFFFFFF). Any consumer honoring the
`_MAX` field (other OSes, AML-level tooling) reads a different
aperture than the one the patcher intends.

Fixed shape: `emit_dsdt` also writes `_MAX=0x3FFFFFFF` (so the
emitted descriptor agrees with itself for every floor), or the
comment is corrected and the inconsistency documented as
intentional.

### F-W19PW-REV-5 (n) -- doc miscites the vec-14 inject count

`W19_PROBE_WEDGE.md:60` cites "(`w16 inj v=0xe` x8, zero `w16
ref`)" against the wedged tip. The committed wedged log carries
**48** `w16 inj v=0xe` lines (56 `w16 inj` lines total, including
the 8 `w16 inject defer vec=0x40` lines the count was probably
taken from); `w16 ref` is zero as claimed. The mechanism point --
vec-14 delivery worked on the wedged tip, no reference-fault
fallback ever fired -- is verbatim-true; the cited count is wrong
by 6x on the delivery's own evidence heading.

Fixed shape: the doc cites the committed count (`w16 inj v=0xe`
x48, or `w16 inj` x56 of which 8 are the v=0x40 contract-probe
defers) or drops the count.

## Discharge matrix (for the corr leg)

- F-W19PW-REV-1: re-aim `r_w19_probe_wedge::
  emitted_window_tracks_the_floor` and
  `r30_3::acpi_tables_signatures_checksums_structure` to
  decode-semantics (no `&dsdt[36..] == &acpi::DSDT_AML` under the
  union); restate the sidecar's module-green claim and the doc's
  round-trip clause for union truth.
- F-W19PW-REV-2: fix both `reqs=0` attributions in
  `W19_PROBE_WEDGE.md`.
- F-W19PW-REV-3: commit the w19p diag output under `kernel/logs/`
  (with the .gitignore negation it needs), or re-scope the doc's
  verbatim claim to committed bytes.
- F-W19PW-REV-4: patch `_MAX` alongside `_MIN`/`_LEN` in
  `emit_dsdt` (or document + pin the chosen inconsistency).
- F-W19PW-REV-5: correct the `w16 inj v=0xe` count in the doc
  (x48 committed, not x8).

## Review-lane scope

Review doc + evidence doc (`docs/review/`), evidence slices
(`kernel/logs/rev-w19-probe-wedge/*.log`), pin file
(`kernel/tests/r01a-host/src/r_rev_w19_probe_wedge.rs` -- 5 defect
pins asserting the fixed shapes above + green re-derivation pins),
TRACK-U END row, lib.rs x3 admits, sidecar
`kernel/logs/solo-integration/rev-w19-probe-wedge.cmd.txt`,
`.gitignore` negation `!kernel/logs/rev-w19-probe-wedge/**/*.log`.
Zero production bytes changed. All authored lines US-ASCII.

## Corrective addendum (corr-w19-probe-wedge)

All five findings are addressed on `corr/w19-probe-wedge`
(branched off the wave1/integration tip carrying this review's
merge, f9578c0e2; rebased onto 08ea6073a once corr/w19-rng-bind
merged ahead). Finding text above is unchanged; each row names
where the correction landed. corr (w19-probe-wedge): production
fix on `vmm_smoke/src/boot/acpi.rs` (the emitted DWordMemory now
carries a patched `_MAX`) plus decode-semantics re-aims on the two
newly-red pins and doc/sidecar restatements on the lane's own
report machinery.

| id | status | closure |
| --- | --- | --- |
| F-W19PW-REV-1 | CLOSED | `r_w19_probe_wedge::emitted_window_tracks_the_floor` and `r30_3::acpi_tables_signatures_checksums_structure` no longer assert `&dsdt[36..] == &acpi::DSDT_AML`; both bind the emitted decode semantics (`_MIN` = emit arg, `_LEN` = `0x40000000` - arg, `_MAX` = 0x3FFFFFFF emitted patched, `_MIN+_LEN-1 == _MAX`), marked `Re-aim (corr-w19-probe-wedge)`. The impl sidecar's `6/6 GREEN` is kept on record and qualified by an appended corrective note (5/6 at the merge tip, 6/6 again here); the impl doc's round-trip clause is restated for union truth. |
| F-W19PW-REV-2 | CLOSED | `docs/tracku/W19_PROBE_WEDGE.md` no longer attributes `w17r done: reqs=0` to the wedged log in either place: the wedged log carries zero `w17r` census lines (parked at the w4 halt), and the line is now cited against the post-fix canonical only. |
| F-W19PW-REV-3 | CLOSED | the verbatim guest line is on committed record: `kernel/logs/rev-w19-net-traffic/carrier-f4cf74778-netdiag.log` (a rev-w19-net-traffic lane diag re-run, landed by 90bc44a35) carries `acpi PNP0A03:00: ignoring host bridge window [mem 0x00100000-0x3fffffff window] (conflicts with Reserved ...)` -- the review's `kernel/logs/**/*.log` scan missed existing committed evidence. The doc cites the line at that path and still marks this lane's own w19p ring print uncommitted; the wedged-log e820/census corroboration is kept. |
| F-W19PW-REV-4 | CLOSED | `emit_dsdt` now writes `_MAX` = `CRS_MEM_WIN_MAX` = 0x3FFFFFFF at `CRS_MEM_WIN_MAX_OFF` = 141 alongside `_MIN`/`_LEN`, so the emitted descriptor is self-consistent (`_MIN+_LEN-1 == _MAX`) for every floor; the stale `matches the byte template's _MAX` comment is corrected (the template's stored 0xEFFFFFFF still never reaches a guest). |
| F-W19PW-REV-5 | CLOSED | the doc cites the committed count (`w16 inj v=0xe` x48; `w16 inj` x56 of which 8 are the v=0x40 contract-probe defers; `w16 ref` x0) -- re-counted live off the wedged log. |

Defect pins: `defect_M_w19pw_rev1_template_equality_unreachable`,
`defect_m_w19pw_rev2_w17r_misattributed`,
`defect_m_w19pw_rev3_guest_line_uncommitted`,
`defect_n_w19pw_rev4_emitted_max_inconsistent`, and
`defect_n_w19pw_rev5_inj_count_miscited` assert the corrected state
and are green on this branch with zero edits to
`r_rev_w19_probe_wedge.rs` (four flipped from base;
`defect_m_w19pw_rev3_guest_line_uncommitted` was already green at
base -- its `found_in_log` leg is satisfied by the committed
`carrier-f4cf74778-netdiag.log` the findings' prose scan missed).
Addendum edits are marked `corr (w19-probe-wedge):`.
