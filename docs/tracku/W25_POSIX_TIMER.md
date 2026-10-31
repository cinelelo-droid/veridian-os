# w25-posix-timer -- first POSIX timer e2e in the guest

Successor lane dispatched on `feat/w25-posix-timer` off
`wave1/integration`. Goal: exercise the guest kernel's POSIX
per-process timer API end to end for the first time --
`timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL, signo SIGUSR1,
a 64-bit sigval cookie)` returning a real kernel timer id,
`timer_settime` arming a 50ms one-shot, the expiry posting a
real signal whose SA_SIGINFO handler reads si_code ==
SI_TIMER (-2), si_tid == the create-returned id, and the
full 8-byte si_value round-tripping the caller's union
sigval; `timer_gettime` reading it_value nonzero armed and
zero spent; `timer_getoverrun` + the siginfo si_overrun both
reporting the deliberate handler-late overrun a blocked
repeating arm accrues; `timer_delete` proving a deleted
timer never fires again; a fresh 30ms/30ms repeating timer
proving it_interval recurrence (2+ deliveries with monotonic
CLOCK_MONOTONIC stamps) and delete-stops-delivery; and the
arm-then-delete negative proving a timer deleted before
first expiry never fires. The plumbing is all proven: the
guest tick (w24-guest-tick) is the real clock source,
signal delivery end to end was proven by
w25-signal-delivery, and timerfd expirations already ran on
the same committed bzImage+carrier (w25-eventfd's
`w25ef one exp=1` / `w25ef per exp=4 ex2=3` -- the kernel's
posix-timers.c core was live; only the timer_create syscall
ABI had never been exercised). All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-posix-timer-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-posix-timer-init.c` + the lane-local door
`src/w25-posix-timer-uart.h` (the uapi sigevent/itimerspec
layouts, timer_* syscalls nr 222..226, clock_gettime nr 228)
over the shared `src/w25-sig-uart.h` signal layer (rt_
syscalls, SA_SIGINFO/SA_RESTORER, the mask ops) which itself
rides the shared `src/w25-proc-uart.h` raw-syscall door.

The whole leg runs in pid 1 -- no fork. Every counted `w25tm`
mark emits from main; the guest's own signal handler writes
memory only. On a delivery the handler bumps the per-route
`w25tm_hit` counter and, for the two verdict-critical
deliveries, latches a once-only field snapshot:
`w25tm_f_dlv` (the one-shot expiry) and `w25tm_f_odv` (the
unblock-path coalesced delivery -- the signal is masked
until the unblock syscall, so route-1 hit #2 IS the
overrun-context delivery by construction). The repeating
stage's deliveries ride `w25tm_hit`, the stamps
`w25tm_t0`/`w25tm_tn`, and the AND-folded siginfo verdict
`w25tm_ok_rep` (each route-2 hit's sig/sno/code/COOKIE_B
check folded in -- a wrong si_value would now fail `rep`).
Main reads the snapshots at the safe
point and prints `dlv`/`hdl`/`odv` verbatim.

The record-then-emit shape is forced by a measured
environmental fact: under this carrier the guest's
CLOCK_MONOTONIC races orders of magnitude faster than wall
time (~6.7s of guest-ms per COM1 line flush -- a 50ms arm
expires inside the gap between two adjacent prints). An
emitting handler cannot know when its bytes are safe, and
an armed-read across a flush boundary reads a spent timer.
So the armed `gta` read sits on the adjacent syscall right
after `timer_settime` (before the `arm` mark's flush), the
handler never touches COM1, and `now=`/`ms=`/`w=`/`a=`/`b=`
fields are honest guest-clock readings -- they prove
ordering and adjacency, not wall durations. The temporal
claims themselves bind on syscall return values and the
kernel-written siginfo fields, which the racing clock
cannot fabricate. Single-writer COM1 holds by
construction.

Stage legs (each emits its counted mark only after its rc
check passed; an abort emits `w25tm fail <stage>` -- the
`fail` token between prefix and stage name makes needle
aliasing structurally impossible, zero fail-exclusion
guards; the F-W25EFD-REV-1 emit-before-check defect class
cannot exist here):

- `ini` -- /init banner (pid=1 ppid=0).
- `ins` -- rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER)
  rc check.
- `cre` -- timer_create(CLOCK_MONOTONIC, SIGEV_SIGNAL,
  signo=10, sigval=0x25c0ffee1122aa55) -> tidA; -ENOSYS
  here would be the honest bound (`fail cre` + park, the
  census recording zero armed stages).
- `arm` -- timer_settime(tidA) one-shot 50ms.
- `gta` -- timer_gettime(tidA) on the adjacent syscall
  while armed: it_value nonzero.
- `dlv` / `hdl` -- the one-shot expiry delivery, printed
  by main from the handler's once-only snapshot:
  sig==10, si_signo==10, si_code==-2 (SI_TIMER),
  si_tid==tidA, ovr==0, and the full 8-byte si_value ==
  the armed cookie; `hdl` carries the payload verdict.
- `gtz` -- timer_gettime on the spent one-shot: it_value
  zero.
- `blk` -- rt_sigprocmask(SIG_BLOCK, usr1).
- `rm2` -- timer_settime(tidA) re-armed 10ms/10ms while
  the signal is masked.
- `unb` -- rt_sigprocmask(SIG_UNBLOCK) rc + the hit count
  (the coalesced pending signal delivers on this
  syscall's return path).
- `odv` -- the unblock-path delivery, printed by main
  from the handler's once-only snapshot: the masked
  window's expirations coalesced onto one pending
  standard-signal instance, si_overrun >= 1 (the
  handler-late overrun, honestly reported).
- `gto` -- timer_getoverrun(tidA), the syscall's live
  read of the LATEST delivery's overrun residue (>= 1;
  3 on the recorded run -- the still-armed tidA kept
  delivering past the unblock, so this is not `odv`'s
  latched 364).
- `del` -- timer_delete(tidA).
- `dng` -- post-delete drain: hit count frozen across a
  multi-interval window (a deleted timer never fires).
- `cr2` -- timer_create -> tidB (fresh sigval cookie).
- `rp2` -- timer_settime(tidB) 30ms/30ms repeating.
- `rep` -- a ~95ms wait budget of live deliveries (the
  observed first->last stamp span ran ~3,603 guest-ms on
  the raced clock): n >= 2, the first and last
  handler-recorded CLOCK_MONOTONIC stamps, monotonic,
  with every route-2 hit's siginfo verdict AND-folded
  into ok=.
- `dl2` -- timer_delete(tidB).
- `neg` -- post-delete drain: tidB's hit count frozen
  (delete stops further delivery).
- `nvr` -- tidC armed 60 SECONDS then deleted on the
  adjacent syscalls: `w=` records the guest-ms between
  arm and the delete's return (< 60000 by construction,
  i.e. the delete provably landed inside the arm window
  -- under the racing guest clock a ~60ms arm window
  would expire before the delete could enter the
  kernel), and its hit count stays zero (a
  deleted-before-first-expiry timer never fires).
- `all` -- the aggregate: every field derived from the
  recorded stage rcs/verdicts, never a literal.

## Census

The leg counts the 22 stage marks with per-stage counters
(`w25tm_ini` .. `w25tm_all`) armed in the THR-line scan AND
the tail-flush mirror of `vmm_smoke/src/linux_leg.rs`; the
`w25tm done:` line prints all 22 tallies. The needles are
`w25tm <stage> ` literals -- `w25tm fail <stage>` lines can
never alias them, so no exclusion clause exists anywhere.

## Evidence

Carrier:
`kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log`
(`--cpu host --smp 1 --memory 768 --release`, the w22
virtio-console feature set, on `target/linux-guest/`
carrying the committed `kernel/payloads/linux/bzImage` +
this lane's packed initramfs). The verbatim `w25tm` wire
marks + the host census line sit in the GOAL EVIDENCE block
of `kernel/logs/solo-integration/w25-posix-timer.cmd.txt`.
The aggregate and census lines, verbatim:

```text
[guest] veridian-ldd guest: w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1
[vmm_smoke] w25tm done: ini=1 ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 all=1
```

Stage facts the wire carried: si_code -2 (SI_TIMER) on
each siginfo-reported delivery (the two route-1
snapshots `dlv`/`odv` print verbatim; the route-2
deliveries' si_code checks run handler-side and fold
into `rep`'s ok=), si_tid == the create-returned timer id,
si_value == 0x25c0ffee1122aa55 byte-exact on the one-shot,
si_overrun 364 on the blocked-repeat coalesced delivery
(the masked window's expirations at racing-clock speed)
with timer_getoverrun reading >= 1 on the same timer,
hit counts frozen across every post-delete drain, the
fresh repeating timer's 2+ monotonic deliveries (n=71,
stamps a < b), and the arm-60s-delete timer's zero
deliveries with w=0 (delete provably inside the arm
window).

## Unexercised surface (negative space, named not claimed)

The exercised surface is CLOCK_MONOTONIC + SIGEV_SIGNAL +
relative-interval arms. The following POSIX-timer surface
is NOT exercised by this persona and no surface claims it:
`SIGEV_THREAD_ID` (thread-directed delivery),
`CLOCK_REALTIME` (only CLOCK_MONOTONIC is armed),
`TIMER_ABSTIME` (every settime passes flags=0),
disarm-by-zero `it_value` (timers are removed by
timer_delete, never disarmed in place),
`timer_getoverrun`'s 0 path (the only read is on a timer
with a live overrun),
`SIGEV_NONE` (no notification leg),
NULL `sigevent` (the SIGALRM default notification leg),
and re-arm of a fired one-shot (tidA's second arm is a
repeating re-arm, not a re-primed one-shot; `nvr`'s timer
is deleted inside its first arm).

## stage_span

The 22 `w25tm` census arms + the `w25tm done` print grow
the FEATURED union ELF's first PT_LOAD one page:
re-measured on the built ELF (readelf per-segment page
span + 16 stack + DDENV, feature w22-virtio-console on),
the live `init/src/loader.rs` demand moves from 156 to 157
and the band re-aims `limit: 4044 -> 4045` inside the same
fence headroom (the comment chain at the limit records the
verbatim intermediates).
