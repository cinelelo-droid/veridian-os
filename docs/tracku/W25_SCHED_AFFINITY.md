# W25-SCHED-AFFINITY -- first sched_setaffinity(203) /
# sched_getaffinity(204) surface as the measured object
# in the guest: the per-build cpumask_size copy bound,
# the get-door's real size contract (word alignment binds;
# min(len, cpumask_size) returns, not a blanket
# undersized -EINVAL), the intersect semantics (empty and
# all-offline refuse; the mixed mask silently narrows to
# the allowed part), fork inheritance of cpus_allowed,
# the cross-pid doors on a live task, the -EPERM cred
# boundary that guards set but not get, the -ESRCH pair
# on the dead pid, and the -EFAULT pair

This lane lands the first **sched_setaffinity /
sched_getaffinity pair as the measured object** in the
guest. The w25-sched sibling rode only the basic {cpu0}
narrow/restore round-trip inside a scheduler-lifecycle
persona; the dedicated affinity contract -- the size
rules on both doors, the intersect narrowing, the
inheritance and cross-pid and cred rules -- was never
measured anywhere in the corpus.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs (no
busybox), the whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-sched-affinity-uart.h` door header (setuid 105 /
sched_setaffinity 203 / sched_getaffinity 204; the
userspace cpuset as a four-word `{cpu0..cpu255}` window;
EINVAL 22 / EFAULT 14 / ESRCH 3 / EPERM 1; the popcount
and field-equality comparators and the hex16 word
printer). Every verdict host-probed on 6.8.0-1061-aws
BEFORE the guest run (cpumask_size() is per-build: 8
bytes on the host, 32 on the guest's Alpine
6.6.14-0-virt; getaffinity returns min(len,
cpumask_size); EINVAL when len*8 < nr_cpu_ids or len is
not word-aligned; setaffinity copies min(len,
cpumask_size) bytes verbatim and zero-fills the rest).
The guest run then corrected the lane's ONE wrong
pre-load: the nrm stage was first authored as "len <
cpumask_size refuses -EINVAL" (the host's cpumask_size=8
build happens to agree with that rule at the sizes it
could probe) -- the real 6.6
`sys_sched_getaffinity` binds word alignment and
nr_cpu_ids instead, so nrm re-aimed to a four-len probe
{r4=-22, r8=8, r12=-22, r24=24} and the kernel's own
source (kernel/sched/core.c) is cited in the stage
comment.

The lane proves the whole contract honestly:

- **The identity probes.** `ini` records pid=1 ppid=0
  (the persona IS /init). `boo` getaffinity(0, 32)
  anchors the boot mask: rc names this build's
  cpumask_size 32, word0 0x1 = {cpu0}, popcount 1 under
  --smp 1. `pid` getpid() and pid 0 name the same task
  (eq=1).
- **The copy bound.** `wrt` asks 64 bytes on a
  0xAA-filled buffer: the kernel writes exactly its
  32-byte mask and the 0xAA tail survives (ub=32).
- **The get-door size contract.** `nrm` probes lens
  {4,8,12,24}: unaligned 4 and 12 refuse -EINVAL; the
  aligned 8 and 24 return len itself (min(len,32) under
  this build) -- the alignment-and-nr_cpu_ids rule, not
  an undersized refusal. `zro` size 0 refuses -EINVAL
  (0*8 < nr_cpu_ids).
- **The set round-trip + the intersect legs.** `set`
  writes {cpu0} and reads it back (rc=0, rb=32, n=1).
  `emt` the empty mask and `off` {cpu200} and `hib`
  {cpu255} all refuse -EINVAL -- the intersect with the
  possible set is empty. `mix` {cpu0,cpu200} SUCCEEDS
  and silently narrows: the read-back is exactly {cpu0}
  -- a non-empty intersect is not a refusal; the leg
  that separates "mask wrong" from "intersect empty".
  `szz` size 0 refuses -EINVAL before the mask is read.
- **The fixture arc.** `kid` forks a pipe-parked child;
  the parent's getaffinity on it field-equals the parent
  mask (cpus_allowed inherits across fork). `xst` sets
  {cpu0} ON the child cross-pid and reads it back.
  `epm` drops the child's creds to uid 65534: its set on
  the parent's task refuses -EPERM, its get on the same
  task still reads rc 32 (the cred check guards only the
  write door -- CAP_SYS_NICE for another task's
  affinity), and its self-set stays allowed; the four
  verdicts ride the ack pipe. `esr` waits and reaps;
  both doors then name the dead pid -ESRCH.
- **The refusal twins.** `eft` feeds both doors a bad
  user pointer: -EFAULT verbatim on set and on get.
- **The closing witness.** `eq0` re-reads the mask
  after every refusal: rc 32, w0 0x1, n=1, field-equal
  to boo -- nothing drifted. `cls` closes the go/ack
  pipes (u=4). `cnt` the call ledger: sa=11 setaffinity
  calls, ga=16 getaffinity calls, fx=13 fixture ops
  across both processes. `all` the aggregate.

Emit discipline: every counted `w25sa <stage>` mark
emits only after its own rc check; aborts are
`w25sa fail <stage>` (the fail token between prefix and
stage -- alias-impossible); the `w25xz` hush preamble is
uncounted; /init stays the single COM1 writer inside its
own emit span (the child's emits ride the ack pipe as
fields on the parent's epm mark, never as marks).

Verdict FIXED first pass: `w25sa all ini=1 boo=1 pid=1
wrt=1 nrm=1 zro=1 set=1 emt=1 off=1 mix=1 hib=1 szz=1
kid=1 xst=1 epm=1 esr=1 eft=1 eq0=1 cls=1 ok=1`; census
`w25sa done: ini=1 boo=1 pid=1 wrt=1 nrm=1 zro=1 set=1
emt=1 off=1 mix=1 hib=1 szz=1 kid=1 xst=1 epm=1 esr=1
eft=1 eq0=1 cls=1 cnt=1 all=1 sa=11 ga=16 fx=13` --
carrier
kernel/logs/w25-sched-affinity/carrier-release.host-smp1-m768.log
sha256 47303f47bc04e1240e5a10289a971ce18afcffce424c6c6b8c4fa5469a0c2cfc,
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`, 103,811 lines.

Tip-regression disclosure: this lane's tree inherits a
pre-existing wedge from the merged siblings (the
w25-irq-delivery-fixes F-IRQ-7 designation kicks stall
the guest's first marks on tip). The persona + census
above were developed and verified on this lane tree with
the two `vcpu_kick` designation calls locally neutered
(a LANE-DEBUG edit that was reverted before commit --
the PR carries ZERO of that diff); the wedge itself is
owned by its own fix lane. The observed marks + census
are the honest post-heal evidence the lane produces.
