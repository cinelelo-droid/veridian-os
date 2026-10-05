# W25-POSIX-MQ -- first POSIX message-queue end-to-end

This lane lands the first **POSIX mqueue** path in the guest: a
queue minted by `mq_open("w25mq", O_RDWR|O_CREAT|O_EXCL|O_NONBLOCK,
{mq_maxmsg=4, mq_msgsize=64})`, a second `mq_open` on the same name
binding the queue's *blocking* description, `mq_getsetattr`
read-back, `mq_timedsend`/`mq_timedreceive` exercising the
priority-order drain, both `-EAGAIN` edges (empty read, full
write), `mq_notify`'s one-shot `SIGEV_SIGNAL` delivery with the
once-consumed + re-arm proof, a real absolute `CLOCK_REALTIME`
timeout on `mq_timedreceive` returning `-ETIMEDOUT`, mqd
inheritance across `fork` in both directions, and `mq_unlink`
retiring the name under live descriptors.

Differentiated from the sibling notification lanes: `w25-fd-notify`
exercised `timerfd`/`eventfd`/`signalfd` and `w25-signal-delivery`
proved the raw signal path, but the mqueue IPC namespace -- a named
kernel object carrying sized, *prioritized* messages, per-
description `O_NONBLOCK`, the one-shot notification registration
consumed on delivery, and descriptor semantics that survive both
`fork` (the child holds no open of its own) and `mq_unlink` (the
queue persists while any description stays open) -- was never
exercised.

The guest personality is `tools/linux-guest/src/w25-mq-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-mq-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-mq-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. No `disk.img` member: mqueue is a pure IPC
namespace (the kernel's internal mqueue mount serves `mq_open`
whether or not `/dev/mqueue` is mounted), so the image carries
`/init` + the dev nodes + `/proc` alone.

Queue-name form: the persona passes the bare single-component
key `w25mq`, not POSIX's `/w25mq`. Under the guest kernel's
mqueue path, `mq_open` hands `QSTR(name)` verbatim to
`start_creating_noperm`/`lookup_noperm_common`, which returns
`-EACCES` for any name containing `/` (observed first-run:
`opn a=-13` for the `/`-form). The bare key queues under the
same mqueue root dentry -- `/name` is a libc-side convention,
not part of the key this kernel stores -- so the full syscall
surface exercises identically.

## Stage wire (verbatim marks)

```
w25mq init pid=1 ppid=0
w25mq opn a=<mqd1> b=<mqd2> mx=4 ms=64   # two descriptions, one queue
w25mq att rc=0 fl=<nonblock> mx=4 ms=64 cur=0 ok=1   # mq_getsetattr read-back
w25mq ega rc=-11 ok=1         # timedreceive on the EMPTY nonblock mqd1 -> -EAGAIN
w25mq snd r0=0 r1=0 r2=0 ok=1 # sends "a"@5 "b"@30 "c"@0
w25mq ful s4=0 s5=-11 ok=1    # "d"@7 fills 4/4; "e"@9 -> -EAGAIN (full)
w25mq rcv p0=30 p1=7 p2=5 p3=0 ok=1      # drain reads PRIORITY order, not send order
w25mq nfy rc=0 sg=10 cd=-3 f1=1 f2=1 f3=2 ok=1
    # rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER) + mq_notify arm;
    # empty->nonempty send fires once (si_signo=10 si_code=SI_MESGQ),
    # the second send does NOT (registration consumed), the re-arm
    # fires again (count 1 -> 1 -> 2)
w25mq tmo rc=-110 ms=<~300> ok=1         # BLOCKING mqd2, abs CLOCK_REALTIME
                                        # deadline -> -ETIMEDOUT, measured
                                        # on CLOCK_MONOTONIC
w25mq inh frk=<pid> xst=7 rp=9 cp=K7 ok=1 # child recv "P"@7 on inherited
                                        # mqd1, replies "K7"@9 on inherited
                                        # mqd2, reaped exit 7
w25mq unl u=0 nx=-2 ok=1      # mq_unlink rc=0; no-create mq_open -> -ENOENT
w25mq all opn=1 att=1 ega=1 snd=1 ful=1 rcv=1 nfy=1 tmo=1 inh=1 unl=1 ok=1
```

The persona is single-process except the `inh` fork, and the child
emits nothing (its recv verdict rides the queue itself as the reply
message), so every mark is serialized by call order; wire order is
the causal order `init < opn < att < ega < snd < ful < rcv < nfy <
tmo < inh < unl < all`.

## Syscall door (x86_64)

`mq_open`=240, `mq_unlink`=241, `mq_timedsend`=242,
`mq_timedreceive`=243, `mq_notify`=244, `mq_getsetattr`=245,
`clock_gettime`=228, `rt_sigaction`=13 (sigsetsize 8; SA_SIGINFO |
SA_RESTORER with a naked `rt_sigreturn`=15 trampoline) in the
lane-local `w25-mq-uart.h`; `fork`=57, `wait4`=61,
`exit_group`=231 and the rest ride the shared `w25-proc-uart.h`.
The `mq_attr` record is eight longs (flags/maxmsg/msgsize/curmsgs +
four reserved); the `sigevent` the kernel reads is 32 bytes
(`sival_int` @0, `sigev_signo` @8, `sigev_notify` @12 = SIGEV_SIGNAL
0) inside a zeroed 64-byte buffer.

## Census

The leg counts all twelve stage markers in both the THR-line arm
and the tail-flush mirror (`w25mq <stage> ` needles; `opn` is the
only abort-capable stage and carries the `opn fail` exclusion, so
a `w25mq opn fail` line is excluded from its stage's count) and
prints
`w25mq done: ini= opn= att= ega= snd= ful= rcv= nfy= tmo= inh= unl= all=`
at census time, strictly after the w25in block. (The `opn` stage
emit rides the wire before its own success check, so on an
aborted open the wire would carry both the stage mark and the
`w25mq opn fail` line -- the exclusion binds the fail line
itself, not the stage mark.)

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on the lane-tip tree: the twelve `w25mq` census arms
plus the `w25mq done` print grew the first PT_LOAD one page --
132 PT_LOAD pages (107+14+11) + 16 stack + DDENV = demand 149,
band `3888..4037` inside fence headroom `4037..4096`
(`init/src/loader.rs` limit `4036 -> 4037`).

Evidence: `kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_posix_mq.rs`.
Sidecar: `kernel/logs/solo-integration/w25-posix-mq.cmd.txt`.
