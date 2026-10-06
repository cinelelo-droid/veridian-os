# CORR-W25 PROCESS-VM -- corrective leg

Lane `corr-w25-process-vm` (corr/w25-process-vm off
origin/wave1/integration tip `289eb8c21` -- the integrator
heal on top of the merge `5909d459f` that landed the
review) closing the four findings of the hostile review
`rev-w25-process-vm`
(`docs/tracku/reviews/w25-process-vm.md`, verdict
REVISE -- 0C/0M/0m/4nn). Zero edits to the review pin
file (`kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs`)
and zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-process-vm)`). The
lane delta is record surfaces only: the TRACK-U
`| w25-process-vm |` impl row's sidecar clause + pin
gloss, the impl lane sidecar's FOREIGN STAGED FEEDS claim
+ `cnt` gloss, and the lane doc's `cnt` gloss -- no emit
loop, wire byte, kernel, leg, init, or tools byte.

No corrective carrier re-run or persona re-pack is owed:
every finding is a record-surface falsity -- the
committed carrier
(`kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log`,
sha256
`26af2d52b775fcddd5c78abfa096bf1fb827a35af86a69385227005397116257`,
110,895 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The healed
states are re-derived host-side by
`r_corr_w25_process_vm.rs`.

## Finding -> fix map

**F-W25PV-REV-1 (nn, record-only) -- the impl TRACK-U
row advertised sidecar content the sidecar does not
carry.** The `| w25-process-vm |` END row's gates cell
advertised "verbatim tails + EXPECTED-RED in
`kernel/logs/solo-integration/w25-process-vm.cmd.txt`";
the committed sidecar has zero `EXPECTED-RED` bytes and
zero `test result:` tails -- its SECOND PASS section
describes the method and delegates the numbers to the PR
body. The two prior impl rows (w25-getrandom,
w25-netlink-route) deliberately softened the same slot
to "gate records". CLOSED: the row's sidecar clause now
reads "gate records in
`kernel/logs/solo-integration/w25-process-vm.cmd.txt`" --
matching the committed content. Re-derived in
`corr_rev1_row_sidecar_clause_true` (both advertised
needles gone from the row + the "gate records" binding
present + the sidecar's actual gate-record content
verified + the advertised sections still absent).

**F-W25PV-REV-2 (nn, record-only) -- the all-zero
censuses claim is falsified by the cited log.** The
sidecar's FOREIGN STAGED FEEDS claimed "The sibling
lanes' censuses print all-zero on this run"; carrier
:110885 prints `w25gr done: ini=0 ... all=0 rqf=2
rqb=128 rqq=2` -- the getrandom census' virtio-rng queue
ledgers really moved (the staged feed's rng door served
twice). The cited w25nl census at :110887 IS all-zero;
the universal claim failed on w25gr. CLOSED: the claim
is scoped to the stage counters and w25gr's nonzero
queue ledgers are disclosed verbatim. Re-derived in
`corr_rev2_allzero_claim_scoped` (the carrier's w25gr +
w25nl census lines re-parsed field-exact + the scoped
claim + disclosure present + the universal phrasing
gone).

**F-W25PV-REV-3 (nn, record-only) -- the `cnt` ledger
was glossed as a boundary total it is not.** The lane
doc (:51-52) and the sidecar (:89-91) glossed `cnt` as
"the bytes moved across the remote-iovec boundary:
rd=64, wr=64" -- a definite-total label. The
accumulators live inside the red and wrt legs only
(init.c :311/:336); the ovz leg moved another 3,616
bytes across the same boundary, deliberately uncounted
(the persona's own comment scopes it correctly: "the red
leg's full read + the wrt leg's full write"). CLOSED:
both records now scope the ledger to the counted
full-copy legs with the ovz partial recorded as
uncounted. Re-derived in `corr_rev3_cnt_ledger_scoped`
(the single `rd_bytes +=`/`wr_bytes +=` sites re-walked
at :311/:336 + the persona's scoped comment verbatim +
the wire `cnt rd=64 wr=64` + `ovz rc=3616` singletons +
the defect pin's own scoping-needle window re-run over
both records).

**F-W25PV-REV-4 (nn, record-only) -- the TRACK-U row's
pin gloss named coverage the pin file does not carry.**
The row listed host pins that "re-derive machinery +
carrier log + census + scope";
`r_w25_process_vm.rs` carries 8 `#[test]`s (machinery,
guest_init wiring, carrier proof, census, stage_span,
docs, sidecar, bookkeeping) and none asserts the merge's
production scope -- the class io_uring/openat2 carry as
`scope_zero_frozen_bytes`, and this review covers it on
its own side via `merge_scope_clean`. CLOSED: the gloss
now reads "machinery + carrier log + census +
stage_span + records" -- every named item maps to a real
test. Re-derived in `corr_rev4_tracku_gloss_carried`
(the pin file's real `#[test]` census + fn-name list +
the absent scope-pin class verified + the healed gloss
present).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `init`, `tools` bytes --
  the whole lane delta is .gitignore negations, the
  TRACKER (impl-row clause + gloss fixes + the new corr
  END row), the review doc's append-only addendum, the
  corr doc, the impl lane sidecar's two fix sites, the
  lane doc's gloss fix, this lane's own sidecar + pin
  file + lib.rs admits, and the paired gate logs under
  `kernel/logs/corr-w25-process-vm/`. The scope pin
  `corr_scope_record_surfaces_only` asserts the
  committed delta name-list plus append-only on the
  review doc, row-confinement on TRACKER, and fix-site
  confinement on the impl sidecar + lane doc.
- Frozen surfaces untouched: `r_rev_w25_process_vm.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, persona
  sources, pack script, carrier log, and both
  `kernel/logs/{w25,rev-w25}-process-vm/` evidence dirs
  are byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records now
  hold), not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base detached at `289eb8c21`, head
  this branch); sorted FAILED-name comm = base-only
  exactly the four defect pins flipping green; head-only
  = sanctioned successor-scope classes only. Verbatim
  logs + sorted lists under
  `kernel/logs/corr-w25-process-vm/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- clean
  (this lane authors zero vmm_smoke bytes).
- `rustfmt` on `r_corr_w25_process_vm.rs`; US-ASCII on
  every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-process-vm.cmd.txt`.
