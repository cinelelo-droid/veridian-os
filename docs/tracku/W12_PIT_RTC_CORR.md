# CORR lane: w12-pit-rtc corrective (rev-w12-pit-rtc)

Lane `corr/w12-pit-rtc`, branched off `rev/w12-pit-rtc` head
`1768bd11d` and fused with `origin/wave1/integration` (merge
`fd4c508ee` -- the tip carried the ipc-fase3 chain), PR into
`wave1/integration`. Closes all nine findings of
`docs/reviews/REVIEW_W12_PIT_RTC.md` (**REVISE -- 0c/1M/4m/4n**;
impl PR #138, review PR #140). The nine `defect_*_w12pr_rev*` pins
in `kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs` assert the
fixed shapes and flip green with **zero edits** to the review
file's defect tests.

## What landed

- **F-W12PR-REV-1 (M)** -- *MC146818 periodic fire rate inverted.*
  `rtc.rs` used the rate formula as the period
  (`32768 >> (RS-1)` divider ticks). RS divides the 32768 Hz input
  by 2^(RS-1): the fire period is `1 << (RS-1)` divider ticks and
  the fire rate `32768 >> (RS-1)` Hz -- RS=6 -> 32 ticks ->
  1024 Hz, RS=11 -> 1024 ticks -> 32 Hz; the whole band now runs
  hardware-true. The lane pin `rtc_periodic_irq8_and_regc` baked
  the wrong period and is re-aimed at the true one (marker
  `Re-aim (corr-w12-pit-rtc)`): RS=11 yields three quiet
  ~327-tick exits then one fire on the 4th; the masked-PIE PF
  latch leg is preserved.

- **F-W12PR-REV-2 (m)** -- *century CMOS double-encoded.*
  `0x32` is plain CMOS RAM like `0x0E..=0x31` -- DM conversion
  applies to the ten calendar registers only. The seeded
  `SEED_CENTURY` image is stored once in `cmos[0x32]` at
  construction and the special `enc()` read arm is gone: the
  byte stores and reads verbatim under either data mode.

- **F-W12PR-REV-3 (m)** -- *BCD skipped on single-byte arms.*
  `bcd16` decode now runs on the lobyte/hibyte reload arms too:
  the BCD bit governs every access class, so a BCD `0x99`
  lobyte program loads 99 counts (not 153) and a `0x01` hibyte
  program loads 100.

- **F-W12PR-REV-4 (m)** -- *LO/HI latch never released.* The
  `ACCESS_LO | ACCESS_HI` release arm is no longer empty: after
  the latched image serves its single programmed byte the latch
  drops and subsequent reads return the live count.

- **F-W12PR-REV-5 (m)** -- *oneshot count frozen at expiry.* At
  expiry the counter wraps to `0xFFFF` and keeps decrementing
  like silicon mode 0: post-expiry read-back returns the
  wrapped-down image (reload 100 + a 150-tick advance reads
  `0xFFCE`), and the one-shot edge still latches once.

- **F-W12PR-REV-6 (n)** -- *arm/read-back fidelity cluster.*
  (a) A control word no longer clears the running count/reload:
  a running channel keeps decrementing the old count in the new
  mode until the new reload lands; only OUT takes its new
  initial state immediately. (b) Mode 3 OUT is derived
  `count > reload/2` after each advance -- the N/2 half-period
  flip ((N+1)/2 high phase for odd N) instead of one toggle per
  wrap. (c) The dead `Pit::write_gate` surface is removed:
  ch0/ch1 gates are tied high on the PC and the live ch2 gate
  belongs to `consumer::Pit2` (`pit2.write_gate` on port 0x61
  unchanged).

- **F-W12PR-REV-7 (n)** -- *RTC fidelity cluster.* (a) UF/UIE
  now pulses once per second boundary crossed
  (`fires += whole`), not once per advance. (b) Named bounds in
  `docs/tracku/W12_PIT_RTC.md` SS6: calendar writes **clamp**
  into range where silicon stores **verbatim**, and RegA **DV**
  bits are stored-inert (the divider chain always runs
  32768 Hz).

- **F-W12PR-REV-8 (n)** -- *ch2 read-back split-ownership edge.*
  Named in SS6: a read-back command with the ch2 mask bit set
  latches the model's inert ch2 image while `in 0x42` keeps
  serving `consumer::Pit2`'s live count -- `Pit2` has no latch
  surface, so the latched image stays dead (bookkeeping only).

- **F-W12PR-REV-9 (n)** -- *doc drift.* The impl TRACK-U row's
  pin summary reads "12 tests", matching the mod's real
  `#[test]` count (and lane-doc SS7).

## Scope guard

Only `vmm_smoke/src/boot/{pit,rtc}.rs`, the impl pin file's two
re-aimed cells, the lane/review docs, TRACK-U, lib.rs admits,
and this lane's own files moved -- zero `kernel/src` / `shared/`
bytes; `tools/check-abi-freeze.sh` passes at this head.
`linux_leg.rs` is untouched: no leg consumer called
`Pit::write_gate`, and every other dispatch arm already routed
correctly.

## Re-aims (equal-or-greater)

Every cell this diff legitimately moves carries a
`Re-aim (corr-w12-pit-rtc)` marker beside its preserved
provenance marker: `r_w12_pit_rtc`'s RS=11 periodic asserts +
both pin files' `rows` census literals (551/552 -> 556 at the
merged tip: ipc-fase3 chain x3 + rev + this corr END row);
TRACK-U impl-row "10 tests" -> "12 tests" (F-9); impl/rev
Evidence cells amended (`correction landed via corr-w12-pit-rtc`).
Sibling-lane census literals keep drifting integrator-owned
expected-red -- classified in the sidecar, never chased.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- the nine
  defect pins green, the lane's 12 pins green, corr pin green;
  remaining failures are pre-existing sibling census literals
  (classified, not chased).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.

Verbatim gate tails: `kernel/logs/solo-integration/corr-w12-pit-rtc.cmd.txt`.
