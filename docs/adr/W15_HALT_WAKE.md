# W15-HALT-WAKE -- the dead-park wake: deliverable-interrupt delivery to a halted vCPU

Lane: `feat/w15-halt-wake` off `origin/wave1/integration`
@`62c42561f`. Evidence: canonical prior tail
`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`
(160,249 lines) and the fresh post-fix canonical
`kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log`.

## The named frontier

The w14 lane closed the USERFAULT thread-7 park; its canonical tail
then exposed the real structural defect -- the guest dead-parks in
`pv_native_safe_halt` mid-initcall:

```text
Freeing unused kernel image (initmem) memory: 2636K
[vmm_smoke] w4 guest halt after exits=30852
[vmm_smoke] w9 halt: rip=0xffffffff819d2a1e ...
[vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits
[vmm_smoke] w4 run done: exits=30899
```

The w15-initramfs-console lane's committed-bzImage disassembly bound
the halt RIP pair verbatim: `0xffffffff819d2a1d: sti` /
`0xffffffff819d2a1e: hlt` -- `sti; hlt`, the idle pair
(`safe_halt`) the `kernel_init` chain is parked on, RFLAGS.IF=1.

## Cause-class decomposition

**Who parks.** `pv_native_safe_halt`: `sti; hlt` -- a halted vCPU
makes no exits. The model debits its service quantum per exit
(`pit2.tick()` / `lapic.tick()` / pit/rtc/hpet advance / the UART
wire leg / the virtio drains all live inside the exit dispatch), so
a parked vCPU freezes every timer and wire source that could ever
produce a deliverable vector. The HALT arm then resumed
unconditionally, the guest re-halted a few instructions later, and
the 48-streak bound fired -- 1:1 hlt->resume->hlt churn with zero
delivery possible. The named blocker: an interrupt model that only
services pending vectors while the vCPU exits can never wake a
HLTed vCPU.

**Why resuming alone can never work.** A resume is only a wakeup
when a vector is deliverable at that instant -- a pending
LAPIC/PIC/IOAPIC line under RFLAGS.IF=1, or an NMI-class latch at
any IF. With the service legs frozen the latched set is empty and
stays empty: resume -> hlt -> resume -> bound. The `sti; hlt`
pair makes it worse -- halting with IF=1 is the guest's own
declaration that it is waiting for an interrupt the model could
not produce.

**The gate, verbatim.** `rf & 0x200 != 0` -- the RFLAGS.IF bit read
once per halt entry (the register is frozen while the vCPU parks).
The external-vector pick sits under it; the NMI latch bypasses it.
HLT wakes on INTR or NMI; with IF=0 only an NMI can wake it.

## Decision

`vmm_smoke/src/linux_leg.rs` -- the HALT arm parks in-model instead
of resuming blindly:

- `if exit == VCPU_RUN_EXIT_HALT` enters the park loop (`PAUSE`
  exits keep the old resume -- a pause spin is a hint, not an
  interrupt wait). Each poll debits the identical service quantum
  the serviced-exit block makes, through `w15_park_service` on a
  `W15Park` device bundle: PIT ch0 / RTC / HPET comparators / the
  LAPIC LVT (TMCCT and TSC-deadline both inside `Lapic::tick`),
  the UART wire leg and its scripted-input arm, and the virtio
  drains (w11/w12/w13 service + the w14 census polls). Two legs
  intentionally absent: the LAPIC MMIO page poll (a parked vCPU
  writes no registers -- the file's copy is already the guest's
  program) and the ICR census (its tally can only change on a
  guest write).
- The park leaves only when a **deliverable** vector exists. Pick
  order mirrors the serviced-exit chain: `lapic.peek_nmi` at any
  IF; then under IF=1 `lapic.peek_due` -> `lapic.pending_ipi` ->
  `ioapic.peek_pending` -> `pic.peek_pending` -> the armed pit0
  leg (an unmasked RTE drains through the ioapic; anything else
  falls back to the legacy `W9_IRQ_VECTOR` = 0x30). PIC gets its
  own pick slot in the park rather than piggybacking the ioapic
  drain -- the park polls serially, so the slightly fairer shape
  costs nothing and keeps the drain semantics readable.
- The staged vector enters through the same door:
  `vm_inject_interrupt`, taken only behind a committed call
  (peek -> commit -> take -- the consume-after-commit rule). The
  guest resumes into its handler on the next `vcpu_run`, a halted
  core completing `hlt` into the interrupt the way silicon does.
- The bound is honest, not hidden: `W15_PARK_POLL_BOUND` = 2048
  polls (~20 s of guest-time at the ~10 ms quantum) with no
  deliverable vector prints `w15 park bound:` and stops -- a real
  dead park (nothing armed, or IF=0 with no NMI-class latch) is
  named, not churned into exits.
- Two new non-consuming views so the wake check never drops a
  latched pin: `IoApic::peek_pending` and `PicPair::peek_pending`
  (same lowest-pin resolution and vector decode as
  `take_pending`; the consume still happens behind the commit).
- `init/src/loader.rs` carries the lane's provisioning re-aim:
  the park leg over the fused w14-virtio-blk-e2e trio grew the
  union ELF, so the vmm_smoke `stage_span` moves 3888..3977 ->
  3888..3989 (demand 101 = 92 PT_LOAD + 8 stack + DDENV,
  re-measured on the built union ELF at the fused head), inside
  the same SPAWN_POOL fence headroom.

## Census

`w15 done: halt_entries= wake_deliveries= resumed_exits= park_polls=`
-- plus `w15 wake vec= src= entry= polls=` per delivered wake
(16-print budget, src: 1=NMI 2=LVTT-due 3=IPI 4=ioapic 5=pic
6=pit0-legacy) and the first-park `w10 lapic:`/`w10 pit2:` dumps
naming which sources the guest armed at the halt.

## Outcome (fresh canonical log)

`kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log`
(160,017 lines) -- the guest reaches the identical halt waypoint
and the park now answers the wake question with evidence instead
of churn:

```text
Freeing unused kernel image (initmem) memory: 2636K
[vmm_smoke] w4 guest halt after exits=30852
[vmm_smoke] w9 halt: rip=0xffffffff819d2a1f ... rflags=0x246 if=1
[vmm_smoke] w10 lapic lvtt=0x0 svr=0x0 tmict=0 tmcct=0 pending=0
[vmm_smoke] w10 pit2 ch0_armed=0 ch0_count=0 irq0=0 ch2_armed=0
            ch2_count=0 gate=0 out2=0
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector
            if=1
[vmm_smoke] w4 run done: exits=30852 guest_bytes=14690
            unsupported_msrs=3
[vmm_smoke] w15 done: halt_entries=1 wake_deliveries=0
            resumed_exits=0 park_polls=2048
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

The parked leg debited 2,048 service quanta (~20 s guest-time)
and the latched set stayed empty on every one: the guest armed
**zero** deliverable sources at the halt -- LVTT vector=0
(TSC-deadline wrote 0x6e0 once early but the timer never got a
vector), SVR=0x0, TMICT=0, PIT ch0 unprogrammed, ioapic/PIC
latched nothing. Inside the modeled source set this program
dead-parks too: `sti;hlt` with no armed modeled source sleeps
forever. That is a bound on the models, not a silicon
claim -- real hardware can wake a `sti;hlt` on sources this
lane does not model (BIOS-residue PIT/PIC state -- the lane
census reads `pic_imr=0x0`, fully unmasked -- i8042 edges,
NMIs off-platform). The bound names it
verbatim, the armed-state dumps show why, and the run still
closes by the designed path (`w4 run done` -> the runner's
terminal marker). `wake_deliveries=0` is the honest count -- no
fabricated delivery.

## Parked items

- The LAPIC program is never written by this payload at the park
  -- no xAPIC MMIO program reached the file's page mirror and no
  x2APIC window MSR appears in the `w8 msr` stream (the
  TSC_DEADLINE write is the only timer-adjacent MSR). The next
  honest frontier is the guest's LAPIC/timer programming path
  itself; if a later lane arms any source (x2APIC window,
  local-timer setup, a virtio bind), this mechanism delivers it.
- The IF=0-only-NMI wake class is implemented (the NMI latch is
  not IF-masked) but unexercised by this payload -- the guest
  halts with IF=1, so the external path is what the carrier
  observes.
- The direct-`0x30` pit0 legacy arm is reachable only while the
  pin-2 RTE is masked/unprogrammed -- the guest on this payload
  routes its timers through the ioapic, so the arm is carried,
  not exercised.
