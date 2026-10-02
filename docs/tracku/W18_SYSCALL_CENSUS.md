# W18 -- syscall-census: pid1 parks in clock_nanosleep; the boundary is the guest clockevent

Lane `w18-syscall-census`. Base `origin/wave1/integration`
@8afd2f86b (audit-merge-18 merged). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log`;
sidecar
`kernel/logs/solo-integration/w18-syscall-census.cmd.txt`.

## The question

The guest reaches real userspace (user_exits>0 -- the pfprobe
payload completes and init runs). What does userspace actually do
next? Instrument the syscall path end-to-end: every
SYSCALL/sysret (or int 0x80) the guest issues from ring-3, the
nr + args + return we give it, and find the FIRST
unmodeled/mishandled one -- the honest frontier for "init runs a
real program".

## The instrument (no SYSCALL VM-exit exists)

A guest `syscall` insn transitions CPL 3->0 without a VM-exit --
the leg cannot intercept dispatch. Two sensors, both live at the
census bound, instrument the surface instead:

* `w18_frame_sample` -- at every kernel-mode exit (guest RIP
  >=0xffff800000000000) reads the CURRENT task's stack-top
  pt_regs (rsp|0x3fff page-masked top, 168-byte frame): cs&0xffff
  ==0x33 + orig_ax<=453 (corr (w18-syscall-census): <450 raised
  to the verified table top -- index 453, do_syscall_64's `cmp
  $0x1c6`) + ip/usp ring-3 admits a live syscall
  frame into a 24-slot W18Census table keyed on (task stack,
  nr). A slot whose (nr,ip) changed finalizes the previous nr
  into `nr_done` -- a completed-or-rewound syscall -- and a slot
  whose ax enters the errno band (>=0xfffffffffffff001, the
  -ENOSYS entry stamp 0xffffffffffffffda excluded -- corr
  (w18-syscall-census)) stamps
  `first_ret` with (nr, ip, ax, exit). Per-exit sampling of the
  RUNNING task's stack covers in-flight syscalls only.
* `w18_frame_walk` -- at each census bound walks the Alpine
  init_task linked list (<=24 tasks; Alpine anchors; the done
  line carries a `trunc=` flag -- corr (w18-syscall-census)) and
  prints
  every task whose stack-top pt_regs is a user frame: pid, comm
  (2 hex words), nr, ip, ax, di/si/dx/r10, usp, on_cpu. This is
  the BLOCKED-task complement to the running sampler -- a parked
  task's frame sits at its kernel-stack top forever.

Sampler result is honestly empty and the walk carries the whole
verdict: `w18 done: samples=0 slots=0 ovf=0` across the
8192-exit window -- the only user task (pid1) was blocked for the
entire window, so the running-task sampler never saw a frame
(the RUNNING task during those exits is swapper/idle, whose
stack top is not a user frame; kernel stack is empty while a
task runs in ring-3).

## The census (verbatim)

Guest reaches userspace: `w15 done: kernel_hi=1 user_exits=68
init_exits=68 first_rip=0x401780 @exit=3987
last_rip=0x40ef69 exc_lines=16` -- first_rip 0x401780 is the
init ELF's ELF entry; all 68 userspace exits land inside the
init image band (0x400000-0x4b8000).

Post-userspace kernel-streak bound fires at +8192 exits:
`w15 post-userspace bound: 8192 kernel exits, last user
rip=0x40ef69`.

The walk at the bound (24 tasks scanned):

```
w18 frame pid=1 comm=0x74696e690x0 nr=230 ip=0x445d0e
  ax=0xffffffffffffffda di=0x0 si=0x0 dx=0x7ffcb63c2010
  r10=0x7ffcb63c2010 usp=0x7ffcb63c1fc0 oncpu=0
w18 walk done: tasks=24 user_frames=1
w18 done: samples=0 slots=0 ovf=0
w18 first-ret nr=18446744073709551615 ip=0xffffffffffffffff
  ax=0xffffffffffffffff @exit=18446744073709551615
```

`comm=0x74696e690x0` is "init\0\0\0" little-endian. `first_ret`
unset (MAX sentinel): no frame was ever observed carrying an
errno-band ax -- no syscall was caught at a staged error return.

## Reading pid1's frame

nr=230 is `clock_nanosleep`. The user ip=0x445d0e is the return
address just past the `syscall` insn inside init's static glibc
`__internal_syscall_cancel` stub (0x445d08 `mov 0x10(%rbp),%rax`
loads nr; 0x445d0c `syscall`; 0x445d0e `leave;ret`) -- the
generic cancellable-syscall trampoline every glibc blocking call
rides. Args: di=0 (CLOCK_REALTIME), si=0 (flags=0, relative),
dx=r10=0x7ffcb63c2010 (req/rem timespec on the user stack).
This is init's `__sleep(10)` -- the payload's `main` is three
`puts` banner lines then `sleep(10)` in an infinite loop, and
nanosleep lowers to `clock_nanosleep(CLOCK_REALTIME,0,...)` on
this glibc.

`ax=0xffffffffffffffda` (-ENOSYS) is NOT a returned error: x86-64
syscall entry (`PUSH_AND_CLEAR_REGS rax=$-ENOSYS`,
arch/x86/entry/calling.h) stamps pt_regs.ax with -ENOSYS as the
default at entry, and `do_syscall_64` overwrites it only at the
post-dispatch retval store. Verified on the extracted vmlinux:
the guest's `do_syscall_64` body writes `regs->ax = retval` at
0x819ce1a0 (immediately after the indirect table call), writes
-38 only on the nr>453 / ni path, and x64
`sys_call_table[230]` = 0xffffffff8116f590 = a real
`__x64_sys_clock_nanosleep` (reads di@0x70=clockid, si@0x68
=flags, dx@0x60=req, r10@0x38=rem from pt_regs -- exactly the
values the frame holds). ax=-38 therefore means the syscall is
IN FLIGHT: entered, dispatched, never returned.

pid1's blocked chain (park-dump stack words, deepest to leaf)
verifies where: 0x81a000ea = entry_SYSCALL_64's `call
do_syscall_64` return site -> 0x819ce1a0 = the retval-store
return site inside do_syscall_64 -> 0x8116f66e = the `cltq`
immediately after `call posix_clock->nsleep` inside
__x64_sys_clock_nanosleep -> hrtimer/do_nanosleep frames ->
0x819e4f9d leaf (__schedule region). Task state=0x2001
(TASK_INTERRUPTIBLE|TASK_FREEZABLE) -- do_nanosleep's freezable
wait. pid1 is genuinely parked inside the hrtimer sleep.

## The boundary

1. **nr=230 clock_nanosleep @rip=0x445d0e -- in flight, parked
   in the guest's own hrtimer freezable wait.** Its completion
   needs the guest's clockevent to expire the sleep timer. The
   guest programs the LAPIC TSC-deadline comparator: 53
   `w8 msr w0x6e0` arms through ~exit 4015 (last value
   0x3ad0a00c80, absolute host-TSC-scaled deadline), deliveries
   printed as `w10 inject vec=0xec ok=1` x15 (print capped at
   16 total injects -- later deliveries are census-only), then
   the guest went NOHZ-idle: no more arms. At the bound
   `w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0`
   -- LVTT mode-10 (TSC-deadline) armed, vector 0xec, unmasked.
   The leg's Lapic model anchors `tsc_accum` to the armed value
   and fires on the next serviced tick -- every programmed
   deadline expires ~one exit after arming. Whether the guest's
   hrtimer machinery then completes the sleep within the bound
   window is guest-time/cadence territory: the tick-delivery
   machinery (w16-intx / w17-producer lanes) and the inject
   machinery are explicitly reserved -- named, not chased.
2. **No other user syscall is observable in the window.** The
   walk finds exactly one user frame in 24 tasks; the sampler
   never caught a mid-syscall running task (pid1 blocked the
   whole window -- consistent, not a blind spot).
3. **No error return was ever staged.** `w18 first-ret` never
   set: no guest syscall was served an errno-band result at any
   sampled or parked frame.
4. Guest console evidence: init's own `puts` output never
   reached the UART -- `guest_bytes=1510` total and output dies
   after ~7.7s guest time (the [guest] stream ends at
   __common_interrupt chatter); serial/UART-output is a separate
   leg, not the syscall frontier. `w13 done: rx_delivered=0`,
   `w11 done: ioapic_delivered=0`, `w12 done: pit_edges=0
   rtc_fires=0 hpet_fired=0` -- every model interrupt source
   except the LAPIC TSC-deadline stayed silent; the leg's vec30
   wake cadence delivered 8191 wakes the guest rejects
   (`noirq=10` logged; entered=43).

## Verdict

Init issues exactly one blocking syscall at the bound --
clock_nanosleep(10s) -- and it is a genuine in-flight kernel
sleep, not a mishandled ABI surface: the guest kernel dispatched
it (real table entry, args decoded), parked the task, and holds
it in a freezable hrtimer wait whose expiry is bound to the
guest clockevent. The honest frontier is not a missing syscall
semantic in the vmm leg; it is whether guest timer delivery
completes the sleep -- owned by the tick/inject lanes. No
in-lane fix exists: the first unmodeled surface is not in the
syscall path.

Deliverables: census instrument in `vmm_smoke/src/linux_leg.rs`
(W18Census + w18_frame_sample + w18_frame_walk +
w18_slots_live, bound-tail dumps), canonical log committed
(sha256 ff003e87e94eead305af302a4dece2f4d071907bfdadcabf743ff9
1cdd4cf1bb, 67,236 lines), pins
`kernel/tests/r01a-host/src/r_w18_syscall_census.rs`, TRACK-U
END row, sidecar, .gitignore negation. US-ASCII.

## Corrective addendum (corr-w18-syscall-census)

`corr/w18-syscall-census` closes the three findings of
`kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md`
(REVISE 0c/0M/1m/2n) inside `vmm_smoke/src/linux_leg.rs` --
test-domain only, zero `kernel/src`/`shared` bytes:

* F-W18SC-REV-1 (m): the errno-band arm now excludes the exact
  -ENOSYS entry stamp (`ax != 0xFFFF_FFFF_FFFF_FFDA`) --
  entry_SYSCALL_64 parks -38 in regs->ax until the post-dispatch
  retval store, so on a live frame that value reads in-flight,
  never returned. The residual bound this leaves is named
  honestly: a genuine -ENOSYS completion stages the same ax, so
  it is unobservable by the live-frame method -- only a (nr, ip)
  transition closing the slot can carry a completion (nr_done),
  and a frame torn down between samples loses the errno
  entirely. The bound is also printed in the census tail
  (`w18 err bound: ...`).
* F-W18SC-REV-2 (n): the admit gate now covers the verified
  table top -- `nr > 453` rejects only the ni-arm nrs
  (do_syscall_64's own `cmp $0x1c6` bound), so nrs 450..=453
  are sampled instead of silently dropped.
* F-W18SC-REV-3 (n): `w18 walk done` now prints `trunc=` -- 0
  iff the walk observed the init_task sentinel (the chain fully
  discharged inside the cap); 1 on any other end (the
  24-iteration cap, a dead link, or a dead node). tasks=24
  trunc=0 no longer reads as a possibly-truncated walk.
