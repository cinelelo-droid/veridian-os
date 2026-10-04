# REVIEW: w25-rtc-wallclock -- hostile independent re-derivation

Lane `rev-w25-rtc-wallclock` (branch `rev/w25-rtc-wallclock`).
Subject: `w25-rtc-wallclock` merged on `wave1/integration` at
`a91e1b83e` (merge parents `d3b43f0d6`/`91a24b0e6`; the impl lane
branched off `d3b43f0d6`). Doc `docs/tracku/W25_RTC_WALLCLOCK.md`
(121 lines); evidence under `kernel/logs/w25-rtc-wallclock/` --
canonical `carrier-release.host-smp1-m768.log` (sha256
`30076065ec577401d3470ab76206d98e9b23bed7ad1f08f1ec71e7f8809bb075`,
92,126 lines, `exits=15990 guest_bytes=1467`; matches the
committed `.cmd.txt` `iter1_log_sha256`),
`baseline-pre-census.host-smp1-m768.log` (92,031 lines, sha256
`47bcce88cd10838be7abe451ef538dece877a2afef06ecc894834ab33672bc45`,
has `.cmd.txt`), and `baseline-staging-denied.host-smp1-m768.log`
(227 lines, sha256
`5a388cbd6d25af188c428de7a2e08fcbb42083f5df91b6a8a5142bc0dcd543a1`,
no `.cmd.txt`). Impl pin
`kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs` (449 lines,
9 tests). Impl production delta (merge first-parent diff
`d3b43f0d6..a91e1b83e`): `init/src/loader.rs` (stage_span re-aim
only), `vmm_smoke/src/linux_leg.rs` (decode + census),
`tools/linux-guest/src/w25-rtc-init.c`,
`tools/linux-guest/pack-w25-rtc-initramfs.sh` -- zero
`kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke` sources (`vmm_smoke/src/boot/rtc.rs`
sha256 `8eea6fc8598e199ee372be80f1c6acd595fe172b906a156ab9543eeeb5608156`,
read end to end), the persona C source, the loader, and the
MC146818A/HD146818A datasheet semantics -- never the lane doc's
own narration. Every logged line quoted here was extracted from
the committed log bytes; every census figure was re-counted
from the raw `qual=`/transcript lines.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

Every substantive claim re-derives byte-exact: the "model
already present" claim is literally true (`rtc.rs` is
sha256-identical across the merge), the door-hit census
re-counts exactly (94 events = 47 index writes + 45 data reads
+ 2 data writes, splitting into uip=5 / bcd=35 / sts=5 / ram=0
against the latched index), the guest's printed wall time is
NOT fabricated (`w25rtc wall 2026-01-01 00:00:52` is the BCD
decode of the served `sec v=0x52` bytes at exit 5269, and every
`w25rtc regs` field byte-matches a verbatim transcript line),
the seed epoch is honest (fixed `SEED` = Thu 2026-01-01
00:00:00, never host-seeded -- baseline and carrier print
identical persona output because the emulation is
deterministic), and the stage_span re-aim re-derives exactly
(union ELF = 116 PT_LOAD pages + 16 stack + DDENV = demand 133
= the loader's own denial number).

The refutation pass turns up one real gap and three notes:

- **F-W25RTC-REV-1 (m)**: the UIP claim overstates spec
  coverage. The doc says UIP is "asserted per spec timing (the
  last ~244 us of each emulated second)" and the impl pin's own
  comment calls the bound "the spec's 2 ms update-in-progress
  window at 32768 Hz". The model asserts UIP only while
  `sec_ticks >= 32760` -- the last 8 of 32768 divider ticks,
  ~244 us: the spec's *warn* window. Per MC146818A/HD146818A
  Table 3 the UIP bit also covers the ~1984 us update-transfer
  cycle itself (~2228 us total, ~=73 ticks -- the value QEMU's
  mc146818rtc model uses). The model clears UIP during the very
  interval the spec keeps it high. Either the claim text must
  be corrected to warn-window-only, or the model widened to
  cover the update cycle.
- **F-W25RTC-REV-2 (n)**: the persona's 12h-face parse drops
  the meridian. `read_wall` masks `rtc_read(0x04) & 0x7f`
  (correct read-side decode) but `emit_wall` prints the hour
  bare -- under reg-B 24H=0 a 2 PM read would print "02"
  (no `PM`/`AM` qualifier, no 24h conversion). Unexercised:
  the evidence runs 24h=1 throughout.
- **F-W25RTC-REV-3 (n)**: the persona decodes the century byte
  per reg-B DM (`dec(rtc_read(0x32), binary)`) but century is
  outside DM's scope -- silicon serves it as a fixed BCD byte
  and this model serves it verbatim (`_ => self.cmos[idx]`).
  Under DM=binary mode the print would read year `3226`.
  Unexercised: the evidence runs dm=0 throughout.
- **F-W25RTC-REV-4 (n)**: `baseline-staging-denied
  .host-smp1-m768.log` is committed evidence with no `.cmd.txt`
  run header -- its sha256 cannot be cross-verified the way the
  carrier and pre-census baseline are (the F-W25PO-REV-4 class
  precedent).

## A. "The model already present" claim -- VERIFIED TRUE

The lane claims `rtc.rs` shipped with `w12-pit-rtc` and the lane
delta adds decode + census + persona only. Verified: `rtc.rs`
at the merge tip is sha256 `8eea6fc8...8156`, byte-identical to
the w12-era blob; the first-parent diff `d3b43f0d6..a91e1b83e`
touches exactly `init/src/loader.rs`, `vmm_smoke/src/linux_leg.rs`,
and the two `tools/linux-guest/` files -- zero `rtc.rs`, zero
`kernel/src`/`shared` bytes. Claim holds.

## B. Door hits -- VERIFIED EXACT

The raw `qual=` decode is correct: `0x700040` = OUT to :70
(index select), `0x710048` = IN byte from :71 (data read),
`0x710040` = OUT to :71 (data write). Rip census re-counted
from the committed log:

- kernel `rtc_cmos` rips `0xffffffff8104faf6`/`faf8`: 19
  probe pairs; `fb26`/`fb2a`: 2 write pairs (A=0x26, B=0x02)
  = 42 kernel-rip door events -- "dozens at boot" holds.
- persona rips `0x401xxx`: 10 read pairs; `0x402xxx`: 8 read
  pairs firing twice each = 26 persona reads (+26 index
  writes) = 52 events.

Total 94 door events == `idx(47) + drd(45) + dwr(2)` exactly.

## C. Census fields vs print sites -- VERIFIED EXACT

All eight counters exist in `linux_leg.rs` (`w25r_idx`, `ird`,
`drd`, `dwr`, `uip`, `bcd`, `sts`, `ram`, plus `w25r_log`
budget) and the tail print `w25rtc done: idx= ird= drd= dwr=
uip= bcd= sts= ram=` exists at the park. Canonical tail at
log :92085: `idx=47 ird=0 drd=45 dwr=2 uip=5 bcd=35 sts=5
ram=0`. Re-derived per-reg read census from transcript lines:
uip=5 (reg-A: kernel 2273/2289/4769/4773 + persona 5005),
sts=5 (reg-B 2287/4779/4785/5265 + reg-C 4783), bcd=35 (sec 9,
min 4, hr 4, dow 3, dom 4, mon 4, yr 4, cen 3), ram=0. Sums:
5+35+5+0=45=drd. The read-split needles `0x0a => uip`,
`0x00..=0x09 | 0x32 => bcd`, `0x0b..=0x0d => sts`, `_ => ram`
are present verbatim. Transcript bounded at `W25RTC_LOG_BUDGET
=96`; 94 decoded lines < 96, untruncated.

## D. UIP -- REFUTED IN PART (F-W25RTC-REV-1)

Impl: `rtc.rs` REG_A arm asserts `REGA_UIP` iff
`reg_b & REGB_SET == 0 && self.sec_ticks >= 32760` -- i.e. the
last 8 divider ticks of each emulated second, 8/32768 s =
244.14 us. That is precisely the datasheet's warn window
(244 us before the update-transfer cycle). It is NOT the whole
spec window: Table 3 keeps UIP high through the ~1984 us
update cycle as well (~2228 us total; QEMU's model uses 73
ticks). The doc's "asserted per spec timing" and the impl
pin's comment "the spec's 2 ms update-in-progress window" both
describe coverage the impl does not provide -- the pin comment
is internally inconsistent (equating ~244 us with 2 ms).
Evidence honesty: all 5 reg-A reads print `uip=0` -- the
narrow window is unobserved at ~10 ms/exit granularity, and
nothing claims otherwise.

## E. Reg-B/face semantics -- VERIFIED, all claimed bits implemented

`REGB_DM_BINARY`/`REGB_24H` present; `dec`/`enc` apply DM per
read/write of the calendar regs; 12h mode encodes `h12 |
pm<<7` and decodes symmetrically; reg-C read serves
`reg_c & 0x70` with IRQF OR'd only over *enabled* flag sources
then clears `reg_c = 0` -- the carrier's reg-C read at exit
4783 served `0x50` = PF|UF with IRQF correctly absent (B=0x02
=> PIE/AIE/UIE all off), spec-faithful. REG_D serves `0x80`
VRT verbatim. SET halts the wall update and drops the partial
second. Alarm regs (0x01/0x03/0x05) and century (0x32) are
stored verbatim via `self.cmos[]` -- the model's honest bound
(alarm bytes not DM-decoded; AIE stored, never routed) is
commented in `rtc.rs` and claimed nowhere in the doc.

## F. Guest wall print -- NOT FABRICATED (refutation target closed)

Every `w25rtc regs` field byte-matches a served transcript
value at a specific exit: `sec=0x55` re-read at the dump sweep
(5267-5297 swept `sec v=0x52`; the later `regs` dump swept
`sec v=0x55` -- two independent read sweeps 3 emulated seconds
apart, both honest). `w25rtc wall 2026-01-01 00:00:52` is the
BCD decode of the w0 sweep bytes (`sec v=0x52`, `cen v=0x20` ->
2000+26). `w25rtc wall2 00:01:08` and `w25rtc date
2026-01-01 0:01:08` agree -- `date` decodes the kernel's own
`time(2)` (the rtc_cmos hctosys seed; doc names the same-source
caveat honestly). `rtc_adv=1` = w1.sec!=w0.sec across the 1.2 s
nanosleep. `uip polls=1 last=0x26` = the persona's bounded
poll observed reg-A=0x26 uip=0. Persona prints go out COM1 via
`emit`, parks in `for(;;) pause()`.

## G. stage_span re-aim -- VERIFIED EXACT

Rebuilt `vmm_smoke` with the carrier's own recipe
(`-Tagent.ld`, `w22-virtio-console`, release): 3 PT_LOAD
segments page-spanning 93 + 12 + 11 = 116 pages; demand =
116 + 16 stack + 1 DDENV = 133 == the denied run's loader
line :217 `staging demand 133 exceeds declared span
3888..4018; denied` == the doc's "116 PT_LOAD + 16 stack +
DDENV". Band 3888..4021 inside fence 4021..4096. Exact.

## H. Baselines -- VERIFIED

`baseline-pre-census` (92,031 lines): identical 8 guest persona
lines byte-for-byte (deterministic emulation -- fixed seed, no
host clock; j0/dj differ by jiffies noise only), zero `w25rtc
io` decode lines (the decode did not exist), `w4 run done:
exits=15989` (+1 vs carrier = run noise). `baseline-staging-
denied` (227 lines): the live loader denial at :217. F-4: the
denied log lacks a committed `.cmd.txt`.

## I. Bookkeeping -- VERIFIED

TRACK-U row `| w25-rtc-wallclock |` present (:1183); lib.rs
x3 admits (MODS :12326 sorted, ROWS :13242, END decl :21539);
`.gitignore` :730 `!kernel/logs/w25-rtc-wallclock/**/*.log`
(the only negation needed -- `.cmd.txt` isn't under `*.log`);
sidecar `w25-rtc-wallclock.cmd.txt` VERDICT PASS with paired
attribution + classified expected-reds; abi-freeze pre-existing
FAIL (`lost marker: ee1cbf3a`) disclosed honestly in the
sidecar.

## Checked and waived

- `wall`/`regs` sec skew (0x52 vs 0x55): independent sweeps,
  RTC ticked between them -- honest.
- Baseline persona output identical to carrier: deterministic
  emulation (fixed SEED, never host-seeded), not fabrication.
- `exits=15989` vs `15990`: +1 run noise; `rtc_seconds=200` in
  both.
- UIP never observed high: 244 us of a ~1 s emulated second at
  ~10 ms/exit granularity; printed honestly as `uip=0`.
- `v=0xNN` doc schematic vs the emitted minimal-hex `v=0x0`:
  schematic notation, not a verbatim claim.
- `uip=` census label covers all reg-A reads (kernel config
  reads included): the doc's own definition, self-consistent.
- `bcd=` census label includes century 0x32: named explicitly
  in the doc's field list.
- Port 0x70 read-back returns the latch (`ird=0` anyway): AT
  hardware treats 0x70 as write-only -- harmless superset.
- Alarm regs / CMOS RAM served verbatim: unexercised, claimed
  nowhere.
- AIE stored-not-fired: honest `rtc.rs` bound comment, not
  claimed.
- `date`/`wall2` agreement is same-source (both trace to the
  RTC via hctosys): doc names it.
- `dj` jiffies delta vs 1.2 s nanosleep: rate unverifiable and
  unclaimed.
- `dow=4` = Thursday is the model's internal convention (DOW
  is convention-free CMOS RAM; the persona prints the raw byte,
  never a weekday name).
- `emit` dual path (COM1 primary, /dev/console fallback): only
  COM1 exercised.
- `w25rtc ioperm miss` path unexercised (ioperm succeeded).

## Findings census

| id | class | finding | defect pin |
|----|-------|---------|------------|
| F-W25RTC-REV-1 | m | UIP claim overstates spec coverage (warn-window-only impl; doc says "per spec timing", impl pin comment says "the spec's 2 ms window") | `defect_m_w25rtc_rev1_uip_spec_window_claim` |
| F-W25RTC-REV-2 | n | persona 12h-face read drops the PM meridian from output (unexercised) | `defect_n_w25rtc_rev2_persona_12h_meridian` |
| F-W25RTC-REV-3 | n | persona decodes century per-DM though silicon/model serve it fixed-BCD (unexercised) | `defect_n_w25rtc_rev3_century_dm_decode` |
| F-W25RTC-REV-4 | n | `baseline-staging-denied` lacks a committed `.cmd.txt` run header | `defect_n_w25rtc_rev4_denied_cmdtxt_missing` |

c=0 M=0 m=1 n=3 --> verdict REVISE.

## Corrective addendum (corr-w25-rtc-wallclock)

All four findings are addressed on `corr/w25-rtc-wallclock`
(branched off the `wave1/integration` tip carrying this
review's merge, `c202a613e`). Finding text above is
unchanged; the rows name where each correction landed. F-1
is a claim-text correction (zero model bytes -- the honest
warn-window bound stays), F-2/F-3 alter only unexercised
persona paths (the evidence runs `24h=1` and `dm=0`
throughout, so the emitted bytes are identical), and F-4 is
provenance bookkeeping -- no corrective carrier re-run is
owed and the committed carriers stay the runtime evidence
under the frozen pins. Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke` bytes; the `tools` delta is
exactly `tools/linux-guest/src/w25-rtc-init.c`.

| id | status | closure |
| --- | --- | --- |
| F-W25RTC-REV-1 | CLOSED | The claim-text arm: all four carrying surfaces now state warn-window-only UIP coverage -- `docs/tracku/W25_RTC_WALLCLOCK.md` ("reg-A UIP asserted for the warn window only ... the ~1984 us update-transfer cycle is not held"), `kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs` (docstring + comments; the "2 ms update-in-progress window" conflation gone), the TRACK-U `| w25-rtc-wallclock |` impl row, and the lib.rs END-decl comment. The model is untouched -- `sec_ticks >= 32760` stays. Re-derived in `corr_rev1_uip_claim_corrected` (8/32768 s = 244.14 us recomputed live vs the ~2.2 ms spec window; all four surfaces re-read overclaim-free AND naming the warn window). |
| F-W25RTC-REV-2 | CLOSED | `tools/linux-guest/src/w25-rtc-init.c`: `read_wall` captures the hour byte's bit7 meridian into `w->pm` and `emit_wall(w, h24)` appends ` AM`/` PM` only under the 12h face -- the masked decode `rtc_read(0x04) & 0x7f` stays the single calendar value, and the exercised `24h=1` output is byte-identical. Re-derived in `corr_rev2_meridian_qualified`. |
| F-W25RTC-REV-3 | CLOSED | The century byte now decodes `bcd(rtc_read(0x32))` unconditionally -- 0x32 is outside DM's scope (silicon serves it fixed-BCD; this model serves it verbatim via `self.cmos[]`), so a DM=binary print no longer reads year 3226. The exercised `dm=0` output is byte-identical. Re-derived in `corr_rev3_century_fixed_bcd`. |
| F-W25RTC-REV-4 | CLOSED | `kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.cmd.txt` committed -- a reconstructed invocation record with `iter1_log_sha256` recomputed live = the artifact sha256 `5a388cbd6d25af188c428de7a2e08fcbb42083f5df91b6a8a5142bc0dcd543a1`, the denial line + signal-15 termination verified off the log bytes, and un-derivable fields marked `unrecorded`. Re-derived in `corr_rev4_denied_cmdtxt_committed`. |

Defect pins: `defect_m_w25rtc_rev1_uip_spec_window_claim`,
`defect_n_w25rtc_rev2_persona_12h_meridian`,
`defect_n_w25rtc_rev3_century_dm_decode`, and
`defect_n_w25rtc_rev4_denied_cmdtxt_missing` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs`.
