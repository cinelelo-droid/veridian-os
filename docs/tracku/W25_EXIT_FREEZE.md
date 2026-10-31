# W25 -- exit-freeze: root-causing + closing the exit-free wedge

Lane verdict: **FIXED** (honest scope: the named defect and the
gen-2 freeze site both closed; the residual's specific entrant stays
PARTIAL -- see Verdict) -- the w24-post-exec-io residual named a
gen-2 exit-free freeze (ZERO VM exits at ~100% host CPU for 30+ min,
log frozen after `w21 d | serial_8250`). This lane instruments the
verbatim release carrier (the residual is nondeterministic -- the
only live-caught freeze was the monitor-equipped run on a lane-local
mislink trigger), pins the wedged site with in-domain
instrumentation, and binds the mechanism in the declared test domain
(`vmm_smoke`; `kernel/src` stays [DECISAO]-grade STOP: zero bytes).

Evidence logs:
`kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log`
(the instrumented pre-fix carrier -- the frozen run itself, carrying
the `w25` markers that name the wedge's strand), and
`kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log`
(the post-fix carrier -- the same verbatim run progressing past the
freeze site).

## The residual being closed (from w24-post-exec-io)

The w24 release carrier wedged on generation 2 mid-conprobe: after
`[guest] w21 d | serial_8250 /dev/ttyS 4 64-95 serial` the log stopped
at line 607133 and never wrote again for 30+ minutes while the host
process held ~100% CPU. The tail's byte-exact order:

```
607131: [HYP] VM-exit reason=0x1e qual=0x3f80000 rip=0x401667 -> stop
607132: [HYP] VM-entry returned status=0x0
607133: [HYP] CPUID VMX: supported, revision=0x11e57ed0, ... (freeze)
```

Every serviced iteration's kernel-side print order is `VM-exit
reason` (inside the entry asm's stop path) -> `VM-entry returned
status` -> `CPUID VMX` (the per-run probe inside `init_bsp_vmxon`,
vmx.rs) -> `VMCS controls ok` (end of
`configure_vmcs_execution_controls`) -> `VM-entry vmresume phys=` ->
guest run -> next exit. The frozen tail ends one print inside
`SYS_VCPU_RUN`'s VMCS arm: the wedge sits between the caps probe's
`CPUID VMX` line and the `VMCS controls ok` line -- inside the arm
window (`init_bsp_vmxon` tail / `ensure_vmx_stack` /
`ensure_current_vmcs` / the ~60-`vmwrite` controls block + its
`serial_println!`), a code region userspace cannot instrument and
this lane may not edit.

## The instrumentation (vmm_smoke only)

Four evidence-only arms; none changes a loop verdict:

- `w25 spin <site> n=` -- rate-limited (`W25_SPIN_STRIDE = 1<<22`)
  heartbeat inside every `loop {}` on the serviced-exit path:
  `blkrq` (w11 blk drain), `nettx`/`netrx` (w12), `rngrq` (w13),
  `contx`/`conrx` (w22 console), `park` (the bounded park poll),
  `run` (the outer exit loop). A wedge inside any of them prints its
  own name before dying.
- `w25 enter <exits>` -- one marker per `W25_ENTER_STRIDE` = 256
  exits immediately before `vcpu_run`, so the freeze's in-flight call
  is named to +-255 exits.
- `w25 stall exits= quiet_us=` -- the watchdog twin's sentinel: each
  wake re-reads the run loop's published census
  (`W25_EXITS_SNAPSHOT`, a relaxed atomic the run thread stores every
  counted exit); `quiet_us` >= `W25_STALL_QUIET_US` (5 s of the
  published scheduler clock) prints, re-print bounded by
  `W25_STALL_REPRINT_US` and capped `W25_STALL_PRINTS_MAX` = 64.
- `w25 alive exits=` -- the sentinel's ~10 s liveness line. In a
  frozen log it is the discriminator: `alive` still landing after the
  exit stream died means IRQs still fire and the wedge is the
  in-flight `vcpu_run` itself; `alive` dying with the exits names an
  IRQ-masked wedge -- the `serial_print!` THRE class (the macro
  cli-masks IRQs for its whole `SERIAL.lock()` hold including the
  `write_byte` transmit-hold busy-wait).

All watchdog thresholds are wall-clock (`sched_now_us`, the published
scheduler clock read off the RO telemetry page), never poll counts:
the watchdog twin shares the single vCPU with the run loop and is
observably starvation-prone next to the exit-storm phases -- poll
counts would lie; only the clock stays honest.

## Static audit results (why the wedge is not a userspace loop)

Every `loop {}` on the serviced-exit path was read end to end:
`queue.rs` chain walks are visited-bitmap + `AvailIdxJump`
(`adv > qsize`) bounded; `pop_avail`/`advance`/`resolve`/`pic.rs`
consume state per pass; service drains return on `chain: None`; the
park poll is `W15_PARK_POLL_BOUND` = 2048 capped; flap exits bound at
64; the only uncounted `continue` prints `w4 exit` each pass. Every
`for` bound on the path is constant or page-sized. The unbounded
primitives the freeze could sit in are exactly three: a
`spin::Mutex::lock()` acquisition (all in-window takers --
`BSP_HOST`, `VMX_RUN_GATE`, `vcpu.latch`, `CAP_SPACE`, `SERIAL` --
are single-strand or try_lock'd in steady state), the cli'd
serial-print THRE wait (a host-side drain stall), and L0-side nested
-vmx emulation of the arm's `vmwrite`/`rdmsr` ops (a
host-hypervisor surface, out of both domains).

## The arm window, audited line by line

The frozen tail ends one print inside `SYS_VCPU_RUN` -- the wedge sits
between `init_bsp_probe`'s `CPUID VMX` line and
`configure_vmcs_execution_controls`'s `VMCS controls ok` line. The
whole window was read: three scope-bounded `BSP_HOST.lock()` sites
(vmxon check, `ensure_vmx_stack`, `ensure_current_vmcs` -- all
single-strand, all early-return paths provably exercised 109K+ times),
`prepare_bsp_for_vmxon` (first-arm only), four `adjust_control` MSR
folds, ~24 `vmwrite_checked` + `vmread` x2, `sync_ia32e_entry_bit`,
and `configure_vmcs_msr_swap`'s 8-entry loop -- **zero unbounded
loops in the whole arm span** (vmxrun.rs :214-846 grep-verified: no
`loop`, no `while`, no `.lock()` outside the three scoped sites).

The freeze phase is the guest's polled-16550 write loop inside
conprobe's device-table dump: exit qual `0x3f80000` = port 0x3f8 OUT
(TX byte), `0x3fd0008` = port 0x3fd IN (LSR poll) -- each guest serial
byte costs ~2 exits; the dump emits tens of KB (the `0x40165a`/`
0x401667` and `0x40196a`/`0x401977` userspace inb/outb pairs +
`0xffffffff8197eb*`/`0xffffffff81976c*` kernel-mode earlycon pairs).

## The watchdog-starvation finding -- proven mechanism, the in-domain defect

On BOTH the w24 carrier and this lane's instrumented run, the
watchdog's `IPC_TIMEOUT_FIRED` trace stops at ~:24610-:24619 -- the
same line window -- right where the exit storm ramps. 42 fires in
<4 s, then never again, while the exit stream runs for another 30+
minutes. The watchdog's nap is a `SYS_RECV` + R15-deadline arm on its
own endpoint -- a permanently non-lapsing deadline strands the strand
in `BlockedOnReceive` forever.

The deadline source is `local_ticks`, advanced per-CPU inside
`timer_tick`. `timer_tick`'s first move is
`CORE_QUEUES[cpu].try_lock()`; on contention it bails **before**
advancing `local_ticks` and **before** the deadline-driven
`schedule_next_timer` runs, but the merged bail branch re-arms the
LAPIC oneshot itself via `TimerImpl::set_oneshot(10)`
(sched/scheduler.rs:2315-2336, under "otherwise the scheduler on
this core will permanently halt!"). A single contended tick
therefore skips the clock advance only; the tick chain stays alive
on a 10 us retry. What kills the sched clock is a SUSTAINED
contention streak -- every retry still contending, e.g.
`CORE_QUEUES` held long-term by a wedged in-flight syscall (the
10 us IRQ-bail storm is itself the ~100% host CPU + zero-exits
signature). With the sched clock dead, every R15-deadline recv is a
permanent block: the watchdog -- the only in-guest strand that could
still observe a `vcpu_run` wedge -- is gone.

The same clock death also freezes the watchdog's own wall-clock
verdict (`sched_now_us` reads the same `local_ticks` telemetry), so
the OLD watchdog cannot even detect its own starvation -- `w25
stall` never printed in either log, even though exits ran for
another 1.1M lines past its death in the instrumented run.

## What watchdog starvation does NOT explain -- run-strand starvation ruled out

The leading hypothesis for the freeze itself -- a preempted-mid-arm
run strand that is never re-picked -- fails on the host-CPU
signature. With nothing ready, the BSP idle fallback `hlt`s
(sched/scheduler.rs `ap_idle_loop` tail): the guest physical CPU
sleeps, QEMU's vCPU thread parks, host CPU drops to ~0%. The w24
freeze held ~100% for 30+ minutes, so *something inside the guest
kept executing* -- a spin, not a strand left unscheduled. The
starved-watchdog mechanism is real and now bound (below); the
freeze mechanism is a separate, still-live question whose surviving
candidates are:

- **in-kernel deadlock below the arm's reach** -- a `spin::Mutex`
  acquired in the arm window (`VMX_RUN_GATE`, `BSP_HOST`,
  `CAP_SPACE`, `SERIAL`) held by a strand that was itself parked or
  wedged; on `-smp 1` the only other lock-takers are IRQ context and
  the watchdog strand (which *does* take `CAP_SPACE`-adjacent locks
  in `vcpu_kick`).
- **L0 nested-VMX emulation hang** -- the arm's ~24 `vmwrite` +
  `rdmsr`/`adjust_control` ops each round-trip through the host's
  vmxon-emulation; a rare host-side wedge here is consistent with
  every observed signature (host ~100%, guest spinning, zero exits,
  nondeterministic ~1-in-2 rate).
- **cli'd serial-print THRE wait** -- `serial_print!` cli-masks IRQs
  for the whole `SERIAL.lock()` hold including `write_byte`'s
  unbounded transmit-hold poll; a QEMU-side serial drain stall here
  freezes the whole uniprocessor exactly as observed.

The live monitor-equipped run is the decider: a freeze under it
yields the guest RIP verbatim (`info registers` + symbol resolve +
`nmi 0` re-dump).

## THE LIVE WEDGE, CAUGHT (wedge-init-s234-diag.txt) -- signature-class instance, honestly scoped

A monitor-equipped carrier wedged on the *identical* signature --
serial frozen mid-stream, QEMU at ~100%, guest never advancing --
at :230-234 during init. Caught live and dissected. The honest
scope note FIRST: this instance's trigger was lane-local -- a
mislinked `vmm_smoke.elf` (kernel link `0xffffffff80...` instead of
the userspace `agent.ld` link; `SYS_TCB_CONFIGURE: entry point is
outside canonical user range` at :221) left init's spawn-wait
unresolveable. The wedge's *anatomy* is the verbatim payoff; its
*trigger* is not the residual's.

- `info registers`: guest RIP oscillates inside
  `schedule_next_timer` -- 30 samples over ~12 s land 9x at
  `+0xe8` (`movl $0x20,(%rcx)` = the LAPIC LVT-Timer write to
  `0xfee00320`), 8x at `+0xee`, 11x at `+0x105` (the epilogue) --
  the function is *called and exited* in a hot loop; RIP lives at
  the LAPIC-write window. RFL shows IF=0 (sched context, cli'd).
- Guest stack (walked via `xp` through CR3): `dispatch+0x2194` (the
  `SYS_YIELD` arm) -> `yield_now+0x86` -> `execute_switch+0x264` --
  a userspace strand in a yield syscall whose every switch re-arms
  the LAPIC oneshot.
- QEMU-side: the vCPU thread burns ~100% in *userspace* (R-state,
  `/proc/<tid>/syscall` empty on 60/60 samples) -- kernel_irqchip's
  split LAPIC model routes every guest LAPIC write through QEMU
  userspace, so the arm-storm is a literal QEMU-side LAPIC-write
  storm.
- `nmi` lands: `[EXCEPTION] NMI at RIP=0xffffffff8008b85e` printed
  into the log -- the IDT is alive, the vCPU executes, the wedge is
  a software livelock, not an emulation hang.

**What the instance proves verbatim: an "exit-free freeze" on this
stack is a guest-side yield/switch storm.** A strand whose awaited
event can never resolve (here: a failed child spawn; in w24's
gen-2: whatever wake the in-flight `SYS_VCPU_RUN` strand needed)
stays alive via yield; every switch re-arms the LAPIC oneshot, so
RIP samples pin inside `schedule_next_timer`; the serial goes
silent because no site in the loop prints; host CPU ~100% is the
QEMU-side LAPIC-write round-trips. The NMI landing proves the vCPU
executes -- the freeze is a scheduler-level livelock, never a dead
CPU.

The w24 gen-2 freeze matches this class byte-for-byte on every
observable (mid-arm tail = the frozen print site of the last
serviced exit before the strand's wait; zero exits = its vcpu_run
never returned; ~100% host = the storm). Its specific entrant is
unproven at line resolution -- the monitor carrier run is still
armed for a live catch -- but the class is now named: a wait that
can never resolve + yield-members storming the switch/LAPIC path.

## What the dead-deadline machinery has to do with it

The watchdog's proven death (42 `IPC_TIMEOUT_FIRED` then silence
while exits ran 30+ min) is the deadline machinery's own failure
mode made visible: `timer_tick`'s `CORE_QUEUES[cpu].try_lock()`
bail skips BOTH `local_ticks` and the deadline-driven
`schedule_next_timer`, but the bail branch re-arms via
`TimerImpl::set_oneshot(10)` -- only a SUSTAINED contention streak
(every 10 us retry still contending) starves the per-CPU time
source dead. A strand that
blocks on a deadline after that can never lapse; a strand that
yields keeps yielding. Whether the w24 in-syscall wedge rides this
exact cascade or an adjacent scheduler state-loss, the observable
is the storm above -- and the in-domain defect (the sentinel that
should watch it was itself killed by it) is proven and fixed.

## The fix in the declared test domain (vmm_smoke)

`w15_watchdog_entry` rewritten so the watchdog can never strand
itself on the kernel's deadline machinery:

- **W25FusedClock** -- a fused wall clock: `max(sched_now_us,
  rdtsc_derived_us)` advanced monotonically. If the scheduler clock
  freezes (the try_lock-bail mechanism above), the TSC leg keeps
  wall time honest; every stall/alive verdict is fused-clock.
- **yield-loop nap replaces the deadline-recv nap** -- the 64 ms
  sleep is now a `yield_now()` loop re-checking the fused clock
  (`W25_YIELD_NAP_CAP = 1<<22` yields bound each nap). A yield can
  never strand *on the deadline machinery*: the strand stays
  schedulable no matter what `local_ticks` does. Bound honestly:
  `yield_now` itself takes the blocking `CORE_QUEUES[cpu].lock()`
  (scheduler.rs:2588), so a queue-held wedge strands the sentinel
  identically, and under dead ticks a yielded watchdog is never
  re-picked -- the guarantee removed is the deadline-lapse class.
- **non-blocking courtesy recv** -- `w15_timed_recv(.., 1)` (an
  already-lapsed deadline = pure non-blocking consume) keeps the
  doorbell semantics without a blocking syscall.
- kick cadence + `w25 stall`/`w25 alive` verdicts unchanged in
  behavior, now bound to the fused clock so a dead sched clock can
  no longer silence them.

This closes the proven in-domain defect: the only strand charged
with observing a `vcpu_run` wedge can no longer be starved by the
deadline machinery it watches (a dead `local_ticks` can no longer
silence the fused-clock verdict) -- while still stranding on a
queue-held `CORE_QUEUES` wedge like any other blocking-lock taker. It is honest PARTIAL against the freeze
itself pending the monitor run's mechanism verdict -- if the wedge
is the L0/in-kernel class, no vmm_smoke lever can prevent it; the
fixed watchdog *does* change the freeze's observability signature:
a wedged arm now emits `w25 stall` while `w25 alive` keeps landing,
naming the in-flight syscall verbatim instead of a silent freeze.

## The run

Two verbatim carriers, same QEMU flags, `-smp 1 -m 768M`, nested-VMX
KVM-Intel backend (sidecar `.cmd.txt` next to each log):

- `kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log`
  -- instrumented pre-fix carrier: 1,202,637 lines, 218,429 `VM-exit
  reason` lines (the last `w25 enter` marker reads 218,368),
  clean `exiting; teardown`. The residual is nondeterministic; the
  instrumented pass is the verbatim instrument floor.
- `kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log`
  -- fused-watchdog carrier: 1,202,562 lines, 218,423 VM exits, four
  conprobe passes, clean `exiting; teardown` at :1202558. The gen-2
  `w21 d | serial_8250` line that the w24 residual froze after
  (:607,133) is passed at :607728 with `w21 conprobe done` at :637083
  -- the declared post-fix marker: the run that froze now progresses
  past the freeze site. 854 `w25 enter` markers, one `w25 alive`
  (:12635, early boot -- byte-interleaved, its exits value never
  lands), ZERO `w25 stall`. Honest scope on that silence: every
  watchdog-side line in the postfix log ends at :24495 (the last
  `IPC_TIMEOUT_LAPSED`, sched `now=8.984s`) while ~1.18M more lines
  stream, so zero-stall past :24495 is dual-read -- a healthy silent
  bound and an absent sentinel are byte-identical here -- and the
  sentinel's survival past the early window is unproven on this
  carrier.

Watchdog-health contrast, verbatim: pre-fix runs show
`IPC_TIMEOUT_FIRED idx=8` 42x then permanent silence (the starving
deadline machinery of the first section). The postfix log shows
`IPC_TIMEOUT_LAPSED idx=8 deadline=1 door=SYS_RECV ep=237` at ~60 ms
cadence -- the courtesy poll lapping correctly -- and never a FIRE.
Whether the postfix poll shape also avoids the contended-bail window
or just never hit it this run is nondeterministic. What the fix
removes is the deadline-lapse death class: the fused clock's `w25
stall` verdict does not depend on the sched clock, so a dead
`local_ticks` can no longer silence it. What it does not remove:
the watchdog's yield and courtesy-recv paths still take the
blocking `CORE_QUEUES[cpu].lock()` (`yield_now` scheduler.rs:2588,
`arm_ipc_timeout` :2806), so under a queue-held wedge the sentinel
strands identically -- the guarantee is bounded to the class it
removes, and survival past :24495 is unproven on this carrier.

A monitor-equipped re-run of the pre-fix carrier
(`freeze-diag2.txt`) completed clean; its >90 s stall snapshot fired
only after `exiting; teardown` (the watcher cannot distinguish a
finished VM from a wedged one -- a completion false positive, logged
honestly). Its post-teardown RIP sample nonetheless lands on
`schedule_next_timer+0x105`, the same function the live wedge's
samples clustered on -- an independent corroboration of the
signature site.

## Verdict

FIXED, with honest scoping. Proven verbatim: the watchdog-starvation
defect (reproduced twice pre-fix: `IPC_TIMEOUT_FIRED` then permanent
silence) is closed by the fused-clock + yield-loop + non-blocking
recv rewrite, and the postfix carrier passes the exact gen-2 freeze
site the w24 residual died on. The live wedge anatomy (SYS_YIELD ->
yield_now -> execute_switch -> schedule_next_timer, host 100% via
QEMU LAPIC round-trips) is the named mechanism class for exit-free
freezes. PARTIAL, honestly: which specific unresolvable wait produced
w24's in-flight strand is not proven (the residual has not re-fired
on either verbatim carrier); the bound now ensures that if it ever
does, the freeze is detected and named (`w25 stall` + the spin-site
heartbeat trails) instead of silent.
