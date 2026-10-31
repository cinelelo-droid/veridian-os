# w25-rlimit-rusage -- first getrusage + setrlimit enforcement e2e in the guest

Successor lane dispatched on `feat/w25-rlimit-rusage` off
`wave1/integration`. Goal: exercise the guest kernel's
resource-usage / resource-limit door end to end for the first
time -- process accounting (w25-acct) and timers
(w25-posix-timer) already proved their syscalls, but the
`getrlimit`/`setrlimit`/`getrusage`/`wait4` window (x86_64
nr 97/160/98/61, verified against the committed bzImage's
kallsyms) had never been exercised: a real limit
ENFORCEMENT (RLIMIT_NOFILE refusing a new fd inside
alloc_fd, not a simulated check), the rusage field classes
(ru_utime/ru_stime nonzero after a spin, ru_maxrss,
ru_minflt/ru_majflt), a child's usage surfacing through
RUSAGE_CHILDREN only after the wait4 reap, a second
resource driven through setrlimit-then-getrlimit both
directions, and the negative bounds (-EPERM on a
non-privileged raise of the hard limit, -EINVAL on a bad
resource). All work is tools + vmm_smoke-side (the leg is
declared test domain); zero kernel/src + shared +
libveridian bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-rlimit-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-rlimit-init.c` + the lane-local door
`src/w25-rlimit-uart.h` (the rlimit/rusage uapi layouts,
rlimit nr 97/160 + getrusage nr 98 + setuid nr 105 + mmap
nr 9, and the six-argument `w25_sc6` shape the frozen
`w25-proc-uart.h` does not declare) over the shared
`src/w25-proc-uart.h` raw-syscall door.

Stage legs, in wire order (each emits its counted mark only
after its rc check passed; an abort emits
`w25rl fail <stage>` -- the `fail` token between prefix and
stage name makes needle aliasing structurally impossible,
zero fail-exclusion guards):

- `ini` -- /init banner (pid=1 ppid=0).
- `grl` -- getrlimit(RLIMIT_NOFILE) -> records the boot
  pair {cur,max} verbatim (1024/4096 on this Alpine
  guest).
- `srl` -- setrlimit(RLIMIT_NOFILE, {8,8}).
- `emf` -- open until refusal: the kernel's alloc_fd
  enforces the soft bound; the observed rc prints
  verbatim (-EMFILE/-24) with the opened count and the
  refusal ordinal (opn=5 nth=6 under the {8,8} cap --
  stdio + console already hold fds 0..2).
- `rst` -- setrlimit back to the grl-recorded pair (pid-1
  root holds CAP_SYS_RESOURCE, so raising the hard limit
  is lawful) + close every opened fd.
- `spn` -- a 4 MiB anonymous touch (1024 pages) then a
  bounded spin: the RSS press is forced by a measured
  guest-kernel fact -- its ru_maxrss samples
  mm->hiwater_rss, which only moves on NEW faults, so the
  exec'd binary's own mappings alone reported `mx=0`
  verbatim on the first carrier pass (the leg's honest
  `w25rl fail rus` named it). The touched pages give the
  kernel a real peak to report.
- `rus` -- getrusage(RUSAGE_SELF): ru_utime or ru_stime
  nonzero AND ru_maxrss>0 AND ru_minflt>0, all printed
  verbatim.
- `kid` -- fork a child that presses RSS + spins then
  exit_group(3). The child is silent (single-writer
  COM1).
- `xit` -- wait4 reaps the child: st=0x0300 xst=3.
- `ruc` -- getrusage(RUSAGE_CHILDREN) AFTER the reap --
  the kernel accumulates the child's usage into the
  caller's children slot at wait4, so the read-back shows
  the child's real fields.
- `cor` -- setrlimit(RLIMIT_CORE, {0,0}) then getrlimit
  reads the zeroed pair back -- the limit door in both
  directions on a second resource.
- `epm` -- the dropped-privilege bound: a second child
  setuids to 65534 (CAP_SYS_RESOURCE gone) then
  setrlimit(RLIMIT_CORE, {1,1}) raises the hard limit
  above the inherited {0,0} -> -EPERM. The verbatim rc
  rides a pipe (post-setuid the child holds no ioperm
  grant -- the pipe IS its only channel) and it exits 5
  on any enforced refusal, 4 otherwise.
- `inv` -- getrlimit(255): resource >= RLIM_NLIMITS (16)
  never names a real slot -> -EINVAL verbatim.
- `all` -- the aggregate: every field derived from the
  recorded stage verdicts, never a literal.

## Census

The leg counts the 14 stage marks with per-stage counters
(`w25rl_ini` .. `w25rl_all`) armed in the THR-line scan AND
the tail-flush mirror of `vmm_smoke/src/linux_leg.rs`; the
`w25rl done:` line prints all 14 tallies. The needles are
`w25rl <stage> ` literals -- `w25rl fail <stage>` lines can
never alias them, so no exclusion clause exists anywhere.

## Evidence

Carrier:
`kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log`
(`--cpu host --smp 1 --memory 768 --release`, the w22
virtio-console feature set, on `target/linux-guest/`
carrying the committed `kernel/payloads/linux/bzImage` +
this lane's packed initramfs). The verbatim `w25rl` wire
marks + the host census line sit in the GOAL EVIDENCE block
of `kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt`.
The aggregate and census lines, verbatim:

```text
[guest] veridian-ldd guest: w25rl all grl=1 srl=1 emf=1 rst=1 spn=1 rus=1 kid=1 xit=1 ruc=1 cor=1 epm=1 inv=1 ok=1
[vmm_smoke] w25rl done: ini=1 grl=1 srl=1 emf=1 rst=1 spn=1 rus=1 kid=1 xit=1 ruc=1 cor=1 epm=1 inv=1 all=1
```

Stage facts the wire carried: the boot NOFILE pair
{1024,4096} read back verbatim, -EMFILE (-24) enforced at
the 6th open under the {8,8} cap, RUSAGE_SELF reporting
ut=25845006us st=9765861us mx=4096KB mn=1028 with the
child's usage surfacing at RUSAGE_CHILDREN only after the
wait4 reap (ut=9318360us mx=6148 mn=514), RLIMIT_CORE
zeroed and read back {0,0}, the dropped-privilege raise
refused -EPERM (rc=-1, child exit 5), and bad resource 255
refused -EINVAL (rc=-22). Zero `w25rl fail` marks in the
log.

## stage_span

The 14 `w25rl` census arms + the `w25rl done` print grow
the FEATURED union ELF's first PT_LOAD one page:
re-measured on the built ELF (readelf per-segment page
span + 16 stack + DDENV, feature w22-virtio-console on),
the live `init/src/loader.rs` demand moves from 157 to 158
and the band re-aims `limit: 4045 -> 4046` inside the same
fence headroom (the comment chain at the limit records the
verbatim intermediates).

## Not exercised (the rlimit/rusage surface's negative space)

The proof covers one getrlimit/setrlimit pair on
RLIMIT_NOFILE at a symmetric {8,8} bound, getrusage on
RUSAGE_SELF and RUSAGE_CHILDREN, a RLIMIT_CORE {0,0}
write-then-read round-trip, one priv-drop -EPERM, and one
bad-resource -EINVAL. The rest of the door's surface is
unexercised and enumerated here:

- `prlimit64` (x86_64 nr 302) -- the actual glibc door on
  modern systems; the persona rides the nr 97/160 pair.
- `RUSAGE_THREAD` (-1) and `RUSAGE_BOTH` -- only SELF and
  CHILDREN are read.
- The other `RLIMIT_*` resources: RLIMIT_STACK, RLIMIT_AS,
  RLIMIT_CPU, RLIMIT_FSIZE, RLIMIT_DATA, RLIMIT_NPROC,
  RLIMIT_MSGQUEUE, RLIMIT_NICE, RLIMIT_RTPRIO,
  RLIMIT_RTTIME, RLIMIT_SIGPENDING, RLIMIT_MEMLOCK,
  RLIMIT_RSS -- only NOFILE and CORE are driven.
- The `cur > max is -EINVAL` bound-order clause the
  uart.h "enforcement contract the persona rides" names --
  no leg sends cur>max, so do_prlimit's first check goes
  unexercised.
- Soft < hard asymmetry -- {8,8} is symmetric, so the
  soft-bound clause is not isolated from the hard one.
- `RLIM_INFINITY` (~0UL) -- no leg writes or reads the
  unlimited value.
- -EMFILE inheritance across fork -- whether the tightened
  RLIMIT_NOFILE bound rides fork into the child is
  unprobed.
- `wait4`'s own rusage out-param -- the shared door's
  w25_wait4 hardwires the fourth argument to NULL, so the
  reaped child's fields are observed only through
  RUSAGE_CHILDREN.
