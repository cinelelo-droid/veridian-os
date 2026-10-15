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
