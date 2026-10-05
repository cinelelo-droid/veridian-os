# W25-PIDFD -- first pidfd path end-to-end in the guest

This lane lands the first **pidfd** path in the guest: the
descriptor-bound process handle that kills the pid-reuse
window. `pidfd_open` (x86_64 nr 434) mints a descriptor on a
live forked child; `poll(2)` on the pidfd reports the real
pidfd poll semantic -- 0 fds / revents 0 while the bound task
is provably alive, `1|POLLIN` once its whole thread group has
exited (a zombie counts: the exit is observable BEFORE the
reap); `pidfd_send_signal` (nr 424) delivers SIGKILL through
the descriptor, and `wait4` reaps the killed status verbatim.
The refusal bounds all print verbatim:
`pidfd_send_signal` on the reaped child-1's still-open pidfd
returns `-ESRCH` (the descriptor pins the pid object but the
task lookup fails), `pidfd_open` on the reaped pid returns
`-ESRCH`, and `pidfd_send_signal` on a bogus fd AND on a live
non-pidfd `/dev/null` fd both return `-EBADF`.

Differentiated from the sibling process lanes:
`w25-process-lifecycle` proved fork/wait4/exit and
`w25-fork-exec` proved the exec path, but the pidfd variant --
a file descriptor bound to the pid object, pollable for the
exit and signalable without a pid-reuse window -- was never
exercised. `w25-signalfd` proved the signal-FD read side; this
lane proves the process-FD poll + send side.

The guest personality is
`tools/linux-guest/src/w25-pidfd-init.c` (static `-nostdlib`
init; whole-line marks on COM1 via the lane-local
`w25-pidfd-uart.h` door over the shared `w25-proc-uart.h`).
The pack script
`tools/linux-guest/pack-w25-pidfd-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img` member: a pidfd is a
pure anon inode; the image carries `/init` + the dev nodes +
`/proc` alone.

The "child that sleeps" is deterministic by construction: the
guest's CLOCK_MONOTONIC races ~6000x wall under this KVM
carrier (the w25-posix-timer measurement), so a nanosleep nap
cannot order "poll before exit" vs "poll after exit". Child-1
instead blocks on a `pipe` read until the parent's go byte
lands, then `exit_group(42)`. The poll-before-exit reads
against a provably-blocked live child; the poll-after-exit leg
is a bounded 200x10ms retry so guest-clock racing can only
shorten a try, never fabricate a miss into a pass.

The persona is single-writer end to end: both children never
touch COM1 (child-1 only reads the pipe; child-2 only
pause()s), so wire order IS the causal order
`ini < frk < pfd < pl0 < go < pl1 < xit < fk2 < pf2 < sig <
kld < sigd < ded < bad < all`.

## Stage wire (verbatim marks)

```
w25pf ini pid=1 ppid=0
w25pf frk kid=<pid> ok=1     # pipe()+fork(); child blocked on go read
w25pf pfd fd=<fd> rc=1 ok=1  # pidfd_open(kid, 0) mints the descriptor
w25pf pl0 rc=0 ev=0 ok=1     # poll(pfd, POLLIN, 0) on live child -> 0/0
w25pf go rc=1 ok=1           # release byte: child -> exit_group(42)
w25pf pl1 rc=1 ev=1 tr=<n> ok=1
    # bounded retry polls 1 fd, POLLIN, while the child is a
    # ZOMBIE -- the real pidfd poll semantic (exit observable
    # ahead of the reap); tr counts tries in 1..=200
w25pf xit pid=<pid> st=0x00002a00 xst=42 ok=1
    # wait4 reaps the normal exit verbatim (WIFEXITED,
    # WEXITSTATUS 42)
w25pf fk2 kid=<pid2> ok=1    # second child, pause()s forever
w25pf pf2 fd=<fd2> rc=1 ok=1 # pidfd_open on the live child-2
w25pf sig rc=0 ok=1          # pidfd_send_signal(pfd2, SIGKILL)
w25pf kld pid=<pid2> st=0x00000009 sig=9 ok=1
    # wait4 reaps the killed status verbatim (WIFSIGNALED,
    # WTERMSIG 9)
w25pf sigd rc=-3 ok=1        # send_signal on reaped child-1's
    # pidfd -> -ESRCH (fd pins the pid object, task is gone)
w25pf ded rc=-3 ok=1         # pidfd_open on the reaped pid
    # -> -ESRCH (find_get_pid fails)
w25pf bad r1=-9 r2=-9 nfd=<fd> ok=1
    # pidfd_send_signal(-1) -> -EBADF AND
    # pidfd_send_signal(<live /dev/null fd>) -> -EBADF
w25pf all frk=1 pfd=1 pl0=1 go=1 pl1=1 xit=1 fk2=1 pf2=1 sig=1 kld=1 sigd=1 ded=1 bad=1 ok=1
```

Honest bound: if the guest kernel refuses the pidfd door
(-ENOSYS or -EPERM at pidfd_open/send_signal), the persona
prints `w25pf bnd rc=<neg>` verbatim and parks -- the lane
bounds at the refusal, never a fabricated pass. Structural
aborts print `w25pf fail <stage>` with the `fail` token
BEFORE the stage tag so a fail mark can never substring-match
a counted `w25pf <stage> ` needle.

## Syscall door (x86_64)

`poll`=7, `pidfd_send_signal`=424, `pidfd_open`=434 in the
lane-local `w25-pidfd-uart.h` (plus `pipe`/`fork`/`wait4`/
`open`/`read`/`write`/`ioctl`/`mount`/`pause`/`getpid`/
`exit_group` on the shared `w25-proc-uart.h` -- byte-frozen by
sibling rev pins, included only). POLLIN=0x0001; SIGKILL=9;
ESRCH=3, EBADF=9, ENOSYS=38, EPERM=1. `struct w25_pollfd` is 8
bytes (`fd` @0, `events` @4, `revents` @6). pidfd_open's flags
arg must be 0; pidfd_send_signal's `info` NULL lets the kernel
compose the SI_USER record, `flags` must be 0.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed): the
union leg paces earlier generations' door-script bytes
(`w24 m fed`, `w25fp fed`) onto COM1 RX during the run. Inert
for this lane -- the persona opens `/dev/ttyS0` only for the
ECHO-off ioctl and never reads the console.

## Census

The leg counts all sixteen stage markers in both the THR-line
arm and the tail-flush mirror (`w25pf <stage> ` needles with
trailing space, so `w25pf fail <stage>` lines can never alias
a stage) and prints
`w25pf done: ini= frk= pfd= pl0= go= pl1= xit= fk2= pf2= sig= kld= sigd= ded= bad= bnd= all=`
at census time, strictly after the w25sd block. `bnd` counts
the refusal mark -- 0 on a passing run, 1 iff the kernel
refused the door (and then the earlier stage fields are 0 too:
the lane BOUND, it did not pass).

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the lane-tip tree: the
sixteen `w25pf` census arms plus the `w25pf done` print grew
the first LOAD one page (120 -> 121) -- 147 PT_LOAD pages
(121+15+11) + 16 stack + DDENV = demand 164, band
`3888..4052` inside fence headroom `4052..4096`
(`init/src/loader.rs` `limit: 4051` re-aimed to `4052`;
provenance segment appended to the limit comment chain, +0
lines, the lib.rs `5_260` loader arm holds).

Evidence: `kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_pidfd.rs`.
Sidecar: `kernel/logs/solo-integration/w25-pidfd.cmd.txt`.
