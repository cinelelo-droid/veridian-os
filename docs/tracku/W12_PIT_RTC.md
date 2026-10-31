# W12-PIT-RTC -- guest-visible i8254 PIT + MC146818 RTC/CMOS device models in vmm_smoke: legacy timing ports decode; named bound = PIC cascade + alarm leg

Status: **BOUNDED-ADVANCED** on `feat/w12-pit-rtc`
(base `wave1/integration` @ `149f2e06b` -- the fused
w11-virtio-blk chain tip); **corrective `corr-w12-pit-rtc`
landed** -- all nine `REVIEW_W12_PIT_RTC.md` findings
(0c/1M/4m/4n) closed, see `docs/tracku/W12_PIT_RTC_CORR.md`.
This lane is the legacy-timing half
the w11 lanes left open: the two port-probed parts every PC
guest's early boot touches before the ACPI devices are even
enumerated.

## 1. What the guest now sees

The linux_leg guest's port space previously left the entire
legacy timing surface unmapped: `in/out` to the PIT's data/cmd
ports and the RTC's index/data pair fell to the generic
unhandled-port tail. Both now decode as real register files:

- **i8254 PIT** (`vmm_smoke/src/boot/pit.rs`) -- the full
  three-channel part at `0x40..=0x43`: mode-command decode at
  `0x43` (channel select, lo/hi access class, modes 0-5 with
  the silicon 6/7->2/3 aliases, access-0 count latch, channel
  field 3 = the read-back command latching count and/or status
  per the channel mask), per-channel reload latch with lo/hi
  flip-flop and BCD decode, running counts advancing on the
  leg's service quantum. Mode classes: mode 0 (oneshot expiry
  edge), mode 2 rate generator and mode 3 square wave
  (periodic -- self-reloading at wrap); modes 1/4/5 ride the
  oneshot shape (named bound -- no leg consumer programs
  them).
- **MC146818 RTC/CMOS** (`vmm_smoke/src/boot/rtc.rs`) -- the
  index/data pair at `0x70`/`0x71`: bits 6:0 select a register
  in the 128-byte file, bit 7 is the **NMI-enable flag** --
  honored by persisting it (`nmi_disabled()` reads true while
  set, like hardware). Regs 0x00-0x09 are the wall clock
  (sec/min/hour + alarm shadows, dow/dom/month/year + the
  ACPI-era century byte at 0x32); RegA carries the
  divider+rate select with a computed read-only UIP; RegB the
  SET/PIE/AIE/UIE/DM/24h control bits; RegC the read-clearing
  IRQ flag byte (IRQF composed from the enabled sources); RegD
  reports VRT. The clock advances under `!SET` with proleptic
  Gregorian rollover (leap years honored), encodes on read per
  DM (binary vs BCD) and 24h/12h (PM bit), freezes under SET.

## 2. Time source -- the Pit2-class service quantum

The harness has no wall clock in the exit loop; every timed
device debits the same convention w9/w11 established: one
serviced `SYS_VCPU_RUN` exit ~= 10 ms of guest time.

- PIT: `PIT_TICKS_PER_EXIT = 11_932` -- 10 ms at the 8254's
  1.19318 MHz input. `Pit::advance` walks each armed+loaded
  channel: periodic modes count wrap edges (self-reload + OUT
  toggle, one IRQ0 pulse per ch0 edge); oneshot modes edge once
  at expiry then latch quiet until a re-arm.
- RTC: `RTC_MILLITICKS_PER_EXIT = 327_680` -- the same 10 ms
  debited to the 32768 Hz divider input at 1/1000-tick
  resolution so the .68-tick residue accumulates honestly
  (~68 ticks recovered every 100 exits). RegA rate select
  divides the 32768 Hz input by 2^(RS-1) -- the fire period is
  `1 << (RS-1)` divider ticks, the fire rate `32768 >> (RS-1)`
  Hz (RS=6 -> 1024 Hz reset default; RS=11 -> 32 Hz) -- firing
  IRQ8 per period under PIE; each whole-second boundary under
  !SET advances the clock and pulses UF/UIE once per boundary
  crossed.

## 3. IRQ routing

- PIT ch0 edges ride IO-APIC pin 2 -- the w11 MADT type-2 ISO's
  IRQ0->GSI2 target (`PIT_IRQ0_PIN = 2`).
- RTC fires ride pin 8 (`RTC_IRQ_PIN = 8`, identity-mapped --
  no ISO override exists for IRQ8).
- Both legs assert `ioapic.assert_line(pin)` under the same
  `!hpet.legacy_irq0_claimed()` gate -- silicon disconnects
  IRQ0/IRQ8 from the legacy parts while HPET legacy-replacement
  is armed, and the w11 model's `legacy_irq0_claimed` is
  exactly that predicate. RegC flags still land regardless
  (PF/UF set hardware-true even while the pin stays masked).
- Draining is unchanged: `ioapic.take_pending()` inside the
  exits>=4 RFLAGS.IF region -> `vm_inject_interrupt` --
  the same door HPET fires ride.
- **Feeder ownership**: the w9 cadence feeder
  (`W9_IRQ_PERIOD=48`) gains a third suppression term --
  `pit.irq0_claimed()` = ch0 armed && loaded && periodic. A
  periodic arm (the clockevent program) transfers IRQ0 to the
  PIT; a mode-0 oneshot arm does NOT claim the line -- a
  oneshot cannot sustain a tick source alone, so the feeder
  keeps ticking through one.

## 4. Wiring in linux_leg

- After `pit2.tick()` the leg runs
  `pit.advance(PIT_TICKS_PER_EXIT)` and
  `rtc.advance(RTC_MILLITICKS_PER_EXIT)`, accumulating the
  w12 census and asserting the computed pin for every
  returned edge/fire.
- Port dispatch: `0x40`/`0x41` -> `pit` ch0/ch1 data; `0x43`
  decodes the command byte's channel field --
  `cmd_channel(p1) == 2` routes the mode write to the pinned
  `con::Pit2` consumer (the `pit_calibrate_tsc` semantics stay
  exactly as pinned); everything else (ch0/ch1 arms and the
  read-back command) lands on the model. `0x70`/`0x71` ->
  `rtc` index/data.
- Reads mirror: `0x40`/`0x41` serve the model's latch/live
  count; `0x42` still serves `Pit2`; `0x70` reads back the
  index latch (NMI bit included); `0x71` serves the selected
  register with RegC's read-clear semantics.
- Final census: `w12 done: pit_edges= rtc_fires=
  rtc_seconds= pit_claimed=` printed once at run end.

## 5. ACPI surface -- deliberately unchanged

No discovery table is required: the 8254 and MC146818 are
port-probed ISA legacy parts -- the guest's `i8253` clockevent
and `mc146818` RTC drivers open ports 0x40-0x43 and 0x70/0x71
unconditionally, and the w11 MADT ISO already declares the
IRQ0->GSI2 route the PIT edges ride. The HW-reduced FADT's
flags stay verbatim (the guest already boots with them);
adding a PNP `PNP0B00`-class descriptor would be discovery
window-dressing for parts the probe never consults. Consistent
with the w11 principle: tables only where a device must be
discovered.

## 6. Named bounds (honest)

- ch2 stays `con::Pit2`'s: the model's ch2 state advances for
  completeness but the leg keeps the pinned calibration
  consumer on port traffic -- split ownership, named in code.
- The W9 feeder suppression is now three terms deep
  (periodic PIT arm OR HPET leg-rt claim) -- the guest's own
  programming decides the owner; a masked RTE drops edges
  like silicon (no PIC cascade modeled).
- RTC alarm matches (AIE/AF) are stored state, never fired --
  no leg consumer programs an alarm; RegC still reports AF.
- Calendar writes **clamp** into range where silicon stores
  the byte verbatim -- sec/min `.min(59)`, dow `1..=7`, dom
  `1..=31`, month `1..=12`, hour `<=23`; a guest-programmed
  out-of-range image is unanswerable at this bound.
- RegA **DV** bits (6:4) are stored-inert -- writes land
  `reg_a = v & 0x7F` but the divider chain always runs at
  32768 Hz; the three non-run encodings are unmodeled.
- ch2 read-back stays bookkeeping-only: a read-back command
  with the ch2 mask bit set latches the model's inert ch2
  image, while `in 0x42` keeps serving the real (Pit2)
  channel's live count -- `con::Pit2` has no latch surface,
  so the latched image stays dead (split-ownership edge).
- RegA UIP approximates the real 244 us pre-second window as
  "the last 8 divider ticks of the second" -- same guest-visible
  shape at the exit quantum.
- HPET leg-rt gating suppresses BOTH device legs' pin asserts
  (silicon behavior), while flag bits still accumulate.
- The wall clock seeds a fixed deterministic date
  (2026-01-01 00:00:00 UTC) -- the model has no host wall clock.

## 7. Evidence

- The guest-side probe lines beyond the port decode stay
  **parked** -- a live clockevent switch still awaits the
  w10-guest-tick LAPIC leg; no probe line is fabricated.
- Host pins `kernel/tests/r01a-host/src/r_w12_pit_rtc.rs` --
  12 tests: command-byte channel decode + latch-vs-arm
  discrimination, ch0 mode-3 periodic edge census against the
  per-exit quantum + `irq0_claimed` feeder semantics, mode-0
  oneshot fire-once + non-claim, read-back status/count latch
  + flip-flop, ch0 edge -> IO-APIC pin-2 Inject ->
  take_pending door, RTC index/data BCD wall-clock round-trip
  + NMI-enable bit persistence, DM binary + 12h PM encodings,
  divider+periodic IRQ8 fire census + RegC IRQF-compose-then-
  clear + flag-latch-under-masked-PIE, second-boundary
  rollover + SET freeze + RegD VRT, leg wiring + module-mount
  + census-line source anchors, lane-doc contract needles,
  bookkeeping (END row + END decl + sidecar fields + TRACK-U
  census 551).
- Carrier leg `tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 512
  --release` on the /dev/kvm host -- verbatim serial log
  committed under `kernel/logs/w12-pit-rtc/` per the
  `.gitignore` lane-block convention.
- Sidecar `kernel/logs/solo-integration/w12-pit-rtc.cmd.txt`
  -- verbatim gate tails + EXPECTED-RED classification.

## 8. Expected-red classification (integrator-owned)

`r28_1`'s loader `stage_span` literal drifts if the carrier leg
measures a different ELF staging demand (the w9/w11 convention
re-aims it to the measured value in place). Sibling lanes'
TRACK-U row-census pins (every `rows, N` literal <= 550) drift
+1 under this lane's END row -- integrator-owned re-aims, same
class as every ledger append.
