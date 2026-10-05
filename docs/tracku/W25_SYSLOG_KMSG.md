# W25-SYSLOG-KMSG -- first kernel-log WRITE/consume boundary end-to-end

This lane lands the first **kernel printk ring buffer
WRITE/consume boundary** path in the guest: a single -nostdlib /init persona
that opens `/dev/kmsg` `O_WRONLY` (the userspace INJECT side of
the boundary) and writes ONE record `"<5>w25km-ring-token-
7f3d2a\n"` -- devkmsg_write consumes the `<5>` level prefix, so
the record lands with facility LOG_USER and level 5 -- then
exercises the `syslog(2)` read side, whose records carry the
**old syslog `<pri>text` format** (the `pri,seq,us,flags;text`
devkmsg header only rides `/dev/kmsg` file reads):
`SYSLOG_ACTION_SIZE_BUFFER` (the ring's power-of-two text
arena), `SYSLOG_ACTION_SIZE_UNREAD` (the BYTES still unread on
the type-2 read cursor), `SYSLOG_ACTION_READ` dequeueing
exactly one unread record (the type-2 cursor advances, so a
second `SIZE_UNREAD` drops by the dequeued record's own byte
count `n` -- measured inside a bounded quiet-window retry
because a straggler kernel record landing between the size
reads widens the delta honestly, `t=` recorded), then `d2q`
keeps READing until the token's own `<13>` record dequeues --
the byte-verified type-2 read-back, `rdc=` counting the records
drained (stragglers append after the token in FIFO order and
can never starve it) -- and finally `SYSLOG_ACTION_READ_ALL`
dumping the live ring where the token's record reads back
**byte-verified**: exactly one line `<13>[ts] TOKEN` (`cnt=1`,
`hit=1`), the record's own header decodes `pri=13`
(`LOG_USER*8+5` = the userspace-boundary stamp), and the
record's bytes -- printk timestamp prefix included -- ride the
mark verbatim in `rec=`. Every stored record's text opens with
its printk timestamp `[<secs>.<usec>] ` (CONFIG_PRINTK_TIME is
part of the text, not metadata), so the byte-exact match is
`<pri>` + `[ts] ` + TOKEN + line-end. The errno
doors close the leg: `syslog(99)` and `syslog(READ_ALL, buf,
-1)` both return `-EINVAL`, and `open("/dev/w25km-absent")`
returns `-ENOENT` -- the negative returns ARE the evidence,
printed verbatim.

Differentiated from the sibling lanes: the printk ring's
read side was exercised before -- w19-rng-bind's `rng-probe`
ran `SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL`
inside its own guest leg and streamed the dumped record
lines verbatim onto its carrier (`[rngprobe] dmesg:`), and
`con-probe` opens `/dev/kmsg` -- but no prior leg wrote to
or consumed the ring. This lane is the first guest-side
exercise of the WRITE/consume boundary: userspace record
inject via `/dev/kmsg` `O_WRONLY`, the type-2 destructive
READ cursor paired with `SIZE_UNREAD` unread-byte
accounting, byte-exact `<pri>[ts] text` record
verification, and the syslog errno doors
(`-EINVAL`/`-ENOENT`).

The guest personality is `tools/linux-guest/src/w25-kmsg-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-kmsg-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-kmsg-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img` member: the printk
ring is a pure kernel buffer with no filesystem view to mount,
so the image carries `/init` + the dev nodes + `/proc` alone.

The hush emits under the uncounted `w25kz` prefix (printk-mute
via `/proc/sys/kernel/printk`, ttyS0 ECHO-off via TCGETS/TCSETS
-- the leg's own marks could otherwise echo back onto the ring
it is measuring) BEFORE the first counted `w25km` marker.

## Stage wire (verbatim marks)

```
w25km init pid=1 ppid=0 mnt=0   # devtmpfs+proc mounts clean
w25km opn fd=3 ok=1             # open("/dev/kmsg", O_WRONLY)
w25km wrt n=27 ok=1             # ONE "<5>token\n" write
w25km szb n=<pow2> ok=1         # SIZE_BUFFER ring text arena
w25km szu n=<bytes> ok=1        # SIZE_UNREAD unread BYTES
w25km red n=<m> pri=<p> ok=1
    # READ dequeues the OLDEST unread record (`<pri>text`) --
    # a kernel straggler, not necessarily the token; the
    # header is recorded from the dequeued record itself
w25km su2 a=<x> b=<x-n> t=<tries> ok=1
    # unread BYTES drop by exactly the read's n across the
    # dequeue (t= counts bounded quiet-window retries -- a
    # straggler record in between widens the delta honestly)
w25km d2q rdc=<reads> hit=1 rec=<verbatim> ok=1
    # drain READs until the token's own `<13>` record
    # dequeues -- the byte-verified type-2 read-back; rec=
    # rides the dequeued record's bytes verbatim
    # (`<13>[<ts>] w25km-ring-token-7f3d2a`); last=/cur=
    # carry the tail-record head + the unread count on a
    # miss -- honest diagnostics for an evicted token
w25km ral n=<bytes> hit=1 cnt=1 pri=13 rec=<verbatim> ok=1
    # READ_ALL dumps the ring `<pri>[ts] text`; the token's
    # record reads back byte-verified and rides the mark
    # itself in rec= (the uncounted `w25kz dbg` mark carries
    # the raw dump window around the token when it appears)
w25km inv rc=-22 rc2=-22 ok=1   # syslog(99) + len -1 -> -EINVAL
w25km enf rc=-2 ok=1            # open("/dev/w25km-absent") -> -ENOENT
w25km all ini=1 opn=1 wrt=1 szb=1 szu=1 red=1 su2=1 d2q=1 ral=1 inv=1 enf=1 ok=1
```

The persona is single-process end to end (no fork): every mark
is serialized by call order, so wire order is the causal order
`init < opn < wrt < szb < szu < red < su2 < d2q < ral < inv <
enf < all`.

## Syscall door (x86_64)

`syslog`=103 in the lane-local `w25-kmsg-uart.h` (plus
`read`/`write`/`open`/`ioctl`/`mount`/`nanosleep`/`getpid`/
`pause`/`close`/`exit_group` on the shared `w25-proc-uart.h`).
Actions: `SYSLOG_ACTION_READ`=2 (type-2 dequeue, `<pri>text`
per record), `SYSLOG_ACTION_READ_ALL`=3 (dump of every live
record, `<pri>text` lines, cursor untouched),
`SYSLOG_ACTION_SIZE_UNREAD`=9 (unread BYTES),
`SYSLOG_ACTION_SIZE_BUFFER`=10 (text arena bytes). An unknown
action or a negative `len` is `-EINVAL`. `/dev/kmsg` writes
land records with facility LOG_USER(1): the read-back pri is
`8+level` -- `<5>` reads back `<13>` -- the userspace-boundary
stamp a kernel-origin record (pri <= 7) can never carry.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed): the
union leg paces earlier generations' door-script bytes
(`w24 m fed`, `w25fp fed`) onto COM1 RX during the run. Inert
for this lane -- the persona opens `/dev/ttyS0` only for the
ECHO-off ioctl and never reads the console.

## Census

The leg counts all twelve stage markers in both the THR-line
arm and the tail-flush mirror (`w25km <stage> ` needles;
`opn`/`wrt` are the abort-capable stages and carry the
`<stage> fail` exclusions so an abort mark can never count as
its stage; the counted stage marks themselves emit strictly
after their own abort checks, so an aborted leg posts
census=0 on the stage) and prints
`w25km done: ini= opn= wrt= szb= szu= red= su2= d2q= ral= inv= enf= all=`
at census time, strictly after the w25sf block.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the fused tree (this lane
rebased onto `wave1/integration` tip `2bc961864` carrying
w25-sysv-sem + w25-eventfd + w25-signalfd/sysv-shm unions):
the twelve `w25km` census arms plus the `w25km done` print
grew the first LOAD one page (111 -> 112) -- 137 PT_LOAD pages
(112+14+11) + 16 stack + DDENV = demand 154, band `3888..4042`
inside fence headroom `4042..4096` (`init/src/loader.rs` limit
`4041` -> `4042`; provenance segment appended to the limit
comment chain, +0 lines). Lane-tip measure recorded verbatim:
135 PT_LOAD (110+14+11) = demand 152 -> `4040`; the union
supersession was re-derived at the rebase.

Evidence: `kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_syslog_kmsg.rs`.
Sidecar: `kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt`.
