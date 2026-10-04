# w25-unix-socket -- first AF_UNIX end-to-end in the guest

Lane `feat/w25-unix-socket` off `origin/wave1/integration` tip
`1fa3fa2b9`. Evidence carrier:
`kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log`
(KVM `-cpu host -smp 1 -m 768`, `--linux-guest-carrier`,
`VMM_SMOKE_FEATURES=w22-virtio-console`, release).

## Mechanism

The guest kernel (Alpine `6.6.14-0-virt`, `CONFIG_UNIX=y`,
`CONFIG_NET=y`, `CONFIG_PROC_FS=y`, `CONFIG_DEVTMPFS=y`) already
proved virtio-net sockets e2e (w25-udp-datagram, w25-tcp-listen,
w25-tcp-bulk rode the NIC wire), but the unix-domain transport --
the `proto_ops` door into `net/unix/`, stream byte exchange on a
connected pair, readiness through the select and poll ABIs, and
SCM_RIGHTS ancillary fd passing -- was never exercised end to end.

The persona `tools/linux-guest/src/w25-unix-init.c` (one -nostdlib
static binary packed as a standalone newc cpio; no busybox) runs
the whole chain as /init:

1. `socketpair(AF_UNIX, SOCK_STREAM, 0, sv)` -- the connected pair
   in one syscall; no bind, no path, no wire.
2. `select(b+1, {b}, NULL, NULL, {0,0})` reads `0` BEFORE the
   a->b write (the empty leg -- a stale-ready flag could not).
3. `write(a, "W25UX-A2B", 9)`; the post-select returns `n=1` with
   the b bit set -- the readiness flip witnessed empty->ready.
4. `read(b, 9)` drains the payload byte-exact.
5. `poll({a, POLLIN}, 0ms)` reads `0` before the b->a write, `n=1`
   with `revents&POLLIN` after -- the second ABI's flip witnessed.
6. `read(a, 9)` drains `"W25UX-B2A"` byte-exact.
7. `open("/proc/sys/kernel/ostype")` (`"Linux\n"`) and consume
   `Lin` -- the fd's shared file offset now sits at 3.
8. `sendmsg(a, iov{"F",1} + cmsg{SOL_SOCKET, SCM_RIGHTS, f})` --
   the fd rides the pair as ancillary data.
9. `recvmsg(b, iov{8} + cbuf{32})` returns the payload byte plus
   a cmsghdr `level=SOL_SOCKET type=SCM_RIGHTS` installing a NEW
   fd number `g` (`g != f`) that names the SAME open file
   description.
10. `read(g, 2)` returns `"ux"` -- the continuation of the
    sender's offset. A reopened path would reread `"Li"`; the
    shared offset IS the open-file-description identity proof.
11. `w25ux all ...` aggregate, then park (pid 1 cannot exit).

Emit discipline: COM1-raw only (ioperm + THR-empty poll), whole
marker lines, printk muted + console-tty echo off before the
first counted marker; hush marks ride the uncounted `w25uz`
prefix. The wire order IS the causal proof: `sel` cannot precede
the write it observed, `scr` cannot precede `scs`, and `off`
reads bytes the sender's fd consumed.

Leg side (`vmm_smoke/src/linux_leg.rs`, test domain): eight
counters `w25ux_{sp,sel,a2b,pol,b2a,scs,scr,off}` incremented on
the `<stage> ` needles in BOTH the THR-fed uart-line arm and the
tail-flush mirror, each with its `<stage> fail` abort-mark
exclusion; the `w25ux done:` census prints all eight fields after
the `w25mm done` block.

## Verdict: FIXED

Verbatim from the carrier:

```
w25ux init pid=1 ppid=0
w25ux sp a=3 b=4 rc=0
w25ux sel pre=0 n=1 fd=4 rdy=1
w25ux a2b w=9 r=9 ok=1
w25ux pol pre=0 n=1 ev=1
w25ux b2a w=9 r=9 ok=1
w25ux scs rc=1 f=5
w25ux scr rc=1 g=6 cmsg=1
w25ux off pre=Lin dat=ux ok=1
w25ux all sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1 ok=1
[vmm_smoke] w25ux done: sp=1 sel=1 a2b=1 pol=1 b2a=1 scs=1 scr=1 off=1
```

- `sp`: socketpair created the pair; a=3, b=4, rc=0.
- `sel`: select on b read 0 before the write, 1 after; the b bit
  is the one that lit.
- `a2b`: the a->b drain returned all 9 bytes byte-exact.
- `pol`: poll on a read 0 ready pre-write, 1 with POLLIN after.
- `b2a`: the return drain, byte-exact.
- `scs`: sendmsg sent the 1-byte payload carrying the ancillary
  fd; f=5 is the sender's ostype fd.
- `scr`: recvmsg delivered the payload byte and the SCM_RIGHTS
  cmsg; g=6 is a NEW fd number (`g != f`).
- `off`: the passed fd's read continues the sender's consumed
  offset -- `pre=Lin` (what f read) `dat=ux` (what g read next)
  -- the same open file description, proven by data flow.

Every `all` field is a derived boolean, not a literal: each
stage's fail mark parks before `all`, so the printed `ok=1` is
only reachable through the full chain.

## Scope

Persona + pack script + lane-local socket door header
(tools/linux-guest, +3 files); leg census machinery
(vmm_smoke/src/linux_leg.rs -- test domain, +8 counters, 8 scans
x2 arms, done print); loader band re-aim (init/src/loader.rs
`limit: 4028 -> 4029` -- the w25ux census arms grew the FEATURED
union ELF's first PT_LOAD one page vs the pre-lane union tip
(+2 pages vs the w25-mount-fs tip: 98 -> 100 first-LOAD,
122 -> 124 total);
re-measured on this tree,
agent.ld-linked + w22-virtio-console: 124 PT_LOAD pages
(100+13+11) + 16 stack + DDENV = demand 141); pins + doc + row +
sidecar + gitignore negations. ZERO kernel/src/shared/libveridian
bytes authored.

Sidecar: `kernel/logs/solo-integration/w25-unix-socket.cmd.txt`
(TIMESTAMP/RUNNER/BASE/BRANCH/VERDICT/GOAL EVIDENCE/PERSONA/
CARRIER/CENSUS/GATES/SECOND PASS/EXPECTED-RED/BOUNDARIES).
