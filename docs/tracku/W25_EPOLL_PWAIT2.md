# w25-epoll-pwait2 -- first dedicated epoll_pwait2(2) surface (nr 441)

Lane `feat/w25-epoll-pwait2`, branched off `e9059b8fe` and rebased
onto the healed `origin/wave1/integration` tip `0739b3ed7` (the
fix/w25-boot-deposit relocatable-deposit heal unblocked every
carrier boot). The guest's measured object is the 64-bit-timespec wait
door:

    epoll_pwait2(epfd, events, maxevents,
                 const struct timespec *tmo,
                 const sigset_t *sigmask, size_t sigsetsize)

x86_64 nr 441, live since linux 5.11. epoll_pwait's millisecond int
timeout is replaced by a nanosecond `timespec` and the sigmask arg
installs a mask for the wait window and restores it on return. The
committed Alpine bzImage (6.6.14-0-virt) carries the door:
extracted-vmlinux kallsyms shows `__x64_sys_epoll_pwait2`.

## Wire

Counted marks `w25pw <stage>`; hush marks `w25xz`; aborts
`w25pw fail <s>` (fail between prefix and stage name -- can never
alias a stage). Emit-after-check: every mark emits only after its rc
check. Single COM1 writer: the forked killer children run
nanosleep+kill+exit_group only and the SA_SIGINFO handler latches
siginfo facts in memory.

## Stages (wire order)

`ini` pid=1/ppid=0 -> `ins` rt_sigaction(SIGUSR1,
SA_SIGINFO|SA_RESTORER) -> `epc` epoll_create1(CLOEXEC) ->
`pip` pipe -> `efd` eventfd2 -> `tfd` timerfd_create(MONO) ->
`add` three EPOLL_CTL_ADDs (fd-as-data cookies) ->

`par` PARITY: pipe byte + eventfd u64 armed; epoll_wait(4,1500) ->
n1=2 then epoll_pwait2(4,{1,0}) -> n2=2 on the SAME still-ready set,
same (events,data) pairs (pr=1 ef=1). The two doors read identical
readiness verbatim.

`nil` NULL timespec = infinite wait on the still-ready set -> rc=2
immediately (the kernel never consults a timeout that is not there);
then the byte + u64 drain so the timeout legs see an empty set.

`twf` timerfd 80ms one-shot -> rc=1 EPOLLIN on the tfd cookie;
read() answers the 8-byte expiration count exp=1.

`ns1` the {tv_sec=0, tv_nsec=1} minimum-sleep leg on the empty set:
rc=0, `el_ns=` records the real granularity the ask was rounded to
(host reads ~61us; on the KVM carrier the guest clock races the wall
~6000x, so the recorded number is guest-clock -- bounded below by
the ask, never above; the w24-guest-tick lesson).

`tmo` {0,45ms} expiry -> rc=0, el bounded below by the ask.

`eiv` timespec grammar: {0,1e9}, {0,-1}, {-1,0} all -> -EINVAL.

`ssz` sigsetsize grammar: a valid mask with sizes 0/4/7/9/16/128 all
-> -EINVAL (the kernel requires sigsetsize == sizeof(sigset_t) == 8
on this ABI; a NULL sigmask skips the check entirely -- measured);
size 8 proceeds to a real 1ms wait -> rc=0.

`mxz` maxevents grammar: 0 and -1 -> -EINVAL.

`efa` EFAULT doors: events pointer unmapped -> -EFAULT **only when
an event is ready to copy out** (a bare timeout never touches the
buffer -- measured; the leg re-arms the pipe byte for it); timespec
pointer unmapped -> -EFAULT; sigset pointer unmapped at size 8 ->
-EFAULT.

`msk` sigmask swap: a quiet child nanosleeps 60ms then
kill(getppid(), SIGUSR1) and exits; the parent's
epoll_pwait2(epfd,,4,{300ms},{SIGUSR1|SIGCHLD},8) blocks delivery
inside the window so the wait runs its full timeout (rc=0,
el>=200), and the pending SIGUSR1 drains on the mask-restore return
path -- the handler has already run when control resumes (hit=1,
si_signo=10, si_code=SI_USER=0, si_pid=the child). SIGCHLD rides in
the mask too: the quiet child's exit edge must not wake the window.
Under ptrace an IGNORED SIGCHLD is still a traced signal stop and
without the mask bit it cut the masked wait to -EINTR at ~61ms --
measured on 6.8.0-1061-aws and fixed by the mask bit; untraced the
signal is discarded at generation. This makes the leg tracer- and
carrier-identical.

`ein` the honest -EINTR leg: a second quiet child nanosleeps 50ms
then kill(getppid(), SIGUSR1); the UNMASKED 400ms wait is cut short
-> rc=-4, handler ran (hit=2).

`cls` teardown (5 closes) -> `cnt` ledger `pw=`(epoll_pwait2)
`ew=`(epoll_wait) `ct=`(epoll_ctl) `tm=`(timerfd_settime)
`fr=`(forks) `kl=`(killer children asked for) `dl=`(handler
deliveries) -> `all` aggregate.

## Census graft (compact, fence-disciplined)

`static W25PW_CTRS: [AtomicU16; 28]` fn-scoped (21 stages + 7 ledger
fields) + `#[unsafe(link_section=".data")] static W25PW_STAGES:
[u8; 83]` packed blob + ONE shared `w25pw_arm` prefix-scan helper
bare-called at both uart sites (after `w25sb_arm`) +
`w25qc_dec_field` reuse + loop-driven `w25pw done:` print strictly
after `w25sb done:`.

FEATURED union ELF re-measure on the healed 0739b3ed7 tree
(agent.ld-linked, verbatim RUSTFLAGS recipe, readelf per-segment
ceil page-span): BASELINE 193 PT_LOAD pages (163+18+12) sha256
b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04 --
byte-identical to the w25-faccessat2 grafted sha verbatim
(deterministic build confirmed); GRAFTED 193 (163+18+12) sha256
fe5f440ee56fa7ea7fffd690075592352ef582987a0745e7a51ad0f86aa41b6d
-- PT_LOAD delta 0 (LOAD2 +40B and LOAD3 +136B stay in-page),
+18 stack + 1 DDENV = demand 212 inside the armed 3840..4096 =
256-slot span (headroom 212..256). Loader mega-line clause grafted
LAST; armed literals untouched.

(First measure against the pre-heal base e9059b8fe recorded delta
+1 -- the census code crossed LOAD1's edge then; the faccessat2
union's own +1 page moved the boundary so this graft rides the
slack it created.)

## Evidence

- `kernel/logs/w25-epoll-pwait2/host-probe.log` -- every verdict
  host-measured BEFORE the guest run (truth table + kallsyms +
  the ptrace/SIGCHLD disclosure).
- `kernel/logs/w25-epoll-pwait2/dry-run.out` -- the persona on the
  host kernel, 20 marks ok=1 (the `w25pw cnt` ledger
  mark carries no `ok=` field).
- `kernel/logs/w25-epoll-pwait2/dry-run.strace` -- the persona door
  ledger door-for-door with `cnt`; the strace also
  carries the unshare-envelope's clone(:119) +
  wait4(10191) unfinished/resumed lines (:120/:251/:255)
  -- harness-side, not a persona door.
- `kernel/logs/w25-epoll-pwait2/carrier-release.host-smp1-m768.log`
  -- the FEATURED carrier run under KVM.
- `kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt` -- the
  sidecar (base/tip/gates/tails).

## Corrective addendum (corr-integrator-union)

| id | status | closure |
| --- | --- | --- |
| F-UNION-REV-2 | CLOSED | Merge `580f72c15` (this lane's landing) silently healed two committed defects with zero disclosure in the merge message: (a) it dropped a committed diff3 base-marker orphan line `||||||| parent of b423afeb2 (w25-epoll-pwait2: first epoll_pwait2 surface (nr 441))` carried at `.gitignore:2443` on the P2 side, and (b) it dedup'd 4 duplicate MODS entries in the `successor_admits` table (`r_ext_vmcs_state`, `r_fabric_hygiene`, `r_fix_sched_idle`, `r_fix_cap_destroy` -- each duplicated at P2, singleton at M). Both resolutions were correct; the silence is the defect. The follow-on merge `f934b5f80` repeated the same silent duplicate-MODS dedup vs its own P2 graft. Disclosed at `docs/tracku/CORR_INTEGRATOR_UNION.md`. |
