# CORR-W25 PROCESS_MADVISE -- the corrective lane closing the two findings of rev-w25-process-madvise

`corr/w25-process-madvise` closes the two findings of
the hostile review `rev-w25-process-madvise`
(`docs/tracku/reviews/w25-process-madvise.md`, verdict
REVISE -- 0C/0M/1m/1nn; the review merged at `f934b5f80`
on `wave1/integration`, and this lane branched off that
tip -- the review merge was already in, so no fuse was
needed). Both findings are record-honesty mislabels --
the mechanism verdict was SOUND and stands untouched:
all 32 `w25mv` stage marks singleton ok=1 at their
recorded offsets + `all`, the cnt ledger mv=29 pf=5
ch=4 mt=3 re-derived door-for-door from the persona's
own call sites AND the committed strace (31 nr-440 =
29+2 children; 7 pidfd_open = 5+2), `w25mv done:` at
:114688 strictly after `w25sb done:`/`w25ft done:`, the
fence re-derived fence-exact (merge base `0739b3ed7`
193 PT_LOAD demand 212 sha256 `b2c17f4f..`, lane tip ==
merged tip 193/212 sha256 `454e15a1..` -- MARGINAL
DELTA ZERO: LOAD1 byte-same 0xa3000, LOAD2 +0x10, LOAD3
+0xc0), the host re-probe byte-exact on both legs,
firstness clean, zero production bytes verified.

F-W25MV-REV-1 (m): three surfaces (the lane doc :157,
the impl sidecar :59-60, host-probe.log's closing line)
claimed "all 36 counters =1" -- contradicted by the
wire they reproduce: the `w25mv done:` census line
carries 32 stage counters =1 plus the four ledger cells
mv=29 pf=5 ch=4 mt=3 (counted sums, not marks).

F-W25MV-REV-2 (nn): the loader clause's "baseline
pre-graft 192 PT_LOAD ... +1 page .text delta" and the
impl row's "PT_LOAD DELTA +1 page (.text)" cited the
lane-frame delta vs `e9059b8fe` un-anchored inside a
union clause; in the merge frame the marginal cost is
zero pages (merge base already 193/212).

The frozen `defect_F_w25mv_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs`
assert the corrected states; this lane's fixes flip
both green, and the lane's own pins re-derive each
healed state independently (the done line re-counted
off the frozen carrier wire, the clause window + impl
row re-read for frame anchoring, the armed band
re-asserted with the headroom arithmetic).

Scope: record surfaces only. Zero kernel/src, shared,
libveridian, vmm_smoke, pm, tools, or bootloader bytes;
the only `init/` delta is the loader clause's pure
comment graft (the armed literals and the `limit:`
line shape are byte-frozen); the rev pin, impl pin,
carrier pair, dry-run pair, and
`kernel/logs/rev-w25-process-madvise/` are
byte-identical; the `kernel/logs/w25-process-madvise/`
delta is host-probe.log alone; the review doc delta is
an append-only `## Corrective addendum
(corr-w25-process-madvise)`; the TRACK-U delta is the
`| w25-process-madvise |` impl row's FENCE MEASURE heal
plus the `| w25-process-madvise-corr |` END row; the
lib.rs delta is add-only (sorted MODS seat +
pair-adjacent ROWS seat + END decl); the .gitignore
delta is add-only. No corrective carrier re-run is
owed: nothing on the wire was wrong -- only the record
was.

## Finding -> fix map

- **F-W25MV-REV-1 (m)** -- the lane doc, impl sidecar,
  and host-probe.log each claimed "all 36 counters =1"
  for the `w25mv done:` census. CLOSED: each surface
  now records that the done line carries 32 stage
  counters =1 plus the four ledger cells mv=29 pf=5
  ch=4 mt=3 (counted sums, not marks); the falsified
  count is gone from every surface and the corrected
  composition is re-counted in-pin off the frozen
  carrier's own done line (exactly 32 `=1` cells +
  `mv=29 pf=5 ch=4 mt=3`; the `[AtomicU16; 36]` census
  array = 32 stages + 4 ledger, machinery honest).
- **F-W25MV-REV-2 (nn)** -- the loader clause and the
  TRACK-U impl row cited the 192->193 PT_LOAD delta
  vs `e9059b8fe` un-anchored. CLOSED: the clause
  comment graft names `e9059b8fe` (sha256
  `7e520db4..`) where the delta is cited and discloses
  the merge-frame marginal cost ZERO pages (merge base
  `0739b3ed7` already 193/212 sha256 `b2c17f4f..`;
  LOAD1 byte-same 0xa3000, LOAD2 +0x10, LOAD3 +0xc0 --
  the graft stayed in-page); the impl row's
  `PT_LOAD DELTA +1 page (.text)` is anchored `vs
  e9059b8fe` with the same zero-page merge-frame
  disclosure. Every cited number still verifies
  byte-exact against the review's own four-way
  elf-remeasure.

## Closure table

| id | severity | status | healed surface |
|----|----------|--------|----------------|
| F-W25MV-REV-1 | m | CLOSED | lane doc + impl sidecar + host-probe.log record 32 stage counters =1 + ledger mv=29 pf=5 ch=4 mt=3 |
| F-W25MV-REV-2 | nn | CLOSED | loader clause + TRACK-U impl row name e9059b8fe at the cited delta and disclose the merge-frame marginal cost ZERO pages |

Defect pins flipped green:
`defect_F_w25mv_rev1_done_line_counter_count`,
`defect_F_w25mv_rev2_clause_frame_unanchored`
(`kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs`
-- frozen, untouched).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- paired base-vs-head run (base detached at
  `f934b5f80`, head this branch); sorted FAILED-name
  comm = base-only the two `defect_F_w25mv_rev*` pins
  flipping green lane-side; head-only = sanctioned
  sibling-scope classes only (frozen-scope/self-purity
  pins reading this lane's new files, integrator-owned).
  Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-process-madvise/`.
- `bash tools/check-abi-freeze.sh` -- record-only lane,
  zero ABI surface drift.
- `rustfmt --edition 2021` on
  `r_corr_w25_process_madvise.rs`; US-ASCII on every
  authored surface.

See the sidecar
`kernel/logs/solo-integration/corr-w25-process-madvise.cmd.txt`
for the verbatim gate tails, the paired attribution,
and the EXPECTED-RED classification.
