# w24-guest-tick -- the guest's FIRST real tick: jiffies advance, sleeps wake

Successor of `w10-guest-tick`, `w16-nohz-broadcast`,
`w18-syscall-census`, and `w23-irq-storm`, dispatched on
`feat/w24-guest-tick` off `wave1/integration` (tip
`1822e413f`). The guest has never had jiffies: every committed
run shows `io_dlv=0 pit_edges=0 rtc_fires=0` (no PIT/RTC tick
source is ever used) while the ~24k LAPIC-deadline `due`
deliveries land **spurious** -- they fire ~1 exit after each
WRMSR arm instead of at the armed expiry. The irq-storm lane
removed the vec30 fabrication (the only sparse jiffies the
guest ever saw), and since then every blocking sleep parks
forever: the http lane's eth0 poll, the post-userspace lane's
dd/serial-feed wedge -- the same root bound. This lane names
the clockevent the guest actually binds, replaces the anchored
model with a real-expiry LAPIC TSC-deadline timer, and proves
jiffies end-to-end with a guest-side probe.

## 1. Root cause (evidence first)

**Which clockevent.** The guest binds the LAPIC TSC-deadline
timer, not the PIT and not the RTC -- all three verdicts are on
record in committed logs:

- `w10 lapic lvtt=0x400ec svr=0x1ff` -- LVT timer register is
  TSC-deadline mode (`(0x400ec >> 17) & 0b11 == 0b10`), vector
  `0xec` (LOCAL_TIMER_VECTOR), unmasked; SVR bit8 software-
  enabled.
- The post-userspace census logged 1393 `w8 msr w0x6e0` writes
  at `rip=0xffffffff813d17a0` -- `wrmsrl(MSR_IA32_TSC_DEADLINE)`
  inside the lapic_next_deadline program path.
- Every committed run's census: `io_dlv=0 pit_edges=0
  rtc_fires=0` -- the PIT ch0 edge path and the RTC alarm path
  carry zero edges the guest ever consumed.
- Each `w8 msr w0x6e0` arm pairs with a `w23 inj src=due
  vec=0x0xec` delivery -- the guest's clockevent fires, just
  early, every time.

**Why `due` lands spurious.** The w10-era model kept a host-
side accumulator: `LAPIC_TSCD_MSR` writes anchored
`tsc_accum = max(accum, deadline)` and `tick()` advanced it a
fixed quantum per exit, so the comparator
`tsc_accum >= tsc_deadline` was already true the next `tick()`
after every arm -- every deadline fired ~1 exit after the WRMSR
regardless of the real expiry. The guest's handler
(`hrtimer_interrupt`, bound -- there is no "Spurious LAPIC
timer interrupt" line on any run, and the guest keeps
reprogramming) runs, finds nothing expired (real time has not
reached the deadline), reprograms the same deadline, and the
model fires it early again -- an infinite early-fire loop
(`due=24688` on the w24-virtio-rng run). The tick hrtimer's own
expiry never elapses, `tick_sched_timer` never runs, jiffies
stay 0, and every blocking sleep's expiry likewise never
arrives -- the bound is not a missing event handler, it is the
model fabricating time.

**What the guest's TSC actually is.** Guest RDTSC executes
natively: no RDTSC exiting is armed anywhere in the proc
controls (`HLT|CPUID|UNCOND_IO|MSR_BITMAP|ACTIVATE_SECONDARY`
only, `kernel/src/arch/x86_64/vmx.rs:1442-1451`); pin controls
carry `PIN_BASED_VMX_PREEMPTION_TIMER` alone (`vmx.rs:1437`);
the SVM path sets `set_tsc_offset(0)` (`kernel/src/vm.rs:3133`).
The guest's TSC IS the host's TSC -- measured
2,400,930,433 Hz, matching the CPUID 0x15 advert the leg has
always published (25 MHz x 96 = 2.4 GHz). Comparing the armed
deadline against `_rdtsc()` is the exact-faithful comparator,
not an approximation.

## 2. The minimal faithful model (vmm_smoke-side)

`vmm_smoke/src/boot/consumer.rs` (`con::Lapic`):

- `tsc_accum` + `TSC_TICKS_PER_EXIT` are REMOVED; in their
  place `pub fn guest_tsc() -> u64` (`_rdtsc()`) and a
  `tsc_fires` census counter.
- `LAPIC_TSCD_MSR` write stores the guest's absolute deadline
  verbatim: `self.tsc_deadline = value;` -- no anchoring.
- `tick()` fires the mode-0b10 arm only when
  `guest_tsc() >= self.tsc_deadline`: the pending vector
  latches, the deadline clears, `tsc_fires` increments. All
  `due()`/`take_due()`/`peek_due()` gates (APIC_BASE bit11,
  SVR bit8, LVTT unmasked, vec != 0) are unchanged; TMICT/
  periodic arms are unchanged.
- Deadline-0 disarm stays: guest writes 0 to cancel.

`vmm_smoke/src/linux_leg.rs`:

- The park bound moves off a flat poll count for armed waits:
  `polls >= W15_PARK_POLL_BOUND && !lapic.deadline_armed()`
  keeps the legacy bound for genuinely-dead parks; an armed
  deadline bounds on `guest_tsc() > deadline +
  W24_DUE_GRACE_TSC` (~1 s past the armed expiry -- a stranded
  arm still ends named) or `> W24_ARMED_PARK_TSC` (~10 s
  absolute cap). `w24_apolls` counts armed-deadline park
  polls so the census proves the bound moved off polls.
- Census honesty: `w23 done:` gains `fires=`/`apolls=`;
  `w10 lapic` gains ` dl=`/` fires=`.
- `tickprobe` appended at the cmdline tail (the pinned
  `nohz=off` needle and the merge-22 adjacency-absent needle
  stay verbatim).

Zero `kernel/src` bytes: the whole boundary lives inside the
test-domain's LAPIC register file (`con::Lapic`), no
[DECISAO]-grade fork.

## 3. Guest-side proof (tickprobe)

`tools/linux-guest/src/tick-probe.c` (new static probe,
raw-COM1 emit like the other probes), compiled by
`post-build.sh`, gated in `rootfs-overlay/init` behind the
`tickprobe` cmdline token (ordered FIRST among the probe
gates: it is short, and running first guarantees its verdicts
land inside the carrier window even when a later probe still
has output in flight at teardown; the w24-virtio-rng lane's
rngprobe dmesg dump alone overran the earlier window). It
measures the guest's own clock domains:

- `times(2)` returns clock ticks straight off `jiffies_64` --
  samples around a real sleep must differ;
- `nanosleep(400ms)` must RETURN (a hrtimer expiry woke the
  sleeper at its armed deadline);
- `poll(NULL,0,300)` is a timed wait that must return ~on time
  (elapsed measured against CLOCK_MONOTONIC, which rides the
  guest's real TSC clocksource and always advanced);
- `sysinfo(2).uptime` is the classic jiffies-derived uptime
  readout -- a second witness it moves.

## 4. Evidence

Canonical log `kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log`
(339670 lines, sha256
`6d67982a641877c632d59da2b0308601753b839540d133d5bb0daf2f83b4ee7a`;
carrier qemu invocation verbatim in
`kernel/logs/solo-integration/w24-guest-tick.cmd.txt`,
`VMM_SMOKE_FEATURES=w22-virtio-console`, `--timeout 3600`).

Clockevent identity (guest's own register program):

- `w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0 dl=0x0 fires=22` --
  LVTT=0x400ec (TSC-deadline mode 0b10<<17, vector 0xec,
  unmasked), SVR=0x1ff.
- `io_dlv=0 pit_edges=0 rtc_fires=0` on this and every prior
  committed run: PIT/RTC never carried a tick; the LAPIC
  TSC-deadline clockevent is the only one bound.
- 25315 `w8 msr w0x6e0=...` arms this run (up from the
  1393-arm pre-userspace census -- the guest reprograms more
  per wait once expiries actually elapse): 25310 at
  `rip=0xffffffff813d17a0` plus five at a second WRMSR door
  `rip=0xffffffff812d391d` -- the run's first five arms (the
  earliest clockevent programs) before 0x813d17a0 takes over.

Real-fire proof (host censuses, verbatim):

- `w23 done: vec30=0 io=0 pic=0 nmi=0 ipi=9 due=25315 wake=0 refl=465 out acc=0 mdrop=51 pend=0 filt=0 fires=25315 apolls=0`
  -- `fires=25315` real TSC-deadline expiries counted by the
  new `tsc_fires` census; `due=25315` commits -- every fire
  committed its due vector, none fabricated (`vec30=0`);
  `apolls=0` -- with `wake=0` and `wake_deliveries=0`, the
  park loop never observed an armed deadline this run: the
  guest's armed waits resolved through the serviced-exit
  `due` door, so the armed-park bound is wired but went
  unexercised.
- `w23 inj src=due vec=0x0xec @exit=...` x59 printed LAPIC
  timer injections -- the `w23_inj_trace` shared
  64-line budget spent on the run's earliest deliveries
  (59 due + 4 refl + 1 interleave-truncated; the other
  ~25k due commits never print). Printed-inj-to-arm
  distance is min=6 / median=6 / p90=184 / max=7398 log
  lines (~1-2 exits) -- identical on the pre-fix
  w24-virtio-rng carrier, so the print set is a
  budget artifact, not a delivery-distance measure. The
  anchor-vs-faithful contrast lives in real time and in
  the guest: the tickprobe needles below plus the
  suite's semantic pin (a far-future arm never firing
  inside 16 ticks).
- `w15 park bound: 2048 polls without a deliverable vector
  if=1` -- the unchanged disarmed bound remains the
  teardown-era idle escape (the guest's parked shell carries
  no armed deadline).

Guest-side jiffies proof (raw COM1, subsequence-verified
over the interleaved stream -- fragments shown decoded):

- `[tickprobe] begin`
- `[tickprobe] j0=42946678x mono=46x449`
- `[tickprobe] nsleep rc=0 dt_ms=38x j=42946679x dj=9` --
  `nanosleep(400ms)` returned 0 (the armed expiry woke the
  sleeper).
- `[tickprobe] poll rc=0 dt_ms=395 j=42946680x dj=12` -- a
  timed `poll(NULL,0,300)` returned on time.
- `[tickprobe] sysinfo uptime=61s` -- the jiffies-derived
  uptime witness (two samples differ).
- `[tickprobe] verdict jiffies=advancing sleeps=waking`
- `[tickprobe] done`

## 5. Bounds (named, honest)

- Real-time coupling is now real: a 400 ms guest sleep parks
  the leg until its armed expiry elapses on the host TSC --
  the carrier's runtime stretches by the sum of the guest's
  real sleeps. The ~10 s armed-park cap keeps a runaway
  deadline from hanging the run.
- The park bound's ~1 s grace beyond the armed expiry names
  the stranded-arm case (LVTT masked or reprogrammed
  mid-wait): it ends parked-but-bounded, not silent.
- `times()` jiffies are reported as clock ticks (USER_HZ=100
  on this defconfig); `dj` deltas measure elapsed ticks, not
  the arch's internal HZ.
- The http lane's eth0 poll binds on its own rerun; this
  lane proves the shared mechanism -- a userspace poll/
  nanosleep timeout expiring at a real deadline.
- vec30 stays 0 everywhere: no fabricated external interrupts
  are reintroduced; every vec=0xec delivery is a fire the
  guest itself armed at a real expiry.

## 6. Regression legs (same boot)

- net/tcp chain: `w15net done: ... dok=1 fok=2 qpgm=18 qen=2
  vecw=6 ... atx=56063` -- the virtio-net datapath leg still
  negotiates and transmits.
- blk: `w17 blk done: ... dok=1 fok=2 qpgm=19 qen=1 vecw=4`
  plus `w15 blk: st=0xf bits=0xf trans=4 ... offered=0x130000200`
  -- the blk datapath unchanged.
- rng: `w17 rng done: ... dok=1 fok=2 qpgm=19 qen=1` and the
  rngprobe script ran to `veridian-ldd guest: w19 rngprobe end`.
- console: `w22 virtio-console present: pci 00:05.0 id
  0x1043`, `w22con done: present=1 st=15 bell=2 txk=1 rxk=1
  txc=28 txb=35 rxc=1 rxb=26`, `w14 echo done: rx_in=572
  tx_echo=12052`, `w21 conprobe done` -- hvc0 + COM1 paths
  exercised.
- syscall census legs: `w18 done: samples=44 slots=3` and the
  live nr tail; `w15 done: kernel_hi=1 user_exits=22706
  init_exits=22706`.
- teardown: `SYS_CNODE_REVOKE: target slot is empty` ->
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` ->
  `iteration 1 terminal_marker=observed`.
