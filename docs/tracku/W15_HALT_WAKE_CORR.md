# W15-HALT-WAKE CORR -- corrective closure of
# rev-w15-halt-wake

Lane `corr/w15-halt-wake`. Closes all five findings of the
hostile review `rev-w15-halt-wake`
(`docs/reviews/REVIEW_W15_HALT_WAKE.md` -- REVISE 0c/1M/2m/2n;
review PR #191 of impl lane PR #188 @`28f047be1`, reviewed at
the rev head `ce3b282da`). Branched off the review head; the
rev head already carried the `wave1/integration` tip
`220ecf982`, so the corr-start fusion was a no-op
fast-forward. Every `defect_*_w15hw_rev*` pin flips green with
zero edits to `kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs`
and zero edits to the review doc's findings (append-only
corrective addendum).

## Per-finding closure

- **F-W15HW-REV-1 (M) -- the park's script arm feeds
  `queue_staged`.** `vmm_smoke/src/linux_leg.rs`
  `w15_park_service`: the one-shot w13-mirror feed was the
  second `queue_input(` call site; it now calls
  `queue_staged(p.script)` -- the same bounded accept under the
  name the ledger permits for a second producer. `queue_input(`
  is back to exactly one call site, so
  `r_rev_w13_uart16550_rx::scripted_input_honesty_rederived`,
  `r_w14_virtio_blk_e2e::leg_census_and_feed_anchors`, and
  `r_rev_w14_virtio_blk_e2e::leg_wiring_feed_and_halt_rederived`
  un-red with it.
- **F-W15HW-REV-2 (m) -- the park carries the staged feed.**
  `W15Park` gains `w14_script: &[u8]` + `w14_script_off: &mut
  usize` and `w15_park_service` runs the staged arm under the
  same gate the serviced leg uses (`rdai_armed` + IRQ4 RTE
  unmasked): `queue_staged` the remaining chunk, advance the
  cursor, debit `blk_cen.rxq`. A guest that halts mid-script no
  longer starves -- the staged bytes still complete on the
  wire leg into the IRQ4 edge the pick chain drains (driven
  live in `corr_rev2_park_carries_staged_feed`).
- **F-W15HW-REV-3 (m) -- the park's takes keep the MSI
  attribution.** The src-1 arm reads `park.lapic.nmi_from_msi()`
  before `take_nmi` clears the flag; the src-3 arm takes the
  IPI through `park.lapic.take_ipi_kind()` and folds
  `IpiSrc::Msi` deliveries into `w14_msi_inj` -- the same
  reads the serviced chain makes. The flat
  `park.lapic.take_ipi()` consume is superseded in place (named
  in the arm's comment, which is also what the frozen
  consume-after-commit pins anchor on). MSI-sourced wakes now
  land attributed.
- **F-W15HW-REV-4 (n) -- `w15_resumed_exits` has real
  semantics.** The commit arm sets `w15_resume_pending` instead
  of incrementing next to `w15_wake_deliveries`; the exit path
  (after the park loop yields, on the first counted exit the
  resumed vCPU produces) clears the flag and does the += --
  the "exit path after the park loop yields" the finding named.
  The census decl and `resumed_exits=` print are unchanged.
- **F-W15HW-REV-5 (n) -- the forever claim is scoped.** The ADR
  and the lane doc now bound the dead-park claim to the modeled
  source set and name the unmodeled silicon sources the review
  listed (BIOS-residue PIT/PIC state -- the lane's own census
  reads `pic_imr=0x0`, fully unmasked -- i8042 edges, NMIs); the
  "on silicon this program sleeps forever" phrasing is gone.

## Discipline kept

- `kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs`: zero
  bytes changed -- the five `defect_*` pins flipped green via
  the artifact fixes.
- `docs/reviews/REVIEW_W15_HALT_WAKE.md`: append-only --
  corrective addendum above the findings, zero finding edits.
- Zero `kernel/src` + `shared/` bytes -- the findings were
  `vmm_smoke` (test-domain) and doc claims only;
  `check-abi-freeze.sh` stays PASS.
- No sibling-pin re-aims needed this lane: the frozen
  consume-after-commit anchors (`park.lapic.take_ipi()` et al.)
  stay satisfied through the supersede comment -- comment
  mentions are an accepted satisfier class for the
  flat-needle pins.
- US-ASCII on every authored line; the pre-existing `--` style
  kept.
- Census drift classified, not chased: this lane's +1 TRACK-U
  END row reddens the sibling `census_literals_rederived`
  rows-literal (603 -> 604) and the serial suite's pre-existing
  expected-red classes (rederived-absence pins, TCG boot smoke,
  the ~430 baseline fails) ride unchanged -- all named in the
  sidecar.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=/home/ubuntu/repos/veridian-os-corr-w15-halt-wake
  cargo test --manifest-path
  /home/ubuntu/repos/veridian-os-corr-w15-halt-wake/kernel/tests/r01a-host/Cargo.toml
  --lib` -- own + rev pins green; the classified expected-red
  classes ride unchanged.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `rustfmt +nightly-2026-09-02 --edition 2021
  kernel/tests/r01a-host/src/r_corr_w15_halt_wake.rs` on the new
  file; `--check` on touched `vmm_smoke`/`lib.rs` hunks (the
  pre-existing hand-wrap drift is not reformatted).
- Sidecar: `kernel/logs/solo-integration/corr-w15-halt-wake.cmd.txt`.
