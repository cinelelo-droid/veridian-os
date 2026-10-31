# w25-process-lifecycle -- guest fork/execve/waitpid/exit-status chain proved e2e

Successor lane dispatched on `feat/w25-process-lifecycle` off
`wave1/integration` (tip `16dd14b4f`). Goal: prove the userland
process lifecycle end to end for the first time as a dedicated
persona path: `fork()` -> child `execve()` of a DISTINCT binary ->
child `_exit(42)` -> parent `waitpid()` -> `WIFEXITED` +
`WEXITSTATUS == 42` verified in-process -> the whole chain printed
-> clean park. Staged `/bin/sh` commands already execute post-exec
(w24-post-exec-io) and SYS_PROCESS_EXIT exists, but the lifecycle
was never proven as a path. All work is tools + vmm_smoke-side
(the leg is declared test domain); zero kernel/src bytes.

## The persona (tools/linux-guest)

Three `-nostdlib` static binaries packed as a standalone
initramfs (`pack-w25-proc-initramfs.sh`; the stock payload's
/init is a busybox shell and cannot be this lane's driver). The
radix-12 payload window is 4096 slots shared with bzImage
(~3,545 pages) -- three ~900 KB glibc statics overflowed it on
the first carrier attempt (`payload staging FAILED`), so every
persona call is a direct x86_64 syscall through the shared
`src/w25-proc-uart.h` door (~10 KB per binary, initramfs ~31
KB):

- `/init` (`src/w25-proc-init.c`) -- the parent. Prints its own
  getpid/getppid, forks, waits, decodes the status, verifies the
  full chain, prints a summary census line, then parks in
  `pause()` (pid 1 must not exit).
- `/bin/w25exit` (`src/w25-proc-exit.c`) -- the reaped child.
  Reached ONLY through the parent's execve: its first marker
  landing on the wire IS the exec proof -- a binary never linked
  into /init is emitting. Prints its own getpid/getppid (ppid
  must read the parent's 1), holds past the parent's probe,
  prints the exit marker, `_exit(42)`.
- `/bin/w25hold` (`src/w25-proc-hold.c`) -- the held child,
  reached through a second fork+execve. Prints its identity once
  then parks forever: its job is persistence, not exit -- the
  leg's task census walks it as a live task_struct
  (`comm=w25hold`).

Every marker goes raw on COM1 (`ioperm` + `outb`, byte-at-a-time
with the THR-empty poll) -- COM1-raw ONLY, whole lines in a
single pass. The w19p discipline: `/dev/console` writes double
the byte stream onto the same UART and the carrier's [guest]
line assembler merges the writes byte-interleaved. Two more
interleave classes sat inside the persona itself: the hush marks
(printk-mute / echo-off / mounts) can race residual kernel bytes
before the mute lands, so they emit under the uncounted `w25pz`
prefix; and a parent's line byte-interleaved with a child's when
both emitted inside one scheduling window (each outb its own
port-IO exit -- observed verbatim on an early run: `w25pl fork
rc=` and `w25pc exec pid=` merged into one line). The
serializer is a PIPE, not a sleep -- guest-time nanosleep
elapses near-instantly on the wire when the emulated clock
outruns wall time: the child dup2's the go-pipe's read end onto
fd 7 before execve and blocks until the parent's own lines are
emitted; the held child acks down fd 9 so `w25pl done` provably
follows `w25ph hold`. Before the first counted marker, init
mounts proc+devtmpfs, writes `0` to `/proc/sys/kernel/printk`,
and drops the console tty's RX echo (TCSETS on /dev/ttyS0) --
printk-mute plus echo-off leave com1_raw the single writer.

## The wait-blocking proof (wire order, not claim)

The evidence ordering IS the mechanism:

1. `w25pl init pid=1 ppid=0` -- the parent's own identity.
2. `w25pl fork rc=<N> child=<N>` -- fork's return IS the child
   pid, printed before any wait.
3. `w25pl wait0 rc=0 st=00000000` -- the WNOHANG probe fired
   while the child was verifiably alive (parked on the go-pipe
   read): no reapable status yet.
4. `w25pc exec pid=<N> ppid=1` -- the exec'd child's own view,
   unblocked by the go-byte: same pid the fork named, parent
   read back as 1.
5. `w25pc exit 42` -- emitted immediately before `_exit(42)`:
   the last guest byte the child can produce.
6. `w25pl wait rc=<N> st=00002a00 exited=1 xst=42` -- the
   parent's waitpid return, decoded: `st=0x2a00` is WIFEXITED
   (low 7 bits zero) with WEXITSTATUS 42 in the next byte.

Because (5) precedes (6) on the same wire, the wait genuinely
blocked: a waitpid that returned early would have printed before
the child's exit marker existed. (4) is the honest control half
-- a probe that found nothing to reap while the child ran.

## Parentage honesty

getpid/getppid print on all three sides: init `pid=1 ppid=0`,
exit-child `pid=<N> ppid=1`, hold-child `pid=<N> ppid=1`. The
fork rc equals the exec'd child's own getpid, and the wait rc
names the same pid back. Kernel-side corroboration comes free:
the leg's halt-bound `w16 task` census walks the guest task list
at the park and finds `comm=w25hold` as a live task_struct --
a fork+execve product the model itself enumerates; the reaped
exit-42 child's absence from that list is equally honest.

## Leg-side census (vmm_smoke, test domain)

`linux_leg.rs` gains marker-line scans in the THR-fed line arm
(and the tail-flush mirror): `w25p_pl` counts the parent's lines
(init/fork/wait0/wait/fork2/done = 6 on a clean chain), `w25p_pc`
the exit-child's (exec/exit = 2), `w25p_ph` the held child's
(hold = 1), `w25p_cx` the child-exit-marker subset of `pc` (= 1).
The teardown census prints them as `w25p done: pl= pc= ph= cx=` --
model-side attestation that every chain step crossed the UART
door, leg-verified rather than guest-claimed.

## Evidence

Canonical: `kernel/logs/w25-process-lifecycle/carrier-release.host-smp1-m768.log`
(buildroot 7.1.13 payload via `tools/linux-guest/build.sh`, the
packed persona initramfs overlaid at
`target/linux-guest/initramfs.cpio`).

Verbatim chain (carrier log):

```
46575:[guest] veridian-ldd guest: w25pl init pid=1 ppid=0
47954:[guest] veridian-ldd guest: w25pl fork rc=46 child=46
49374:[guest] veridian-ldd guest: w25pl wait0 rc=0 st=00000000
50686:[guest] veridian-ldd guest: w25pc exec pid=46 ppid=1
51683:[guest] veridian-ldd guest: w25pc exit 42
53548:[guest] veridian-ldd guest: w25pl wait rc=46 st=00002a00 exited=1 xst=42
54982:[guest] veridian-ldd guest: w25pl fork2 rc=47 child=47
56291:[guest] veridian-ldd guest: w25ph hold pid=47 ppid=1
58231:[guest] veridian-ldd guest: w25pl done fork=46 wait=46 hold=47 xst=42 ok=1
```

Teardown census (same log):

```
102655:[vmm_smoke] w16 tasks head=0xffff888003dcb2e8
102740:[vmm_smoke] w16 task pid=47 comm=0x646c6f683532770x0 st=0x1 oncpu=0 stack=0xffffc90000198000
102782:[vmm_smoke] w25p done: pl=6 pc=2 ph=1 cx=1
102791:[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Verdict: FIXED -- the goal evidence is in the committed log:
fork rc + child pid verbatim, child-side exec + marker +
exit(42), parent waitpid rc + `st=00002a00` (status 42), the
`w25p done` census line, and the `w16 task` census naming
`comm=w25hold`.

## Scope

`tools/linux-guest/` persona (3 sources + pack script),
`vmm_smoke/src/linux_leg.rs` census arms (test domain),
`kernel/logs/w25-process-lifecycle/` evidence + `.gitignore`
negation, `docs/tracku/W25_PROCESS_LIFECYCLE.md`, TRACK-U END
row, sidecar
`kernel/logs/solo-integration/w25-process-lifecycle.cmd.txt`,
host pins `kernel/tests/r01a-host/src/r_w25_process_lifecycle.rs`
(+ lib.rs x3 admits). Loader stage_span re-aimed: the census
arms + print grew the runner ELF three PT_LOAD pages (116 total,
demand 133) -- `limit: 4018 -> 4021`, the loader's own denial
line on the first carrier attempt. ZERO kernel/src/shared bytes.
