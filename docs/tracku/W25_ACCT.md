# w25-acct -- first BSD process accounting e2e in the guest

Successor lane dispatched on `feat/w25-acct` off
`wave1/integration`. Goal: exercise the guest kernel's BSD
process accounting surface end to end for the first time --
`acct(2)` arming the kernel's do_exit record-appender onto a
file the persona creates (`/acct.log` on the tmpfs rootfs --
no disk member needed: the same-boot read-back is the proof,
persistence across reset is not claimed), a forked child
whose `prctl(PR_SET_NAME)` stamp lands verbatim in the
record's `ac_comm`, a userspace CPU spin so the record's
comp_t-decoded `ac_utime` is a real kernel-measured nonzero,
`exit 7` reaped as `st=0x0700` with the kernel's O_APPEND
write already committed inside do_exit, then the O_RDONLY
read-back (`n=64 nrec=1` -- exactly one record in the armed
window) and the acct_v3 field parse: `ac_exitcode=0x700`,
`ac_pid` the forked child verbatim, `ac_ppid=1`, `ac_uid=0`,
AFORK set in `ac_flag`, `ac_version=3`, the raw `ac_etime`
bits. `acct(NULL)` disarms, and the errno bounds follow with
accounting off (so the probes never perturb the record
stream): a missing path answers -ENOENT, `/dev/null` answers
-EACCES at the kernel's S_ISREG check, and a `setuid(65534)`
child's acct() answers -EPERM -- `capable(CAP_SYS_PACCT)`
fires before the path open. The guest's earlier lanes proved
process wiring, every IPC transport, ptrace, and the syslog
boundary; the accounting door (`sys_acct` nr 163) was never
exercised. All work is tools + vmm_smoke-side (the leg is
declared test domain); zero kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-acct-initramfs.sh`; the stock payload's
busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-acct-init.c` + the lane-local door
`src/w25-acct-uart.h` over the shared `src/w25-proc-uart.h`
raw-syscall layer (acct nr 163, prctl nr 157, setuid nr 105;
the acct_v3 64-byte record layout and the comp_t decode
re-checked against uapi `linux/acct.h`).

The config question is settled by inspection, not assumed:
the committed bzImage carries no IKCONFIG marker, so the
embedded gzip payload was decompressed and its kallsyms
interrogated -- `__x64_sys_acct`, `acct_on`, `acct_process`,
`acct_collect`, `acct_account_cputime`, `acct_update_integrals`,
`acct_v3` all present. `CONFIG_BSD_PROCESS_ACCT`+V3 are
compiled in; this leg exercises the live path. The honest
-ENOSYS bound stays wired anyway: an arm refusal emits
`w25ac fail arm rc=-38` verbatim and parks -- the syscall
contract IS the evidence, never a fabricated success.

The parent emits every counted `w25ac` mark; the accounted
child emits the single `w25ax kid` arm mark while the
parent is provably parked inside `wait4` (the child's COM1
write completes before its exit, and wait4 cannot return
before the exit -- strictly stronger than a go/ack pipe).
The privilege-bound child writes no COM1 bytes at all: after
`setuid(65534)` it holds no CAP_SYS_RAWIO, so ioperm's grant
is gone -- its verbatim rc rides an 8-byte report pipe the
parent reads after the reap and prints as `epm`.

Stage legs (each emits its counted mark only after its rc
check passed; an abort emits `w25ac fail <stage>` /
`w25ax fail <stage>` -- the `fail` token between prefix and
stage name makes needle aliasing structurally impossible, so
the census carries zero fail-exclusion guards):

* `init` -- banner, `pid=1 ppid=0` (persona is /init).
* `fil` -- `open("/acct.log", O_WRONLY|O_CREAT|O_TRUNC, 0600)`
  on the tmpfs rootfs: the kernel opens the path itself
  O_WRONLY|O_APPEND, so the file must already exist.
* `arm` -- `acct("/acct.log")` rc=0: accounting live. A
  -ENOSYS/-EINVAL answer here is the honest bound.
* `kid` (ax) -- the child names itself `w25ackid` via
  PR_SET_NAME, emits its arm mark, burns ~3s of userspace
  CPU (so `ac_utime` decodes nonzero), exits 7.
* `xit` -- wait4 reaps the child: `st=0x0700 xst=7`; the
  record was committed inside do_exit, before the reap.
* `rec` -- `open("/acct.log", O_RDONLY)` + read to EOF in
  the SAME boot: `n=64`, `nrec=1` -- one armed window, one
  record, no stray exits leaked in.
* `ver` -- the record parse: our child located by
  ac_comm/ac_pid/ac_exitcode and the decoded fields printed
  verbatim -- `ec=00000700 pid=361 ppid=1 uid=0 fl=03
  vr=03 ut=303 st=0 io=0 rw=0 etx=43d68000
  comm=w25ackid ok=1` (ut in USER_HZ ticks; etx the raw
  ac_etime bits).
* `dis` -- `acct(NULL)` rc=0: accounting off.
* `eno` -- `acct("/no-such-dir/x")` -> -ENOENT verbatim.
* `reg` -- `acct("/dev/null")` -> -EACCES verbatim (the
  S_ISREG refusal).
* `epm` -- the setuid(65534) child's acct() -> -EPERM
  verbatim (rc rides the pipe), exit 5 reaped
  `st=0x0500 xst=5`; accounting is off, so that exit writes
  no record.
* `all` -- the aggregate verdict, every stage's ok flag.

## Census (vmm_smoke/src/linux_leg.rs)

Twelve counters: the parent's eleven `w25ac` stages
(ini/fil/arm/xit/rec/ver/dis/eno/reg/epm/all) plus the
child's `w25ax kid` arm mark, scanned on both the THR-line
arm and the tail-flush mirror (zero `fail`-exclusion
clauses -- none can be needed) and printed as the
`w25ac done:` census line after the `w25pt done` block,
the child field named `xkd`.

## Evidence

`kernel/logs/w25-acct/carrier-release.host-smp1-m768.log`
-- verbatim guest marks from the Alpine linux-virt
`6.6.14-0-virt` carrier (the carrier's own banner at
:7242; the CONFIG_BSD_PROCESS_ACCT pin is the kallsyms
evidence above). Invocation and verbatim gate output
recorded in `kernel/logs/solo-integration/w25-acct.cmd.txt`.

Verbatim observed marks (this run):

```
w25ac init pid=1 ppid=0
w25ac fil fd=3 path=/acct.log ok=1
w25ac arm rc=0 ok=1
w25ax kid pid=361 comm=w25ackid ok=1
w25ac xit st=00000700 xst=7 ok=1
w25ac rec fd=3 n=64 nrec=1 ok=1
w25ac ver ri=0 nrec=1 ec=00000700 pid=361 ppid=1 uid=0 fl=03 vr=03 ut=303 st=0 io=0 rw=0 etx=43d68000 comm=w25ackid ok=1
w25ac dis rc=0 ok=1
w25ac eno rc=-2 ok=1
w25ac reg rc=-13 ok=1
w25ac epm rc=-1 st=00000500 xst=5 ok=1
w25ac all fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 ok=1
w25ac done: ini=1 fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 all=1 xkd=1
```

Two sequencing facts the run taught, recorded so the next
lane does not re-derive them:

* `acct(2)` opens the path itself (`O_WRONLY|O_APPEND|
  O_LARGEFILE` in `acct_on`) -- the file must already exist
  and be a regular file; create-then-close before arming.
  `capable(CAP_SYS_PACCT)` is checked BEFORE the open, so a
  dropped-privilege caller gets -EPERM even on a path that
  does not exist (the epm probe's file was live anyway --
  order is named, not depended on).
* The record write happens inside `do_exit` before the
  reaper's wait4 returns -- arming, exiting, reaping, and
  reading the file back all serialize on this boot's wire
  with no fsync dance. Kernel threads can also land records
  in an armed window: the parser matches on
  (ac_comm, ac_pid, ac_exitcode) instead of assuming record
  0 is ours (this run had `nrec=1`, no strays).

Foreign staged feeds named inert: the persona never reads
the console (the /dev/ttyS0 open is the ECHO-off ioctl
attempt only -- this run printed `w25nz echo-off n/a`, the
TCGETS refused under the still-warm devtmpfs race; all
counted marks landed intact regardless), so the
w13/w14/w15/w20/w21/w24/w25fp/w25fm/w17 staged scripts park
unread in the RX FIFO (`w24 m fed gen=0 @exits=1` at
:4500 named).

## Not exercised (the acct surface's negative space)

Named so the next lane does not inherit the gap
invisibly -- the door's unexercised surface, verbatim:

* `acct()` on a DIRECTORY -- a second S_ISREG-class bound
  (`/dev/null` proved the character-device arm; a real
  directory's refusal is unrun).
* `acct(NULL)` when accounting was never armed -- the
  disarm-on-unarmed answer is unrun (this lane's `dis`
  always follows a live arm).
* Re-arm switching the target file -- `acct(a)` while a
  record stream is armed on `b`: the kernel's re-arm
  semantics unproven.
* Record ordering under multiple exits in one armed
  window -- this run produced exactly one record
  (`nrec=1`); multi-record append order is unrun.
* A zero-utime fast-exit record -- the other comp_t
  extreme (this run's `ut=303` exercised only the
  nonzero side).
* `ac_flag`'s AFORK bit clearing on a successful execve
  -- this lane's child never execs, so only the set side
  is observed.
* The record fields the `ver` gate never checks:
  `ac_gid` (@12), `ac_tty` (@2), `ac_btime` (@24),
  `ac_stime`'s value (@34, printed but not bound),
  `ac_mem` (@36), `ac_io`/`ac_rw` values (@38/@40,
  printed zero this run), `ac_minflt`/`ac_majflt`
  (@42/@44), `ac_swaps` (@46), and `ac_etime`'s value
  (@28, raw bits printed, magnitude unbound).
