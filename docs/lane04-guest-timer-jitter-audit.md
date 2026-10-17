# Lane04: Guest Timer Jitter Audit — the guest tick only advances on hlt-wake

Audit of the guest-visible clock in the hypervisor Linux runs
(`hypervisor-linux-smoke` payloads), both backends — SVM (proven on
WSL2-KVM) and VMX (mechanical parity, untested on this AMD host).

## The mechanism, precisely

The guest programs PIT channel 0 once during early boot:

```
[PIT] ch0 programmed reload=0x2e9c        # 0x2e9c = 11932 → ~100 Hz (CONFIG_HZ=100)
```

and thereafter runs on the `jiffies` clocksource (`clocksource:
refined-jiffies` → `clocksource: jiffies`; `tsc-early` registers too
but the printk timestamps track jiffies). The emulated PIC tracks only
`pic1_mask`/`pic1_base` — there is **no IRR/ISR model, no timer
accumulator, and no periodic IRQ source anywhere in the exit loop**.

The *only* place IRQ0 is ever injected is the HLT-exit handler
("hlt-wake"):

* SVM (`kernel/src/arch/x86_64/svm.rs`, `SVM_EXIT_HLT` arm): if the
  guest is interruptible (`RFLAGS.IF`), IRQ0 is unmasked, and
  `pit_ch0_programmed` latched, `EVENTINJ` is written with vector
  `pic1_base+0` and the guest resumes at `nrip`. Priority is
  IRQ3-first (COM2 interactive traffic) then IRQ0.
* VMX (same contract, this lane's parity work): the HLT arm sets
  `timer_wake_pending`, and the Resume-boundary injector offers IRQ0
  as the lowest-priority `VM_ENTRY_INTR_INFO` candidate — losing to
  any UART injection that lands at the same entry, exactly as SVM's
  next-boundary UART write overwrites the hlt EVENTINJ. One VMX-only
  edge: an entry interruptibility shadow (`STI; HLT` — blocking-by-STI
  survives to the `hlt` exit) makes the candidate undeliverable that
  boundary and it is consumed, so the tick is *lost* — the guest still
  resumes correctly, it just ages one tick slower. Rare; both losses
  fold into the same "jiffies under-run" divergence rather than a hang.

So the guest's tick advances **once per guest `hlt` with a wake
source**, not per wall-clock time:

```
guest jiffies ≈ count of hlt exits where IF=1 && IRQ0 unmasked
              (minus the ones COM2 traffic or UART THRI stole)
```

Each injection delivers exactly *one* timer tick — there is no way to
deliver "N missed ticks" because there is no elapsed-time accounting
to miss. The exit loop has no periodic wake of its own: exits only
happen when the guest does something interceptable.

## Observable consequences

1. **Jiffies run slow and jitter-coupled to the exit rate.** An idle
   guest burns exits at the nested-virt hlt round-trip rate (~1k
   exits/s measured on WSL2-KVM) → jiffies advance at roughly that
   rate, *not* at the programmed 100 Hz. A *busy* guest never hlt's →
   jiffies freeze entirely while it computes: scheduling quanta,
   RCU grace periods, `msleep`, and poll timeouts all stretch to
   arbitrary multiples of guest-visible time.
2. **Timers still *work* — they just fire late.** Because every hlt
   re-arms an IRQ0 wake, a guest blocked in `schedule()`/`hlt` does
   eventually tick and notice expiry. The interactive BusyBox session
   is usable because its actual I/O wake source is IRQ3 (COM2), which
   doesn't depend on the tick at all.
3. **`u64` exit counters are the hypervisor's only clock.** The whole
   run contract (graces, session quiet/max bounds, payload-done drain)
   is already exit-budgeted rather than wall-budgeted — consistent
   with the guest's own time being exit-coupled, but it means the
   session-idle bound (~150k exits ≈ 2.5 min measured) drifts with
   host speed exactly like jiffies do.

## Why a "simple" periodic IRQ0 injection is not simple

Wiring `EVENTINJ`/`VM_ENTRY_INTR_INFO` with IRQ0 at every Nth entry
boundary is mechanically ~15 lines — but it is *wrong*, in both
directions:

* **Exit-coupled over-ticking.** At ~1k exits/s, every-entry or
  every-10th-entry injection drives jiffies at 1–10 kHz — 10–100×
  over-clocked. `msleep(100)` would return in ~1 ms of host time;
  timeouts collapse; the guest races through waits it should sit in.
  Slowing it by a fixed divisor still couples guest time to exit
  rate, which itself varies with guest behaviour (idle vs. boot).
* **Coalesced-edge semantics don't exist in the PIC model.** Real
  timer IRQs are edge/level pulses latched into IRR; a blocked guest
  (IF=0, masked, interruptibility shadow) *accumulates* pending ticks
  and catches up when it unblocks. Our PIC stub has mask+base only —
  an injection attempted while undeliverable is silently dropped (the
  level-latch discipline suppresses re-tries that aren't edges), so
  periodic injection *loses* ticks exactly when the guest is busiest:
  the starvation gets *worse*, not better, without an IRR model.

A correct fix needs the two pieces the model deliberately doesn't
have:

1. **A wall-clock reference the exit loop can read.** `rdtsc` is
   available in the exit path, but converting TSC cycles → PIT ticks
   needs calibrated TSC Hz. The kernel has that machinery
   (`calibrate_invariant_tsc_against_hpet` in `smp.rs`) but it is not
   plumbed into the hypervisor state — plumbing it is a real change,
   not a wire.
2. **A timer accumulator / IRR latch.** On each VMRUN/Resume boundary:
   `ticks_due = (now - epoch) * tick_hz / tsc_hz`; inject at most one
   IRQ0 when `ticks_due > 0` and deliverable, decrement on delivery,
   and let it accumulate (bounded) while blocked — that *is* a minimal
   PIT device (~100+ lines with the deliverability edges), not a wire.

## What was done here

* VMX gained the *same* hlt-wake model SVM has (IRQ3 priority, then
  IRQ0 with `pit_ch0_programmed` tracking) — parity, not an upgrade.
* No periodic injection was wired: it would change guest timekeeping
  semantics in ways that fail both directions and can't be validated
  on this AMD host.
* Recommendation for a follow-up: implement the accumulator-PIT
  against host TSC (calibrated once at hypervisor init), shared by
  both backends, with the IRR latch — that is the only version that
  actually fixes scheduling starvation rather than trading it for
  over-ticking.

# Implementation (shipped in `db89a05` + follow-up)

Exactly the recommended design landed; this section records what was
built, what the live run then exposed, and the evidence.

## `PitAccum` — shared, host-testable (`kernel/src/arch/x86_64/pit_accum.rs`)

* `tsc_hz` published once at guest launch by
  `detect_or_calibrate_tsc_hz()` (freestanding-only): CPUID leaf
  0x15/0x16 first, host PIT channel-2 one-shot measurement as
  fallback. `None` → backends keep the legacy one-tick-per-hlt wake.
* `arm_reload(reload, now)` on every completed channel-0 lo/hi write;
  reload 0 folds to 0x10000. A reprogram restarts the epoch/frac and
  drops owed ticks — matching real counter-restart semantics.
* `advance(now_tsc)` takes an *absolute* timestamp and folds elapsed
  cycles into ticks via a u128 fixed-point remainder — sub-tick
  accuracy is preserved across exits. Backward TSC reads are no-ops.
* IRR latch: `note_inject` marks one IRQ0 in-service; only PIC EOI
  (`note_eoi`) releases it. Ticks owed while the latch is held or the
  guest undeliverable accrue into `pending` (bounded at 256; excess
  lands in `lost_overflow`) — coalescing, not queue-bombing.
* Called once per VMRUN/Resume boundary and inside the bounded hlt
  wait (`hlt_wait_cycles`/`hlt_wake_decision` are shared too).

## Backend wiring

* SVM: `SvmLinuxGuest.pit`; arm in the PIO ch0 path, `note_eoi` in the
  PIC EOI path, `advance` at the top of the exit loop, injection in
  `maybe_inject_pit_irq` (vector `pic1_base+0`).
* VMX: `VmxHost.pit` (in `BSP_HOST`); same arm/EOI/advance contract;
  injection in `maybe_inject_uart_irqs_vmx` via `VM_ENTRY_INTR_INFO`,
  which is also cleared when nothing injects (stale-valid-bit fix).
* **UART starve-break (`pit_deferred`)**: UART IRQs keep priority at a
  same-boundary collision — but a continuously-asserted UART source
  (IER.THRI level-pending once the guest tty arms TX interrupts) would
  otherwise claim *every* boundary and freeze jiffies. If an
  injectable tick loses a collision, `pit_deferred` gives it first
  slot at the next boundary; if it still can't go, the UARTs fall
  back. Bound: one boundary.
* Post-init/userspace grace exits raised 16k→96k / 40k→120k: exit
  budgets buy less guest progress once the timer is real (delay and
  probe loops calibrated against a truthful clock take the wall time
  they actually need).
* Evidence-only diagnostics kept: an 8192-exit `[SVM][PIT-DBG]`
  sampler (armed/pending/in_service/lost/mask/IF/last PIO port) and a
  per-inject line — they attribute any silent window to exactly one
  gate from the serial log alone.

## Two runtime discoveries the audit didn't predict

1. **The guest drives channel 0 in *oneshot* clockevent mode, not
   periodic.** The serial log shows `reload=0x7fff` (clockevents
   max-delta programming) interleaved with varying next-event values
   (0x643..0x7fff ≈ 0.5–6.5 ms deadlines). The accumulator's
   reload-write-resets-count model happens to match oneshot semantics
   closely enough: first tick lands at the programmed deadline and the
   guest reprograms on each IRQ0. Periodic-mode drift beyond that is
   bounded by how fast the guest reprograms — acceptable, noted.
2. **The real fast-clock culprit was CPUID leaf 0x15, not the tick
   path.** The old emulation returned a *fake 1 GHz* TSC "to prevent
   calibration hangs"; RDTSC actually ticks at the host rate
   (~3.7 GHz), so the guest clocksource ran ~3.7× fast once TSC was
   selected (measured: `date` +30 s per 8.1 s host; `sleep 5` →
   1.51 s wall; watchdog eventually flagged tsc unstable).
   Both backends now report the calibrated rate: leaf 0x15 encodes
   crystal=numerator·rate (kHz-unit numerator when >4.29 GHz), leaf
   0x16 reports base MHz; VMX's max leaf was raised 0x7→0x16 to match.
   Guest now boots `tsc: Detected 3702.023 MHz TSC` — fast calibration
   lands.
3. **`initcall_blacklist=i8042_init` added to the shared cmdline.**
   With a truthful clock, the i8042 probe's real-time wait loops
   (previously 3.7× shorter in wall time under the fast clock, and
   exit-expensive under emulation) stalled the boot silently for
   minutes. The serial-console guest has no PS/2 dependency; skipping
   the initcall removes the stall entirely.

# linux-guest-preempt: bounded-cadence exits for a spinning guest

The accumulator fixed *clock rate*, but live work-session evidence
(`wsl2-kvm-work-20261016-103844`) confirmed the remaining HLT-bound
half: a guest task that pure-spins generates zero interceptable
events — `[SS] hog start 3000ms target` and `[SS] hog done` sit on
*adjacent* serial lines, then `pending=255` bursts. Ticks accrue but
can only be injected at a VM-exit boundary, so a CPU-bound guest is
never preempted.

The `linux-guest-preempt` kernel feature (opt-in, default off) closes
that gap with the mechanism real hypervisors use — a host periodic
timer + the physical-interrupt intercept:

* `prepare_vmcb_linux_guest` sets VMCB `intercept_misc1` bit 0
  (`SVM_INTERCEPT_INTR`): a *pending physical maskable interrupt*
  while the guest runs yields `#VMEXIT 0x60` instead of vectoring
  into the guest's IDT.
* `run_svm_linux_guest` arms a self-contained periodic source before
  the exit loop. This runs before `init_interrupts` — host IF down,
  LAPIC uncalibrated, 8259 still firmware-programmed — so the arm
  sequence masks the PIC (no stray 8259 vector into the pre-init
  IDT), masks+stops any firmware LVT timer state, enables the BSP
  LAPIC (SVR bit 8), calibrates against real PIT ch2 when
  `LAPIC_TICKS_10MS` is still 0, arms 10 ms periodic at vector 32,
  then raises host IF. `SvmPreemptGuard` disarms (mask timer, then
  restore IF) on every path out — including early `?` returns.
* `#VMEXIT 0x60` (`SVM_EXIT_INTR`) resumes the loop: the pending
  LAPIC tick delivers to the host IDT on resume (`timer_tick` —
  early-returns while `SCHEDULER_ACTIVE` is clear, always EOIs so
  the source repeats), and the next loop top's `pit.advance` +
  `maybe_inject_pit_irq` injects accrued guest IRQ0 at real cadence.
* New counters: `RunState.intr_exits`, `intr=` in the stopped
  report, bounded per-tick log lines.
* Without the feature an `0x60` exit still fails closed as unknown.

VMX parity is intentionally not wired: the equivalent is the VMCS
pin-based external-interrupt-exiting control plus a host source —
mechanical to write, but untestable on this AMD host (same honesty
contract as the COM2 parity note).

## Evidence (preempt run, 2026-10-16, AMD Ryzen 5 7500F WSL2-KVM)

Feature set `hypervisor-linux-smoke,linux-guest-embedded-payload,
linux-guest-96m,guest-control,linux-guest-preempt`; artifacts
`kernel/logs/lane04/wsl2-kvm-workpreempt-20261016-105106.{serial,runner,
com2-transcript}.txt`. Same 13-command COM2 work session as the
baseline.

**A/B against the HLT-bound baseline (`wsl2-kvm-work-20261016-103844`):**

| signal | baseline | preempt |
|---|---|---|
| serial events inside `hog` window | 0 (adjacent lines) | 174 IRQ0 injections, `pending≈0` |
| IRQ0 after hog | `pending=255` burst | none — cadence held throughout |
| transcript ordering | `hog done` → `sleep` | `sleep actual=2007ms` → `hog done=3001ms` |
| INTR exits (0x60) | 0 (unknown class) | `intr=634` |
| result / failure | UserspaceReached / 0x0 | same — no regression |
| workload | PASS 8/8 | PASS 8/8 |
| GCP COM1 | Ready negotiated=0x1 | Ready negotiated=0x1 |

The ordering flip is the scheduling-latency claim: with periodic
exits the guest's own scheduler preempts the spinning task, the
concurrent `nanosleep(2000)` task is scheduled *and* wakes at
~2.0 s of guest time — mid-hog. In the baseline the sleeper could
not even reach its `nanosleep` call until the hog exited.

Arm/disarm audit trail in the serial log:
`preempt: INTR intercept armed on VMCB` (prepare) →
`preempt: LAPIC periodic 10ms armed, INTR intercept on (host_if_was=false)`
+ a fresh `[SMP] LAPIC Timer calibrated: 625160` inside the run →
`preempt tick exit #1..#8` and `#500` at a *userspace* rip →
`preempt: LAPIC periodic stopped, host IF restored` → normal
`[SMP] LAPIC Timer calibrated: 624896` + `Interrupts enabled (STI)` +
`Scheduler started` — the pre-init arm borrows nothing the normal
init path can't cleanly re-establish.

## Evidence

Host tests (`kernel/tests/r01a-host`, run from `/tmp` — the repo's
`.cargo/config.toml` forces freestanding `build-std`):
14 lane04 cases green — wall-clock period math, sub-tick remainder
carry, reload-0 fold, absolute-timestamp advance, hlt wake window,
pending bound, EOI-gated coalescing, reprogram/reset, uncalibrated
degrade, next-tick deadline. Full serial suite: 1666 passed / 0 failed
/ 19 ignored.

WSL2-KVM (`tools/run-qemu-wsl2-kvm.sh`, COM2 unix-socket session into
the `linux-lane04shell` BusyBox ttyS1, feature set
`hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control`):

```
tsc: Detected 3702.023 MHz TSC          # guest fast-calibration lands
ECHO_RTT   wall=0.12s                   # shell responsive
sleep 2; sleep 2  ->  wall=4.22s        # 4 guest-s ≈ real time
sleep 5           ->  wall=5.25s        # ~1.05x incl. echo/RTT
date +%s deltas   ->  +2,+2 per sleep; 9s per 8.14s host (~1.1x incl. cmd overhead)
```

Before the CPUID fix the same session showed `date` +30 s per 8.1 s
host and `sleep 5` returning in 1.51 s — the accumulator itself was
already delivering bounded, EOI-gated ticks (`pending=256`,
`lost_overflow` growth while IF=0, in-service gating visible in the
PIT-DBG samples); it was the guest's clocksource that raced.

## Remaining gaps

* VMX path is mechanical parity — untested on this AMD host. The
  preempt mechanism's VMX twin (pin-based external-interrupt exiting
  + host source) is not wired; enabling it blind would be unverifiable.
* `linux-guest-preempt` is opt-in, not default — the default
  linux-guest feature set keeps the HLT-bound baseline semantics.
* The PIC model still has no general IRR/ISR queue — only the single
  in-service timer latch; other vectors still edge-inject per
  boundary.
* Session run bounds are still exit-counted (guest-progress proxies),
  so wall duration of a smoke run varies with host speed — unchanged
  by this fix.
* `i8042_init` blacklisting is a smoke-payload choice; a guest that
  wants PS/2 needs a real i8042 model, not just a longer grace.
