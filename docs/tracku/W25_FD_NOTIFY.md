# w25-fd-notify -- first fd-notification e2e in the guest

Successor lane dispatched on `feat/w25-fd-notify` off
`wave1/integration`. Goal: exercise the guest's
fd-notification syscall family end to end for the first time
-- timerfd expiry delivered as fd readability off the real
LAPIC tick (poll posts POLLIN only when the guest kernel's
timer wheel fires; the expiry count then read back as the
fd's 8-byte payload), eventfd as both an accumulating counter
and an EFD_SEMAPHORE counting semaphore, and signalfd
carrying a blocked SIGUSR1's siginfo record via fd read. The
signal path itself was proven (w25-signal-delivery: install +
pending delivery + rt_sigreturn) and guest-time waits exist
(nanosleep in w25-signal-delivery's delay leg); the
fd-notification syscalls were never exercised. All work is
tools + vmm_smoke-side (the leg is declared test domain);
zero kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-fd-initramfs.sh`; the stock payload's
/init is a busybox shell and cannot be this lane's driver).
The radix-12 payload window rules glibc statics out (the
w25-proc payload-budget ruling), so every call is a direct
x86_64 syscall through the shared `src/w25-proc-uart.h` door
plus the lane-local `src/w25-fd-uart.h` notification layer:
poll (nr 7), rt_sigaction/rt_sigprocmask/rt_sigreturn
(13/14/15), kill (62), clock_gettime (228), timerfd_create/
settime/gettime (283/286/287), signalfd4 (289 -- mask-then-
sizemask-then-flags order), eventfd2 (290), the
itimerspec/pollfd/signalfd_siginfo wire layouts, and the
EFD_SEMAPHORE / *_NONBLOCK / *_CLOEXEC / SIG_BLOCK /
SA_SIGINFO|SA_RESTORER flag values.

`/init` (`src/w25-fd-init.c`) runs the chain:

- `timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|TFD_CLOEXEC)`
  (`w25fd tcr fd= rc=`), then `timerfd_settime` armed one-shot
  30ms relative (`w25fd tst rc=`).
- The notification wait: the 30ms `tst` arm expires inside
  the emit gap between the marks, so the leg re-arms a fresh
  500ms one-shot (`timerfd_settime`,
  `it_value.tv_nsec = 500000000`) adjacent to
  `poll(&pfd, 1, 5000)` on the timerfd; `clock_gettime`
  brackets the call -- poll only posts POLLIN when the guest
  kernel's timer wheel fires the expiry on the real LAPIC
  tick, so `rc=1 ev=1 ela=<ms> ok=1` is a real guest-time
  wait measured on the same clock (`w25fd pol`; the carrier's
  `ela=2287` measured that 500ms arm).
- `read(tfd, buf, 8)` returns the expiry count as a u64
  (`w25fd twt n=8 exp= ok=`); a 20ms periodic re-arm plus a
  55ms nanosleep accumulates `exp >= 2` (`w25fd tpr`) -- the
  wheel kept firing, not one lucky edge.
- `eventfd2(0, EFD_NONBLOCK|EFD_CLOEXEC)` (`w25fd efd`), two
  8-byte writes of 5 and 7, one read returns the whole 12 and
  resets the counter, the drained re-read is -EAGAIN
  (`w25fd acc v=12 dr=-11 ok=1`).
- `eventfd2(0, EFD_SEMAPHORE|EFD_NONBLOCK|EFD_CLOEXEC)`
  (`w25fd sem`), write 3, three reads each return exactly 1
  (the semaphore decrements, never empties at once), drain is
  -EAGAIN (`w25fd sct r1=1 r2=1 r3=1 dr=-11 ok=1`).
- `rt_sigprocmask(SIG_BLOCK, {USR1})` (`w25fd sbk`), then
  `rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER + restorer)`
  (`w25fd ins`) -- a REAL handler install is required: the
  persona is pid 1 in a standalone initramfs, so it is
  SIGNAL_UNKILLABLE and the guest kernel drops a SIG_DFL
  signal to init at send time; with no handler nothing would
  ever pend. The installed handler + block keeps USR1
  queueable-but-pending so only the fd can dequeue it.
- `signalfd4(-1, &mask, 8, SFD_NONBLOCK|SFD_CLOEXEC)`
  (`w25fd sfd`), `kill(getpid(), SIGUSR1)` (`w25fd kil`),
  then one 128-byte `signalfd_siginfo` read decoded
  in-context -- ssi_signo @0 = 10, ssi_code @8 = SI_USER = 0
  (kill origin), ssi_pid @12 = the persona's own pid
  (`w25fd srd n=128 sig=10 pid=1 code=0 ok=1`). The queue is
  drained by the fd read: a second read is -EAGAIN
  (`w25fd sdr rc=-11 ok=1`).
- The aggregate `w25fd all` derives every field from a
  recorded event -- the fd rcs, the poll verdict, the byte
  counts, the counter read-outs, the siginfo decode, the
  drain rcs, and `dlv=` the handler's own delivery latch
  (stays 0: the fd carried the signal, the handler frame
  never ran). Any stage's `w25fd <stage> fail` mark parks the
  guest before `all` can print.

## The leg census (vmm_smoke, declared test domain)

`vmm_smoke/src/linux_leg.rs` counts each stage mark as the
UART door carries it, in both the THR-line arm and the
tail-flush mirror, abort-capable stages excluding their own
`<stage> fail` marks so an aborted leg can never count twice
as its stage. The `w25fd done` print reports all sixteen
counters -- tcr/tst/pol/twt/tpr/efd/acc/sem/sct/sbk/ins/
sfd/kil/srd/sdr/dlv -- with `dlv` expected 0 (the census's
negative check: a delivered-to-handler signal would emit the
handler's mark; the fd dequeue is the only honest path).

## Evidence

`kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log`
-- the verbatim carrier record (Alpine 6.6.14-0-virt stock
payload `kernel/payloads/linux/bzImage`; the packed persona
initramfs rides `target/linux-guest/initramfs.cpio`):

```
[guest] veridian-ldd guest: w25mz printk-mute rc=1
[guest] veridian-ldd guest: w25mz echo-off n/a
[guest] veridian-ldd guest: w25mz mounts=0
[guest] veridian-ldd guest: w25fd init pid=1 ppid=0
[guest] veridian-ldd guest: w25fd tcr fd=3 rc=1
[guest] veridian-ldd guest: w25fd tst rc=1
[guest] veridian-ldd guest: w25fd pol rc=1 ev=1 ela=2287 ok=1
[guest] veridian-ldd guest: w25fd twt n=8 exp=1 ok=1
[guest] veridian-ldd guest: w25fd tpr exp=3 ok=1
[guest] veridian-ldd guest: w25fd efd fd=4 rc=1
[guest] veridian-ldd guest: w25fd acc v=12 dr=-11 ok=1
[guest] veridian-ldd guest: w25fd sem fd=5 rc=1
[guest] veridian-ldd guest: w25fd sct r1=1 r2=1 r3=1 dr=-11 ok=1
[guest] veridian-ldd guest: w25fd sbk rc=1
[guest] veridian-ldd guest: w25fd ins rc=1
[guest] veridian-ldd guest: w25fd sfd fd=6 rc=1
[guest] veridian-ldd guest: w25fd kil rc=1
[guest] veridian-ldd guest: w25fd srd n=128 sig=10 pid=1 code=0 ok=1
[guest] veridian-ldd guest: w25fd sdr rc=-11 ok=1
[guest] veridian-ldd guest: w25fd all tcr=1 tst=1 pol=1 twt=1 tpr=1 efd=1 acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 srd=1 sdr=1 dlv=0 ok=1
[vmm_smoke] w25fd done: tcr=1 tst=1 pol=1 twt=1 tpr=1 efd=1 acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 srd=1 sdr=1 dlv=0
```

## Gates

See `kernel/logs/solo-integration/w25-fd-notify.cmd.txt` for
the verbatim invocation, gate tails, the paired base-vs-head
pin suite diff, and the EXPECTED-RED classification.

## Verdict

FIXED -- the fd-notification family proven end to end: timerfd
expiry via poll + expiry-count reads off the real guest tick,
eventfd accumulate + counting-semaphore modes with honest
-EAGAIN drains, signalfd carrying a blocked SIGUSR1's siginfo
record on the fd with the handler's delivery latch at zero.
