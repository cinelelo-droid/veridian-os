# w25-sysv-sem -- first SysV semaphore IPC e2e in the guest

Successor lane dispatched on `feat/w25-sysv-sem` off
`wave1/integration`. Goal: exercise the guest's SysV
semaphore family end to end for the first time --
`semget` minting a keyed set, `semctl` SETALL/GETALL
moving whole-array values, `semctl` IPC_STAT decoding
the set's metadata, `semop` applying multi-op batches
atomically (all-or-nothing rollback on an IPC_NOWAIT
refusal and all-applied on success), the
IPC_NOWAIT -EAGAIN path, a blocked wait-for-zero
woken by another process's decrement (GETZCNT as the
in-kernel waiter proof), SEM_UNDO replaying a child's
adjustment at exit (GETVAL restore), and IPC_RMID
tearing the set out from under a blocked decrementer
(EIDRM wake) with post-removal IPC_STAT answering
-EINVAL. The guest's earlier IPC lanes each proved a
different transport (pipes, fifos, sockets, eventfd/
timerfd, posix mq, SysV shm); the semaphore half of
the SysV surface -- the only resource-arbitration IPC
primitive -- was never exercised. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-sysvsem-initramfs.sh`; the stock
payload's /init is a busybox shell and cannot be this
lane's driver). The radix-12 payload window rules
glibc statics out (the w25-proc payload-budget
ruling), so every call is a direct x86_64 syscall
through the shared `src/w25-proc-uart.h` door plus the
lane-local `src/w25-sysvsem-uart.h` SysV-sem layer:
semget/semop/semctl (64/65/66); IPC_PRIVATE 0,
IPC_CREAT 01000, IPC_NOWAIT 004000, SEM_UNDO 010000,
IPC_RMID/IPC_STAT 0/2, GETPID/GETVAL/GETALL/GETNCNT/
GETZCNT 11/12/13/14/15, SETVAL/SETALL 16/17. The
`w25_sembuf` record is the kernel's 6-byte packed
{sem_num u16, sem_op i16, sem_flg i16}; the
`w25_semid_ds` record mirrors the kernel's 104-byte
semid64_ds layout (48-byte ipc64_perm, otime at +48,
ctime at +64, nsems u64 at +80).

The twenty-four-mark chain -- all twenty-four marks
census-armed (the parent's ini/get/sal/ga0/stat/ega/
mno/mop/frk/zcn/zwk/rp/und/fr2/ncn/rm2/rp2/rmv/all
plus the children's zrm/zw0/udo/brm/drm) -- one mark
per stage, abort marks `<stage> fail` on the five
abort-capable stages (get/sal/pipe/frk/fr2), and the
go/ack pipe pair serializing the three writers onto
one COM1 wire:

- `init` -- pid 1 identity emit.
- `get` -- `semget(IPC_PRIVATE, 4, IPC_CREAT|0600)`
  mints the four-sem set (id recorded).
- `sal` -- `semctl(SETALL)` seeds {2,1,1,0}: s0
  carries two units, s1 one unit plus a pending
  wake-room for the zwk leg, s2 the SEM_UNDO
  scratch, s3 zero for the nowait + blocked legs.
- `ga0` -- `semctl(GETALL)` reads the seed back
  verbatim (v0..v3 = 2,1,1,0).
- `stat` -- `semctl(IPC_STAT)` decodes sem_nsems==4
  and a nonzero sem_ctime (the SETALL stamped it).
- `ega` -- a single-op `semop {s3 -1|IPC_NOWAIT}`
  answers -EAGAIN -- the refusal path on an empty
  sem.
- `mno` -- a three-op batch {s0 -1, s1 +2,
  s2 0|NOWAIT} whose last op refuses: the whole batch
  rolls back, GETALL still {2,1,1,0} -- atomic
  non-application.
- `mop` -- a two-op batch {s0 -1, s1 +2} lands
  atomically: GETALL reads {1,3,1,0}.
- `frk` -- `fork()`; child A appears.
- `zrm` -- child A armed-emits rc=1, then blocks in
  `semop {s1 wait-for-zero}`.
- `zcn` -- the parent polls `semctl(GETZCNT s1)`
  until it reads 1 -- the child is provably inside
  the kernel's wait-for-zero sleep before the wake
  is sent (no blind sleep).
- `zw0` -- the parent's `semop {s1 -3}` drains s1
  to zero; child A's wait-for-zero returns rc=0.
- `udo` -- child A `semop {s2 -1|SEM_UNDO}` then
  exits(9) -- the adj is registered for replay.
- `zwk` -- recorded-emit mark: the wake op's rc=0,
  sampled before the child woke, emitted after its
  ack (COM1 stays single-writer during the wake).
- `rp` -- parent `wait4` reaps child A, status
  0x900 -> exit code 9.
- `und` -- `semctl(GETVAL s2)` reads 1 again: the
  child's SEM_UNDO adj replayed at exit.
- `fr2` -- `fork()`; child B appears.
- `brm` -- child B armed-emits rc=1, then blocks in
  `semop {s3 -1}` on the still-empty sem.
- `ncn` -- the parent polls `semctl(GETNCNT s3)`
  until it reads 1 -- the decrementer is provably
  inside the kernel's sleep.
- `drm` -- the parent's `semctl(IPC_RMID)` destroys
  the set; child B's blocked semop returns -EIDRM,
  then exits(8).
- `rm2` -- recorded-emit mark: the RMID's rc=0,
  emitted after child B's ack.
- `rp2` -- parent `wait4` reaps child B, status
  0x800 -> exit code 8.
- `rmv` -- a post-removal `semctl(IPC_STAT)` on the
  dead id returns -EINVAL -- the set is gone.
- `all` -- the aggregate: every field derives from
  a recorded parent-side stage event (syscall rcs,
  the GETALL/IPC_STAT/GETVAL reads, the waiter
  counts, both reaps); the children's marks ride
  the wire verbatim but feed no `all` field.

### Emit discipline and the wake legs' choreography

Same COM1-raw contract as every w25 lane: ioperm'd
0x3f8, whole-line emits through `struct w25_ln`, no
glibc. printk-mute is attempted and ttyS0 echo switched
off first, under the uncounted `w25ez` hush prefix, so
a garbled mute byte can never touch the census (the
`w25ez printk-mute` mark is absent from the committed
carrier -- its emit sits inside `if (fd >= 0)` on
/proc/sys/kernel/printk, so on this wire the mute is
attempted-but-unevidenced; mounts=0 and echo-off both
landed). The
multi-process legs reuse the go/ack pipe pair (fork
inherits both ends): the child emits its armed mark
only after go; the parent proceeds only after ack.
Between a child's go and its next ack the parent
emits nothing -- the wake op's rc (zwk) and the
RMID's rc (rm2) are sampled into locals and emitted
after the child's ack arrives, so the wire stays
single-writer while still recording the parent's
side of the wake. The waiter proofs are the kernel's
own counters: GETZCNT(s1) and GETNCNT(s3) polled to
==1 (400 x 5ms bound) before the wake op fires.

## Census (vmm_smoke, post-check)

Twenty-four new counters in `vmm_smoke/
src/linux_leg.rs`, declared beside the w25sf block,
armed in the THR-line scan and the tail-flush
mirror arm (every `contains("w25se <stage> ")` /
`contains("w25sx <stage> ")` needle carries a
trailing space so a short stage stem can never
prefix-match a longer sibling mark; the `<stage>
fail` exclusion itself rides an explicit
`!contains("<stage> fail")` guard -- `w25se get
fail` contains `w25se get `, so the space alone
cannot do it -- armed on the four abort-capable
counted stages get/sal/frk/fr2, matching the four
counted-stage fail marks exactly). Five real fail
marks exist across the abort-capable stages
(get/sal/pipe/frk/fr2) -- `w25se pipe fail` rides
the uncounted `w25se pipe ` stem, so the four
guards cover exactly the four counted stages.
`w25se done:` prints all twenty-four fields in mark
order after the `all` mark; the census is post-check
(the leg's own marker reads happen before any other
leg logic consumes the line buffer).

## Verbatim goal evidence

From the committed carrier log (`carrier-release.
host-smp1-m768.log` -- the leg's whole-wire capture,
persona initramfs rides `target/linux-guest/
initramfs.cpio`):

```
[guest] ver1idian-ldd guest: w25ez echo-off rc=0
[guest] veridian-ldd guest: w25ez mounts=0
[guest] veridian-ldd guest: w25se init pid=1 ppid=0
[guest] veridian-ldd guest: w25se get id=0
[guest] veridian-ldd guest: w25se sal rc=0
[guest] veridian-ldd guest: w25se ga0 rc=0 v0=2 v1=1 v2=1 v3=0 ok=1
[guest] veridian-ldd guest: w25se stat rc=0 ns=4 ct=1 ok=1
[guest] veridian-ldd guest: w25se ega rc=-11
[guest] veridian-ldd guest: w25se mno rc=-11 v0=2 v1=1 v2=1 v3=0 ok=1
[guest] veridian-ldd guest: w25se mop rc=0 v0=1 v1=3 v2=1 v3=0 ok=1
[guest] veridian-ldd guest: w25se frk rc=46 child=46
[guest] veridian-ldd guest: w25sx zrm rc=1
[guest] veridian-ldd guest: w25se zcn n=1 ok=1
[guest] veridian-ldd guest: w25sx zw0 rc=0
[guest] veridian-ldd guest: w25sx udo rc=0
[guest] veridian-ldd guest: w25se zwk rc=0
[guest] veridian-ldd guest: w25se rp rc=46 st=00000900 xst=9
[guest] veridian-ldd guest: w25se und v=1 ok=1
[guest] veridian-ldd guest: w25se fr2 rc=47 child=47
[guest] veridian-ldd guest: w25sx brm rc=1
[guest] veridian-ldd guest: w25se ncn n=1 ok=1
[guest] veridian-ldd guest: w25sx drm rc=-43
[guest] veridian-ldd guest: w25se rm2 rc=0
[guest] veridian-ldd guest: w25se rp2 rc=47 st=00000800 xst=8
[guest] veridian-ldd guest: w25se rmv rc=-22 ok=1
[guest] veridian-ldd guest: w25se all get=1 sal=1 ga0=1 stat=1 ega=1 mno=1 mop=1 frk=1 zcn=1 zwk=1 rp=1 und=1 fr2=1 ncn=1 rm2=1 rp2=1 rmv=1 ok=1
[vmm_smoke] w25se done: ini=1 get=1 sal=1 ga0=1 stat=1 ega=1 mno=1 mop=1 frk=1 zcn=1 zwk=1 rp=1 und=1 fr2=1 ncn=1 rm2=1 rp2=1 rmv=1 all=1 zrm=1 zw0=1 udo=1 brm=1 drm=1
```

The kernel image is the buildroot-2026.08 build
(linux 7.1.13, `CONFIG_SYSVIPC=y` from the upstream
x86_64 defconfig -- verified in the staged
`.config`), not the Alpine stock payload.

## Gates

See `kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`
for the verbatim records: the FEATURED union ELF
re-measure that re-aimed `init/src/loader.rs`
stage_span to limit 4041 (136 PT_LOAD pages =
111+14+11, demand 153), `cargo build -p vmm_smoke`
release, `gcc -fsyntax-only` on the persona .c,
`rustfmt` on the pin file, `bash tools/check-abi-freeze.sh`,
and the paired base/head r01a-host suite comm diff.
