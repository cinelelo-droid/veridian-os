# w25-sched -- first POSIX scheduling-syscall e2e in the guest

Successor lane dispatched on `feat/w25-sched` off
`wave1/integration`. Goal: exercise the guest kernel's
scheduling door end to end for the first time -- process
wiring (w25-fork-exec, w25-process-lifecycle,
w25-pthread), rlimits (w25-rlimit-rusage), timers, and IPC
already proved their surfaces, but the scheduling syscalls
(sched_yield nr 24, getpriority/setpriority nr 140/141,
sched_setparam/getparam nr 142/143,
sched_setscheduler/getscheduler nr 144/145,
sched_get_priority_max/min nr 146/147,
sched_rr_get_interval nr 148, sched_setaffinity/
getaffinity nr 203/204 on x86_64) had never been
exercised anywhere in the tree. The nrs were re-checked
against the x86_64 uapi table at lane time: the dispatch
brief's enumeration also listed nr 127 and nr 149, which
on this arch name `rt_sigpending` and `mlock` -- NOT
scheduling doors; the verified set above is what the
persona rides, and the re-check is disclosed here, in the
uart header comment, and on the lane bookkeeping
surfaces (w25-memfd-seal disclosure precedent).

Mark-prefix disclosure: the brief names `w25sc_`/`w25sx_`.
Those collide with frozen sibling marks -- the
w25-sysv-shm lane's counted children (w25ss cat/chk/wr/cdt)
and the w25-sysv-sem lane's counted children (w25se
zrm/zw0/udo/brm/drm) already answer needles starting
`w25s`, so the lane rides `w25sd` (the parent's seventeen
stage marks + `all`), `w25sy` (the yield child's one
counted line), and `w25nz` (the shared uncounted hush).
Every surface carries this substitution verbatim.

All work is tools + vmm_smoke-side (the leg is declared
test domain); zero kernel/src + shared + libveridian
bytes; init touched only at the declared loader.rs
stage_span re-aim.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-sched-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-sched-init.c` + the lane-local door
`src/w25-sched-uart.h` (the sched uapi layouts --
`struct w25_sched_param`, the fixed 128-byte `cpu_set_t`
word map, the policy constants, PRIO_PROCESS -- plus the
thirteen sched wrappers over the shared
`src/w25-proc-uart.h` raw-syscall door's w25_sc0..sc3
shapes and the fork/wait4/pipe machinery it already
carries).

Stage legs, in wire order (each emits its counted mark
only after its rc check passed; an abort emits
`w25sd fail <stage>` -- the `fail` token between prefix
and stage name makes needle aliasing structurally
impossible, zero fail-exclusion guards):

- `ini` -- /init banner (pid=1 ppid=0).
- `gsc` -- sched_getscheduler(0) reads the honest current
  policy (SCHED_OTHER=0 printed verbatim).
- `gpm` -- sched_getparam(0): rc=0 and the kernel's real
  sched_priority (0 under OTHER) printed verbatim.
- `bnd` -- sched_get_priority_max /
  sched_get_priority_min over SCHED_OTHER, SCHED_FIFO,
  SCHED_RR: the six canonical uapi bounds re-derived
  exactly (mxo=0 mno=0 mxf=99 mnf=1 mxr=99 mnr=1).
- `yld` -- sched_yield() -> rc=0.
- `kid` -- fork a child; `w25sd kid pid=` emits the real
  child pid (the child's own emissions ride the go/ack
  gate: it reads the go byte, yields 8 times, emits its
  ONE counted `w25sy yld n=8 bad=` line, then writes the
  ack verdict byte and exits 7 on clean loop / 6 on a
  yielded rc -- `w25sy fail yld` on a bad yield).
- `xit` -- wait4 reaps the child AND the ack byte is
  read: `st=00000700 xst=7 ack=a` only when the reap
  matched (w==c, WIFEXITED) AND the child's verdict byte
  is 'a' -- the child's clean-verdict rides inside the
  parent's counted mark.
- `aff` -- sched_getaffinity(0, 128, &mask): the kernel
  copies cpumask_size() bytes (rc=32 on this build --
  NR_CPUS 256/8), word0's cpu0 bit set, popcount
  printed verbatim.
- `anr` -- sched_setaffinity(0, 128, {cpu0}) narrows the
  mask, then sched_getaffinity round-trips the narrowed
  bytes (rc2=32, w0=..0001, n=1).
- `ars` -- sched_setaffinity back to the aff-recorded
  mask, round-tripped again.
- `sst` -- sched_setscheduler(0, SCHED_FIFO, {1}) under
  pid-1's credential model: the kernel's honest answer
  prints verbatim; under this guest's init credentials
  (CAP_SYS_NICE held) the flip SUCCEEDS -- rc=0 -- and
  sched_getscheduler(0) re-reads pol=1 (the brief's
  sanctioned success branch: "if it succeeds,
  getscheduler verifies the policy flip"; an -EPERM
  branch would have been printed and verified as pol=0
  unchanged).
- `prm` -- sched_setparam(0, {7}) under FIFO then
  sched_getparam read-back: `req=7 pri=7` -- the FIFO
  band round-trip.
- `rst` -- sched_setscheduler(0, SCHED_OTHER, {0}):
  restore; getscheduler re-reads pol=0.
- `npr` -- getpriority(PRIO_PROCESS, 0) -> the kernel's
  raw `20 - nice` transform (kernel/sys.c "Ugh" --
  nice 0 reads back 20), then setpriority(-5) and a
  second getpriority read: CAP_SYS_NICE makes the lower
  lawful, n2=25 (nice -5) printed verbatim. An -EPERM
  answer would have printed verbatim with n2==n0.
- `np2` -- setpriority(+10) -> getpriority reads back 10
  (the priority-door round-trip both directions).
- `nrs` -- setpriority(0) restore -> getpriority reads
  back 20.
- `rri` -- sched_rr_get_interval(0, &ts): rc=0 with the
  kernel's real timespec fields (the fair class's
  get_rr_interval answer -- on this boot the read-back
  was sec=0 nsec=0 verbatim, the runqueue slice under
  CFS being zero at that instant; a refusal would have
  printed the observed errno instead).
- `inv` -- sched_get_priority_max(9): policy 9 names no
  uapi class -> -EINVAL (-22) verbatim.
- `all` -- the aggregate: every field derived from the
  recorded stage verdicts, never a literal.

## Census

The leg counts the 19 parent stage marks + the child's
mark with per-stage counters (`w25sd_ini` ..
`w25sd_all`, `w25sy_yld`) armed in the THR-line scan AND
the tail-flush mirror of `vmm_smoke/src/linux_leg.rs`;
the `w25sd done:` line prints all 20 tallies. The
needles are `w25sd <stage> ` / `w25sy yld ` literals --
`w25sd fail <stage>` / `w25sy fail yld` lines can never
alias them, so no exclusion clause exists anywhere.

## Evidence

Carrier:
`kernel/logs/w25-sched/carrier-release.host-smp1-m768.log`
(`--cpu host --smp 1 --memory 768 --release`, the
w22-virtio-console feature set, on
`target/linux-guest/` carrying the committed
`kernel/payloads/linux/bzImage` + this lane's packed
initramfs). sha256
`d7196b90342e1b408e931ca4d9f8be33a280a665013d4ca584ddee18793685f0`,
102,313 lines == its `.cmd.txt` `iter1_log_sha256`,
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`. The verbatim `w25sd`/`w25sy` wire marks
+ the host census line sit in the GOAL EVIDENCE block of
`kernel/logs/solo-integration/w25-sched.cmd.txt`. The
aggregate and census lines, verbatim:

```text
[guest] veridian-ldd guest: w25sd all gsc=1 gpm=1 bnd=1 yld=1 kid=1 xit=1 aff=1 anr=1 ars=1 sst=1 prm=1 rst=1 npr=1 np2=1 nrs=1 rri=1 inv=1 ok=1
[vmm_smoke] w25sd done: ini=1 gsc=1 gpm=1 bnd=1 yld=1 kid=1 xit=1 aff=1 anr=1 ars=1 sst=1 prm=1 rst=1 npr=1 np2=1 nrs=1 rri=1 inv=1 all=1 sy_yld=1
```

Stage facts the wire carried: getscheduler pol=0
(SCHED_OTHER) and getparam pri=0 read verbatim; the six
priority bounds exact ({0,0} OTHER, 1..99 FIFO/RR);
yield rc=0 then the go/ack-gated child (pid=374) yield
x8 clean and reaped xst=7 with the ack verdict byte;
getaffinity rc=32 bytes with cpu0's bit set (n=1) then
the cpu0-only narrow/restore round-trips; the FIFO
capability flip SUCCEEDED under pid-1's CAP_SYS_NICE
(sst rc=0 pol=1) with the {7} setparam read-back and
OTHER restore; getpriority's raw transform verified
20 -> 25 -> 10 -> 20 through the -5/+10/0 nice writes;
rr_get_interval answered rc=0 sec=0 nsec=0 (the fair
slice's honest read-back); bad policy 9 refused -EINVAL.
Zero `w25sd fail` / `w25sy fail` marks in the log.

## stage_span

The twenty `w25sd`/`w25sy` census arms + the `w25sd
done` print grew the FEATURED union ELF's first PT_LOAD
one page (117 -> 118): re-measured on the built ELF
(readelf per-segment page span + 16 stack + DDENV,
feature w22-virtio-console on), the live
`init/src/loader.rs` demand moves from 159 to 160 and
the band re-aims `limit: 4047 -> 4048` inside the same
fence headroom (the comment chain at the limit records
the verbatim intermediates; the pre-aim carrier denial
is preserved verbatim at
`kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log`
-- the loader's own `staging demand 160 exceeds declared
span 3888..4047; denied` line, 225 lines, sha256
`29df130565c5c89add5ba9df4adce57fe7af7e7dd8ca9d6714c9ae8ec497958f`).

## Not exercised (the scheduling surface's negative space)

The proof covers one getscheduler/getparam read, the
three canonical priority-bound pairs, a yield + a gated
yield-child reap, getaffinity + setaffinity narrow and
restore round-trips on cpu0, one FIFO setscheduler flip +
setparam read-back under a capability-holding pid 1, the
nice door's -5/+10/0 round-trips through getpriority,
one rr_get_interval read, and one bad-policy -EINVAL.
The rest of the door's surface is unexercised and
enumerated here:

- `sched_setattr`/`sched_getattr` (x86_64 nr 314/315) --
  the modern door carrying SCHED_DEADLINE
  (`struct sched_attr`); the persona rides the legacy
  setscheduler/setparam pair.
- `SCHED_DEADLINE` itself (policy 6) -- requires the
  attr door; the legacy path's SCHED_FIFO exercise
  covers the RT class's commit path but not deadline's.
- `SCHED_BATCH`/`SCHED_IDLE` (policies 3/5) and
  `SCHED_RESET_ON_FORK` (the OR'ed flag) -- only OTHER
  and FIFO are driven through setscheduler.
- The -EPERM branch of setscheduler/setpriority -- the
  guest's pid-1 holds CAP_SYS_NICE so the honest-success
  branch was exercised; a dropped-privilege child
  (setuid) probing the refusal path is unridden (the
  w25-rlimit-rusage persona's setuid child pattern would
  carry it).
- `sched_setaffinity` on a MULTI-cpu mask and AP-cpu
  memberships -- the carrier runs --smp 1, so only
  cpu0's bit is ever populated; the mask-narrow /
  restore round-trips prove the door but not per-AP
  placement.
- `sched_yield`'s observable scheduling effect -- the
  yield legs prove rc=0 under go/ack serialization, not
  ordering effects against a peer runnable task.
- `getpriority`/`setpriority` on PRIO_PGRP and PRIO_USER
  -- only PRIO_PROCESS with who=0 is driven.
- `sched_rr_get_interval` under a live RR policy -- the
  read ran under OTHER (fair-slice answer); the RR
  class's timeslice field is unexercised.
- `nice` (nr, unassigned on x86_64 -- setpriority is the
  only door) and `sched_getattr`'s utilization/clamp
  fields.
