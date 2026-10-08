# W25-PROCESS-MRELEASE -- first process_mrelease(2)
# surface end-to-end in the guest: nr 448
# process_mrelease(pidfd, flags) measured as the
# object for the first time -- every live verdict
# host-probed on 6.8.0-1061-aws under
# `sudo -n unshare -Urn` BEFORE the guest run; the
# guest's Alpine 6.6.14-0-virt bzImage carries
# __x64_sys_process_mrelease + __x64_sys_pidfd_open
# + smaps_rollup in kallsyms, so the wire is the
# LIVE family: 34 counted marks over the pidfd-gated
# release-door walk (family detector, the negative
# taxonomy, the fused kill->release->dup trio under
# a narrated scheduling cover, the uid-mismatch
# boundary pair, the post-reap -ESRCH tail) and the
# mr=11 pf=3 ch=2 call ledger exactly as derived.

This lane lands the first **process_mrelease(2)
surface as the measured object** in the guest:
process_mrelease (syscall nr 448, live since Linux
5.15) was never called anywhere in the corpus --
the integrator grep-verified zero hits across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src; the corpus covers
madvise/MADV_DONTNEED and pidfd doors separately
but never the pidfd-gated release door.

DISCLOSURE -- wire prefix: the dispatch's wire tag
`w25mr` collides with the MERGED w25-mremap lane's
live census (identical prefix): the first carrier
run's own log records mremap's `[vmm_smoke] w25mr
done:` census cross-counting this lane's marks
(its ini=/cnt=/all= matched this lane's ini/cnt/
all marks and its mr=11 field matched this lane's
`cnt mr=11` ledger). The wire, the door
constants, and the census statics ride `w25mre`/
`W25MRE_*` instead; file names keep the dispatch's
`w25-process-mrelease-*` shape (precedent:
w25-kcmp's w25kc -> w25kp). The same run also
proved a stale-binary hazard: the first w25mre
carrier's `w25mre done:` census printed all zeros
because its vmm_smoke ELF was built 20 seconds
before the arm's `p + 6` -> `p + 7` rest-slice fix
landed -- the re-run carrier (attempt 2, the
dispatch's one wedge retry) carries the honest
census. The superseded attempt-1 log was never
committed (superseded inside the same
carrier-proof commit e8fbe2a3d), so no sha256
exists to record for it -- its identity is the
stale-binary narration here and in the impl
sidecar's DISCLOSURE 3.

process_mrelease(pidfd, flags) asks the kernel to
free the victim mm's private pages NOW -- the
oom-reaper's synchronous twin (mm/oom_kill.c
`process_mrelease`). Two truths drove the persona
shape, both host-probed and ftrace-verified on the
6.8.0-1061-aws host BEFORE the guest run (the v5.15
/ v6.6 / v6.8 sources agree):

- The release gate is `task_will_free_mem`: the
  victim must be DYING (SIGNAL_GROUP_EXIT armed at
  kill time, or single-thread PF_EXITING). A live
  sleeping/SIGSTOP'd victim answers -EINVAL -- the
  dispatch sketch's "sleeping/blocked victim" leg is
  measured and narrated as `liv` (-22), not a
  release.
- There is NO uid/ptrace creds check anywhere in
  the 5.15+ body -- the sketch's -EPERM boundary is
  a divergence; `prm` measures a uid0 -> uid-65534
  cross-uid release landing 0, and `rlp`/`rlm` show
  the drop-priv child reaching the same -EINVAL
  not-dying gate (never -EPERM).

Deterministic sequencing on a single vCPU: the
victim child mmaps + touches 4 MiB of private anon,
ack-pipes, then parks in SIGSTOP (mm held, proc
entry live). The parent runs the negative legs
first, then the fused trio: `kil`
kill(v1,SIGKILL) arms group-exit at send time ->
`rel` mrelease lands 0 with the mm still pinned by
the unreaped zombie -> `rs1` reads VmRSS back via
/proc/<pid>/status (the probe measured 4460->~0;
the zombie's proc entry can already be gone, which
still answers below the pre watermark) -> `dup`
repeats the door on the same pidfd (0 via the
MMF_OOM_SKIP short-circuit while the task is still
dying, -ESRCH where its exit won the gap -- honest
either way) -> `rip` wait4s then re-releases ->
the pinned pidfd answers -ESRCH.

The single-CPU race is real and is narrated, not
hidden: ftrace on the host showed the SIGKILL'd
victim's ~166us exit path fits inside a ~171us
kill->mrelease gap when CFS hands it a wakeup
bonus on init's return-to-user path. The trio runs
under a two-layer narrated scheduling cover
(`w25xz sched` mark, uncounted): a
sched_setscheduler(0, SCHED_FIFO, 30) bump that is
honored wherever init's userns carries real
CAP_SYS_NICE (the guest's init userns; -EPERM
under a -Urn no-map envelope), plus a
privilege-free sched_setaffinity CPU-migration so
on SMP hosts the trio runs on the sibling CPU
while the victim exits on its own. `rel`/`prm` are
race-honest: {0 where the cover held, -ESRCH where
the woken victim's exit won the gap} -- the dry-run
strace's ptrace stops measured that loss on ALL
THREE fused trios (its own :320 records
process_mrelease(9,0) = -1 ESRCH for prm); the
honest per-envelope split is strace -3/-3/-3,
un-straced 0/-3/0 (rel=0, dup=-3, prm=0 --
dry-run.out), guest 0/0/0 (the sealed trio lands
on the carrier's single vCPU).

Wire shape (w25 conventions): 34 counted `w25mre`
marks emit-after-check, `w25mre fail <s>` keeps
`fail ` between prefix and stage so it cannot
alias a stage name; `w25xz` hush lines are
uncounted; one COM1 writer -- the victim and the
drop-priv releaser child report over pipes and
never touch the wire. `cnt` carries the door
ledger (mr=/pf=/ch= plus r0=/r1= the pre/post
VmRSS kB); `all`/`all+` splits the presence-list
aggregate; `cls` closes the two pidfds + both ack
ends before the ledger lands.

## Divergences vs the dispatch sketch (all
host-probed, all narrated on the wire)

1. "sleeping/blocked victim" -> the gate wants a
   DYING victim; a merely stopped one answers
   -EINVAL (`liv`). The release window is armed by
   SIGKILL on the still-parked, still-unreaped
   zombie.
2. "non-pidfd fd -> -EINVAL" -> measured -EBADF on
   every 5.15+ kernel (`npd`; a bogus fd `bfd` and
   a negative fd `gpd`'s probe leg answer -EBADF
   too).
3. "-EPERM uid-mismatch / ptrace-access gate" ->
   absent in the 5.15+ body; `prm` = 0, `rlp`/`rlm`
   = the pidfd Open works cross-uid and the release
   hits -EINVAL (not dying), never -EPERM.
4. "concurrent mrelease -> -ESRCH or
   success-per-race" -> on a still-dying victim the
   already-done short-circuit (MMF_OOM_SKIP)
   answers 0 deterministically while the task
   lives; -ESRCH is the exit-won-the-gap answer
   (`dup` narrates both).
5. Sequencing finds the sketch didn't mention:
   `kill_orphaned_pgrp` broadcasts SIGHUP+SIGCONT to
   stopped members when a pidns-init child exits
   (the victim re-stops in a loop and masks SIGHUP),
   and the kill->release gap is a genuine
   preemption race the scheduling cover exists to
   close.

## Compact census (the fence form this lane
needed)

The leg-side census machinery is the COMPACT form:
a packed 131-byte stage-name blob pinned to .data
(`#[unsafe(link_section)] static W25MRE_STAGES:
[u8; 131]`), a `static W25MRE_CTRS: [AtomicU16;
36]` fn-scoped counter array, ONE shared
`w25mre_arm` prefix-scan over `w25mre ` at both
uart sites (the
THR-line `uart.line(n)` site and the tail-flush
`uart.line(uart.pending())` mirror), the generic
`w25qc_dec_field` reused for the cnt ledger fields
(` mr=`/` pf=`/` ch=` -- no lane-local dec twin),
and a loop-driven `[vmm_smoke] w25mre done:` print
emitting the same ` name=count` field shape every
prior lane's print produced, strictly after
`w25kp done:`.

Why this form: the re-based tip (the integrator's
second GpaMap diet, c224467a2) leaves only ~32B of
LOAD2 slack -- so the census keeps its census state
in .data and its new unique .rodata literals at
24B total (`w25mre ` 7B + ` pf=` 5B + `w25mre
done:` 12B; ` mr=`, ` ch=`, the `cnt ` key bytes,
and
`[vmm_smoke] ` are already pooled). The FEATURED
union re-measure (agent.ld-linked,
--features w22-virtio-console, the
rev-w25-pkeys recipe verbatim) on the grafted tree:
189 PT_LOAD (161+17+11) = demand 208, sha256
b4ddfe19d9e75cd0b2230b7598fa388f27bf503921e9c958a7a5e234b7333a9d
-- ZERO growth vs the dieted-tip baseline (189/208,
sha256
65bf9c7852aa846c2e7e970c7eac6c217bdd8ec1c41f979185cb84e13b894bd5
reproduced byte-exact on this box). Armed literal
untouched -- band HELD 3888..4096 fence-exact; the
loader.rs mega-line graft records it (+0 lines).
(First measure on the pre-diet tip had breached
+2: recorded in elf-measure.txt with the
STOP-and-report that parked this lane until the
integrator diet freed the slot.)

## Evidence

- `kernel/logs/w25-process-mrelease/host-probe.log`
  -- the pre-run verdict record on 6.8.0-1061-aws
  (every leg under both unshare envelopes + a
  real-uid `sudo -n` leg; the dying-gate probe, the
  uid-mismatch release, the zombie/ESRCH
  taxonomy, the ftrace race measure, and the
  scheduling-cover measurements).
- `kernel/logs/w25-process-mrelease/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry
  run under `sudo -n unshare --fork --pid
  --mount-proc -Urn`: all 34 marks ok=1 (the
  un-straced run's rel=0, dup=-3, prm=0,
  r0=4120 r1=-3); the strace-verified door
  ledger counts 11 parent mreleases + 1 child
  mrelease + 3 parent pidfd_opens + 1 child
  pidfd_open door-for-door == cnt's
  mr=11 pf=3 ch=2, with the strace's own
  rel/dup/prm = -ESRCH/-ESRCH/-ESRCH honestly
  recording every trio losing the
  ptrace-slowed gap. PROVENANCE DISCLOSURE
  (corr-w25-process-mrelease, F-W25MRE-REV-2):
  these artifacts were produced by an
  UNCOMMITTED mark-mirror variant of the
  persona -- the strace records
  open("/tmp/w25mr-wire.out") = 4 followed by
  40 write(4,"<mark line>") calls; dry-run.out
  is that mirror file renamed. No committed
  revision carries the mirror path (every
  committed emit is w25_com1_raw ioperm+outb
  only, so the committed binary emits ZERO
  marks under this envelope); the sibling dry
  patch convention is dup2(1,300) +
  w25_write(300) -- this lane's uncommitted
  variant used the /tmp file mirror instead.
- `kernel/logs/w25-process-mrelease/carrier-release.host-smp1-m768.log`
  -- the guest wire: all 34 marks ok=1, census
  echo `w25mre done:` strictly after `w25kp
  done:`; the `.cmd.txt` records the verbatim
  invocation + terminal marker + exit status.
- Host pins
  `kernel/tests/r01a-host/src/r_w25_process_mrelease.rs`
  -- machinery (blob + array + shared arm fn at
  x2 sites + generic dec_field + done-print
  order), persona wiring (nrs + 34 stages + the
  emit discipline + ledger + pack), probe
  verdicts, carrier mark/census recount,
  stage_span clause, bookkeeping, US-ASCII.
- Sidecar
  `kernel/logs/solo-integration/w25-process-mrelease.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row
  `| w25-process-mrelease |`.

Scope: persona + uart header + pack script + leg
census arms + loader clause + pins + lib.rs x4 +
gitignore + doc + sidecar + evidence. ZERO
kernel/src/shared/libveridian/pm committed bytes;
the only init/src byte line touched is the
loader.rs stage_span mega-line graft.
