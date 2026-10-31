# W25-EVENTFD -- first eventfd+timerfd native end-to-end

This lane lands the first **native** exercise of the guest's
anon-inode counter + timer file descriptors end to end: `eventfd2`
mints the counter, writes accumulate (5+7 drains as **12** in one
read, the emptied NONBLOCK counter `-EAGAIN`s), `poll` readiness
tracks the counter state in both directions (**POLLOUT-only** at 0,
**POLLIN|POLLOUT** nonzero, **POLLIN-only** at saturation, POLLOUT
restored by the drain), the `ULLONG_MAX-1` bound refuses the +1
write with `-EAGAIN`, `EFD_SEMAPHORE` turns reads into counting
decrements (three **1**s out of a counter of 3), `fork` shares the
counter on **one file description** (the parent's pre-fork 5 plus
the child's go/ack-serialized 21 reads back **26** -- a private
copy could only show 5), `wait4` reaps the child's exit 14. Then
`timerfd_create(CLOCK_MONOTONIC)` arms a 200ms **one-shot** (poll
posts POLLIN, the read returns expiration count **1**, the drain
`-EAGAIN`s, a bounded re-poll stays silent, `timerfd_gettime`
reports the spent spec's `it_value` all-zero (the asserted
`one_ok` conjunct; the preset-dirtied `it_interval` half is
a silent-pass guard and is not re-read)) and a 100ms/100ms
**periodic**
(~350ms of guest sleep accumulates **>=2** expirations into one
read, a further ~250ms adds **>=1** more -- the wheel keeps firing
between reads -- disarm + drain leaves `-EAGAIN` and a silent
poll).

Differentiated from the sibling fd lanes: `w25-epoll` armed a
timerfd only as an `epoll_wait` wakeup and added an eventfd only
as an EPOLLIN source; `w25-fd-notify` sampled eventfd/timerfd
read-outs through `poll` as notification probes. The objects' OWN
semantics -- accumulate vs semaphore reads, the saturation bound,
readiness transitions, the fork-shared counter, one-shot vs
periodic expiration counts -- were never the measured thing until
now.

The guest personality is `tools/linux-guest/src/w25-eventfd-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-eventfd-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-eventfd-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. No `disk.img`: the anon-inode objects need
no mounted filesystem (the w25-epoll pack shape).

## Stage wire (verbatim marks)

```
w25ef init pid=1 ppid=0 clk=0          # CLOCK_MONOTONIC readable before any arm
w25ef efd fd=<n> rc=1                  # eventfd2(0, EFD_NONBLOCK|EFD_CLOEXEC)
w25ef acc v=12 dr=-11 ok=1             # write 5 + write 7; one read drains 12; next -EAGAIN
w25ef pol e0=4 e1=5 e2=4 ok=1          # poll: POLLOUT -> POLLIN|POLLOUT -> POLLOUT
w25ef sat w2=-11 ev=1 dr=<max-1> e2=4 ok=1  # counter = ULLONG_MAX-1; +1 write -EAGAIN;
                                       # POLLOUT withdrawn; drain returns the full counter
w25ef sem fd=<n> rc=1                  # eventfd2(0, EFD_SEMAPHORE|NONBLOCK|CLOEXEC)
w25ef sct r1=1 r2=1 r3=1 dr=-11 ok=1   # three counting reads of 1; fourth -EAGAIN
w25ef frk rc=<pid> child=<pid>         # counter pre-armed with 5; pipes+fork
w25ec wr rc=8 v=21                     # CHILD: go-gated +21 into the inherited fd, emitted
                                       # while the parent is parked on the ack read
w25ef shr v=26 dr=-11 ok=1             # one shared file description: 5 + 21 = 26
w25ef rp rc=<pid> st=<hex> xst=14 ok=1 # wait4 reaps; exit status 14
w25ef tfd fd=<n> rc=1                  # timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC)
w25ef one rc=0 ev=1 n=8 exp=1 dr=-11 p0=0 ok=1   # 200ms one-shot: 1 expiry, spent, silent
w25ef per rc=0 n=8 exp=<>=2> ex2=<>=1> dis=0 dr=-11 p0=0 ok=1
                                       # 100ms periodic: expirations accumulate across
                                       # sleeps; disarm + drain -> -EAGAIN + silent poll
w25ef all efd=1 acc=1 pol=1 sat=1 sem=1 sct=1 frk=1 shr=1 rp=1 tfd=1 one=1 per=1 ok=1
```

The fork leg is two processes, so a `go`/`ack` pipe pair
serializes the emitters (the w25-sysv-shm serializer): the child
emits `w25ec wr` only while the parent is parked on a blocking
ack read, so wire order is the causal order
`init < efd < acc < pol < sat < sem < sct < frk < wr < shr < rp
< tfd < one < per < all`.

## Syscall door (x86_64)

`eventfd2`=290, `timerfd_create`=283, `timerfd_settime`=286,
`timerfd_gettime`=287, `poll`=7, `clock_gettime`=228 in the
lane-local `w25-eventfd-uart.h`; `read`/`write`/`open`/`close`/
`ioctl`/`pipe`/`fork`/`wait4`/`mount`/`nanosleep`/`getpid`/`getppid`/
`pause`/`exit_group` ride the shared `w25-proc-uart.h`. The
`EFD_*`/`TFD_*` flag values (the shared O_NONBLOCK `04000` /
O_CLOEXEC `02000000` octals), `EFD_SEMAPHORE`, `POLLIN`/`POLLOUT`,
`EAGAIN`, and the 8-byte `pollfd` + 32-byte `itimerspec`
(it_interval @0, it_value @16) layouts live in the same door.

## Census

The leg counts all fifteen stage markers in both the THR-line arm
and the tail-flush mirror (fourteen parent `w25ef <stage> `
needles + the child's `w25ec wr `; exactly the four abort-capable
stages -- efd/sem/frk/tfd, the four real fail marks -- carry
`<stage> fail` exclusions that bind the fail line itself: a
`<stage> fail` line is excluded from its stage's count. On
efd/sem/tfd the counted stage mark emits unconditionally BEFORE
the stage's own success check (`w25ef efd fd=`/`w25ef sem fd=`/
`w25ef tfd fd=` precede the `efd fail`/`sem fail`/`tfd fail`
branches), so on an abort path the wire carries BOTH the stage
mark and the fail line and the stage still counts -- the
exclusion dedups the fail line only; `frk` alone emits only on
success (the `c < 0` -> `frk fail` check precedes the
`w25ef frk rc=` emit). No dead guards, the rev-w25-inotify (n)
exclusion-drift class avoided) and prints
`w25ef done: ini= efd= acc= pol= sat= sem= sct= frk= shr= rp= tfd=
one= per= all= wr=` at census time, strictly after `w25sp done:`
(source order).

Staged-feed disclosure (the F-W25FP-REV-3 precedent): this union
carrier also carries sibling lanes' staged scripts onto the
guest's COM1 RX (`w24 m fed gen=0 @exits=` / `w25fp fed gen=0
@exits=` -- line numbers in the sidecar). Inert by construction:
the persona opens /dev/ttyS0 only for the ECHO-off ioctl and
never reads the console, so the staged bytes sit unread to
teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on this lane-tip tree: the fifteen `w25ef`/`w25ec`
census arms plus the `w25ef done` print held the ELF flat --
134 PT_LOAD pages (109+14+11) + 16 stack + DDENV = demand 151,
band `3888..4039` unchanged inside fence headroom `4039..4096`.
On the merged tree the signalfd union sits underneath: the same
arms cross a page boundary -- FEATURED union ELF re-measured:
135 PT_LOAD pages (110+14+11) + 16 stack + DDENV = demand 152,
band `3888..4040`, `init/src/loader.rs` limit `4039 -> 4040`.
Both numbers are provenance-recorded verbatim in the loader's
comment chain (lane-tip measure + merged-union re-derivation;
sibling pins carrying the 4039/151/134 literals enter the
superseded-literal expected-red class).

Evidence: `kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_eventfd.rs`.
Sidecar: `kernel/logs/solo-integration/w25-eventfd.cmd.txt`.
