# CORR-W24 HVC0-INPUT -- corrective leg

Lane `corr-w24-hvc0-input` (corr/w24-hvc0-input off
origin/wave1/integration @1876154ed, the tip carrying the
review's merge) closing the three findings of the hostile
review `rev-w24-hvc0-input`
(`docs/reviews/REVIEW-W24-HVC0-INPUT.md`, verdict SOUND --
0c/0M/0m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. All three findings are doc-wording (n-class) defects
on the impl lane doc `docs/tracku/W24_HVC0_INPUT.md`. Zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/`vmm_smoke`
bytes.

No corrective carrier re-run is owed: the findings are
doc-wording defects whose evidence is already on the
committed carrier -- the review itself re-derived the
persona `begin` marker at :46601 (garbled `begiwn`), the
first ldisc echo at :48035, `hvc0 open` at :67202, `shell
exec` at :81284, the guest cmdline at :17363, and the
mid-boot census `st=1 ... rxpend=60` at :37448 inside the
`w4 guest halt` dump at exits=4855 off
`kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`
-- so the committed carrier stays the runtime evidence under
the frozen pins. Each fix's obligation is re-derived
host-side by `r_corr_w24_hvc0_input.rs`: the queue directions
re-parsed off `vmm_smoke/src/virtio/console.rs` (receiveq
chains all-writable / `RxDescNotWritable` vs transmitq chains
all-readable / `TxDescWritable`), the carrier's chronology +
census lines re-asserted in order, and the corrected doc
surfaces re-read.

## Finding -> fix map

**F-W24HCI-REV-1 (n) -- the receiveq direction label was
backwards.** `docs/tracku/W24_HVC0_INPUT.md`'s rx-path bullet
read "the rxq, a device-readable queue per spec". Per spec +
the model's own enforcement, the receiveq carries
device-WRITABLE buffers: the guest posts writable descriptor
chains and `service_rx` fills them (its direction gate
rejects any non-writable descriptor as `RxDescNotWritable`);
device-readable is the transmitq (guest output, all-readable
chains, a `WRITE` flag -> `TxDescWritable`). The parenthetical
now reads "the rxq, a device-writable queue per spec" -- the
sentence's own "writable descriptor chains" clause made the
same point all along. Re-derived in
`corr_rev1_rxq_direction_label_fixed` (the directions
re-parsed off `console.rs`, then the doc surface re-read:
`a device-readable queue` absent doc-wide, `a device-writable
queue per spec` present).

**F-W24HCI-REV-2 (n) -- "the echoes precede userspace" was
literally falsified.** The doc's landmark 2 parenthetical
claimed the ldisc echoes precede userspace; the persona IS
userspace and its `begin` marker lands at :46601, BEFORE the
first echo at :48035. What the echoes actually precede is the
persona's own hvc0 open (:67202) and the shell exec
(:81284/:87296) -- and the load-bearing clause ("input was
consumed at fill time", rxpend drained pre-open) is true and
kept. The parenthetical now reads "the echoes precede the
persona's own hvc0 open and the shell: input was consumed at
fill time". Re-derived in
`corr_rev2_echo_chronology_fixed` (persona < first echo <
open < exec re-asserted off the carrier, the `rxpend=60`
mid-run census re-anchored, then the doc surface re-read).

**F-W24HCI-REV-3 (n) -- the mid-boot census was misnamed
"pre-boot".** The doc's landmark 8 called the :37448
`w22con done:` line "the pre-boot census pair"; it is
mid-boot -- the guest kernel cmdline printed at :17363 and
the census sits inside the `w4 guest halt` dump at
exits=4855. What it precedes is the first fill/delivery:
`rxpend=60` (all staged bytes pending), `st=1`
ACKNOWLEDGE-only, `txb=0`. The doc now calls it "the
pre-fill census pair" and discloses it as a mid-boot
snapshot. Re-derived in `corr_rev3_census_label_fixed` (the
census's position after the guest cmdline + inside the halt
dump + before the first echo re-asserted off the carrier,
its `rxpend=60`/`st=1`/`txb=0` fields re-read, then the doc
surface re-read).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_hvc0_input.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The three defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only touch outside
  lane bookkeeping is the lane doc's three wording
  corrections.
- The mechanism was never in doubt -- the review is SOUND;
  this lane corrects the record, not the machinery.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24hci_rev{1,2,3}` flip green on the
  committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The three defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
