# W25-FUTEX-WAITV -- first futex_waitv(2) surface
# end-to-end in the guest: futex_waitv nr 449 (kernel
# 5.16+) measured as the object for the first time --
# every live verdict host-probed on 6.8.0-1061-aws under
# `sudo -n unshare --fork --pid --mount-proc -Urn`
# BEFORE the guest run; the guest's Alpine
# 6.6.14-0-virt bzImage carries __x64_sys_futex_waitv
# in kallsyms, so the wire records the LIVE family:
# 42 counted stages, the 36/7/18/4/1 call ledger
# exactly as strace-derived on the host dry-run
# (a plain non-namespaced capture -- the
# provenance/envelope corrections are recorded
# below).

This lane lands the first **futex_waitv vector door as
the measured object** in the guest: futex_waitv
(syscall nr 449,
`futex_waitv(struct futex_waitv *w, unsigned nr,
unsigned flags, struct timespec *timeout, clockid_t
clockid)`) was never called anywhere in the corpus --
grep-verified zero hits across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src. The w25-futex lane covers
the plain FUTEX_WAIT/FUTEX_WAKE door (nr 202,
relative-time wait on one uaddr); the waitv door is
disjoint: a vector of up to FUTEX_MAX_WAITV=128
(uaddr,val,flags) waiters, an ABSOLUTE timeout on a
clockid, and a 0-based index return naming which
waiter fired.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox), the whole-line COM1 emits built by the
frozen `w25-proc-uart.h` helpers plus this lane's
`w25-futex-waitv-uart.h` door header (the sysc
numbers 449/202/228/234/13/15; the waiter flags
literals FUTEX_32 2 / FUTEX_PRIVATE 128 /
FUTEX_MAX_WAITV 128; SA_RESTORER 0x04000000; the
errno magnitudes EINTR 4 / EAGAIN 11 / EFAULT 14 /
EINVAL 22 / ENOSYS 38 / ETIMEDOUT 110; the
w25fv_waitv/w25fv_wake/w25fv_clock_gettime/
w25fv_tgkill/w25fv_sigaction door wrappers over
w25_sc5/w25_sc4/w25_sc2/w25_sc3/w25_sc4 plus the
restorer trampoline for the signal leg). The
measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- `smk` door smoke + eno arm (1-waiter val mismatch
  -> -EAGAIN; -ENOSYS would flip the whole wire to
  the honest refusal family);
- `eag`/`tin` second -EAGAIN / timeout-NULL mismatch;
- the refusal taxonomy: `nul` NULL waiters -EINVAL
  (measured: NOT -EFAULT), `nr0` nr=0 -EINVAL, `nrb`
  nr=129 -EINVAL, `nrm` nr=128 boundary all-mismatch
  -EAGAIN, `flg`/`f8n` syscall flags -EINVAL, `ckr`/
  `ckm` REALTIME/MONOTONIC + abs timeout -EAGAIN,
  `ckb`/`ckx` bad clockids -EINVAL, `ckn` the
  clockid-is-unchecked-without-timeout proof -EAGAIN,
  `bwa` PROT_NONE waiters -EFAULT, `bua`/`bup` wild/
  unaligned uaddr -EINVAL (measured: key derivation
  fails first, NOT -EFAULT), `wfv` the waiter's flags
  word REQUIRED (bare 1 -EINVAL; FUTEX_32 accepted),
  `rsv` __reserved=1 -EINVAL, `w3p` the
  FUTEX_32|PRIVATE keyed variant -EAGAIN;
- the absolute-timeout family on clockid: `tm0` {0,0}
  instant -ETIMEDOUT, `tmp` past instant, `tms`
  now+80ms real expiry (ms= field), `tma` the
  {0,80ms} instant-expiry proof that waitv's timeout
  is ABSOLUTE (contrast the w25-futex lane's relative
  FUTEX_WAIT where the same value parks 80ms), `tmn`
  negative -EINVAL, `tmb` wild timeout ptr -EFAULT;
- `map`/`crt` the waker-thread machinery (clone, NPTL
  flag set minus SETTLS);
- `sig` tgkill(SIGUSR1) mid-wait -> -EINTR (the
  SA_RESTORER trampoline is required on x86_64 --
  without it __setup_rt_frame fails and the task dies
  SIGSEGV SI_KERNEL; no SA_RESTART, so the wait
  returns -EINTR);
- the vector doors: `swk` single waitv woken by
  FUTEX_WAKE on the uaddr (the FUTEX_WAIT bitmask
  equivalence), `vec` 4-vector wake on word[2] -> rc
  2, `v0w` 3-vector wake on word[0] -> rc 0, `vmm`
  all-mismatch -EAGAIN, `dup` duplicate-uaddr legal
  (-EAGAIN then a val-match park -> -ETIMEDOUT);
- the fork legs: `frk` MAP_SHARED rendezvous (the
  parent's FUTEX_WAKE lands on the shared key),
  `frn` private-anon divergence (the child's copy
  loses its key at fork; a wake on either side misses
  -> -ETIMEDOUT), `fni` a fresh child wait is never
  latched by a pre-fork wake;
- `unm`/`cls` teardown, `cnt` the verbatim call
  ledger (wv=36 wk=7 tm=18 ch=4 sg=1), `all`/`all+`
  the presence-list aggregate -- presence-conditional
  per stage: `w25fv_all` emits a name iff its
  verdict bit held (init.c:299-305 `if (!v)
  return;`), so a stage whose check fails on a given
  envelope (e.g. `ini` where pid != 1) silently
  drops out of `all`.

HOST-SIDE NOTE (narrated in host-probe.log): this dev
box passes futex(202) verbatim -- an earlier probe read
an ops-{0,1} swap but that was the probe's own inverted
WAIT/WAKE constant table; the door emits the true
FUTEX_WAKE everywhere, futex_waitv(449) untouched. (The
first carrier run caught a stale op-0 wake emission at
`swk`; corrected and re-run.)

Rendezvous discipline (the pt lane's recorded
lessons, kept): sched_yield does not deschedule the
single vCPU -- the waker parks on arm words with a
bounded nanosleep poll (no extra futex door rides
the ledger) and takes a real tail before each
wake/kill; children report over pipes, never COM1.

Census machinery (the compact form the radix-12
fence demands): a packed 42-name stage blob + one
`[AtomicU64; 47]` fn-scoped counter array (42 stages
+ the five ledger slots) + a shared prefix-scan arm
x2 sites (THR-line + tail-flush) + generic
w25qc_dec_field reuse for wv/wk/tm/ch/sg + a
loop-driven `w25fv done:` print strictly after
`w25pk done:`. Fence: the union's LOAD2 sat 72 B
under its page bound, so the blob rides .data as a
`static mut [u8;167]` (not a rodata literal) and the
GpaMap committed-GPA table re-aimed 240 -> 224 recs
(the carrier's own `w4 gmem recs=133 dropped=0` line
measures 133 live records). MERGED-TREE UNION
TRUTH (record corrected under F-W25FV-REV-1): the
earlier record here was a lane-tip measure, never a
merged-tree one -- on the merged tree the union ELF
measured 192 PT_LOAD (162+18+12) = demand 211, over
the armed 3888..4096 band. The integrator's third
demand-side diet (GpaMap 224 -> 200 recs +
census-code dedup + done-banner literal pooling)
healed the union to 189 PT_LOAD (161+17+11) =
demand 208 (sha256 31b211147d2dd774..); the armed
band 3888..4096 holds at the fence.

Evidence: `kernel/logs/w25-futex-waitv/` --
host-probe.log, dry-run.out + dry-run.strace,
carrier-release.host-smp1-m768.log;
`kernel/logs/solo-integration/w25-futex-waitv.cmd.txt`;
host pins `kernel/tests/r01a-host/src/
r_w25_futex_waitv.rs` (8 tests).

DRY-RUN PROVENANCE + ENVELOPE (record corrected
under F-W25FV-REV-2/-3): the committed dry-run
artifacts were captured from a host-probe build
whose marks printed over stdout -- the strace
records 45 write(1, ...) emit syscalls and the
.out carries 46 mark lines -- while the committed
persona's `w25_mark` is COM1-raw/ioperm ONLY
(w25-proc-uart.h:253-271): on this host ioperm is
-EPERM and a faithful host re-run emits ZERO marks
on fd 1 (re-derived on the same 6.8.0-1061-aws: 43
futex_waitv calls, 45x ioperm -EPERM, 0 write(1, --
kernel/logs/rev-w25-futex-waitv/host-reprobe.*).
The strace's syscall-level verdicts remain genuine
observations. Its envelope is a PLAIN
non-namespaced run (host pids 36046-36051,
si_uid=1000, mount/printk/ttyS0 refused) -- not
the probe's unshare envelope, and not the same run
as the .out: the .out's `ini` reports pid=1 and
enters `all`, while the strace's `ini` records the
host pid failing (ok=0) and drops out of `all`
(presence-conditional, init.c:299-305).
