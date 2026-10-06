# W25-PPOLL -- first ppoll(2)/pselect6(2) end-to-end in
# the guest: precise-timeout waits, sigmask
# install/drain/restore, real -EINTR, and the
# -EINVAL/-EFAULT doors

This lane lands the first **ppoll(2)** and **pselect6(2)**
paths in the guest: the precise-timeout polling family --
`ppoll` (syscall 271) and `pselect6` (syscall 270) --
exercised natively by the guest kernel for its own caller
across the whole semantics surface: the nanosecond-precision
pure sleep, ready-fd immediate return, empty-pipe timeout
expiry, the per-call sigmask install + pending-drain +
restore contract, the real-signal -EINTR interruption, the
pselect6 same-shape legs including its two-word
`{sigmask, sigsetsize}` pack argument, and the two refusal
doors. The guest already proves every readiness source the
poll rides on (w25-scm-rights' datagram socketpair, the
pipe, w25-timerfd's CLOCK_MONOTONIC timerfd) and the
signal machinery (w25-itimer's SA_SIGINFO + SA_RESTORER
install with a memory-only handler) -- but no `ppoll` or
`pselect6` mark existed anywhere in the tree: the
precise-timeout wait was unexercised until this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-ppoll-uart.h` door header
(ppoll 271 / pselect6 270, socketpair 53, pipe 22,
timerfd_create 283 / timerfd_settime 286, setitimer 38,
clock_gettime 228, POLLIN, the errno words, the
`pollfd`/`fd_set` ABI shapes, and `struct w25pp_sigpack` --
the two-word `{const sigset_t *ss; size_t ss_len}` that
pselect6's sixth argument carries verbatim; ppoll takes its
sigmask as the bare fourth argument with sigsetsize 8 in
the fifth).

The lane proves the whole contract honestly:

- **Timerfd readiness.** `timerfd_settime` arms a 60 ms
  one-shot; `ppoll(tfd, POLLIN, 300ms)` returns `rc=1` with
  `rv=POLLIN` and the `read()` delivers expiration count
  `exp=1`. `el=` records the guest-time wake verbatim --
  under the racing guest tick the wake latency is
  honest-but-unbounded (the w24-guest-tick lesson), so the
  verdict binds on the syscall's own rc + revents +
  expiration count, never on wall duration.
- **NULL-fd pure sleep, ns precision.** `ppoll(NULL, 0,
  {0, 60500000}, NULL, 8)` asks a non-jiffy-aligned
  nanosecond window (60.5 ms) and expires `rc=0`; `el`
  bounded below by the ask -- a wait cannot expire early.
- **Ready-fd immediate return.** One byte written into the
  socketpair makes `ppoll(sv[1], POLLIN, 300ms)` answer
  `rc=1` with `rv=POLLIN` on the ready byte.
- **Timeout expiry.** The empty pipe's `ppoll(pipe_r,
  POLLIN, 55ms)` expires `rc=0`.
- **Sigmask install + drain + restore.** `ppoll(NULL, 0,
  300ms, {SIGALRM}, 8)` runs with SIGALRM masked inside the
  window: the 60 ms ITIMER_REAL arm fires mid-wait, stays
  pending, the wait runs to expiry (`rc=0`, `el>=200`), and
  the pending instance delivers on the mask-restore return
  path -- `h0=0` before the call, `h1=1` when control
  resumes, `sig=sno=14` (SIGALRM latched from si_signo),
  `code=128` (SI_KERNEL).
- **Real -EINTR.** `ppoll(NULL, 0, 400ms)` unmasked, cut by
  the 50 ms arm: `rc=-4` verbatim, handler count `hit=2`.
- **pselect6 same-shape legs.** Ready `rc=1` with the bit
  set in readfds; pure-sleep `rc=0` on a 65.25 ms ask; the
  masked leg rides the two-word pack `{sigmask=[ALRM],
  sigsetsize=8}` to `rc=0` with `hit=3` -- the arm again
  delivers only on restore.
- **Refusal doors, each pinned verbatim.** Bad timespec
  `tv_nsec=1000000000` earns `-EINVAL` on both doors
  (`eiv`/`eis`); the unmapped pollfd and fd_set pointers at
  `0xdeadbee0` earn `-EFAULT` (`efa`/`efb`).
- **Teardown.** Five `close()` doors rc 0 (`u=5`).

Marks ride the whole-line COM1 ledger: `w25pp <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check
(failures emit `w25pp fail <stage>` and park, so no census
needle can alias them), the `w25rz` hush preamble stays
uncounted, and the `cnt` mark carries the per-syscall
ledger (pp= ppoll calls, ps= pselect6 calls, tm= timerfd
doors, st= setitimer arms, dl= signal deliveries).

The carrier's `w25pp done:` census counts the twenty-one
stage markers plus the ledger fields -- all 1s on the
wire, ledger `pp=8 ps=5 tm=2 st=3 dl=3`:

    :33069 [guest] w25pp ini pid=1 ppid=0 ok=1
    :33951 [guest] w25pp ins rc=0 ok=1
    :34986 [guest] w25pp sp rc=0 a=3 b=4 ok=1
    :36044 [guest] w25pp pip rc=0 r=5 w=6 ok=1
    :37036 [guest] w25pp tfc rc=7 fd=7 ok=1
    :38624 [guest] w25pp tfd rc=1 rv=1 exp=1 el=3606 ok=1
    :39946 [guest] w25pp slp rc=0 ns=60500000 el=123 ok=1
    :41047 [guest] w25pp rdy rc=1 rv=1 el=0 ok=1
    :42105 [guest] w25pp tmo rc=0 el=125 ok=1
    :43934 [guest] w25pp msk rc=0 h0=0 h1=1 sig=14 sno=14
           code=128 el=362 ok=1
    :45145 [guest] w25pp ein rc=-4 hit=2 el=119 ok=1
    :46269 [guest] w25pp psr rc=1 bit=1 el=0 ok=1
    :47327 [guest] w25pp pst rc=0 el=120 ok=1
    :48561 [guest] w25pp psm rc=0 hit=3 el=358 ok=1
    :49486 [guest] w25pp eiv rc=-22 ok=1
    :50412 [guest] w25pp eis rc=-22 ok=1
    :51357 [guest] w25pp efa rc=-14 ok=1
    :52301 [guest] w25pp efb rc=-14 ok=1
    :53161 [guest] w25pp cls u=5 ok=1
    :54483 [guest] w25pp cnt pp=8 ps=5 tm=2 st=3 dl=3 ok=1
    :57742 [guest] w25pp all ini=1 ins=1 sp=1 pip=1 tfc=1
           tfd=1 slp=1 rdy=1 tmo=1 msk=1 ein=1 psr=1 pst=1
           psm=1 eiv=1 eis=1 efa=1 efb=1 cls=1 ok=1
    :102942 [vmm_smoke] w25mr done: ini=0 ... all=0 mr=0
            mm=0 um=0 ef=0
    :102943 [vmm_smoke] w25pp done: ini=1 ins=1 sp=1 pip=1
            tfc=1 tfd=1 slp=1 rdy=1 tmo=1 msk=1 ein=1
            psr=1 pst=1 psm=1 eiv=1 eis=1 efa=1 efb=1
            cls=1 cnt=1 all=1 pp=8 ps=5 tm=2 st=3 dl=3
    :102953 [vmm_smoke] exiting; teardown via
            SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-ppoll/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-ppoll.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_ppoll.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-ppoll union, FEATURED re-measure) */` --
the twenty-one w25pp census arms + the pp/ps/tm/st/dl
ledger parses + `w25pp done` print unioned on top of the
w25-mremap tip grew the FEATURED union ELF one page
(first LOAD 136 -> 137; agent.ld-linked, readelf
per-segment ceil(filesz/4096) + 16 stack + DDENV): 164
PT_LOAD pages (137+16+11) = demand 181, band 3888..4069,
`limit: 4068 -> 4069`, merged-tip ELF sha256
0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1.
