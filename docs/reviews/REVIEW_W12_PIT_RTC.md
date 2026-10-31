# REVIEW -- `w12-pit-rtc` (PR #138 -> `wave1/integration`)

**Verdict: REVISE** -- 0 critical / 1 major / 4 minor / 4 notes.

Reviewed at the lane head: `feat/w12-pit-rtc` @ `03728c7b3` atop
`origin/wave1/integration` @ `149f2e06b8`. Merge verified first:
`git merge-base HEAD origin/wave1/integration` = `149f2e06b` -- the
lane's single commit is a direct child of the current base.
Every claim below was re-derived from the source at `03728c7b3`;
nothing in the lane doc, sidecar, TRACK-U row, or PR text was
trusted.

## Scope of the claim

The lane adds two guest-visible legacy-timing device models to the
`vmm_smoke` linux_leg carrier: `boot/pit.rs` -- a three-channel i8254
PIT at `0x40..=0x43` (mode-command decode incl. the read-back
command, lo/hi/BCD reload latch, modes 0/2/3 counted against
`PIT_TICKS_PER_EXIT = 11_932` per serviced exit, ch0 periodic edges
-> `ioapic.assert_line(2)` under the MADT ISO IRQ0->GSI2,
`irq0_claimed()` joining the w9 cadence feeder's suppression terms)
-- and `boot/rtc.rs` -- an MC146818 at `0x70`/`0x71` (BCD/binary wall
clock with Gregorian rollover, divider + periodic IRQ8 on
`RTC_MILLITICKS_PER_EXIT = 327_680` mticks per exit, RegC
IRQF-compose-then-read-clear, RegD VRT, NMI-enable in the index
latch bit 7). ch2 traffic stays on the pinned `consumer::Pit2` via
`pit::cmd_channel` dispatch; both legs gate pin asserts on
`!hpet.legacy_irq0_claimed()`; the guest's ch0-IRQ0 edge stream and
`rtc_cmos` probe are parked behind the w10 tick bound.

## Re-derivation per axis

### 1. Merge + surface -- clean

- `git merge-base` = `149f2e06b8e0...` = the review's pinned base;
  the lane head is a single-commit child of it -- no merge
  gymnastics, zero committed conflict markers in the diff.
- Wire/ABI: the diff touches only `vmm_smoke/src/boot/{mod,pit,rtc}.rs`,
  `vmm_smoke/src/linux_leg.rs`, `kernel/tests/r01a-host/` (pin file +
  lib.rs), `init/src/loader.rs` (`stage_span` 3888..3960 -> 3888..3961
  + Re-aim comment), `docs/`, `kernel/logs/`, `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md`. **Zero `kernel/src`/`shared/` bytes
  moved** -- `tools/check-abi-freeze.sh` re-run live at this head:
  **PASS** (frozen surface identical to the committed manifest; all
  56 manifest-touching transitions amendment-covered).
- Zero `SYS_ERR` occurrences anywhere in the diff -- the frozen
  syscall alphabet is untouched (re-derived: `git diff` grep count
  is 0).

### 2. Census -- re-derived, all literals verified

- `kernel/src` inventory at this head: **248 files / 160,265 LoC /
  141 `asm!` / 639 `unsafe`** -- byte-identical to the
  `w11-hpet-ioapic-rev` census. Zero kernel drift confirmed from
  both directions (diff silent on kernel/src; census unchanged).
- TRACK-U rows: **551** (`| w12-pit-rtc |` appended at END -- the
  +1 over the base's 550). `successor_admits`: MODS = **778**
  members with `"r_w12_pit_rtc"` sorted between
  `"r_w11_virtio_blk"`/`"r_w1_dma_unmap_tcg"`; ROWS = **503** with
  `"| w12-pit-rtc |"` sorted between `"| w11-virtio-blk-rev |"`/
  `"| w2-choreo-pool-headroom |"` -- the F-W11VB-REV-4 self-admit
  class is avoided, both admits verified sorted and present.
- `pub mod r_w12_pit_rtc;` sits at lib.rs END (after every existing
  decl -- the END-only convention, no mid-list splice).
- Pin file `r_w12_pit_rtc.rs`: **12 `#[test]` fns** -- not the 10
  the TRACK-U row text claims (F-W12PR-REV-9).

### 3. The PIT model (`vmm_smoke/src/boot/pit.rs`, 328 lines) -- real, with fidelity defects

- Command decode: channel field 0..=2 arm per channel, field 3 is
  the read-back command latching count and/or status per the
  channel mask (:159-172); access-0 latch command freezes
  `count_latch` (:175-178); modes 6/7 alias to 2/3 like silicon
  (:182-185); reload-0 -> `0x1_0000` (:242-243); access flip-flop
  `high_next` for the lobyte/hibyte pair -- all present and correct
  in isolation.
- `irq0_claimed()` = `armed && loaded && periodic` on ch0 (:144) --
  exactly the "guest's periodic clockevent arm transfers IRQ0 to the
  PIT" semantics the feeder needs.
- `advance` (:295-327): periodic arm re-loads at wrap, toggles OUT,
  counts a ch0 edge per wrap; oneshot arm edges once on expiry then
  latches `fired` -- the shape holds, but see F-1/F-3/F-4/F-5/F-6 for
  the five re-derived fidelity defects (BCD skipped on LO/HI write
  arms, LO/HI latch never released, oneshot count frozen at expiry,
  mode-word arm-state reset, mode-3 OUT duty/edge-shape).

### 4. The RTC model (`vmm_smoke/src/boot/rtc.rs`, 358 lines) -- real, with one inverted headline

- Register file: index latch with NMI bit persisted (:178-179,
  `nmi_disabled` at :168-169); calendar writes decode per
  RegB.DM (`dec` at :190); reads re-encode (`enc` at :230); RegA
  stores `v & 0x7F` (DV bits inert -- divider always runs, F-7);
  RegB.SET drops the in-flight partial second (:215-217, correct);
  RegC composes IRQF from enabled flag sources then clears all flags
  on read (:261-273 -- the HW IRQ-ack semantic, verified); RegD
  reports VRT (:274); BCD helpers are exact (:84-90);
  `month_days` is full proleptic Gregorian incl. the 400-year rule
  (:93-106).
- `advance` (:289-327): milli-ticks -> 32768 Hz divider ticks carry
  correctly; wall clock ticks under `!SET` with full rollover --
  but the periodic leg's rate formula is inverted end-to-end
  (F-W12PR-REV-1, the review's headline) and the century register
  double-encodes (F-W12PR-REV-2).

### 5. The leg glue (`vmm_smoke/src/linux_leg.rs`) -- verified

- Per-exit `pit.advance(PIT_TICKS_PER_EXIT)` +
  `rtc.advance(RTC_MILLITICKS_PER_EXIT)` after `pit2.tick()` inside
  the non-flap exit arm; both pin-assert legs gated on
  `!hpet.legacy_irq0_claimed()` (silicon disconnects IRQ0/IRQ8 while
  leg-rt runs; flags still land); the w9 cadence feeder gains
  `&& !pit.irq0_claimed()` -- verified verbatim in the diff.
- Write dispatch: `0x40`/`0x41` -> model `write_data`, `0x43` ->
  `pit::cmd_channel(p1) == 2 ? pit2.write_mode() : pit.write_mode(p1)`,
  `0x42` -> `pit2.write_data`, `0x61` -> `pit2.write_gate`,
  `0x70` -> `rtc.write_index`, `0x71` -> `rtc.write_data`. Read
  dispatch: `0x40`/`0x41` -> `pit.read_data`, `0x42` -> `pit2.read`,
  `0x70` -> `rtc.index_byte()`, `0x71` -> `rtc.read_data()`. Read
  chain order verified -- no shadowing; ch2 split-ownership holds
  except the read-back edge (F-8).
- END census line `[vmm_smoke] w12 done: pit_edges= rtc_fires=
  rtc_seconds= pit_claimed=` emitted -- verbatim in the diff.
- Pit2 ch2 consumer untouched semantically: `Pit2::write_mode()`
  still arm + flip-flop reset only; non-ch2 mode bytes no longer
  re-arm it (closer to silicon -- a stray ch0 program used to reset
  Pit2's flip-flop, now dispatched to the model). Verified-consistent.

### 6. Evidence + bookkeeping -- verbatim, suite numbers re-derived

- Carrier log `kernel/logs/w12-pit-rtc/carrier-release.host-smp1-m512.log`
  re-inspected live: `w11 virtio-blk present` (:5144), the guest's
  `tsc: Unable to calibrate against PIT` (:65860), `Calibrating
  delay loop...` last guest line (:67725), `w9 timer park census
  rip=0xffffffff810023ef` (:74171 -- identical park rip to w11's
  log), the `No irq handler for vector` cadence at **9x 0.48 + 1x
  0.32** -- byte-identical cadence to the w11 log, i.e. the guest
  parks at the same w9/w10 bound, unregressed. Zero `w12 done` /
  `rtc_cmos` / PIT probe lines -- the ch0 edge stream + rtc_cmos
  are parked, consistent with the sidecar's blocker story (the w10
  tick bound is named verbatim). v1-twinrun log present and real;
  tails show the SIGTERM kill the sidecar claims. **No fabricated
  or self-inflicted evidence found.**
- Sidecar `kernel/logs/solo-integration/w12-pit-rtc.cmd.txt` (160
  lines): TIMESTAMP/RUNNER/BASE/BRANCH/COMMITS/VERDICT/SCOPE/
  EVIDENCE/GATES/RESULT all present; every quoted needle re-checked
  above.
- Host pins re-run live at this head: `r_w12_pit_rtc::*` -- **12/12
  green**. Full suite `cd / && RUST_MIN_STACK=16777216 cargo test
  --lib`: **7719 pass / 207 fail / 19 ignored** -- the claimed
  numbers exactly. Failure class verified hostile: every failure is
  a sibling-lane census literal tripped by this lane's own
  integrator-owned drift -- TRACK-U rows `550`->551 (e.g.
  `r_w4_scheduler_mutex_leak::evidence_and_bookkeeping`), stage_span
  `..3960`->3961 (`r26_2`, `r26_8`, `r29_5`, `r36_2`, `r41_ev`),
  init/src LoC 4737->4740 (`r_wave_a_c6`), last-mod/last-row -- plus
  the PoisonError cascades inside shared test domains (each
  lock-family's census root panics while holding the domain mutex,
  so e.g. `r_w3_sharedframe_2mib::*`, `r_exp_irq::*`,
  `r_w5_sharedframe_*` fail on `PoisonError`, not behavior). Cascade
  proven by isolation: `capacity_refusal_precedes_pte_commit`,
  `derive_bound_admits_the_leaf_extent`, `f2_dead_gmem_*`,
  `mint_and_bind_records_the_line`, `f_vmm_1_1_doors_refuse_*` all
  pass individually. No genuine semantic red introduced by the lane.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean at
  this head.

## Findings

### F-W12PR-REV-1 (M) -- RTC periodic IRQ8 fire-rate is inverted across the whole RS band

`rtc.rs:298` computes `let period = 32768u64 >> (u32::from(rate) - 1);`
and accumulates divider ticks against it as the fire *period*. That
expression is the MC146818's fire **rate in Hz**, not its period:
silicon divides the 32768 Hz input by `2^(RS-1)` -- i.e. the period
in divider ticks is `2^(RS-1)` and the fire rate is
`32768 / 2^(RS-1)` Hz. The code implements `2^(RS-1)` Hz instead --
the reciprocal mapping across the whole band:

| RS | silicon rate / period | this model |
|----|-----------------------|------------|
| 6 (reset default, "1024 Hz") | 1024 Hz / 32 ticks | 32 Hz / 1024 ticks |
| 11 | 32 Hz / 1024 ticks | 1024 Hz / 32 ticks |
| 15 | 2 Hz / 16384 ticks | 16384 Hz / 2 ticks |

Doc S2 states the *rate* correctly ("`32768 >> (RS-1)` Hz") -- the
code divides the accumulator by that same figure as a *tick
period*, producing the reciprocal. Worse, the lane pin
`rtc_periodic_irq8_and_regc` bakes the bug verbatim: its own
comment reads "rate 11 -> 32768>>10 = 32-tick period; ~328 ticks
per exit fires ~10 times" and asserts `fires == 10` -- green only
because it encodes the defect (the correct RS=11 period of 1024
ticks gives **0** fires on the 327.68-tick exit quantum, first fire
on the 4th exit). A guest that programs the RTC's periodic source --
the usual 1024 Hz profiling tick -- sees it ~32x slow at RS<=9 and
up to ~8000x fast at high RS. Defect pin:
`defect_M_w12pr_rev1_rtc_periodic_rate_inverted`.

### F-W12PR-REV-2 (m) -- REG_CENTURY (0x32) double-encodes: seed reads 0x32, guest BCD writes corrupt

Writes hit the generic `_ => self.cmos[idx] = v` arm (:220) storing
the raw guest byte; reads special-case the index
(`rtc.rs:275-278`): `enc(if c == 0 { SEED_CENTURY } else { c })`
re-encodes the raw byte a second time. Two broken round-trips:

- Power-on read: `cmos[0x32] == 0` -> `enc(0x20)` -- `bin_to_bcd(32)`
  = **0x32** in BCD mode ("century 32"), `32` in binary mode
  ("century 32"). Correct: index 0x32 is ordinary CMOS RAM like
  0x0E..=0x31 -- DM conversion applies to the ten calendar
  registers only, so the image reads verbatim (0x20 both modes).
- Guest write: `out 0x71, 0x19` (BCD century 19) stores 0x19 raw;
  BCD read returns `bin_to_bcd(25)` = **0x25** -- write 19, read 25.

Calendar registers do not have this defect (write path decodes via
`dec`, read path encodes via `enc` -- consistent); century is the
sole double-encode -- the fix is to let 0x32 fall through to the
verbatim `_` CMOS arm on read like it already does on write.
Defect pin:
`defect_m_w12pr_rev2_rtc_century_double_encode`.

### F-W12PR-REV-3 (m) -- PIT BCD decode skipped on the lo-only / hi-only write arms

`pit.rs:216-240`: `bcd16` is applied only inside the `_` (ACCESS_LO_HI)
arm (:229). The `ACCESS_LO` arm stores `c.reload = v` raw (:218) and
`ACCESS_HI` stores `c.reload = v << 8` raw (:222) -- a BCD-mode
channel programmed lobyte-only or hibyte-only gets its raw byte(s)
as the binary reload. Silicon decodes BCD per the command's BCD bit
for *every* access mode (`out 0x43, 0x71` = ch1 + lobyte-only +
mode 2 + BCD is a legal word). Doc S1's blanket claim ("lo/hi
flip-flop and BCD decode") and S6's named bounds do not carve this
out. A guest programming BCD lo-only gets `0x99` = 153 counts where
HW runs 99. Defect pin:
`defect_m_w12pr_rev3_pit_bcd_skipped_on_single_byte_arms`.

### F-W12PR-REV-4 (m) -- PIT `count_latch` never releases for lo-only/hi-only channels: first latched image served forever

`pit.rs:271-280`: the release arm that clears `count_latch` after
both image bytes are served lives only in the `_` (ACCESS_LO_HI)
branch -- `ACCESS_LO | ACCESS_HI => {}` explicitly never clears it.
After any latch command (access-0 `0x43` write, or a read-back
command masked onto the channel), a LO- or HI-access channel serves
the frozen byte on **every** `in 0x4x` for the rest of its life --
the live count is never served again until re-arm. HW unlatches
after the programmed read-back byte count (one byte for LO/HI).
Guest-visible: `pit_calibrate_tsc`-style polls on a LO/HI channel
read a stale constant. Defect pin:
`defect_m_w12pr_rev4_pit_lohi_latch_never_releases`.

### F-W12PR-REV-5 (m) -- PIT oneshot count freezes at expiry instead of wrapping to 0xFFFF

`pit.rs:313-322`: the oneshot arm's expiry path latches `fired`,
raises `out`, counts the edge -- and drops the residual `t` entirely
without touching `c.count`. The running count stays at its
pre-expiry value (e.g. reload 100, advance 150: count remains 100 --
not 0, not wrapped) and every later advance is a no-op once
`fired`. Silicon mode 0 continues: at expiry OUT rises **and** the
counter wraps to 0xFFFF and keeps decrementing (post-expiry
read-back walks `0xFFFF` down). Guest-visible: any post-expiry
`in 0x4x` returns the stale pre-expiry count on this model where
silicon returns the wrapped-down image. Read-back fidelity defect.
Defect pin:
`defect_m_w12pr_rev5_pit_oneshot_count_frozen_at_expiry`.

### F-W12PR-REV-6 (n) -- PIT arm/edge fidelity cluster

- `write_mode` (:187-198) clears `loaded`, zeroes `count`, drops
  both latches. A control word on real silicon does **not** stop or
  clear the counter -- the channel keeps decrementing the old count
  in the new mode until the new reload lands (OUT takes its new
  initial state immediately). Here the channel freezes (`advance`
  skips `!loaded`) and reads return 0. Transient -- guests reload
  immediately -- but observable through read-back.
- Mode-3 OUT toggles once per period wrap (:307), giving a square
  wave of period 2N (N high, N low) -- silicon mode 3 runs high for
  N/2 and low for N/2: period N, OUT transition rate 2/N. The
  returned edge census stays correct only because `advance` counts
  wraps rather than OUT transitions; `status_byte` bit7 (and
  `out()`) expose the half-rate image, and odd-N asymmetry is
  unmodeled.
- `Pit::write_gate` (:286-288) is dead on the leg surface -- `0x61`
  dispatches to `pit2.write_gate`, never the model's; consistent
  with the tied-high ch0/ch1 convention, but the dead surface is
  unnamed.
Defect pin: `defect_n_w12pr_rev6_pit_arm_edge_fidelity`.

### F-W12PR-REV-7 (n) -- RTC fidelity cluster

- UF/UIE compress: `whole > 0` produces `reg_c |= REGC_UF` and at
  most **one** `fires += 1` per `advance` (:316-321) regardless of
  how many second boundaries `whole` crossed -- N elapsed seconds
  yield one UF fire where silicon pulses per second. (Adjacent to
  the named exit-quantum bound but not itself named.)
- Calendar writes clamp: `dec(v).min(59)`, `.clamp(1, 7)`, `.clamp(1,
  31)`, `.clamp(1, 12)` (:192-208) where silicon stores the raw
  field verbatim (garbage-in stays garbage until read). Safer than
  silicon; also not identical to silicon -- and unnamed.
- RegA DV bits (6:4) stored but inert -- the divider runs
  unconditionally and UIP is synthesized from `sec_ticks` (:253); a
  guest programming DV=000 (reset/halt) still gets ticking and
  periodic fires. Unnamed.
Defect pin: `defect_n_w12pr_rev7_rtc_fidelity_cluster`.

### F-W12PR-REV-8 (n) -- ch2 read-back command latches the dead model channel while `0x42` serves Pit2 live

`0x43` write dispatch sends `cmd_channel(p1) == 2` command bytes to
`pit2.write_mode()` and everything else -- including read-back
commands (channel field 3) -- to the model. A ch2-masked read-back
(`0xE8`-class) latches the model's **inert** ch2 (it never counts --
ch2 mode/data ports never reach it) while `in 0x42` still serves
`pit2.read()`'s live count: the latch/status-first semantic the
guest just asked for is silently dropped -- no status byte, no
frozen image. `Pit2` has no status-latch surface at all
(consumer.rs:341-344 -- `write_mode()` takes no argument). Direct
consequence of the named split-ownership bound; the read-back edge
of that split is itself unnamed. Defect pin:
`defect_n_w12pr_rev8_ch2_readback_split_ownership`.

### F-W12PR-REV-9 (n) -- TRACK-U row text says "10 tests"; the pin file has 12 `#[test]` fns

Row text "(10 tests)" and "...; 10 tests" -- re-derived count at this
head is **12**. Cheap literal drift in the row's own claim (the
suite count itself -- rows 551, pins green -- is accurate).
Defect pin: `defect_n_w12pr_rev9_tracku_row_test_count`.

## Withdrawn / verified-consistent

- *Century carry at the year 99->0 wrap* (candidate: `tick_seconds`
  never bumps `cmos[0x32]`): withdrawn -- on real MC146818 silicon
  `0x32` is ordinary CMOS RAM (the BIOS-convention century byte),
  not a calendar field; the chip's year counter wraps without
  touching it. The static seeded 0x20 is faithful -- worth a doc
  line, not a defect.
- *SET keeps the periodic leg running* (candidate: SET should halt
  everything): withdrawn -- SET halts the calendar update-transfer
  only; QEMU's MC146818 keeps the divider + PIE running under SET,
  and the model matches (:310-312, the wall-clock leg alone is
  gated).
- *Non-ch2 mode bytes re-arming Pit2*: verified-consistent -- the
  new dispatch sends only `cmd_channel==2` bytes to `Pit2`, so a ch0
  mode word no longer resets Pit2's flip-flop (previously any
  `0x43` write re-armed it). Closer to silicon; pinned-consumer
  semantics preserved.
- *RegC IRQF compose-then-clear*: verified -- IRQF is the OR of the
  enabled flag sources only (:264-270), all flags clear on read;
  masked-PIE flags latch without firing (lane pin's masked-latch
  case re-checked: `reg_c & PF` lands, `fires` stays 0 under
  `!PIE`).
- *Per-second `sec_ticks` arithmetic*: `mticks`->ticks carry and
  `whole` extraction verified exact; `month_days` leap rules
  (400-year clause) byte-verified.
- *Mode 6/7 aliasing, reload-0->0x1_0000, read-back mask decode,
  `high_next` reset on mode word*: all verified exact.

## Evidence

- `cargo test --lib r_w12_pit_rtc`: **12/12 green** at `03728c7b3`.
- Full suite `cd / && RUST_MIN_STACK=16777216 cargo test --lib` from
  `/`: **7719 pass / 207 fail / 19 ignored** -- every failure is the
  sibling-lane census class (w12's own rows/span/LoC/last-mod
  literals + PoisonError cascades; isolated victims pass solo).
- `bash tools/check-abi-freeze.sh`: **PASS** (frozen surface
  identical; all 56 manifest-touching transitions
  amendment-covered).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean.
- Review pin: `kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs`
  (re-derivation pins green; the `defect_*_w12pr_rev1_*` pins are
  expected-red and assert the CORRECT state -- they flip green only
  on a corr fix with zero downstream edits).

[Written by Devin](https://app.devin.ai/sessions/eb7e0ecb3b2043698b393c2eb98c76ab)

## Corrective addendum -- corr-w12-pit-rtc (all nine closed)

The `corr/w12-pit-rtc` lane (branched off this review's head, fused
with `wave1/integration`) closes every finding above; all nine
`defect_*_w12pr_rev*` pins flip green with zero edits to the defect
tests. Dispositions:

- **F-W12PR-REV-1 (M) -- FIXED in code.** `rtc.rs`'s periodic leg
  now treats `1 << (RS-1)` divider ticks as the period (the fire
  rate `32768 >> (RS-1)` Hz is the reciprocal): RS=6 -> 1024 Hz,
  RS=11 -> 32 Hz, whole band restored. The lane pin
  `rtc_periodic_irq8_and_regc` was re-aimed at the true period
  (three quiet ~327-tick exits, the 4th fires; masked-PIE PF leg
  preserved), marker `Re-aim (corr-w12-pit-rtc)`.
- **F-W12PR-REV-2 (m) -- FIXED in code.** REG_CENTURY is plain
  CMOS RAM: seeded once at power-on and read verbatim under either
  DM; the `enc()` arm is gone.
- **F-W12PR-REV-3 (m) -- FIXED in code.** `bcd16` decode applies
  to the lobyte/hibyte reload arms too -- the BCD bit governs
  every access class.
- **F-W12PR-REV-4 (m) -- FIXED in code.** The count latch releases
  after a LO/HI channel serves its single programmed byte.
- **F-W12PR-REV-5 (m) -- FIXED in code.** Oneshot expiry wraps
  `count` to 0xFFFF and keeps decrementing; post-expiry read-back
  serves the wrapped-down image.
- **F-W12PR-REV-6 (n) -- FIXED in code.** A control word keeps the
  running count/reload (only OUT re-initializes); mode 3 OUT is
  `count > reload/2` (the N/2 flip); the dead `Pit::write_gate`
  surface was removed -- ch0/ch1 gates are tied high on the PC and
  the live ch2 gate is `consumer::Pit2`'s.
- **F-W12PR-REV-7 (n) -- FIXED.** (a) UF/UIE pulses once per
  crossed second boundary (`fires += whole`); (b) the calendar-write
  clamps and the stored-inert RegA DV bits are named bounds in
  `docs/tracku/W12_PIT_RTC.md` SS6.
- **F-W12PR-REV-8 (n) -- FIXED as doc bound.** The ch2 read-back
  edge of the split-ownership bound is named in SS6 (the model's
  inert ch2 latches while `in 0x42` serves `Pit2` live -- `Pit2`
  has no latch surface).
- **F-W12PR-REV-9 (n) -- FIXED.** The impl TRACK-U row's pin
  summary reads "12 tests".

Corr pins `kernel/tests/r01a-host/src/r_corr_w12_pit_rtc.rs`
re-derive each closure; lane doc `docs/tracku/W12_PIT_RTC_CORR.md`;
sidecar `kernel/logs/solo-integration/corr-w12-pit-rtc.cmd.txt`.
