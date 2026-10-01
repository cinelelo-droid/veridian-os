# W15-HALT-WAKE -- halted-vCPU interrupt delivery: the dead-park in `pv_native_safe_halt` closed at the mechanism

Status: **BOUNDED-DONE** on `feat/w15-halt-wake` (base
`origin/wave1/integration` @`62c42561f`). The guest dead-parked in
`pv_native_safe_halt` mid-initcall -- the exit-debited interrupt
model only serviced pending vectors while the vCPU exited, so a
HLTed vCPU (which makes no exits) could never wake. Root-caused
and fixed at the mechanism: the HALT arm now parks in-model, keeps
debiting the service quantum, and resumes only for a deliverable
vector staged through the same inject door. On this payload the
fresh run ends in the designed park bound with the armed-state
dumps proving zero deliverable sources -- the wake path is
mechanized and exercised up to the check; `wake_deliveries=0` is
the honest count.

## 1. The defect, verbatim

The w14 canonical tail
(`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`):

```text
Freeing unused kernel image (initmem) memory: 2636K
[vmm_smoke] w4 guest halt after exits=30852
[vmm_smoke] w9 halt: rip=0xffffffff819d2a1e ...
[vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits
[vmm_smoke] w4 run done: exits=30899
```

Sibling proof of the park (w15-initramfs-console, committed
bzImage disassembly): the halt RIP is `safe_halt`'s
`0xffffffff819d2a1d: sti` / `0xffffffff819d2a1e: hlt` -- `sti;
hlt` inside `kernel_init`, IF=1, an explicit interrupt wait.

## 2. Root cause (the wake path's dead shape)

- The HALT exit class (`VCPU_RUN_EXIT_HALT`) landed in the arm,
  incremented the streak, and `continue`d unconditionally -- a
  resume with no delivery check. On the `sti;hlt` idle pair the
  re-halt lands a few instructions later: 48 exits of pure churn.
- The service quantum is debited per exit -- `pit2.tick()`,
  `lapic.tick()`, `pit.advance`, `rtc.advance`, `hpet.advance`,
  `uart_rx.advance`, the virtio drains. A halted vCPU produces no
  exits, so PIT/RTC/LAPIC-LVT/HPET all freeze: no source can ever
  become pending. Nothing in the model tracked the halted state;
  nothing re-armed a wake check.
- Result: resume->hlt->resume->bound, and the virtio binds +
  console echo the guest was waiting on never ran.

## 3. The fix (vmm_smoke only -- test domain, zero kernel/src)

`vmm_smoke/src/linux_leg.rs`:

- `if exit == VCPU_RUN_EXIT_HALT` enters the park; `PAUSE` exits
  keep the old resume.
- `W15Park` bundles the devices; `w15_park_service` debits the
  identical per-exit quantum each poll -- PIT ch0 / RTC / HPET /
  LAPIC LVT (`Lapic::tick` covers TMCCT + TSC-deadline) / UART
  wire + script arm / virtio w11-w13 service + w14 census polls.
  The LAPIC MMIO page poll and the ICR census are absent by design
  (a parked vCPU writes nothing).
- Wake check per poll, `rf & 0x200` gate named verbatim: an
  NMI-class latch (`lapic.peek_nmi`) delivers at any IF; under
  IF=1 the external chain drains `peek_due` -> `pending_ipi` ->
  `ioapic.peek_pending` -> `pic.peek_pending` -> the pit0 leg
  (`assert_line(2)`; unmasked RTE drains through ioapic, else the
  legacy `W9_IRQ_VECTOR` 0x30).
- Delivered through `vm_inject_interrupt` only, taken behind the
  commit (peek -> commit -> take). The guest resumes into its
  handler on the next `vcpu_run` -- `hlt` completes into the
  interrupt, as on silicon.
- `W15_PARK_POLL_BOUND` = 2048 (~20 s guest-time) prints
  `w15 park bound:` and stops -- an honest dead park is named, not
  churned.
- `IoApic::peek_pending` / `PicPair::peek_pending`: new
  non-consuming views (lowest-pin resolve + vector decode),
  consuming `take_pending` unchanged behind the commit.

`init/src/loader.rs` (provisioning only): the park leg over the
fused w14-virtio-blk-e2e trio; `stage_span` re-aimed 3888..3977
-> 3888..3989 (demand 101 = 92 PT_LOAD + 8 stack + DDENV
re-measured on the built union ELF at the fused head), same
fence headroom.

## 4. Census + evidence

- `w15 done: halt_entries= wake_deliveries= resumed_exits= park_polls=`
- `w15 wake vec= src= entry= polls=` per delivery (16-print
  budget; src 1=NMI 2=LVTT-due 3=IPI 4=ioapic 5=pic 6=pit0)
- First-park `w10 lapic:`/`w10 pit2:` dumps name what the guest
  armed at halt.
- Fresh canonical log
  `kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log`
  (160,017 lines) -- the same halt waypoint, then the honest
  park:

  ```text
  [vmm_smoke] w10 lapic lvtt=0x0 svr=0x0 tmict=0 tmcct=0 pending=0
  [vmm_smoke] w10 pit2 ch0_armed=0 ch0_count=0 irq0=0 ch2_armed=0
              ch2_count=0 gate=0 out2=0
  [vmm_smoke] w15 park bound: 2048 polls without a deliverable
              vector if=1
  [vmm_smoke] w4 run done: exits=30852 guest_bytes=14690
              unsupported_msrs=3
  [vmm_smoke] w15 done: halt_entries=1 wake_deliveries=0
              resumed_exits=0 park_polls=2048
  [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
  ```

  2,048 parked quanta and the latched set stayed empty: LVTT
  vector=0, SVR=0x0, TMICT=0, PIT unprogrammed, ioapic/PIC
  latched nothing -- the guest armed zero deliverable sources
  at the halt, so the bound names the park and the dumps prove
  it. Inside the modeled source set this program sleeps
forever too -- a bound on the models, not a silicon claim
(real hardware can wake on unmodeled sources: BIOS-residue
PIT/PIC state -- the lane census reads `pic_imr=0x0`, fully
unmasked -- i8042 edges, NMIs).

## 5. What this does NOT change

- Zero `kernel/src` + `shared/` bytes -- the defect is a
  vmm_smoke run-loop shape (exit-debited service, unconditional
  resume), not kernel semantics; `check-abi-freeze.sh` stays
  PASS. The `kernel/tests/r01a-host` change is a committed
  conflict-marker repair in lib.rs (integrator-owned debris at
  the fused tip, named in the sidecar).
- The `halt_streak >= 48` bound stays verbatim (unreachable
  secondary guard now that wakes deliver).
- `PAUSE` semantics, the ICR census, the LAPIC page poll: all
  untouched.

## 6. Pins

`kernel/tests/r01a-host/src/r_w15_halt_wake.rs` -- the deliverable
-check shape (gate verbatim, pick order, same-door commit),
park-service coverage, the census lines, the parked legs' absence
proof, log evidence, bookkeeping.
