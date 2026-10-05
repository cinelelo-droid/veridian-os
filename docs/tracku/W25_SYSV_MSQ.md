# w25-sysv-msq -- first SysV message queue e2e in the guest

Successor lane dispatched on `feat/w25-sysv-msq` off
`wave1/integration`. Goal: exercise the guest's SysV
message-queue family end to end for the first time --
`msgget` minting a keyed queue, `msgsnd` enqueueing
typed payloads, `msgrcv` selecting by mtype (FIFO
inside a type, out-of-order across types), the
oversized-receive -E2BIG refusal, MSG_NOERROR
truncation, IPC_NOWAIT -ENOMSG on an absent type,
`msgctl` IPC_STAT decoding the queue's real
msqid_ds metadata, a blocked typed receive woken by
another process's send (the child's live
/proc/<pid>/syscall nr 70 = sys_msgrcv as the
in-kernel waiter proof), msg_lspid/msg_lrpid
readback after the wake, and IPC_RMID tearing the
queue out from under a second blocked receiver
(EIDRM wake) with post-removal IPC_STAT and msgsnd
both answering -EINVAL. The guest's earlier IPC
lanes each proved a different transport (pipes,
fifos, sockets, eventfd/timerfd, posix mq, SysV shm
+ sem); the message-queue third of the SysV surface
was never exercised. All work is tools + vmm_smoke-
side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-sysvmsq-initramfs.sh`; the
stock payload's /init is a busybox shell and cannot
be this lane's driver). The radix-12 payload window
rules glibc statics out (the w25-proc payload-budget
ruling), so every call is a direct x86_64 syscall
through the shared `src/w25-proc-uart.h` door plus
the lane-local `src/w25-sysvmsq-uart.h` SysV-msq
layer: msgget/msgsnd/msgrcv/msgctl (68/69/70/71);
IPC_PRIVATE 0, IPC_CREAT 01000, IPC_EXCL 02000,
IPC_NOWAIT 04000, MSG_NOERROR 010000, MSG_EXCEPT
020000; IPC_RMID/IPC_SET/IPC_STAT 0/1/2. The
`w25_msqbuf` record is the kernel's {long mtype,
char mtext[]} door (mtype > 0 mandatory); the
`w25_msqid_ds` record mirrors the kernel's 120-byte
msqid64_ds layout (48-byte ipc64_perm, stime +48,
rtime +56, ctime +64, cbytes +72, qnum +80,
qbytes +88, lspid i32 +96, lrpid i32 +100).

The twenty-three-mark chain -- all twenty-three
marks census-armed (the parent's
init/get/snd/typ/stt/e2b/noe/nwt/frk/syc/snw/rp/
lsp/fr2/sc2/rm2/rp2/rmv/all plus the children's
arm/rcv/brm/drm) -- one mark per stage, and the
go/ack pipe pair serializing the writers onto one
COM1 wire. Census discipline (the dispatch's "arms
emit AFTER rc check" contract): a counted
`w25sm <stage>`/`w25sn <stage>` mark is emitted
only after the stage's verdict check passes; an
aborting stage emits `w25sm fail <stage>` /
`w25sn fail <stage>` instead, a line the census
needles structurally cannot alias (`fail` sits
between the prefix and the stage name), so the
arms carry zero fail-exclusion guards -- the
emit-before-check defect class
(F-W25SP-REV-2/F-W25EFD-REV-1) cannot exist here.

- `init` -- pid 1 identity emit.
- `get` -- `msgget(IPC_PRIVATE, IPC_CREAT|0600)`
  mints the queue (id recorded; the honest
  -ENOSYS bound is `w25sm fail get` + park).
- `snd` -- three `msgsnd`s land payloads at
  mtypes 1/2/3 ("w25msq-one" 10B / "w25msq-two"
  10B / "w25msq-three" 12B; r0=r1=r2=0).
- `typ` -- `msgrcv(msgtyp=2)` pulls the middle
  type first (rc=10, mtype=2, text verbatim).
- `stt` -- `msgctl(IPC_STAT)` decodes the live
  msqid_ds: qnum==2, cbytes==22, lspid==1, ctime
  nonzero, qbytes verbatim.
- `e2b` -- a 64-byte type-4 message queued, then
  `msgrcv(msgsz=32, msgtyp=4, flags=0)` answers
  -E2BIG and leaves it queued.
- `noe` -- the same receive with MSG_NOERROR
  truncates to rc=32 (mtype=4) and consumes it.
- `nwt` -- `msgrcv(msgtyp=9, IPC_NOWAIT)` on the
  {1,3} queue answers -ENOMSG.
- `frk` -- `fork()`; child A appears.
- `arm` -- child A armed-emits rc=1 (go-gated),
  then blocks in `msgrcv(msgtyp=7)`.
- `syc` -- the parent polls the child's live
  `/proc/<pid>/syscall` until nr==70 -- the child
  is provably inside the kernel's msgrcv sleep
  before the wake is sent (no blind sleep; the
  msqid_ds carries no GETZCNT analog, so the
  waiter's own kernel frame is the readback).
- `rcv` -- child A's receive completes on the
  parent's type-7 send: rc=11, mtype=7, the
  "w25msq-wake" payload verbatim.
- `snw` -- the parent's recorded send rc=0,
  emitted only after the child's ack (COM1 stays
  single-writer; a send failure would instead
  IPC_RMID the queue to unstick the child).
- `rp` -- `wait4` reaps child A: `st=00000900`,
  xst=9 (its verdict byte).
- `lsp` -- `IPC_STAT` after the wake:
  msg_lrpid==child A's pid, msg_rtime stamped,
  qnum==2 (the {1,3} pair remains).
- `fr2` -- `fork()`; child B appears.
- `brm` -- child B armed-emits rc=1, then blocks
  in `msgrcv(msgtyp=7)`.
- `sc2` -- the parent's second nr-70 proof on
  child B.
- `drm` -- the parent's `msgctl(IPC_RMID)` tears
  the queue out; the parked receive wakes
  -EIDRM (-43).
- `rm2` -- the parent's recorded RMID rc=0,
  emitted post-ack (an RMID failure would send a
  type-7 message to unstick the child instead).
- `rp2` -- `wait4` reaps child B: `st=00000800`,
  xst=8.
- `rmv` -- post-removal checks: `IPC_STAT` on the
  dead id answers -EINVAL and `msgsnd` on it
  answers -EINVAL (not -EIDRM -- the id itself is
  gone).
- `all` -- the seventeen-field aggregate + ok.

## Census + evidence

`vmm_smoke/src/linux_leg.rs` carries twenty-three
counters (the `w25sm`/`w25sn` decls beside the
w25sx block), counted at the THR-line arm AND the
tail-flush mirror, printed by the `w25sm done`
census line naming every stage field; the
persona's own `w25sm all` aggregate records the
same seventeen parent verdicts. Verbatim
carrier evidence lives at
`kernel/logs/w25-sysv-msq/carrier-release.
host-smp1-m768.log`; the run invocation is
recorded in
`kernel/logs/solo-integration/w25-sysv-msq.cmd.txt`.

The carrier also carries the uncounted `w25nz`
hush chain -- three marks emitted before the
counted chain (printk muted + tty echo dropped +
the mounts probe, so the counted lines stay clean).
The FIRST hush mark is `w25nz printk-mute`
(persona init.c ~:104), which landed at :43187
mangled worst of the three -- verbatim:
`[guest] ?veridian-ldd guest:e w25ncz
prhintk-omute  rc=1w` (the uncounted prefix
itself shredded to `w25ncz`, the keyword to
`prhintk-omute`, a stray `w` on the rc; rc=1 is
legible, so the mute DID land and the post-mute
printk silence is real). The second mark
`w25nz echo-off` landed at :44359 carrying the
`ver1idian` byte-mangle; the third
`w25nz mounts=` landed clean at :45348. The
`w25nz` prefix is uncounted by design -- it
exists for exactly this early-wire mangle class
and cannot alias any counted `w25sm`/`w25sn`
needle; the mangled bytes are the evidence and
are recorded verbatim, never repaired.

## stage_span re-aim

The twenty-three census arms + `w25sm done` print
grew the FEATURED union ELF's first PT_LOAD one
page (111 -> 112). Re-measured on this tree
(agent.ld-linked, `--features w22-virtio-console`,
readelf per-segment page-span + 16 stack + DDENV):
137 PT_LOAD pages, demand 154 -- `init/src/
loader.rs` `limit` re-aimed 4041 -> 4042, band
3888..4042 inside fence headroom 4042..4096.
