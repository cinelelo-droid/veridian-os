# w25-rtc-wallclock -- guest wall clock via the RTC proved e2e

Successor lane dispatched on `feat/w25-rtc-wallclock` off
`wave1/integration` (tip `d3b43f0d6`). Goal: prove the guest's
wall clock composes end to end -- reads of the MC146818 RTC
through the CMOS index/data door (0x70 index, 0x71 data) reach
the model's register file, the served calendar decodes to a
real wall time, and the guest's own cross-check lines it up
with uptime/jiffies. Jiffies were already proven (the LAPIC
TSC-deadline tick); WALL CLOCK was never exercised -- every
door hit fired as a raw `[HYP]` exit with no decode and no
census. All work is vmm_smoke + tools-side; zero kernel/src +
shared bytes.

## Measurement first: what the 0x70/0x71 window does today

Two answers, both proven by the baseline carrier on the merge
tip (`baseline-pre-census.host-smp1-m768.log` -- same persona,
merge-tip leg):

**The IO door exists and is already exercised.** The kernel's
`rtc_cmos` boot probe (`CMOS_READ(RTC_SECONDS)` etc. at
`rip=0xffffffff8104faf6/faf8`) hits ports 0x70/0x71 dozens of
times at boot -- the baseline log shows them verbatim as raw
exits:

```
[HYP] VM-exit reason=0x1e qual=0x700040 rip=0xffffffff8104faf6 -> stop
[HYP] VM-exit reason=0x1e qual=0x710048 rip=0xffffffff8104faf8 -> stop
```

`qual=0x700040` decodes as an OUT to port 0x70 (the index
select), `0x710048` as an IN byte from 0x71 (the data read).
The same probe reaches the RTC the way `hwclock --show` /
`date` does: select the register on 0x70, move a byte on 0x71.

**The rtc model was already present.** `vmm_smoke/src/boot/
rtc.rs` shipped with w12-pit-rtc: register file 0x00-0x0D +
century at 0x32, reg-A UIP asserted for the warn window only
(the last ~244 us of each emulated second, `sec_ticks >=
32760` at the 32768 Hz tick -- the ~1984 us update-transfer
cycle is not held), BCD-vs-binary decode per reg-B DM, 24/12-hour
face per reg-B bit 1, reg-C read-clears, reg-D VRT, periodic/
UIE IRQ8 behind reg-B PIE/UIE, and a declared FIXED seed epoch
(`SEED` = Thursday 2026-01-01 00:00:00 -- never host-seeded).
The 32768 Hz clock debits `RTC_MILLITICKS_PER_EXIT` = 327_680
milli-ticks (~10 ms) per serviced exit, so emulated seconds
advance with wall-rate VM service. What was missing was never
the model -- it was a decode + census + a persona that reads
it.

## Mechanism (the path the kernel actually drives)

- **Leg** (`vmm_smoke/src/linux_leg.rs`): both existing door
  arms get a census + a bounded decoded transcript
  (`W25RTC_LOG_BUDGET = 96`). Index selects print
  `w25rtc io 0x70 wr sel=<name> v=0xNN @exit=N`; data reads
  print `w25rtc io 0x71 rd reg=<name> v=0xNN` with ` uip=<b>`
  appended on reg-A reads; index/data writes get the same
  decode. The census splits data reads by the latched index:
  `uip=` (reg-A polls), `bcd=` (calendar regs 0x00-0x09 +
  century 0x32), `sts=` (B/C/D status), `ram=` (the rest).
  `drd = uip + bcd + sts + ram` holds by construction. The
  teardown tail prints
  `w25rtc done: idx= ird= drd= dwr= uip= bcd= sts= ram=`.
- **Persona** (`tools/linux-guest/src/w25-rtc-init.c`, packed
  by `pack-w25-rtc-initramfs.sh`): the `/init` of the guest
  initramfs -- `veridian-ldd guest: w25rtc req`, `ioperm` on
  0x70..0x71 (a miss parks with `w25rtc ioperm miss`), a
  bounded UIP poll on reg A (the spec-safe read point:
  calendar fields stable for the remainder of the update
  cycle), a reg-B read (DM selects BCD vs binary, 24/12 the
  hour face -- the parse follows whatever is found), the raw
  byte dump (`w25rtc regs dm= ... B=0x..`), then
  `w25rtc wall <Y-M-D H:M:S>` parsed per DM, `w25rtc date
  <Y-M-D H:M:S>` decoding the kernel's own `time(2)` -- the
  rtc_cmos `hctosys` seed if the boot probe bound it. A 1.2 s
  nanosleep straddles an emulated second boundary and the
  second wall read (`w25rtc wall2`) plus
  `w25rtc chk up=<uptime> j0=<ticks> dj=<delta> rtc_adv=<0|1>`
  cross-checks the RTC's seconds against sysinfo.uptime and
  jiffies (times(2) clock ticks).
- **stage_span re-aim** (`init/src/loader.rs`): the union ELF
  re-measured demand 133 at BOTH the merge tip and this lane's
  head -- 116 PT_LOAD pages + 16 stack + DDENV. The +3 pages
  past the declared 130 band arrived with merges after the
  last re-aim (the loader's own denial line names it, kept as
  `baseline-staging-denied.host-smp1-m768.log`); this lane's
  prints + counters add zero PT_LOAD pages. Band re-aims to
  3888..4021 inside fence 4021..4096.

## Evidence chain (canonical carrier)

`kernel/logs/w25-rtc-wallclock/carrier-release.host-smp1-m768.log`
(--cpu host --smp 1 --memory 768 --release, linux-guest-carrier,
Alpine 6.6.14-0-virt payload):

1. `w25rtc io 0x70 wr sel=...` / `w25rtc io 0x71 rd reg=...`
   -- the decoded door transcript (the kernel's own rtc_cmos
   probe first, then the persona's reads), bounded at 96 lines.
2. `veridian-ldd guest: w25rtc req` -> `w25rtc uip polls=N
   last=0x..` -> `w25rtc regs dm= ... yr=0x26 cen=0x20` ->
   `w25rtc wall 2026-01-..` (parsed per DM) -> `w25rtc date ..`
   -> `w25rtc wall2 ..` -> `w25rtc chk up= j0= dj= rtc_adv=1`
   -> `w25rtc done`.
3. `w25rtc done: idx= ird= drd= dwr= uip= bcd= sts= ram=` --
   the census names index selects, data reads, UIP polls, BCD
   fields served, status reads, RAM reads and data writes.
4. `w4 run done:` + `SYS_PROCESS_EXIT` -- bounded park, clean
   teardown.

## Honest bounds

- The epoch is a **fixed seed** (2026-01-01 00:00:00), not
  host-seeded and not wall-synced -- `w25rtc wall`/`date`
  prove the decode + tick, not host agreement.
- Periodic/alarm interrupts exist in the model behind reg-B
  PIE/UIE but the guest requests neither -- no IRQ evidence
  is claimed.
- Seconds advance ~10 ms per serviced exit
  (`RTC_MILLITICKS_PER_EXIT`), not in real time -- the
  `rtc_adv` cross-check witnesses ticking, not rate.
