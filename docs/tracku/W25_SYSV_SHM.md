# w25-sysv-shm -- first SysV shm IPC e2e in the guest

Successor lane dispatched on `feat/w25-sysv-shm` off
`wave1/integration`. Goal: exercise the guest's SysV
shared-memory family end to end for the first time --
`shmget` minting a keyed segment, `shmat` attaching it in
two independent processes at two distinct virtual
addresses, byte-exact payload exchange across the mapping
in both directions, `shmctl` IPC_STAT observing the
shm_nattch bookkeeping as attaches arrive and leave
(inherited-through-fork included), and `shmdt` +
IPC_RMID teardown verified by post-removal EINVAL.
The guest's earlier IPC lanes each proved a different
transport (pipes, fifos, sockets, eventfd/timerfd);
shared memory -- the only transport with zero-copy
semantics -- was never exercised. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-sysvshm-initramfs.sh`; the stock
payload's /init is a busybox shell and cannot be this
lane's driver). The radix-12 payload window rules glibc
statics out (the w25-proc payload-budget ruling), so
every call is a direct x86_64 syscall through the
shared `src/w25-proc-uart.h` door plus the lane-local
`src/w25-sysvshm-uart.h` SysV layer: shmget/shmat/
shmctl (29/30/31), shmdt (67); IPC_CREAT 01000,
IPC_PRIVATE 0, IPC_RMID/IPC_SET/IPC_STAT 0/1/2. The
`w25_shmid_ds` record mirrors the kernel's 112-byte
shmid64_ds layout (48-byte ipc64_perm, segsz at +48,
cpid/lpid i32s at +80/+84, nattch u64 at +88).

The seventeen-mark chain -- all seventeen marks
census-armed (the parent's ini/get/at/frk/nt3/b2a/rp/
nt1/dt/nt0/rm/rmv/all plus the child's cat/chk/wr/cdt;
ini and all are armed counters riding w25ss_ini/
w25ss_all with ini=/all= fields in the done print) --
one mark per stage, abort marks `<stage> fail` on the
five abort-capable stages, and the go/ack pipe pair
serializing the two writers onto one COM1 wire:

- `init` -- pid 1 identity emit.
- `get` -- `shmget(IPC_PRIVATE, 4096, IPC_CREAT|0600)`
  mints the segment (id=0).
- `at` -- `shmat(id)` attaches it in the parent;
  pattern A (64 bytes) is written at va[0..63].
- `frk` -- `fork()`; the child inherits the parent's
  attach (nattch +1 on fork).
- `cat` -- child's own `shmat(id)` at a SECOND virtual
  address (va 0x...a0000 vs parent 0x...a1000) --
  distinct mappings, same segment.
- `chk` -- child verifies the parent's A pattern
  byte-exact through its own mapping (eq=1).
- `wr` -- child writes pattern B at cva+64.
- `nt3` -- parent `shmctl(IPC_STAT)` reads nattch=3
  (parent + inherited + child), segsz=4096, cpid=
  getpid() -- the bookkeeping observes all three
  attach events.
- `b2a` -- parent verifies the child's B pattern
  byte-exact (eq=1) -- shm is bidirectional.
- `cdt` -- child `shmdt(cva)` detaches its own
  mapping, exits(7).
- `rp` -- parent `wait4` reaps the child, status
  0x700 -> exit code 7; the child's exit drops its
  inherited attach too.
- `nt1` -- IPC_STAT now reads nattch=1 (parent only).
- `dt` -- parent `shmdt(pva)` detaches.
- `nt0` -- IPC_STAT reads nattch=0.
- `rm` -- `shmctl(IPC_RMID)` marks the segment removed.
- `rmv` -- a post-removal IPC_STAT returns -EINVAL --
  the segment is gone.
- `all` -- the aggregate: every field derives from a
  recorded parent-side stage event (syscall rcs, the
  IPC_STAT reads, the parent's b2a byte compare, the
  reap status); the child's `chk` eq mark rides the
  wire verbatim but feeds no `all` field.

## The leg census (vmm_smoke, declared test domain)

`vmm_smoke/src/linux_leg.rs` counts each stage mark as
the UART door carries it, in both the THR-line arm and
the tail-flush mirror, abort-capable stages excluding
their own `<stage> fail` marks so a `<stage> fail`
line is excluded from its stage's count. (The get/at
stage emits ride the wire before their own success
checks, so on an abort path the wire would carry both
the stage mark and the `<stage> fail` line -- the
exclusion binds the fail line itself, not the stage
mark; the fail-mark-only emits frk/cat keep an abort
from emitting its stage mark at all.) The `w25ss done`
print reports all seventeen counters -- ini/get/at/
frk/nt3/b2a/rp/nt1/dt/nt0/rm/rmv/all (parent) and
cat/chk/wr/cdt (child).

## Evidence

`kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log`
-- the verbatim carrier record (buildroot-2026.08 linux
7.1.13 `target/linux-guest/bzImage`; the packed persona
initramfs rides `target/linux-guest/initramfs.cpio`):

```
[guest] ver1idian-ldd guest: w25hz echo-off rc=0
[guest] veridian-ldd guest: w25hz mounts=0
[guest] veridian-ldd guest: w25ss init pid=1 ppid=0
[guest] veridian-ldd guest: w25ss get id=0
[guest] veridian-ldd guest: w25ss at va=00007fb5c87a1000 rc=1
[guest] veridian-ldd guest: w25ss frk rc=46 child=46
[guest] veridian-ldd guest: w25sc cat va=00007fb5c87a0000 rc=1
[guest] veridian-ldd guest: w25sc chk eq=1
[guest] veridian-ldd guest: w25sc wr rc=1
[guest] veridian-ldd guest: w25ss nt3 rc=0 nat=3 sz=4096 cp=1 ok=1
[guest] veridian-ldd guest: w25ss b2a eq=1
[guest] veridian-ldd guest: w25sc cdt rc=0
[guest] veridian-ldd guest: w25ss rp rc=46 st=00000700 xst=7
[guest] veridian-ldd guest: w25ss nt1 nat=1 ok=1
[guest] veridian-ldd guest: w25ss dt rc=0
[guest] veridian-ldd guest: w25ss nt0 nat=0 ok=1
[guest] veridian-ldd guest: w25ss rm rc=0
[guest] veridian-ldd guest: w25ss rmv rc=-22 ok=1
[guest] veridian-ldd guest: w25ss all get=1 at=1 frk=1 nt3=1 b2a=1 rp=1 nt1=1 dt=1 nt0=1 rm=1 rmv=1 ok=1
[vmm_smoke] w25ss done: ini=1 get=1 at=1 frk=1 nt3=1 b2a=1 rp=1 nt1=1 dt=1 nt0=1 rm=1 rmv=1 all=1 cat=1 chk=1 wr=1 cdt=1
```

The kernel image is the buildroot-2026.08 build (linux
7.1.13, `CONFIG_SYSVIPC=y` from the upstream x86_64
defconfig -- verified in the staged `.config`), not the
Alpine stock payload.

## Gates

See `kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`
for the verbatim records: the FEATURED union ELF
re-measure that re-aimed `init/src/loader.rs`
stage_span to limit 4035 (130 PT_LOAD pages =
105+14+11, demand 147), `cargo build -p vmm_smoke`
release, `gcc -fsyntax-only` on the persona .c,
`rustfmt` on the pin file, `bash tools/check-abi-freeze.sh`,
and the paired base/head r01a-host suite comm diff.
