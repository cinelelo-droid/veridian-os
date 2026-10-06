# W25-ITIMER -- first setitimer(2)/getitimer(2) +
# ITIMER_REAL/VIRTUAL/PROF signal-delivery end-to-end in
# the guest

This lane lands the first **interval-timer** path in the
guest: `setitimer(2)` (syscall 38) and `getitimer(2)`
(syscall 36) exercised natively by the guest kernel for
their own caller, across all three `which` clocks --
ITIMER_REAL (wall-clock hrtimer -> SIGALRM), ITIMER_VIRTUAL
(process utime cpu-timer -> SIGVTALRM) and ITIMER_PROF
(utime+stime -> SIGPROF). The guest already proves signal
delivery (w25-signal-delivery's kill(2) path) and the
kernel's own tick (w24-guest-tick's real jiffies +
clockevent) -- but no setitimer/getitimer or
SIGALRM/SIGVTALRM/SIGPROF mark existed anywhere in the
tree: the interval-timer arm/spend/disarm/readback chain,
the timer-driven signal post, the masked-expiry coalescing
and the old_value out-param were all unexercised until
this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus the signal layer `w25-sig-uart.h` and this
lane's `w25-itimer-uart.h` door header (getitimer 36 +
setitimer 38 + clock_gettime 228, the ITIMER_* which
constants, SIGALRM 14 / SIGVTALRM 26 / SIGPROF 27, the
uapi itimerval/timeval layouts, SI_KERNEL, EINVAL).

The lane proves the whole contract honestly:

- `rt_sigaction` installs an SA_SIGINFO|SA_RESTORER
  handler on SIGALRM, SIGVTALRM and SIGPROF, each rc 0 --
  the custom restorer trampoline issues rt_sigreturn and
  the kernel restores the interrupted frame verbatim.
- `setitimer(ITIMER_REAL, {50ms, one-shot})` rc 0; the
  adjacent `getitimer(ITIMER_REAL)` reads `it_value`
  nonzero inside the arm and `it_interval` zero -- read
  BEFORE the next emit, because the guest's monotonic
  clock races far past wall time on this carrier.
- The expiry posts a real SIGALRM: the kernel builds the
  rt_sigframe and enters the handler, which latches the
  delivery facts to memory (the single-writer COM1
  discipline -- the handler never touches the wire). The
  `dlv` mark prints them verbatim: sig 14, si_signo 14,
  si_code SI_KERNEL (128) -- the privileged kernel send.
- `getitimer` post-expiry reads `it_value` zero -- the
  one-shot spent.
- The standard-signal coalescing leg: `rt_sigprocmask`
  SIG_BLOCKs SIGALRM, a 10ms/10ms periodic re-arms, and a
  full masked window holds ZERO hits; `SIG_UNBLOCK` lands
  the coalesced pending instance on the unblock's own
  return path -- the sampled hit delta is exactly 1
  (standard signals collapse onto one pending instance;
  there is no queue count to read back). The periodic then
  keeps delivering live: >= 2 further hits with monotonic
  CLOCK_MONOTONIC stamps.
- `setitimer(ITIMER_REAL, 0)` disarms rc 0 and the hit
  count freezes across the drain window (`fz=1`) -- a
  disarmed timer never fires again.
- The `old_value` out-param: arm 40ms, then
  `setitimer(80ms, old=&ov)` on the adjacent syscall --
  `ov.it_value` reports the PREVIOUS arm's nonzero residue
  verbatim (`oms=` in 1..=40).
- `setitimer(ITIMER_VIRTUAL, 40ms)` rc 0, then the
  SIGVTALRM delivery under a pure-userspace spin --
  virtual time only burns while the process executes in
  user mode (no sleeping); sig 26 / si_code SI_KERNEL
  verbatim, then the spent `getitimer(ITIMER_VIRTUAL)`
  reads it_value zero.
- `setitimer(ITIMER_PROF, 40ms)` rc 0 and the SIGPROF
  delivery under the same spin (PROF counts utime+stime,
  so the spin's clock_gettime polls count too): sig 27 /
  si_code SI_KERNEL verbatim.
- The refusal doors verbatim: `setitimer`/`getitimer` with
  which = 3 (past ITIMER_PROF) each earn `-EINVAL`, and a
  `setitimer` with a malformed `tv_usec = -1` earns
  `-EINVAL` from timeval_valid.
- `w25it cnt` is the persona's own call ledger:
  st=10 setitimer doors (arm, rm2, dsr, the old leg's
  arm+set+disarm trio, vt, prf, ebv, etv), gt=4 getitimer
  doors (gta, gtz, vgz, egl), dl= the total deliveries the
  handler counted across all routes (>= 6: the one-shot,
  the coalesced unblock, the live periodics, the virtual,
  the profiling).

The honest bound: any -ENOSYS (the door is not wired) at
any stage emits `w25it fail <stage>` verbatim and parks --
the refusal is the record, never a fabricated pass. `fail`
sits between the prefix and the stage name so no census
needle aliases it.

Every counted mark emits AFTER its own rc check carrying
the rc verbatim -- `w25it <stage> ... ok=<0|1>` with a
trailing space, census arms in `vmm_smoke/src/linux_leg.rs`
scanning the stage needles at both the THR-line site and
the tail-flush mirror. The `[vmm_smoke] w25it done:`
census line counts all twenty-six stage marks plus the
`st`/`gt`/`dl` per-syscall ledgers parsed from the
persona's own `cnt` mark.

Wire order is the causal proof:

    ini < ins < inv < inp < arm < gta < dlv < gtz < blk <
    rm2 < mwt < unb < rep < dsr < fro < old < vt < vdv <
    vgz < prf < pdv < ebv < egl < etv < cnt < all

`ini` = persona identity (pid 1); `ins`/`inv`/`inp` = the
three handler installs; `arm`/`gta`/`dlv`/`gtz` = the
one-shot arm, the armed readback, the SIGALRM delivery,
and the spent readback; `blk`/`rm2`/`mwt`/`unb` = the
masked coalescing legs; `rep`/`dsr`/`fro` = the live
periodic deliveries, the disarm, and the drain; `old` =
the old_value readback; `vt`/`vdv`/`vgz` = the
ITIMER_VIRTUAL legs; `prf`/`pdv` = the ITIMER_PROF legs;
`ebv`/`egl`/`etv` = the -EINVAL doors; `cnt` = the call
ledger; `all` = the aggregate.

The run's verbatim tail (carrier log):

    <CARRIER_TAIL>

Evidence: `kernel/logs/w25-itimer/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-itimer.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_itimer.rs`.
stage_span: <STAGE_SPAN>
