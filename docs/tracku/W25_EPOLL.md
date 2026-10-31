# w25-epoll -- first epoll e2e in the guest

Successor lane dispatched on `feat/w25-epoll` off
`wave1/integration`. Goal: exercise the guest's epoll
event-multiplexer family end to end for the first time --
`epoll_create1` minting an interest list, `epoll_ctl`
EPOLL_CTL_ADD / EPOLL_CTL_MOD / EPOLL_CTL_DEL managing it,
`epoll_wait` level-triggered re-reports over a timerfd
expiry and an eventfd counter (EPOLLIN), and `EPOLLET`
edge semantics on an AF_UNIX socketpair (fire on a ready
transition, silence while a partial drain leaves bytes
pending, re-fire on the next write). The raw signal
path was proven (w25-signal-delivery), the fd-notification
syscalls each exist (w25-fd-notify: timerfd/eventfd/
signalfd readiness on a dedicated poll), and AF_UNIX
transport rides select + poll (w25-unix-socket); the guest's
own multiplexer was never exercised. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-epoll-initramfs.sh`; the stock
payload's /init is a busybox shell and cannot be this lane's
driver). The radix-12 payload window rules glibc statics out
(the w25-proc payload-budget ruling), so every call is a
direct x86_64 syscall through the shared
`src/w25-proc-uart.h` door plus the lane-local
`src/w25-epoll-uart.h` epoll layer: socketpair (nr 53),
epoll_create1/epoll_wait/epoll_ctl (291/232/233),
clock_gettime (228), timerfd_create/timerfd_settime
(283/286), eventfd2 (290). The `w25_epoll_event` record is
the kernel's packed 12-byte layout (`__attribute__((packed))`
-- events at +0, the u64 data cookie at +4); EPOLLIN
0x00000001, EPOLLET 0x80000000, EPOLL_CTL_ADD/DEL/MOD
1/2/3, NONBLOCK/CLOEXEC flag sets carried per-fd.

The nineteen-mark chain -- the seventeen census-armed
stages plus the uncounted `init`/`all` bookends -- one
mark per stage, abort marks `<stage> fail` on the ten
abort-capable stages:

- `init` -- pid 1 identity emit.
- `epc` -- `epoll_create1(EPOLL_CLOEXEC)` mints the epoll fd.
- `tfd` -- `timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC)`.
- `add` -- `epoll_ctl(ADD)` registers the timerfd for EPOLLIN
  with `data.fd = tfd`.
- `arm` -- `timerfd_settime` a 500ms one-shot. Under the
  carrier's ~40x exit-trace dilation the marked arm's own
  500ms expires inside the emit gap before the wait runs,
  so the wt1 leg re-arms a fresh silent one-shot adjacent
  to the call -- the measured wait observes that re-arm.
- `wt1` -- `epoll_wait(5000)` returns 1 event: EPOLLIN with
  the registered fd cookie; `ela=` is CLOCK_MONOTONIC ms
  taken around the call (a real elapsed wait off the guest
  timer wheel -- not a fabricated readable).
- `lvl` -- a second `epoll_wait(250)` with NO read in
  between returns the same fd again: level-triggered
  re-report proof.
- `trd` -- `read(tfd)` the 8-byte u64 expiry count (`exp>=1`),
  then a bounded `epoll_wait(150)` reports nothing (`w0=0`):
  the drained interest goes silent.
- `mod` -- `epoll_ctl(MOD)` rewrites the event's `data` to
  the magic 487; a 400ms re-arm + wait returns `dfd=487`,
  proving the interest list was updated, not re-added.
- `efd` -- `eventfd2(0, NONBLOCK|CLOEXEC)` mints the counter
  fd (the timer is disarmed and drained first so it cannot
  fire into the later waits).
- `ead` -- `epoll_ctl(ADD)` registers the eventfd for
  EPOLLIN.
- `evl` -- one `write(efd, 1)`; two `epoll_wait`s both
  report it (n1=1 n2=1) while the counter stays nonzero,
  then `read` returns v=1: level semantics over eventfd.
- `del` -- `epoll_ctl(DEL)` removes the eventfd; a
  `write(efd, 5)` leaves it plainly readable, yet the
  bounded wait reports 0 -- a removed interest never fires.
- `sp` -- `socketpair(AF_UNIX, SOCK_STREAM|NONBLOCK|CLOEXEC)`
  mints the connected pair.
- `eta` -- `epoll_ctl(ADD)` registers `sv[0]` for
  `EPOLLIN|EPOLLET`: edge-triggered.
- `et1` -- `write(sv[1], "ab")` flips the read side to
  ready; the edge wait returns it with the `sv[0]` cookie.
- `et2` -- `read(sv[0], 1)` takes ONE byte; a bounded
  `epoll_wait(200)` reports nothing while 'b' remains
  pending -- no new transition, no re-fire: the EPOLLET
  edge proof.
- `et3` -- `write(sv[1], "c")` is a new transition; the
  edge wait fires again, and draining to -EAGAIN collects
  the 2 pending bytes.
- `all` -- the aggregate: every field derives from a
  recorded stage event (fd rcs, wait counts, event masks,
  cookies, elapsed ms, byte/counter read-outs, and the
  bounded no-report waits).

## The leg census (vmm_smoke, declared test domain)

`vmm_smoke/src/linux_leg.rs` counts each stage mark as the
UART door carries it, in both the THR-line arm and the
tail-flush mirror, abort-capable stages excluding their own
`<stage> fail` marks so an aborted leg can never count as
its stage. The `w25ep done` print reports all seventeen
counters -- epc/tfd/add/arm/wt1/lvl/trd/mod/efd/ead/evl/
del/sp/eta/et1/et2/et3.

## Evidence

`kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log`
-- the verbatim carrier record (Alpine 6.6.14-0-virt stock
payload `kernel/payloads/linux/bzImage`; the packed persona
initramfs rides `target/linux-guest/initramfs.cpio`):

```
[guest] veridian-ldd guest: w25mz printk-mute rc=1
[guest] veridian-ldd guest: w25mz echo-off n/a
[guest] veridian-ldd guest: w25mz mounts=0
[guest] veridian-ldd guest: w25ep init pid=1 ppid=0
[guest] veridian-ldd guest: w25ep epc fd=3 rc=1
[guest] veridian-ldd guest: w25ep tfd fd=4 rc=1
[guest] veridian-ldd guest: w25ep add rc=1
[guest] veridian-ldd guest: w25ep arm rc=1
[guest] veridian-ldd guest: w25ep wt1 n=1 ev=1 dfd=4 ela=2321 ok=1
[guest] veridian-ldd guest: w25ep lvl n=1 ev=1 ok=1
[guest] veridian-ldd guest: w25ep trd n=8 exp=1 w0=0 ok=1
[guest] veridian-ldd guest: w25ep mod rc=1 n=1 dfd=487 ok=1
[guest] veridian-ldd guest: w25ep efd fd=5 rc=1
[guest] veridian-ldd guest: w25ep ead rc=1
[guest] veridian-ldd guest: w25ep evl n1=1 n2=1 v=1 ok=1
[guest] veridian-ldd guest: w25ep del rc=1 n=0 ok=1
[guest] veridian-ldd guest: w25ep sp a=6 b=7 rc=1
[guest] veridian-ldd guest: w25ep eta rc=1
[guest] veridian-ldd guest: w25ep et1 n=1 ev=1 dfd=6 ok=1
[guest] veridian-ldd guest: w25ep et2 rb=1 n=0 ok=1
[guest] veridian-ldd guest: w25ep et3 n=1 rb=2 ok=1
[guest] veridian-ldd guest: w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1 ok=1
[vmm_smoke] w25ep done: epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1
```

## Gates

See `kernel/logs/solo-integration/w25-epoll.cmd.txt` for
the verbatim invocation, gate tails, the paired base-vs-head
pin suite diff, and the EXPECTED-RED classification.

## Verdict

FIXED -- the epoll multiplexer proven end to end: the
instance minted, the timerfd interest ADD'd and armed, a
blocked epoll_wait posting EPOLLIN with the registered
cookie after a real elapsed wait, the level-triggered
re-report on the unread expiry and its silence after the
drain, the MOD'd cookie carried on the next report, the
eventfd's double level report and its deleted-interest
silence, and the EPOLLET socketpair legs firing on the
write, holding silent on a one-byte partial drain, and
re-firing on the next write.
