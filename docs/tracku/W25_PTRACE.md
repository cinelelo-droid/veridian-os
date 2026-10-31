# w25-ptrace -- first ptrace debugging e2e in the guest

Successor lane dispatched on `feat/w25-ptrace` off
`wave1/integration`. Goal: exercise the guest kernel's
ptrace debugging surface end to end for the first time --
`ptrace(PTRACE_TRACEME)` marking a forked child traced by
its real parent, the `wait4` stop decode (WIFSTOPPED with
the raised SIGSTOP in si_status), `PTRACE_PEEKDATA`/`PTRACE_POKETEXT`
reading and mutating tracee memory at the child's own
pipe-reported address (byte-exact both ways -- the resumed
child's own re-read returns the poked word),
`PTRACE_GETREGS` filling the real 216-byte
user_regs_struct (rip live, orig_rax a sane syscall
number), `PTRACE_CONT` resuming the tracee to exit, the
post-exit -ESRCH refusal, `PTRACE_ATTACH` seizing a
running second child with the wait4 group-stop
notification, `PTRACE_SINGLESTEP` executing one
instruction to a SIGTRAP stop, `PTRACE_DETACH` releasing
the tracee to free-run its bounded loop to exit, a
post-detach re-ATTACH probe answered verbatim, PEEKDATA
on the dead pid -ESRCH, and ATTACH on a non-child
(kthreadd, pid 2) refused -EPERM. The guest's earlier
process lanes proved fork/exec/wait wiring and every IPC
transport; the debugger's door was never exercised. All
work is tools + vmm_smoke-side (the leg is declared test
domain); zero kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-ptrace-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-ptrace-init.c` + the lane-local door
`src/w25-ptrace-uart.h` over the shared
`src/w25-proc-uart.h` raw-syscall layer (ptrace nr 101,
kill nr 62; the PTRACE_* request numbers, the x86_64
user_regs_struct field layout, and the wait4 status
decode all re-checked against the uapi headers).

The parent emits the counted `w25pt` marks; the traced
child and the attach-target second child emit `w25px`
marks. Wire order is causal and single-writer by
construction: child A's `w25px tme` lands only while the
parent is provably parked inside `wait4` (it emits,
raises SIGSTOP, and the parent's wait4 is what returns
next); child B's `w25px lup` lands only while the parent
is parked inside a blocking one-byte sync-pipe read
(the byte drops after the mark). After `PTRACE_CONT`
the tracee writes no COM1 bytes at all -- its observed
canary readback rides the ctl pipe and the parent prints
it in `obs`. No go/ack pipe pair is needed: the wait4/
sync-read parks are strictly stronger than the sibling
lanes' go/ack serializer (a free-running child cannot
emit, period).

Stage legs (each emits its counted mark only after its
rc check passed; an abort emits `w25pt fail <stage>` /
`w25px fail <stage>` -- the `fail` token between prefix
and stage name makes needle aliasing structurally
impossible, so the census carries zero fail-exclusion
guards):

* `init` -- banner, `pid=1 ppid=0` (persona is /init).
* `tme` (px) -- child A: TRACEME rc=0, publishes
  {&canary, canary} over the ctl pipe, `kill(self,
  SIGSTOP)`.
* `tme` -- the parent's wait4 returns the traced stop:
  `st=0x137f`, signal 19 decoded from si_status.
* `pek` -- PEEKDATA at the reported address returns the
  canary word byte-exact.
* `pok` -- POKETEXT installs a new word; a PEEKDATA
  re-read confirms the mutation live in the tracee.
* `grg` -- GETREGS decodes a live user_regs_struct:
  rip nonzero and under the user-canonical bound,
  orig_rax a real syscall number, cs verbatim.
* `cnt` -- CONT resumes the tracee (rc=0).
* `xit` -- wait4 reaps child A: `st=0x0700`, exit 7.
* `obs` -- the pipe's 8 bytes are the canary the resumed
  child re-read: the poked word, byte-exact (the tracee
  saw the poke in its own address space).
* `esx` -- GETREGS on the reaped pid: -ESRCH.
* `lup` (px) -- child B armed, then spins a bounded
  nanosleep loop (~2.5s; SIGSTOP cannot be ignored --
  the loop simply never self-stops, the ATTACH alone
  produces the stop).
* `att` -- ATTACH seizes the running child (rc=0) and
  wait4 reports the group-stop notification (SIGSTOP).
* `stp` -- SINGLESTEP executes one user instruction and
  the tracee stops again: SIGTRAP, `st=0x057f`. A kernel
  without the step path would answer -EIO/-ENOSYS --
  recorded verbatim either way.
* `rat` -- after DETACH, a fresh ATTACH on the
  free-running child: the honest answer recorded
  verbatim (rc=0 re-seized -- then detached again --
  or -ESRCH if the child already exited).
* `dtc` -- the DETACH rc plus child B free-running to
  exit 6 (`st=0x0600 xst=6`).
* `esr` -- PEEKDATA on reaped child A's pid: -ESRCH.
* `epm` -- ATTACH on pid 2 (kthreadd -- no child of
  this tracer): the honest refusal, -EPERM verbatim.
* `all` -- the aggregate verdict, every stage's ok flag.

## Census (vmm_smoke/src/linux_leg.rs)

Eighteen counters: the parent's sixteen `w25pt` stages
(ini/tme/pek/pok/grg/cnt/xit/obs/esx/att/stp/rat/dtc/
esr/epm/all) plus the two `w25px` child arm marks
(tme/lup), scanned on both the THR-line arm and the
tail-flush mirror (zero `fail`-exclusion clauses --
none can be needed) and printed as the `w25pt done:`
census line after the w25sm block, child fields named
`xtm`/`xlp`.

## Evidence

`kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log`
-- verbatim guest marks from the buildroot linux 7.1.13
carrier (CONFIG_SYSVIPC was already proven by the SysV
siblings; ptrace needs no CONFIG gate beyond the
defconfig's defaults). Invocation and verbatim gate
output recorded in
`kernel/logs/solo-integration/w25-ptrace.cmd.txt`.

Verbatim observed marks (this run):

```
w25pt init pid=1 ppid=0
w25px tme rc=0 a=0x0000000000405000 v=0x50ba5ec0ffee1122
w25pt tme st=0000137f sig=19 ok=1
w25pt pek a=0x0000000000405000 v=0x50ba5ec0ffee1122 ok=1
w25pt pok a=0x0000000000405000 w=0xdead5eedc0de7744 rb=0xdead5eedc0de7744 ok=1
w25pt grg rip=0x00000000004014f2 orx=62 cs=0x0000000000000033 ok=1
w25pt cnt rc=0 ok=1
w25pt xit st=00000700 xst=7 ok=1
w25pt obs v=0xdead5eedc0de7744 ok=1
w25pt esx rc=-3 ok=1
w25px lup pid=47 it=50
w25pt att rc=0 st=0000137f sig=19 ok=1
w25pt stp rc=0 st=0000057f sig=5 ok=1
w25pt rat rc=0 ok=1
w25pt dtc rc=0 st=00000600 xst=6 ok=1
w25pt esr rc=-3 ok=1
w25pt epm rc=-1 ok=1
w25pt all tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 ok=1
w25pt done: ini=1 tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 all=1 xtm=1 xlp=1
```

The carrier also carries the uncounted `w25nz`
hush chain -- three marks emitted before the first
counted mark (persona emit order: `printk-mute` ->
`echo-off` -> `mounts`; the printk write is muted and
the tty echo dropped before any counted line can
garble).

The FIRST hush mark is `w25nz printk-mute`, which
landed at :43184 mangled worst of the three, verbatim
wire form:

```
[guest] ?veridian-ldd guest:e w25ncz prhintk-omute  rc=1w
```

-- the uncounted prefix itself shredded to `w25ncz`,
the keyword to `prhintk-omute`, a stray `w` on the rc;
rc=1 is legible, so the mute DID land and the
post-mute printk silence is real. `w25nz echo-off`
landed at :44356 carrying the `ver1idian` byte-mangle
on the banner word; `w25nz mounts=` landed clean at
:45345. The `w25nz` prefix is uncounted by design --
early-wire bytes land while the host-side line
assembly warms up -- and every counted
`w25pt`/`w25px` mark landed intact.

Two sequencing facts the run taught, recorded so the next
lane does not re-derive them:

* PEEK* `data` is a TRACER-side out-pointer:
  `generic_ptrace_peekdata` `put_user()`s the read word to
  `data`, not a syscall return value (glibc's wrapper hides
  this by passing a local). `data=0` answers -EFAULT; -EIO
  is the kernel's copied!=size bound; -ESRCH on a dead pid
  fires before the pointer is touched.
* A re-ATTACH posts its own stop notification: consume it
  (wait4) BEFORE the second DETACH or the pending SIGSTOP
  lands post-detach and freezes the released tracee for
  good (observed mid-loop `st=0x137f` until consumed).

Foreign staged feeds named inert: the persona never
reads the console (the /dev/ttyS0 open is the ECHO-off
ioctl only), so the w13/w14/w15/w20/w21/w24/w25fp/w25fm/
w17 staged scripts park unread in the RX FIFO.

## Not exercised (the door's negative space)

This lane covers the TRACEME/ATTACH attach models,
PEEKDATA/POKETEXT word transfers, GETREGS reads, the
CONT/SINGLESTEP/DETACH control ops, and the
-ESRCH/-EPERM refusal edges. The rest of the ptrace
surface is unexercised and this lane claims nothing for
it:

* `PTRACE_PEEKTEXT`/`PTRACE_POKEDATA` (the flipped
  text/data direction of each exercised arm -- the lane
  ran PEEKDATA + POKETEXT), `PTRACE_PEEKUSER`/
  `PTRACE_POKEUSER` (the user-area/register peek-poke
  forms), `PTRACE_SETREGS` (register WRITE -- only the
  read direction is proven), `PTRACE_GETFPREGS`/
  `PTRACE_SETFPREGS` (FP/XSAVE state), and
  `PTRACE_GETSIGINFO`/`PTRACE_SETSIGINFO` (the siginfo
  door).
* Resume-time signal injection: every CONT/RESTART here
  passed `data=0`; resuming a tracee while delivering a
  nonzero signal is unproven.
* The `PTRACE_SYSCALL` family (per-syscall-entry/exit
  stops), `PTRACE_SYSGOOD`, `PTRACE_SYSEMU`/
  `PTRACE_SYSCALL_SINGLESTEP`, and the `PTRACE_SEIZE`/
  `PTRACE_INTERRUPT`/`PTRACE_LISTEN` group-stop machinery
  together with its `PTRACE_O_*` option event stops
  (exec/fork/vfork/clone/exit/seccomp).
* The `-EIO` unmapped-peek door is named by mechanism
  (the kernel's copied != word-size bound on
  generic_ptrace_peekdata) but never fired on this wire
  -- every peek hit a mapped address.
* `PTRACE_GETREGS` on a running (not stopped) tracee --
  every regs read here ran after a proven stop; the
  -EIO/-EINVAL running-read refusal edge is unproven.

## stage_span

The eighteen census arms + census print grew the
FEATURED union ELF's first PT_LOAD one page:
re-measured on the built ELF (agent.ld-linked,
`--features w22-virtio-console`, readelf per-segment
page-span + 16 stack + DDENV) -- 139 PT_LOAD pages
(114+14+11), demand 156, `init/src/loader.rs`
`limit: 4043 -> 4044`, band 3888..4044 inside the
4044..4096 fence headroom.
