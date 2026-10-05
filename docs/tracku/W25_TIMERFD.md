# W25-TIMERFD -- first dedicated timerfd(2) end-to-end

This lane lands the first **native** exercise of the guest's
timerfd(2) file-descriptor timer as the measured object end to
end: `timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|TFD_CLOEXEC)`
mints the fd; `timerfd_settime` arms a 50ms **one-shot** (poll
posts **POLLIN**, the 8-byte read returns expiration count **1**,
the drained NONBLOCK read `-EAGAIN`s) and a 10ms/20ms **periodic**
(~50ms of guest sleep accumulates **>=2** expirations into one
read -- the count is recorded verbatim; coalescing semantics are
real -- disarm + drain leaves `-EAGAIN`); `timerfd_gettime` on a
60s-armed timer sits on the **adjacent syscall** to the arm (no
emit between -- the racing guest clock, ~6000x wall on this
carrier, cannot lapse the arm inside one syscall pair) and
returns nonzero remaining; `TFD_TIMER_ABSTIME` armed at
`now-1s` proves a past absolute deadline is a valid arm that
fires on the next hrtimer tick (bounded poll posts POLLIN,
read exp=1); an
`it_value=0` settime disarms (read `-EAGAIN`, bounded poll
silent); and the refusal bounds answer verbatim: `timerfd_settime`
on a `/dev/null` fd -> `-EINVAL` (a real fd of the wrong object
type, not -EBADF), `timerfd_create` on clockid 999 -> `-EINVAL`.

Differentiated from the sibling timer lanes: `w25-posix-timer`
covered the SIGEV_SIGNAL `timer_create`/`timer_settime`/
`timer_gettime`/`timer_getoverrun` family -- never the fd
variant; `w25-epoll` armed a timerfd only as an `epoll_wait`
wakeup; `w25-fd-notify` sampled timerfd read-outs through `poll`
as a notification probe; `w25-eventfd` ran a basic
`timerfd_create` + one-shot + periodic pair as stages inside its
own eventfd evidence. The fd-variant timer's OWN dedicated
surface -- the CLOEXEC/NONBLOCK mint, the armed gettime, the
ABSTIME semantics, the disarm, the refusal bounds -- was never
the measured object until now.

The guest personality is `tools/linux-guest/src/w25-timerfd-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
lane-local `w25-timerfd-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-timerfd-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. No `disk.img`: the anon-inode objects need
no mounted filesystem (the w25-epoll pack shape).

## Stage wire (verbatim marks)

```
w25tf init pid=1 ppid=0 clk=0          # CLOCK_MONOTONIC readable before any arm
w25tf tcr fd=<n> rc=1                  # timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|TFD_CLOEXEC)
w25tf one rc=0 ev=1 n=8 exp=1 dr=-11 ok=1   # 50ms one-shot: 1 expiry, spent drain -EAGAIN
w25tf per rc=0 n=8 exp=<>=2> dis=0 dr=-11 ok=1
                                       # 10/20ms periodic: expirations coalesce into one
                                       # read (verbatim count); disarm + drain -> -EAGAIN
w25tf gtm rc=0 g=0 s=<0..59> ns=<ns> dis=0 ok=1
                                       # gettime on the 60s-ARMED timer (adjacent syscall):
                                       # nonzero remaining; cleanup disarm rc 0
w25tf abs ck=0 rc=0 ev=1 n=8 exp=1 dr=-11 ok=1
                                       # TFD_TIMER_ABSTIME at now-1s: the past deadline is a
                                       # valid arm (rc 0, never -EINVAL) that fires on the
                                       # next hrtimer tick -- bounded poll POLLIN, read exp=1
w25tf dis arm=0 rc=0 dr=-11 ev=0 ok=1  # it_value=0 disarms a live 60s arm; read -EAGAIN,
                                       # bounded poll silent
w25tf inv rc1=-22 rc2=-22 ok=1         # settime on /dev/null fd -> -EINVAL;
                                       # timerfd_create(999) -> -EINVAL
w25tf all tcr=1 one=1 per=1 gtm=1 abs=1 dis=1 inv=1 ok=1
```

Emit-after-check throughout: every counted `w25tf <stage>` line
posts only after its own rc check. `tcr` is the lane's one
abort-capable stage -- a mint failure posts `w25tf tcr fail` and
parks (every downstream stage needs the fd) -- and its census arm
excludes the fail line. The single process makes wire order the
causal order `init < tcr < one < per < gtm < abs < dis < inv <
all`.

## Syscall door (x86_64)

`timerfd_create`=283, `timerfd_settime`=286,
`timerfd_gettime`=287, `poll`=7, `clock_gettime`=228 in the
lane-local `w25-timerfd-uart.h`; `read`/`write`/`open`/`close`/
`ioctl`/`nanosleep`/`getpid`/`getppid`/`exit_group` ride the
shared `w25-proc-uart.h`. The `TFD_*` flag values (the shared
O_NONBLOCK `04000` / O_CLOEXEC `02000000` octals +
`TFD_TIMER_ABSTIME`=1), `CLOCK_MONOTONIC`, `POLLIN`/`POLLOUT`,
`EAGAIN`/`EINVAL`, and the 8-byte `pollfd` + 32-byte
`itimerspec` (it_interval @0, it_value @16) layouts live in the
same door.

## Census

The leg counts all nine stage markers in both the THR-line arm
and the tail-flush mirror (`w25tf <stage> ` needles; exactly the
one abort-capable stage -- tcr, the one real fail mark --
carries a `tcr fail` exclusion that binds the fail line itself:
a `tcr fail` line is excluded from the stage's count. The
counted `w25tf tcr fd=` mark emits only on a live fd -- the
`rc >= 0` check precedes the emit -- so the exclusion never
doubles a real success line. No dead guards, the
rev-w25-inotify (n) exclusion-drift class avoided) and prints
`w25tf done: ini= tcr= one= per= gtm= abs= dis= inv= all=` at
census time, strictly after `w25sd done:` (source order).

Hush disclosure (the sysv-shm class): the persona's
printk-mute/echo-off/mount chatter rides the UNCOUNTED `w25tz`
prefix -- those lines can garble under pre-mute byte loss but
can never form a `w25tf <stage> ` needle.

Staged-feed disclosure (the F-W25FP-REV-3 precedent): this union
carrier also carries sibling lanes' staged scripts onto the
guest's COM1 RX (`w24 m fed gen=0 @exits=` / `w25fp fed gen=0
@exits=` -- line numbers in the sidecar). Inert by construction:
the persona opens /dev/ttyS0 only for the ECHO-off ioctl and
never reads the console, so the staged bytes sit unread to
teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on this merged tree (union onto `d55eb9a6b`):
the nine `w25tf` census arms plus the `w25tf done` print
unioned on top of the fanotify union grew the union ELF's
first PT_LOAD one page (120 -> 121) -- 147 PT_LOAD pages
(121+15+11) + 16 stack + DDENV = demand 164, band
`3888..4052` inside fence headroom `4052..4096`
(`init/src/loader.rs` `limit: 4051` -> `4052` re-aimed;
lane-tip measure 146 PT_LOAD/163 held verbatim; merged-tip
agent.ld ELF sha256
`79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe`).
The measure is provenance-recorded verbatim in the loader's
comment chain, which also discloses that this merge's union
restored the `w25fn` arm-closing `}`s that `d55eb9a6b`'s
result dropped at both census sites (a resolve-side repair
the union owed -- disclosed, not authored). The superseded
`limit: 4051` armed-literal asserts in sibling pins
(r_audit_merge38 x3, r_w25_fanotify x1) are the sanctioned
superseded-literal expected-reds.

Evidence: `kernel/logs/w25-timerfd/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_timerfd.rs`.
Sidecar: `kernel/logs/solo-integration/w25-timerfd.cmd.txt`.
