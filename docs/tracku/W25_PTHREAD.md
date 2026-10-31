# w25-pthread -- first thread e2e in the guest

Successor lane dispatched on `feat/w25-pthread` off
`wave1/integration`. Goal: exercise the guest's thread path
end to end for the first time -- `pthread_create` verbatim as
`clone` with the NPTL flag set (shared mm, private stack, TLS
base installed by `CLONE_SETTLS`, parent-tid store via
`CLONE_PARENT_SETTID`, exit-side `CLONE_CHILD_CLEARTID`
write-0 + futex wake), a contended mutex driven on a real
futex word, `pthread_join` as a `FUTEX_WAIT` on the child's
ctid slot, a `detached` child that rendezvous-publishes and
lets the kernel drain its slot, `arch_prctl`
`ARCH_SET_FS`/`ARCH_GET_FS` TLS parity on the threads the
leg verifies (the main thread and joinable child A),
and `MAP_SHARED` visibility as the shared-memory
channel both children publish into. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone initramfs
(`pack-w25-pthread-initramfs.sh`; the stock payload's /init is
a busybox shell and cannot be this lane's driver). The
radix-12 payload window rules glibc statics out (the w25-proc
payload-budget ruling), so every call is a direct x86_64
syscall through the shared `src/w25-proc-uart.h` door plus the
lane-local `src/w25-pt-uart.h` thread/TLS layer: clone (nr 56)
with arg layout ptid@rdx ctid@r10 tls@r8 stack@rsi, futex (202,
NULL timeout explicit on the 4-arg door), arch_prctl (158,
ARCH_SET_FS 0x1002 / ARCH_GET_FS 0x1003), mmap/munmap (9/11),
sched_yield (24), nanosleep (35), gettid (186), exit (60).

`/init` (`src/w25-pthread-init.c`) runs the chain:

- `arch_prctl(ARCH_SET_FS, &main_tls)` then
  `ARCH_GET_FS`+inline `fs:0`/`fs:8` readbacks -- the TLS door
  on the main thread (`w25pt tl0 set= got= fs0= mgc=`), magic
  `0x4d41494e5f544c53` ("MAIN_TLS") carried in fs:8.
- `mmap` a 64KiB child stack + a `MAP_SHARED` page (`w25pt
  map stk= shm=`).
- `clone(W25_CLONE_PTHREAD_FLAGS, stk+len, &ta->ptid,
  &ta->ctid, &tls_a)` -- the NPTL create set verbatim
  (VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|SETTLS|PARENT_SETTID|
  CHILD_CLEARTID = 0x3d0f00). The kernel stores the child tid
  at `ptid` before clone returns; `ctid` starts -1 and the
  parent CAS-publishes the tid into it so the join slot is a
  live value until the kernel's exit clear (`w25pt crt tid=
  ptid=`).
- Contended mutex: parent + child A each run 300 iterations
  of `lock(); ctr++; nanosleep(1ms); unlock()` on one futex
  word. The 1ms hold sleep INSIDE the critical section is the
  load-bearing choice: on the guest's 1-vCPU run a plain
  `sched_yield` inside the lock is ignored -- the running leg
  raced all 300 iterations before the peer was ever scheduled
  (carrier: waits=0 waker=0; the same binary under host
  `taskset -c 0` read waits=599). A nanosleep removes the
  holder from the runnable set entirely, so the peer provably
  runs inside the hold, fails the cmpxchg, and parks on the
  futex word for real. `w25pt mtx waits= waitr= wakes= waker=
  ctr=`: `waits` every issued wait, `waitr` the ones that
  slept-and-woke (EAGAIN returns counted separately),
  `wakes`/`waker` the unlock-side wake traffic, `ctr` the
  2*300 exact-count verdict.
- `pthread_join`: the child parks on a rendezvous word
  (`w25pt_join_in`) until the parent publishes it -- i.e.
  until the parent is inside its join path -- then takes a
  200ms exit tail and `sys_exit`s. The parent polls
  `ta->ctid`: while nonzero it `FUTEX_WAIT`s (shared op --
  the exit wake is mm-shared-keyed; a `_PRIVATE` wait on ctid
  sleeps through it forever); the kernel's clear+wake lands
  inside the parent's registered sleep (`w25pt jn waits=
  woke= ctid= ret= done=`). The rendezvous + tail are what
  make the wake observable: without them the asymmetric
  alternation lets the child finish its leg early, its exit
  drains ctid before the parent's first poll, and the join
  counts the door but never the wake.
- `pthread_detach` analog: child B gets no join; it publishes
  its shm cell, sets `w25pt_det_done`, futex-wakes the
  rendezvous, exits -- the parent wakes and then sees the
  kernel-drained ctid slot (`w25pt det done= ctid= tries=
  tid=`).
- TLS parity on the verified threads (the main thread
  and joinable child A): `ARCH_GET_FS` returns the
  clone-installed base, `fs:0` reads the self-word, `fs:8`
  reads the per-child descriptor magic (`w25pt tls tid= fs=
  fs0= mgc=`). Detached child B's fs/fs0/mgc are recorded
  into its shared task struct but not checked by the leg
  (`ok_det` gates on the clone rc, ptid/tid/done/ctid).
- `MAP_SHARED` visibility: each child stores its magic into
  its own shm slot; the parent reads both back after join +
  rendezvous (`w25pt shm a= b=`).
- `munmap` both mappings (`w25pt unm rc=`), then the `w25pz
  all` aggregate -- every field derived from a recorded event
  -- and `park()` (pid 1 never exits).

Emit discipline is the w25 family discipline, hardened for
threads: COM1-raw only, whole-line emits, printk muted + tty
echo off before the first counted marker, hush marks under
the uncounted `w25pz` prefix -- the init/all banner marks
ride it too (renamed off `w25pt` at corr-w25-ptrace: the
ptrace leg's census ini/all needles aliased these emits
verbatim, F-W25PT-REV-1) -- and **single-emitter**: only
the parent writes COM1. Children record into shared structs;
the parent prints them. A child-emitted whole line still
fragments on the guest UART (observed: child marks dropped or
garbled mid-stream), so `w25pt_dbg_a[]` is the child's
progress channel and the parent renders it.

## The leg census (vmm_smoke/src/linux_leg.rs, test domain)

Nine `w25pt_*` counters declared beside the sibling lanes,
counted in the THR-fed uart line arm AND the tail-flush
mirror (`uart.line(uart.pending())`). The three
abort-capable marks -- `map fail`, `crt fail`, `unm fail`
-- are excluded in BOTH counting sites, so a fail mark can
never count as a stage mark (jn/det never emit fail marks
at all, and `crt fail` also fires from the detached
clone's failure path, so the exclusion is per-mark, not
per-stage). Teardown prints `w25pt done: map= tl0= crt=
jn= mtx= tls= det= shm= unm=` after the sibling census
blocks.

## Evidence (verbatim, committed carrier log)

`kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`
(111,388 lines, sha256
9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a --
the corr-w25-ptrace F-W25PT-REV-1 re-emit on the merged tip;
the pre-rename carrier ran 111,378 lines sha256
7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd),
zero kernel faults / unhandled faults / panics / BUG lines;
the runner record reads terminal-marker observed,
marker_misses=0):

    w25pz init pid=1 ppid=0
    w25pt map stk=00007fb56568f000 shm=00007fb56568e000 ok=1
    w25pt tl0 set=0000000000405130 got=0000000000405130 fs0=0000000000405130 mgc=4d41494e5f544c53 ok=1
    w25pt crt tid=374 ptid=374 ok=1
    w25pt jn waits=1 woke=1 ctid=0 ret=90 done=1 ok=1
    w25pt mtx waits=111 waitr=111 wakes=600 waker=111 ctr=600 ok=1
    w25pt tls tid=374 fs=0000000000405120 fs0=0000000000405120 mgc=a110cacedf000001 ok=1
    w25pt det done=1 ctid=0 tries=0 tid=375 ok=1
    w25pt shm a=00000000a5a5a5a5 b=000000005b5b5b5b ok=1
    w25pt unm rc=0
    w25pz all map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1 ok=1
    [vmm_smoke] w25pt done: map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

What each field proves:

- `crt tid=374 ptid=374` -- the clone returned the kernel's
  real tid and `CLONE_PARENT_SETTID` stored the identical
  value before create returned: the NPTL create door, not a
  fork-shaped shim.
- `mtx waits=N waitr=N waker=N ctr=600` -- the futex word
  parked real waiters and the unlock's wake found them
  (`waitr`, `waker` > 0) while the counter reads exactly
  2*300: contention with zero lost updates, on the guest's
  single vCPU.
- `jn waits=1 woke=1 ctid=0 ret=90 done=1` -- the parent's
  first futex_wait registered while the child's slot was
  still live; the kernel's CLONE_CHILD_CLEARTID clear+wake
  released exactly that wait (woke=1), and post-wake the slot
  reads 0 with the child's shm/return fields already visible:
  a true pthread_join rendezvous, not a reaped-after-fact
  poll.
- `tls fs= fs0= mgc=a110cacedf000001` -- the child's
  `CLONE_SETTLS` base reads back byte-identical through both
  `arch_prctl` and the inline `fs:0`/`fs:8` loads, carrying
  the lane's descriptor magic.
- `det done=1 ctid=0 tries=0 tid=375 ok=1` -- the
  detached child ran its own tid (375, distinct from
  child A's 374), signalled done with zero bound-poll
  retries, and the kernel drained its ctid with no join
  ever performed.
- `shm a=0xa5a5a5a5 b=0x5b5b5b5b` -- both children's
  MAP_SHARED stores are visible in the parent: shared-memory
  visibility through the real mm.
- `unm rc=0` then `all ok=1` -- cleanup landed and every
  stage's recorded verdict is 1.

Wire order on the single COM1 wire IS the causal proof:
init < map < tl0 < crt < jn < mtx < tls < det < shm <
unm < all < census. A suppressed stage shrinks its census
count; a lost wake prints `waits=0`/`woke=0`; an abort emits
a `fail` mark the census excludes. The census cannot pass
with any leg stubbed.

## Boundaries named honestly

- The carrier is the stock Alpine 6.6.14-0-virt kernel/bzImage
  overlaid with the persona cpio; clone/futex/arch_prctl/
  mmap all bound inside the real guest kernel -- no stub
  anywhere.
- The mutex is one futex word over two threads -- NPTL's own
  lock shape (cmpxchg fast path + WAIT_PRIVATE/WAKE_PRIVATE).
  Priority-inversion PI futexes (FUTEX_LOCK_PI) are a
  different door and are not claimed.
- The join proves CLONE_CHILD_CLEARTID's exit-side clear+wake;
  `pthread_join`'s return-value plumbing is proven via the
  shared record (`ret=90`), not a `void **` out-param.
- 1-vCPU only: the leg deliberately contends on UP
  scheduling; SMP contention on the guest is a different
  lane's stage.

## Bookkeeping

Doc this file; sidecar
`kernel/logs/solo-integration/w25-pthread.cmd.txt`; pins
`kernel/tests/r01a-host/src/r_w25_pthread.rs` (8 tests:
machinery_intact_at_tip, guest_init_wired,
carrier_log_pthread_proof, census_honest,
stage_span_reaimed, docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping); lib.rs x3
admits; TRACK-U +1 END row; .gitignore +2 negations;
loader.rs stage_span re-aim `limit: 4029` (FEATURED union ELF
re-measured on this tree: 124 PT_LOAD pages (100+13+11) + 16
stack + DDENV = demand 141, band 3888..4029 inside fence
headroom 4029..4096).

Verdict: FIXED.
