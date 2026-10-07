# W25-MEMBARRIER -- first membarrier(2) inter-CPU barrier
# door end-to-end in the guest: the MEMBARRIER_CMD_QUERY
# advertised-command mask (the ten-command 0x3ff readback
# plus the cpu_id-ignored contrast), the per-command refusal
# taxonomy (-EINVAL on the flags word for every command
# except RSEQ's FLAG_CPU door, -EINVAL on unknown/negative/
# multi-bit cmd, -EPERM on the unregistered private-
# expedited family), the expedited registration state
# machine (GLOBAL_EXPEDITED's missing READY gate vs the
# private family's -EPERM -> register -> 0 cycles), the
# FLAG_CPU doors (self cpu -> 0, bad/offline cpu a silent
# no-op -> 0), the GET_REGISTRATIONS mask readback, and a
# REAL ordering interaction (a CLONE_VM child's
# {r1=y;barrier;r2=x} sampled against the parent's
# {x=1; MEMBARRIER_CMD_PRIVATE_EXPEDITED_SYNC_CORE; y=1}
# window over 128 iterations on a 2-vCPU guest), the join/
# munmap teardown, and the mb/it/thr call ledger

This lane lands the first **membarrier(2) surface as the
measured object** in the guest: membarrier (syscall nr 324)
was never called anywhere in the corpus -- no persona issued
the cmd/flags/cpu_id door, so the whole contract sat
unmeasured: which commands the running kernel advertises,
how the refusal taxonomy splits (-EINVAL vs -EPERM vs the
silent no-ops), and what the ordering door actually does
between two threads' store/load windows.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-membarrier-uart.h` door header
(membarrier 324; the ten single-bit command literals QUERY 0
through GET_REGISTRATIONS 512; MEMBARRIER_CMD_FLAG_CPU; the
errno magnitudes EPERM 1 / EINVAL 22; the three-arg
`w25mb_mb` door; the signed i64 printer) layered over
`w25-pt-uart.h` -- the ordering stage needs a second thread,
and the pt layer carries the proven clone/futex/mmap/munmap
machinery (CLONE_VM shares the mm the private doors register
on). Every verdict was host-probed on 6.8.0-1061-aws under
`sudo unshare --fork --pid --mount-proc` BEFORE the guest
run (kernel/logs/w25-membarrier/host-probe.log: QUERY 1023,
flags -EINVAL on all nine non-RSEQ commands, cpu_id dropped
without FLAG_CPU, unknown/negative/multi-bit cmd -EINVAL,
GLOBAL + GLOBAL_EXPEDITED 0, REGISTER_* 0 idempotent, the
private family's -EPERM unregistered gate, RSEQ FLAG_CPU
self -> 0 / bad cpu silent 0, GET_REGISTRATIONS 340) and
cross-verified against the 6.6 kernel/sched/membarrier.c
dispatch.

Two real-kernel-vs-docs corrections the host probe +
6.6-dispatch cross-verification confirm; the guest wire
confirms each outcome verdict (for FLAG_CPU the observed
0 rides the single-mm early return -- the named mechanism
is real but unexercised by this wire, see below):

- **GLOBAL_EXPEDITED has no registration gate.** The man
  page shape implies -EPERM unregistered; the 6.6
  `membarrier_global_expedited()` dispatch carries no READY
  check at all -- the door returns 0 for an unregistered
  caller (verified host + guest). The -EPERM gate exists
  only on the PRIVATE_EXPEDITED family, each checking its
  own READY bit.
- **FLAG_CPU bad cpu_id is a silent no-op.** The RSEQ door
  (the only command accepting FLAG_CPU) treats
  cpu_id >= nr_cpu_ids or an offline cpu as a no-op
  returning 0 -- not -EINVAL. A nonzero cpu_id on a
  non-FLAG_CPU call is dropped, never validated. The
  mechanism is real in the v6.6 dispatch
  (membarrier_private_expedition's
  `cpu_id >= nr_cpu_ids || !cpu_online -> out`), but
  this wire never reaches it: both FLAG_CPU calls run
  before the ord clone, so mm_users==1 and the
  dispatch's `flags != SYNC_CORE && (mm_users==1 ||
  num_online_cpus()==1)` early return answers 0 before
  cpu_id is consulted -- the observed bc=0 lands on the
  single-mm early return, and the single-threaded host
  probe rides the same shadow. The cpu_id gate is
  unexercised; the wire proves only the
  silent-0-vs--EINVAL contrast.

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0 (the
  persona IS /init).
- **The QUERY door.** `qry` reads the advertised mask:
  m=1023 is the full ten-command BITMASK (QUERY's zero
  value is not a bit; GLOBAL would clear only under
  nohz_full). cp=1023 is the cpu_id-ignored contrast --
  QUERY with cpu_id=7 still returns the mask because the
  dispatch forces cpu_id to -1 without FLAG_CPU.
- **The refusal taxonomy.** `ufl` -EINVAL (QUERY with a
  flags word); `unk` -EINVAL x2 (cmd 1024 past
  GET_REGISTRATIONS' bit; nb=-EINVAL on a negative cmd);
  `mlt` -EINVAL (cmd 3 -- commands are single-bit values, a
  bitmask is not a command); `glf` -EINVAL (GLOBAL +
  flags); `pxf` -EINVAL (PRIVATE_EXPEDITED + FLAG_CPU --
  the flag door exists only on RSEQ); `rqf` -EINVAL (RSEQ
  with FLAG_CPU|bad-bit -- even the flag door masks to
  FLAG_CPU only); `grf` -EINVAL (GET_REGISTRATIONS +
  flags).
- **The shared-alias door.** `glb` rc=0 and cp=0 -- GLOBAL
  runs its synchronize_rcu() on SMP (the guest is --smp 2),
  cpu_id=7 ignored.
- **The expedited registration state machine.** `gxp` 0
  unregistered (the missing-gate correction), `rge` 0,
  `gxe` 0 registered; then the three private-family cycles
  `pxp`/`rpe`/`pxe` (-EPERM -> register -> 0), `sxp`/`rsc`/
  `sxs`, `rqp`/`rrs`/`rqx` -- each private door checks its
  own READY bit, so every -EPERM probe precedes its
  REGISTER_* counterpart in wire order.
- **The FLAG_CPU doors.** `rqc` rc=0 on cpu 0 (self); bc=0
  on cpu 9999 -- a silent no-op, valid. The observed 0
  comes via the single-mm early return (mm_users==1 at
  both calls, pre-clone); the cpu_id gate is unexercised
  by this wire.
- **The registrations readback.** `grg` rc=340 -- the mask
  of the four REGISTER_* commands this mm holds (4|16|64|
  256).
- **The ordering litmus.** `ord` clones a CLONE_VM child
  (crt=<tid>), then runs 128 iterations: parent publishes
  x=0/y=0, arms the rendezvous, stores x=1, calls
  membarrier(PRIVATE_EXPEDITED_SYNC_CORE) -- the one
  expedited door with no single-CPU early return: it
  smp_call_function's ipi_sync_core even on UP, and on this
  2-vCPU guest it IPIs the runqueues carrying this mm --
  then stores y=1. The child, awakened through the futex
  rendezvous, samples r1=y then (after a full barrier)
  r2=x and releases. The forbidden outcome r1==1 && r2==0
  (y observed, x not) is the kernel-doc bug the door exists
  to prevent; forb=0 records what the guest hardware
  measured. crt=<tid> + it=128 bind the shape; the
  forbidden count is the guest's own observation, not a
  doc's promise.
- **The teardown + ledger.** `cls` signals the child out,
  joins on the CHILD_CLEARTID futex (the exit-side clear+wake
  keys on the shared mm, so the wait rides FUTEX_WAIT
  shared), and munmaps the child's stack: u=3. `cnt`
  mb=155 it=128 thr=1 -- 27 fixed doors + 128 litmus calls,
  128 iterations, 1 created thread (the rendezvous's futex
  sleeps are scheduler-paced and deliberately uncounted --
  only fixed-count doors bind). `all` re-derives every
  stage flag.

The carrier's `w25mb done:` census counts the twenty-eight
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] veridian-ldd guest: w25mb ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25mb qry m=1023 cp=1023 ok=1
    [guest] veridian-ldd guest: w25mb ufl rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb unk rc=-22 nb=-22 ok=1
    [guest] veridian-ldd guest: w25mb mlt rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb glb rc=0 cp=0 ok=1
    [guest] veridian-ldd guest: w25mb glf rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb gxp rc=0 ok=1
    [guest] veridian-ldd guest: w25mb rge rc=0 ok=1
    [guest] veridian-ldd guest: w25mb gxe rc=0 ok=1
    [guest] veridian-ldd guest: w25mb pxf rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb pxp rc=-1 ok=1
    [guest] veridian-ldd guest: w25mb rpe rc=0 ok=1
    [guest] veridian-ldd guest: w25mb pxe rc=0 ok=1
    [guest] veridian-ldd guest: w25mb sxp rc=-1 ok=1
    [guest] veridian-ldd guest: w25mb rsc rc=0 ok=1
    [guest] veridian-ldd guest: w25mb sxs rc=0 ok=1
    [guest] veridian-ldd guest: w25mb rqp rc=-1 ok=1
    [guest] veridian-ldd guest: w25mb rrs rc=0 ok=1
    [guest] veridian-ldd guest: w25mb rqx rc=0 ok=1
    [guest] veridian-ldd guest: w25mb rqf rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb rqc rc=0 bc=0 ok=1
    [guest] veridian-ldd guest: w25mb grg rc=340 ok=1
    [guest] veridian-ldd guest: w25mb grf rc=-22 ok=1
    [guest] veridian-ldd guest: w25mb ord crt=374 it=128 forb=0 ok=1
    [guest] veridian-ldd guest: w25mb cls u=3 ok=1
    [guest] veridian-ldd guest: w25mb cnt mb=155 it=128 thr=1 ok=1
    [guest] veridian-ldd guest: w25mb all ini=1 qry=1 ufl=1 unk=1
            mlt=1 glb=1 glf=1 gxp=1 rge=1 gxe=1 pxf=1 pxp=1 rpe=1
            pxe=1 sxp=1 rsc=1 sxs=1 rqp=1 rrs=1 rqx=1 rqf=1 rqc=1
            grg=1 grf=1 ord=1 cls=1 ok=1
    [vmm_smoke] w25mb done: ini=1 qry=1 ufl=1 unk=1 mlt=1 glb=1
            glf=1 gxp=1 rge=1 gxe=1 pxf=1 pxp=1 rpe=1 pxe=1 sxp=1
            rsc=1 sxs=1 rqp=1 rrs=1 rqx=1 rqf=1 rqc=1 grg=1 grf=1
            ord=1 cls=1 cnt=1 all=1 mb=155 it=128 thr=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

CARRIER EVIDENCE CAVEAT: the wave1/integration tip at lane
base (7fc26d3e7) wedges every carrier-gated guest before
/init -- F-IRQ-7's per-inject `vcpu_kick` makes
`VcpuObject::run` early-return `VmExit::Kick` before the
backend consumes `pending_vector`/`staged_inject`, and the
re-kick on each refused commit starves the backend forever.
This log was produced with a LOCAL-ONLY vm.rs experiment
patch (consume the kick without the early Kick return;
never committed) purely to let the guest reach /init -- the
w25mb verdicts themselves are guest-executed membarrier
results over UART, not a product of the patch (the patch
only gates WHEN the backend runs, never what the syscall
answers). Reported upstream as an integrator-owned defect.
