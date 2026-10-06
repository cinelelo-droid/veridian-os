# CORR-W25 USERFAULTFD -- corrective leg

Lane `corr-w25-userfaultfd` (corr/w25-userfaultfd off
origin/wave1/integration tip `af692a823` -- the review's
own merge, which already carried the integrator's
loader.rs heal for F-1) closing the four findings of
the hostile review `rev-w25-userfaultfd`
(`docs/tracku/reviews/w25-userfaultfd.md`, verdict
REVISE -- 1C/0M/1m/2nn). Zero edits to the review pin
file (`kernel/tests/r01a-host/src/r_rev_w25_userfaultfd.rs`)
and zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-userfaultfd)`). The
lane delta is record surfaces plus the three persona
surfaces the findings pin: the TRACK-U
`| w25-userfaultfd |` impl row's stage_span cell (the
lane-side residual of F-1), the pack script's index
mode (F-2), and the two verdict predicates in
`w25-userfaultfd-init.c` with their `W25_ENOENT` door
alias in `w25-userfaultfd-uart.h` (F-3/F-4) -- no emit
loop, wire byte, kernel, leg, init, or pm byte.

No corrective carrier re-run is owed: the committed
carrier
(`kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.log`,
sha256
`56769240bfb9e6ad5060e7b920004f34bcd8fad5756c69106b1d20bc8074a8ec`,
120,124 lines) stays the runtime evidence -- the
corrected predicates still evaluate true on the
recorded wire (the `bnd` refusal was rc=-2 = -ENOENT;
both issued event reads carried a validated
PAGEFAULT). The persona rebuild under the pack
script's own flags compiles clean (init ELF 10,904 B
sha256 `f6c6b1c4..`, cpio 11,776 B sha256 `53bde33d..`).
The healed states are re-derived host-side by
`r_corr_w25_userfaultfd.rs`.

## Finding -> fix map

**F-W25UF-REV-1 (critical) -- the stage_span
"merged-tip re-measure" was falsified and the armed
band under-covered true demand by one slot.** The
lane's clause recorded 158 PT_LOAD (132+15+11) /
demand 175 / band 3888..4063 / "limit 4062 -> 4063" /
sha 24a4828e where the true merged-tip measure is 159
PT_LOAD (133+15+11) / demand 176 / sha 57ea3bd0;
armed 3888..4063 denied the DDENV page at stage 4063.
CLOSED integrator-side on the review merge itself:
the loader mega-line carries `heal (integrator,
rev-w25-userfaultfd F-W25UF-REV-1)` recording the
true merged-tip numbers verbatim, `limit: 4064` arms
band 3888..4064 inside fence headroom 4064..4096,
and the falsified lane clause stays as verbatim
history (`limit: 4063` no longer stands armed).
Lane-side residual closed here: the TRACK-U impl
row's stage_span cell echoed the lane-tip numbers
under a merged-tip label -- it now records the
merged-tip measure (159 PT_LOAD (133+15+11) = demand
176, band 3888..4064, `limit: 4064`, sha 57ea3bd0..)
and the lane-tip numbers ride an explicit lane-tip
label with a corr-w25-userfaultfd re-label note.
Re-derived in `corr_rev1_stage_span_healed` (heal
clause verbatim + armed literal + band/headroom pair
+ the under-armed literal gone + lane clause retained
as history + impl-row re-label).

**F-W25UF-REV-2 (minor) -- the pack script was
committed mode 100644.** The by-path invocation
every `pack-w25-*` sibling honors (100755) failed
Permission denied; the `bash <script>` replay
reproduces both sha256s (F-W25TF-REV-1 class).
CLOSED: `git ls-files -s` reports mode 100755 with
blob `e38beb394e16efc230b091a09cb3b3b6c39b8a2a`
byte-identical -- a mode-only change, zero content
delta -- and the on-disk exec bit honors
`./pack-w25-userfaultfd-initramfs.sh`. Re-derived in
`corr_rev2_pack_script_mode` (index mode + blob
identity + exec bit).

**F-W25UF-REV-3 (nn) -- `bnd_ok = rc < 0` accepted
any refusal errno.** The mark's ok=1 did not
distinguish -ENOENT from -EINTR/-ENOMEM; the claim
was under-pinned. CLOSED:
`bnd_ok = rc == -W25_ENOENT;` binds the pinned errno
(the `cpy.dst = (unsigned long)base + W25UF_LEN;`
premise stands) and the door header gains the
sibling-convention alias `#define W25_ENOENT
W25UF_ENOENT` over `W25UF_ENOENT 2`. Semantic
re-derivation against the frozen carrier's `w25uf
bnd ... rc=-2`: the bound predicate still yields
ok=1 on the recorded wire and rejects a foreign
errno (e.g. -4 EINTR). Re-derived in
`corr_rev3_bnd_errno_bound` (predicate + premise +
alias + carrier bnd mark + gcc syntax probe).

**F-W25UF-REV-4 (nn) -- `ev_seen++` counted issued
reads, not validated events.** The `cnt` ledger's
`ev=` field was a count of read() attempts, honest
on the wire only because park-before-cnt masked the
difference. CLOSED: `ev_seen += ev1_ok` and
`ev_seen += ev2_ok` tally the validated PAGEFAULTs,
each directly fed by its event's ok verdict
(read -> verdict -> tally); no `ev_seen++` remains.
The `w25uf cnt ev=` ledger now counts validated
events, matching the frozen carrier's `ev=2`.
Re-derived in `corr_rev4_ev_seen_validated`
(tally literals + issued-read tally gone + site
order + carrier cnt mark).

## Scope + rules

- Record surfaces plus the three sanctioned persona
  surfaces: `.gitignore`, TRACK-U (the impl row's
  re-label + the `| corr-w25-userfaultfd |` END row),
  the review doc's append-only addendum, this doc,
  the sidecar, lib.rs admits, this lane's pin file,
  the paired gate logs under
  `kernel/logs/corr-w25-userfaultfd/`, and
  `tools/linux-guest/{src/w25-userfaultfd-init.c,
  src/w25-userfaultfd-uart.h,
  pack-w25-userfaultfd-initramfs.sh}` fix sites only.
  The scope pin `corr_scope_record_surfaces_only`
  asserts the committed delta name-list plus
  append-only on the review doc, row-confinement on
  TRACKER, fix-site confinement on init.c (the two
  `ev_seen++;` + `bnd_ok = rc < 0;` removals),
  add-only on uart.h, and mode-only on the pack
  script.
- Frozen surfaces untouched: `r_rev_w25_userfaultfd.rs`
  byte-identical; the review doc's findings stand
  (the addendum is END-appended); the impl pin, the
  impl doc + sidecar, the carrier pair, and both
  `kernel/logs/{w25,rev-w25}-userfaultfd/` evidence
  dirs are byte-identical.
- The defect pins flip green by the real fixes named
  in each finding's FIXED clause (the corrected
  records now hold), not by editing the pins. F-1's
  green rides the integrator heal the review merge
  already carried.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-
  target cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` --
  paired base-vs-head run (base detached at
  `af692a823`, head this branch); sorted FAILED-name
  comm = base-only the defect pins already green at
  base (F-1 integrator-healed) or flipping green
  lane-side; head-only = sanctioned sibling-scope
  classes only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-userfaultfd/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- gcc persona rebuild via
  `tools/linux-guest/pack-w25-userfaultfd-initramfs.sh`
  -- clean; init ELF 10,904 B sha256 `f6c6b1c4..`,
  cpio 11,776 B sha256 `53bde33d..`; `gcc
  -fsyntax-only` on init.c in-pin.
- `rustfmt` on `r_corr_w25_userfaultfd.rs`; US-ASCII
  on every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-userfaultfd.cmd.txt`.
