# w25-signal-delivery -- guest POSIX signal path proved e2e

Successor lane dispatched on `feat/w25-signal-delivery` off
`wave1/integration` (tip `d826473ef`). Goal: prove the POSIX
signal path end to end for the first time as a dedicated persona
path: a guest process installs a handler, a second process sends
the signal, the guest kernel delivers it (handler runs and
verifies the delivery payload), `rt_sigreturn` restores the
interrupted context -- plus the fatal half: SIGSEGV's default
action terminates a faulting child and `wait4` observes
`WIFSIGNALED` + `WTERMSIG == 11`. Process lifecycle
(fork/execve/waitpid/exit, w25-process-lifecycle) and the
interactive shell were already proven; the signal path itself was
never exercised. All work is tools + vmm_smoke-side (the leg is
declared test domain); zero kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone initramfs
(`pack-w25-sig-initramfs.sh`; the stock payload's /init is a
busybox shell and cannot be this lane's driver). The radix-12
payload window is 4096 slots shared with bzImage -- glibc
statics cannot ship (the w25-proc payload-budget ruling), so
every persona call is a direct x86_64 syscall through the shared
`src/w25-proc-uart.h` door plus the lane-local
`src/w25-sig-uart.h` signal layer (rt_sigaction/rt_sigprocmask/
rt_sigreturn/kill numbers, the 32-byte kernel sigaction ABI
layout, SA_SIGINFO/SA_RESTORER, sigsetsize 8). One binary only:
both children are fork-only off /init -- no execve is needed for
a second-process send (a forked child IS a distinct process with
its own pid).

`/init` (`src/w25-sig-init.c`) runs the chain:

- `rt_sigaction(SIGUSR1, {handler, SA_SIGINFO|SA_RESTORER,
  restorer, mask={}})` -- installs a three-argument SA_SIGINFO
  handler; SA_RESTORER supplies the user trampoline the kernel
  points the sigframe's return at (no libc exists to provide it).
- `rt_sigprocmask(SIG_BLOCK, {SIGUSR1})` -- the deterministic-
  order gate: the send lands while delivery is masked, so the
  pending signal is provably delivered by the unblock and the
  sender's `snd` line can never byte-merge with the handler's.
- `fork()` -> sender child: dup2's the go-pipe read end onto fd
  7, blocks on the go-byte, `kill(getppid(), SIGUSR1)`, emits
  `w25sg snd` (pid + ppid + rc), acks down fd 9, `_exit(0)`.
- parent: `w25sg fork`, go-byte, ack-read, `wait4` reap
  (`w25sg reap st=00000000` -- clean WIFEXITED), then
  `rt_sigprocmask(SIG_UNBLOCK)`. The pending SIGUSR1 delivers ON
  the unblock return path: the kernel builds an rt_sigframe on
  the live user stack and enters the handler.
- handler: emits `w25sg dlv` (sig + si_signo + si_code verbatim)
  and `w25sg hdl ok=1` (payload verified: sig==10, si_signo==10,
  si_code==SI_USER -- kill(2) origin), writes the static globals
  `w25sg_hit`/`w25sg_ok`, returns.
- handler `ret` -> restorer trampoline -> `rt_sigreturn` -- the
  kernel restores the interrupted frame; execution resumes at
  the post-syscall instruction. The parent reads the handler's
  globals and emits `w25sg ret rc=0 hit=1 hok=1` -- the `rc`
  field binds the unblock procmask's return code (rt_sigreturn
  itself produces no user-visible rc) -- memory state
  written inside the handler observed post-resume is itself part
  of the context-restore proof.
- fatal half: `fork()` -> crasher child gates on a second
  go-pipe, emits `w25sg arm`, stores through NULL -- #PF in
  user mode, no handler installed, the kernel's default action
  terminates it with SIGSEGV. Parent `wait4` observes
  `WIFSIGNALED` + `WTERMSIG == 11` verbatim (`w25sg seg rc=47
  st=0000000b sig=11 core=0`).
- `w25sg all` aggregates the six stages + `ok=1`; park in
  `pause()` (pid 1 must not exit).

Every marker goes raw on COM1 (ioperm + outb + THR-empty poll),
whole lines in a single pass -- the w19p discipline. The handler
emits through the same door (a syscall inside a user handler is
legal; nothing com1-side is in flight during the unblock window
by construction). Hush marks emit under the uncounted `w25sz`
prefix: `w25sz echo-off` and `w25sz mounts=` emit every run;
`w25sz printk-mute` is conditional on the
/proc/sys/kernel/printk open succeeding and did not emit in
this run (the packaged initramfs lacks that sysctl node -- the
sibling w25pz persona's carrier shows the same absence).

## The pending-delivery proof (wire order, not claim)

The evidence ordering IS the mechanism:

1. `w25sg ins rc=0 blk=0` -- handler installed, SIGUSR1 masked.
2. `w25sg snd pid=46 ppid=1 sig=10 rc=0` -- a second process's
   kill(2) succeeded while the target signal was masked.
3. `w25sg reap rc=46 st=00000000` -- the sender exited cleanly
   and was reaped; the pending signal is the only event left.
4. `w25sg dlv sig=10 sno=10 code=0` -- the unblock's return
   path delivered the pending signal: the kernel built the
   rt_sigframe and entered the handler (si_code=0 == SI_USER,
   kill origin).
5. `w25sg hdl ok=1` -- the handler verified the delivery
   payload in-context.
6. `w25sg ret rc=0 hit=1 hok=1` -- rt_sigreturn restored the
   interrupted frame; the handler's globals are observable.
   The `rc` is the unblock procmask's return code, not
   rt_sigreturn's (sigreturn yields no user-visible rc).
7. `w25sg arm pid=47 ppid=1` -> `w25sg seg rc=47 st=0000000b
   sig=11 core=0` -- the fatal child's armed mark precedes the
   parent's WIFSIGNALED + WTERMSIG==11 decode.

Because (2) precedes (4) on the same wire while the signal was
masked, the delivery is provably a PENDING delivery, and (7)'s
armed mark strictly preceding the seg decode shows the child
died by signal, not by exit path.

## Leg-side census (vmm_smoke, test domain)

`linux_leg.rs` gains six `w25sg`-prefix stage scans in the
THR-fed line arm and the tail-flush mirror (`w25sg ins/snd/dlv/
hdl/ret/seg`), and the teardown census prints
`w25sig done: ins= snd= dlv= hdl= ret= seg=` -- model-side
attestation that every stage crossed the UART door, leg-verified
rather than guest-claimed.

## Evidence

Canonical: `kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.log`
(buildroot 7.1.13 payload via `tools/linux-guest/build.sh`, the
packed persona initramfs overlaid at
`target/linux-guest/initramfs.cpio`; 106,678 lines; sha256
`58e34cd947e7d3db6fc069367ca6a0377814336f3f1032a90fc3e133f4016c26`).

Verbatim chain (carrier log):

```
:46619 [guest] veridian-ldd guest: w25sg init pid=1 ppid=0
:47802 [guest] veridian-ldd guest: w25sg ins rc=0 blk=0
:48895 [guest] veridian-ldd guest: w25sg fork rc=46
:50553 [guest] veridian-ldd guest: w25sg snd pid=46 ppid=1 sig=10 rc=0
:51974 [guest] veridian-ldd guest: w25sg reap rc=46 st=00000000
:53439 [guest] veridian-ldd guest: w25sg dlv sig=10 sno=10 code=0
:54458 [guest] veridian-ldd guest: w25sg hdl ok=1
:55804 [guest] veridian-ldd guest: w25sg ret rc=0 hit=1 hok=1
```

(In `w25sg ret rc=`, `rc` is the unblock procmask's return
code the resumed call produced -- rt_sigreturn has no
user-visible rc.)

```
:56949 [guest] veridian-ldd guest: w25sg fork2 rc=47
:58246 [guest] veridian-ldd guest: w25sg arm pid=47 ppid=1
:60023 [guest] veridian-ldd guest: w25sg seg rc=47 st=0000000b sig=11 core=0
:62084 [guest] veridian-ldd guest: w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1
```

Teardown census (same log):

```
:106668 [vmm_smoke] w25p done: pl=0 pc=0 ph=0 cx=0
:106669 [vmm_smoke] w25sig done: ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1
:106678 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

(the `w25p` counters honestly read zero -- the lifecycle persona
is not running on this carrier; the w25sg arms count only this
lane's marks.)

Verdict: FIXED -- the goal evidence is in the committed log:
handler install + mask (`ins rc=0 blk=0`), a second-process
kill(2) (`snd ... sig=10 rc=0`), the pending delivery into the
SA_SIGINFO handler with payload verified (`dlv sig=10 sno=10
code=0`, `hdl ok=1`), the rt_sigreturn resume with handler
globals observed (`ret rc=0 hit=1 hok=1`), the SIGSEGV
default-action terminate decoded by wait4 (`seg ... sig=11`),
and the `w25sig done` census counting every stage.

## Scope

`tools/linux-guest/` persona (w25-sig-init.c + w25-sig-uart.h +
pack script; the shared w25-proc-uart.h door is reused
byte-identical), `vmm_smoke/src/linux_leg.rs` census counters +
two counting arms + `w25sig done` print (test domain),
`kernel/logs/w25-signal-delivery/` evidence + `.gitignore`
negation, `docs/tracku/W25_SIGNAL_DELIVERY.md`, TRACK-U END
row, sidecar
`kernel/logs/solo-integration/w25-signal-delivery.cmd.txt`,
host pins `kernel/tests/r01a-host/src/r_w25_signal_delivery.rs`
(+ lib.rs x3 admits). Loader stage_span re-aimed: the merged tip
already re-measured at demand 135 (118 PT_LOAD = 95+12+11 at
both base and head -- the +1 drift arrived with merges after the
w25-guest-shell re-aim; this lane's census arms add zero
PT_LOAD pages) -- `limit: 4022 -> 4023` solo; at the
w25-tcp-listen merge the fused union ELF re-measured 119
PT_LOAD (96+12+11), demand 136, so the landed band is
`limit: 4024` with both provenance blocks carried.
ZERO kernel/src/shared bytes.
