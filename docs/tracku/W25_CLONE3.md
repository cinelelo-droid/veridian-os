# W25-CLONE3 -- first clone3 path end-to-end in the guest

This lane lands the first **clone3** path in the guest: the new
struct-clone-args ABI (x86_64 nr 435) that supersedes the
five-argument clone door. `clone3` takes a pointer to
`struct clone_args` -- eleven u64 slots = 88 bytes
(CLONE_ARGS_SIZE_VER2; the kernel accepts 64 <= size <=
PAGE_SIZE and zero-checks any tail past the version it knows) --
plus the size. The lane proves the whole contract:

- `clone3(flags=0, exit_signal=SIGCHLD)` mints a fork-equivalent
  child (the CoW copy shares the parent's stack image) which
  `exit_group(42)`s; `wait4` reaps st=0x00002a00 verbatim.
- `clone3(CLONE_PIDFD, exit_signal=SIGCHLD, pidfd=&slot)` mints
  child-2 AND the pidfd descriptor **at clone time** -- the flag
  stores the fd into the caller's `*pidfd` while the return
  value is the child pid, so no `pidfd_open` is needed. The
  minted fd polls with the identical semantics w25-pidfd proved
  on the pidfd_open descriptor: `poll(pfd, POLLIN, 0)` on the
  provably-alive go-gated child reads 0 fds / revents 0, the go
  byte releases it into `exit_group(43)`, and a bounded retry
  reads `1|POLLIN` on the zombie window -- the exit observable
  ahead of the reap (the descriptor pins the pid object, not a
  live task). `wait4` reaps st=00002b00 xst=43 verbatim.
- `clone3(set_tid={4242}, set_tid_size=1, CLONE_PARENT_SETTID)`
  mints child-3 with the requested tid: three parent-side
  proofs -- the clone3 return value itself is 4242, the
  `*parent_tid` store reads 4242, and the child's OWN
  `getpid()` comes back 4242 down a pipe (pipe bytes are the
  only child->parent channel; COM1 stays single-writer).
  `wait4` reaps the named pid with exit status 0.
- `clone3(CLONE_VFORK, exit_signal=SIGCHLD)` mints child-4
  whose `exit_group(44)` releases the vfork completion
  suspension; `wait4` reaps st=00002c00 verbatim.
- Refusal bounds, all verbatim `-EINVAL`:
  `CLONE_PIDFD|CLONE_THREAD` (a thread-group member must share
  its leader's pidfd -- `clone3_args_valid` rejects the pair
  before anything is minted); `size` 8 < CLONE_ARGS_SIZE_VER0;
  `set_tid_size` 33 > MAX_PID_NS_LEVEL (32); `stack` set with
  `stack_size` 0. Every refusal door carries a child-guard: if
  a kernel ever ACCEPTED one, the minted child exits at once
  instead of running on as a second COM1 writer (the
  CLONE_THREAD door's guard is `exit`, not `exit_group` -- a
  thread shares the parent's address space).

Differentiated from the sibling process lanes:
`w25-fork-exec` proved fork/exec through the legacy clone door
and `w25-pthread` proved CLONE_THREAD stacks, but the
struct-clone-args ABI -- the fd-minting CLONE_PIDFD flag, the
set_tid array, the sized-args versioning -- never ran.
`w25-pidfd` proved pidfd_open'd descriptors; this lane proves
the clone-time mint composes with the same poll machinery.

The guest personality is
`tools/linux-guest/src/w25-clone3-init.c` (static `-nostdlib`
init; whole-line marks on COM1 via the lane-local
`w25-clone3-uart.h` door, which sits ON
`w25-pidfd-uart.h`'s poll door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-clone3-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img` member: a clone3
child is a pure task object; the image carries `/init` + the
dev nodes + `/proc` alone.

The "child that sleeps" is deterministic by construction: the
guest's CLOCK_MONOTONIC races ~6000x wall under this KVM
carrier (the w25-posix-timer measurement), so a nanosleep nap
cannot order "poll before exit" vs "poll after exit". Child-2
instead blocks on a `pipe` read until the parent's go byte
lands, then `exit_group(43)`.

The persona is single-writer end to end: every child never
touches COM1 (child-1 only exits; child-2 only reads the pipe;
child-3 only writes its getpid down the pipe; child-4 only
exits), so wire order IS the causal order
`ini < cl3 < xit < pid < pl0 < go < pl1 < xi2 < tid < vfk <
ref < all`.

## Stage wire (verbatim marks)

```
w25cl ini pid=1 ppid=0
w25cl cl3 kid=<pid> ok=1     # clone3(flags=0, SIGCHLD) child minted
w25cl xit pid=<pid> st=0x00002a00 xst=42 ok=1
    # wait4 reaps the fork-equivalent exit verbatim
w25cl pid kid=<pid2> fd=<fd> ok=1
    # clone3(CLONE_PIDFD): fd minted into *pidfd at clone time
w25cl pl0 rc=0 ev=0 ok=1     # poll(pfd, POLLIN, 0) on live child -> 0/0
w25cl go rc=1 ok=1           # release byte: child -> exit_group(43)
w25cl pl1 rc=1 ev=1 tr=<n> ok=1
    # bounded retry polls 1 fd, POLLIN, while the child is a
    # ZOMBIE -- the real pidfd poll semantic (exit observable
    # ahead of the reap); tr counts tries in 1..=200
w25cl xi2 pid=<pid2> st=0x00002b00 xst=43 ok=1
    # wait4 reaps child-2's exit verbatim
w25cl tid rc=4242 ptid=4242 cpid=4242 w=4242 xst=0 ok=1
    # set_tid={4242} + CLONE_PARENT_SETTID: clone3 rc, the
    # *parent_tid store, and the child's own getpid() all read
    # the requested tid; wait4 reaps the named pid
w25cl vfk kid=<pid4> w=<pid4> st=0x00002c00 xst=44 ok=1
    # CLONE_VFORK completion: the parent's wait4 reaps the
    # released child's exit verbatim
w25cl ref r1=-22 r2=-22 r3=-22 r4=-22 ok=1
    # CLONE_PIDFD|CLONE_THREAD / size<64 / set_tid_size>32 /
    # stack without stack_size -- all verbatim -EINVAL
w25cl all ini=1 cl3=1 xit=1 pid=1 pl0=1 go=1 pl1=1 xi2=1 tid=1 vfk=1 ref=1 ok=1
```

Honest bound: if the guest kernel refuses the clone3 door
(-ENOSYS or -EPERM at clone3), the persona prints
`w25cl bnd rc=<neg>` verbatim and parks -- the lane bounds at
the refusal, never a fabricated pass. Structural aborts print
`w25cl fail <stage>` with the `fail` token BEFORE the stage
tag so a fail mark can never substring-match a counted
`w25cl <stage> ` needle.

## Syscall door (x86_64)

`clone3`=435, `exit`=60 (the thread-guard) in the lane-local
`w25-clone3-uart.h`; `poll`=7 + `struct w25_pollfd` +
`W25_POLLIN` ride the included `w25-pidfd-uart.h`; and
`pipe`/`wait4`/`open`/`read`/`write`/`ioctl`/`mount`/`pause`/
`getpid`/`getppid`/`exit_group` sit on the shared
`w25-proc-uart.h` -- byte-frozen by sibling rev pins, included
only. Flags: CLONE_PIDFD=0x1000, CLONE_VFORK=0x4000,
CLONE_THREAD=0x10000, CLONE_PARENT_SETTID=0x100000. SIGCHLD=17;
EINVAL=22. `struct w25_clone_args` is 88 bytes (flags @0,
pidfd @8, child_tid @16, parent_tid @24, exit_signal @32,
stack @40, stack_size @48, tls @56, set_tid @64,
set_tid_size @72, cgroup @80).

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed): the
union leg paces earlier generations' door-script bytes
(`w24 m fed`, `w25fp fed`) onto COM1 RX during the run. Inert
for this lane -- the persona opens `/dev/ttyS0` only for the
ECHO-off ioctl and never reads the console.

## Census

The leg counts all thirteen stage markers in both the THR-line
arm and the tail-flush mirror (`w25cl <stage> ` needles with
trailing space, so `w25cl fail <stage>` lines can never alias
a stage) and prints
`w25cl done: ini= cl3= xit= pid= pl0= go= pl1= xi2= tid= vfk= ref= bnd= all=`
at census time, strictly after the w25pf block. `bnd` counts
the refusal mark -- 0 on a passing run, 1 iff the kernel
refused the door (and then the earlier stage fields are 0 too:
the lane BOUND, it did not pass).

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the lane-tip tree: the
thirteen `w25cl` census arms plus the `w25cl done` print grew
the first LOAD one page (122 -> 123) -- 149 PT_LOAD pages
(123+15+11) + 16 stack + DDENV = demand 166, band
`3888..4059` HELD inside fence headroom `4059..4096` (the
middle LOAD read 21 -> 15 on the intervening rev-lane merges
since the integrator's measure, so the recorded band still
contains the real demand; provenance segment appended to the
limit comment chain, +0 lines).

Evidence: `kernel/logs/w25-clone3/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_clone3.rs`.
Sidecar: `kernel/logs/solo-integration/w25-clone3.cmd.txt`.
