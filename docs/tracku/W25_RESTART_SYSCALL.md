# W25-RESTART-SYSCALL -- first restart_syscall(2) surface
# end-to-end in the guest: nr 219 measured as the object
# for the first time -- every live verdict host-probed on
# 6.8.0-1061-aws under `sudo -n unshare --fork --pid
# --mount-proc -Urn` BEFORE the guest run; the guest's
# Alpine 6.6.14-0-virt bzImage carries
# sys_restart_syscall + __do_sys_restart_syscall +
# do_no_restart_syscall + hrtimer_nanosleep_restart in
# kallsyms (the __x64_sys_restart_syscall naming variant
# is absent on this tree -- narrated honestly), so the
# wire is the LIVE family: 18 stages over the raw-door
# refusal family, the staged restart-block legs, the
# SA_RESTART contrast, the abstime no-block variant, and
# the per-task fork legs, plus the 8/4/1/4/2 call ledger
# exactly as derived.

This lane lands the first **restart_syscall(2) surface
as the measured object** in the guest: nr 219 was never
called anywhere in the corpus -- integrator
grep-verified zero hits for `restart_syscall`/`sys_restart`
across tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src -- the LAST unmeasured entry
in the w25 syscall frontier.

The thinness IS the surface. restart_syscall is the
kernel-internal resume door, not a normal user door:
SYSCALL_DEFINE0(restart_syscall) just runs
current->restart_block.fn(), and a fresh task's fn is
do_no_restart_syscall -> -EINTR. The REAL replay never
invokes nr 219 by name: when a -ERESTART_RESTARTBLOCK
syscall wakes with NO signal deliverable, the kernel's
own arch_do_signal_or_restart rewrites regs->ax = 219
and rewinds ip by 2 behind userspace's back -- userspace
only ever observes a resumed syscall. That
no-deliverable condition is user-stageable on demand: a
SIG_BLOCK-masked kill landing mid-nanosleep drives the
same internal rewind (the corr host re-probe's strace
records `restart_syscall(...) = 0` and the sleep
completes rc=0 over the full duration, the blocked
signal delivering post-expiry -- no freezer/ptrace
needed). When a handler IS delivered, handle_signal
converts BOTH -ERESTART_RESTARTBLOCK and
-ERESTARTNOHAND to a user-visible -EINTR
unconditionally; SA_RESTART selects in-kernel replay
only for the -ERESTARTSYS class, never for the
restart-block classes. Measured consequence on both
kernel families: every user-invoked nr-219 call answers
-EINTR in every POST-handler window -- and inside the
delivered handler itself (pre-rt_sigreturn, while the
armed hrtimer_nanosleep_restart still sits on
current->restart_block) a raw nr-219 REPLAYS the armed
block to completion (~1920ms -> 0, the corr host
re-probe's in-handler leg; the lane persona's handler
only bumps a counter, so the wire keeps the
post-handler legs). The honest measurement IS the
refusal taxonomy plus the armed-block lifecycle legs.

## The wire (18 stages, `ini` -> `all`)

Every verdict below was host-probed on the real
6.8.0-1061-aws kernel BEFORE the guest run
(kernel/logs/w25-restart-syscall/host-probe.log,
verbatim) and confirmed syscall-for-syscall by the
dry-run strace (dry-run.out + dry-run.strace under
`sudo -n strace -f ... unshare --fork --pid
--mount-proc`).

- `ini` -- pid=1 ppid=0 identity.
- `dck` -- raw restart_syscall() with no armed block:
  -EINTR (do_no_restart_syscall); arms the `w25rs_eno`
  -ENOSYS family fork.
- `idm` -- a second raw call: idempotent -EINTR.
- `arg` -- nr 219 with all six argument registers
  stuffed: identical -EINTR (the 0-arg door reads none).
- `sah` -- rt_sigaction(SIGALRM, handler, SA_RESTORER +
  trampoline): arm the staging interrupt.
- `ns0` -- a forked signaler child kill(2)'s SIGALRM
  ~80ms into the parent's 2s nanosleep(rmtp). On the
  6.8 host the handled signal cuts the sleep -> -EINTR
  with rmtp ~= 1920ms (the -ERESTART_RESTARTBLOCK path:
  hrtimer_nanosleep_restart armed as restart_block.fn,
  rmtp copyout -- the block WAS armed, inside the
  kernel). On the 6.6.14-0-virt carrier guest this
  early leg completes the sleep and delivers the
  handler once (rc=0 rm=0 sg=1 -- identical under
  itimer and kill staging; mid-sleep restart replay
  and post-expiry delivery are indistinguishable on
  this wire). The mark records rc/el/rm verbatim and
  ok= binds exactly the two measured families.
- `ars`/`ar2` -- restart_syscall() immediately after:
  -EINTR, twice. Post-handler the armed block is gone
  for the user door -- the handler delivery already
  converted the class to -EINTR, so by the time
  userspace resumes past rt_sigreturn the restart
  state was consumed on the signal path. (Inside the
  handler itself the same raw call DOES replay the
  block -- corr re-probe in-handler leg, 1919ms -> 0.)
- `nrs` -- a completed 1ms nanosleep (every
  nanosleep-family entry re-inits restart_block.fn =
  do_no_restart_syscall -- the armed-block lifecycle
  ends at the next timer door) then restart: -EINTR.
- `sa2`/`sar` -- SA_RESTART handler + signaler kill vs
  nanosleep: still -EINTR on both kernels (guest
  measured rc=-4). SA_RESTART does not auto-resume
  the nanosleep family; RESTARTBLOCK/NOHAND are
  converted unconditionally.
- `sa3` -- restore the plain SA_RESTORER handler.
- `cna` -- clock_nanosleep(CLOCK_MONOTONIC|
  TIMER_ABSTIME, now+2s) killed ~60ms in: -EINTR on
  both kernels. The abstime mode returns
  -ERESTARTNOHAND -- it arms NO restart block at all
  (kernel never calls set_restart_fn on that path).
- `ar3` -- restart_syscall() again: -EINTR.
- `frk` -- parent re-arms via a nanosleep interrupt,
  forks: the child's raw door answers -EINTR (an armed
  block is per-task; copy_process re-inits fn =
  do_no_restart_syscall). wait4 carries the child's
  exit code 4 (errno magnitude) out; the parent's own
  armed state answers -EINTR too.
- `chd` -- a second child runs its own staged sleep
  inside itself (signaler grandchild kill + nanosleep)
  and exits 0 iff every internal verdict matched
  (either measured family accepted, verbatim).
- `cnt` -- the door-call ledger: rs=8 (parent nr-219
  calls) ns=4 (nr-35) cn=1 (nr-230) sg=4 (SIGALRM
  deliveries) ch=2 (children) -- matches the strace
  ledger door-for-door.
- `all` -- the presence-list aggregate.

Emit discipline is the w25 contract: every counted
`w25rs <stage>` mark emits ONLY after its own rc check
carrying the rc verbatim; `w25rs fail <s>` keeps `fail`
between prefix and stage so it can never alias a stage
name; the `w25xz` hush preamble is uncounted; COM1 has
a single writer (the children report over exit status,
never the UART).

## Census graft (radix-12 fence)

The compact shape re-skins onto the healed tree's
shared census helpers: `static W25RS_CTRS:
[AtomicU64; 23]` in .bss (18 stages + rs/ns/cn/sg/ch
ledger fields) + `#[unsafe(link_section = ".data")]
static W25RS_STAGES_B: [u8; 71]` with a const &str view
`W25RS_STAGES` (rodata has no headroom for the blob) +
ONE `#[inline(never)] w25rs_arm` (find "w25rs " ->
w25_scan_str -> cnt ledger decode via w25qc_dec_field)
called bare at both uart sites + w25_echo_str +
w25_tail for the `w25rs done` print strictly after
w25ms's.

FEATURED union re-measure on the healed tip 28d0d7dda
(the integrator's third diet -- GpaMap 224->200, census
dedup, literal pooling; the earlier f82af57b9 measure
ran 192/211 and the lane STOP-and-reported it):

  BASELINE (pre-graft, healed tip): 189 PT_LOAD
    (161+17+11) = demand 208, sha256
    74e18fe26ec7b7a19c213b25e8320cf7f2240d5af0d4f21ad5b6c995a72bc1ef
  GRAFTED: 189 PT_LOAD (161+17+11) = demand 208, sha256
    1fdc89562450781fd47eef3c4f219de7d3ce43db6be89abed0fa029ac9bd9f10
    -- PT_LOAD DELTA 0, inside the 208-slot band. The
    loader stages demand 208 fine; the carrier wire
    completed end-to-end on the same build.

## Carrier proof

kernel/logs/w25-restart-syscall/carrier-release.
host-smp1-m768.log under the KVM carrier (FEATURED
build, --features w22-virtio-console, --cpu host --smp
1 --memory 768 --release) on the healed tip: all 18
counted marks ok=1,
`w25rs done:` census echo strictly after `w25ms done:`,
ledger rs=8 ns=4 cn=1 sg=4 ch=2, zero `w25rs fail` /
`ok=0` marks. Sidecar kernel/logs/solo-integration/
w25-restart-syscall.cmd.txt records the verbatim
invocation + gate tails.
