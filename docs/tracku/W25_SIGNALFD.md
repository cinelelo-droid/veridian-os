# W25-SIGNALFD -- first dedicated signalfd end-to-end

This lane lands the first **dedicated signalfd** path in the
guest: a descriptor minted by `signalfd4(-1, {SIGUSR1},
SFD_NONBLOCK|SFD_CLOEXEC)`, the empty-queue `read(2)` returning
`-EAGAIN` and `poll(2)` reporting 0 fds, a `kill(2)`-raised
SIGUSR1 flipping poll to `1|POLLIN`, the 128-byte
`signalfd_siginfo` read back and deep-decoded
(`ssi_signo` @0 = 10, `ssi_errno` @4 = 0, `ssi_code` @8 =
`SI_USER` 0, `ssi_pid` @12 = the sender's own pid 1,
`ssi_uid` @16 = 0, bytes 20..127 all zero -- kill(2) fills
nothing past `ssi_uid`), then the descriptor's mask REPLACED
live via `signalfd4(sfd, {SIGUSR2}, 0)` -- the same fd
returned -- after which a re-raised SIGUSR1 pends but reads
`-EAGAIN` and polls 0 (out-of-mask yet still queued), a raised
SIGUSR2 polls `1|POLLIN` and reads its record, and finally
`rt_sigprocmask(SIG_UNBLOCK)` delivers exactly the one
masked-out SIGUSR1 to the never-run-until-now handler.

Differentiated from the sibling signal/fd lanes: `w25-fd-notify`
exercised signalfd only at create + read + drain depth inside a
wider fd survey, and `w25-signal-delivery` proved the raw
sigaction/sigreturn path. The signalfd semantics this lane owns
-- the fd's mask as a LIVE replaceable filter, `read` as a
dequeue that makes the record unreachable to the blocked
handler, `poll` readiness tracking pending-in-mask exactly, and
the out-of-mask pending signal surviving invisible until the
block lifts -- were never exercised.

The guest personality is `tools/linux-guest/src/w25-sigfd-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-sigfd-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-sigfd-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. No `disk.img` member: a signalfd is a
pure IPC anon inode with no filesystem view to mount, so the
image carries `/init` + the dev nodes + `/proc` alone.

SIGNAL_UNKILLABLE: pid 1 drops `SIG_DFL` fatal signals at send
time, so the persona installs never-run `SA_SIGINFO|SA_RESTORER`
handlers on both probe signals (the restorer is a naked asm
stub issuing `rt_sigreturn` -- no libc supplies one) BEFORE the
first raise; the `SIG_BLOCK` keeps every raise pending for the
fd, and the handlers are what keep the signals queueable at
all.

## Stage wire (verbatim marks)

```
w25sf init pid=1 ppid=0
w25sf sbk rc=0              # rt_sigprocmask SIG_BLOCK {USR1|USR2}
w25sf ins rc=0 rc2=0        # never-run SA_SIGINFO|SA_RESTORER on both
w25sf sfd fd=3 rc=1         # signalfd4(-1,{USR1},NONBLOCK|CLOEXEC)
w25sf ega rc=-11 ok=1       # read on the EMPTY queue -> -EAGAIN
w25sf pl0 rc=0 ev=0 ok=1    # poll on the empty queue -> 0 fds
w25sf kil rc=0              # kill(getpid, USR1) queues the signal
w25sf pl1 rc=1 ev=1 ok=1    # poll -> 1 fd, POLLIN
w25sf srd n=128 sig=10 cd=0 pid=1 uid=0 err=0 zt=1 ok=1
    # the 128-byte signalfd_siginfo deep-decoded: signo 10,
    # code SI_USER, pid = self, uid 0, tail bytes 20..127 all
    # zero; the read DEQUEUES the record (the handler can never
    # see it)
w25sf msk rc=3 r1=-11 p1=0 ok=1
    # signalfd4(sfd,{USR2},0) replaces the mask (same fd back);
    # a re-raised USR1 still pends but is out-of-mask: read ->
    # -EAGAIN, poll -> 0
w25sf ms2 p2=1 sig=12 cd=0 pid=1 ok=1
    # kill(USR2) is inside the new mask: poll 1|POLLIN, read ->
    # the USR2 record
w25sf unb d0=0 d1=1 sg=10 cd=0 ok=1
    # SIG_UNBLOCK delivers exactly the one masked-out pending
    # USR1 (dlv 0 -> 1, si_signo 10, si_code SI_USER); the
    # fd-consumed record is gone (a live one would print d1=2)
w25sf all sbk=1 ins=1 sfd=1 ega=1 pl0=1 kil=1 pl1=1 srd=1 msk=1 ms2=1 unb=1 ok=1
```

The persona is single-process end to end (no fork): every mark
is serialized by call order, so wire order is the causal order
`init < sbk < ins < sfd < ega < pl0 < kil < pl1 < srd < msk <
ms2 < unb < all`.

## Syscall door (x86_64)

`poll`=7, `rt_sigaction`=13, `rt_sigprocmask`=14, `kill`=62,
`signalfd4`=289 in the lane-local `w25-sigfd-uart.h` (plus
`read`/`open`/`ioctl`/`mount`/`nanosleep`/`pause`/`getpid` on
the shared `w25-proc-uart.h`). signalfd4's kernel arg order is
`(fd, mask, sizemask=8, flags)` -- sizemask BEFORE flags; fd=-1
creates, a live signalfd fd REPLACES the mask (flags ignored on
the update path, same fd returned). `struct pollfd` is 8 bytes
(`fd` @0, `events` @4, `revents` @6); POLLIN=0x0001.
`signalfd_siginfo` is 128 bytes; for a kill(2) SI_USER record
only signo/errno/code/pid/uid are nonzero. SIG_BLOCK=0,
SIG_UNBLOCK=1; SIGUSR1=10, SIGUSR2=12.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed): the
union leg paces earlier generations' door-script bytes
(`w24 m fed`, `w25fp fed`) onto COM1 RX during the run. Inert
for this lane -- the persona opens `/dev/ttyS0` only for the
ECHO-off ioctl and never reads the console.

## Census

The leg counts all thirteen stage markers in both the THR-line
arm and the tail-flush mirror (`w25sf <stage> ` needles; exactly
the four abort-capable stages -- sbk/ins/sfd/kil, the four real
fail marks -- carry `<stage> fail` exclusions that bind the
fail line itself: a `<stage> fail` line is excluded from its
stage's count. The counted stage marks emit unconditionally
BEFORE their own success checks (`w25sf sbk rc=`/`w25sf ins rc=`/
`w25sf sfd fd=`/`w25sf kil rc=` precede the `sbk fail`/
`ins fail`/`sfd fail`/`kil fail` branches), so on an abort path
the wire carries BOTH the stage mark and the fail line and the
stage still counts -- the exclusion dedups the fail line only)
and prints
`w25sf done: ini= sbk= ins= sfd= ega= pl0= kil= pl1= srd= msk= ms2= unb= all=`
at census time, strictly after the w25mq block.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on the lane-tip tree: the thirteen `w25sf` census
arms plus the `w25sf done` print fit inside the first LOAD's
existing 108th page -- 133 PT_LOAD pages (108+14+11) + 16 stack
+ DDENV = demand 150, band `3888..4038` HELD inside fence
headroom `4038..4096` (`init/src/loader.rs` limit `4038`
unchanged; provenance segment appended to the limit comment
chain).

Evidence: `kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_signalfd.rs`.
Sidecar: `kernel/logs/solo-integration/w25-signalfd.cmd.txt`.
