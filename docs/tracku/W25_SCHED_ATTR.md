# W25-SCHED-ATTR -- first sched_setattr(2)/sched_getattr(2)
# surface end-to-end in the guest: nr 314 sched_setattr and
# nr 315 sched_getattr measured as the object for the first
# time -- the negotiated-size `struct sched_attr` ABI door
# (VER0=48, VER1=56) -- every verdict host-probed on
# 6.8.0-1061-aws under `sudo -n unshare -Urn` (PROBE1, the
# unprivileged envelope) and `sudo -n` (PROBE2, the
# CAP_SYS_NICE envelope) BEFORE the guest run; the guest's
# 6.6.14-0-virt bzImage carries real
# __x64_sys_sched_setattr/sched_getattr bodies (kallsyms-
# verified, not ni_syscall stubs) so the whole family lands
# LIVE: 66 counted stages, the set/get/policy/nice/RT/
# DEADLINE/flag/uclamp arcs end to end, the forked child's
# RESET_ON_FORK read-back, the cross-pid and reaped-pid
# doors, and the 45/35/12/1 call ledger matching the
# strace-verified host counts door-for-door.

This lane lands the first **sched_attr ABI surface as the
measured object** in the guest: sched_setattr (syscall nr
314) and sched_getattr (nr 315) were never called anywhere
in the corpus -- grep-verified zero call-sites for the
314/315 door across tools/linux-guest/src,
vmm_smoke/src, kernel/tests/r01a-host/src, and
docs/tracku/ (the door names do occur mention-level:
`w25-sched-uart.h:61` names sched_attr 314/315 "a
different door" and W25_SCHED.md references it -- zero
CALL sites). The
w25-sched lane covered nr 24 plus the 140-148/203-204
doors; w25-sched-affinity owns the cpumask door
(`w25-sched-uart.h:61` names sched_attr 314/315 "a
different door"); the sched param surface (policy, nice,
rt_prio, the deadline triple, uclamp bounds) behind the
negotiated-size struct is disjoint from every prior lane.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-sched-attr-uart.h` door header (the two sysc numbers
314/315; the policies POL_OTHER 0 / FIFO 1 / RR 2 /
BATCH 3 / IDLE 5 / DEADLINE 6 (4 = SCHED_ISO reserved);
the flag bits FL_RESET_ON_FORK 0x01 / RECLAIM 0x02 /
DL_OVERRUN 0x04 / KEEP_POLICY 0x08 / KEEP_PARAMS 0x10 /
UTIL_MIN 0x20 / UTIL_MAX 0x40; the size contract
ATTR_VER0 48 / ATTR_BYTES 56; the errno magnitudes
EPERM 1 / ESRCH 3 / E2BIG 7 / EFAULT 14 / EINVAL 22 /
ENOSYS 38 / EOPNOTSUPP 95; `struct w25at_attr` the flat
uapi shape; the `w25at_setattr`/`w25at_getattr` door
wrappers over w25_sc3/w25_sc4; the signed i64 printer).
The measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- the get door's negotiated-size readout + EINVAL size
  taxonomy: `gdf` the baseline read (sz=56, pol=0),
  `gpz` size=0 reads back unchanged, `gsz`/`gsn`/`gsb`
  the size-in-(48,4096] and size>4096 -EINVAL edges,
  `gs4` VER0=48 read-back (the kernel fills only the
  fields the caller's size admits), `gsg` size=4096 legal,
  `gfl` flags!=0 -EINVAL, `gfk` KEEP_POLICY flag-as-
  request -EINVAL, `gft` EFAULT on a wild pointer, `gpd`
  ESRCH on a dead pid, `gpn` pid<0 -EINVAL;
- the set door's baseline family: `sot` OTHER reset,
  `sni`/`snr` nice weaken/raise, `sne`/`snl` the CLAMP
  edges (nice clamps to [-20,+19] -- never EINVALs;
  probe correction #1), `sbt` BATCH, `sid` IDLE,
  `sim` the nice-blind IDLE set (the IDLE path never
  touches sched_nice), `sor` back to OTHER;
- the RT family: `sfr` FIFO prio 7 (pol=1, prio=7
  read-back + the util-clamp pin the RT policy shows),
  `srr` RR prio 3, `sro` RT->OTHER restore;
- the EINVAL family: `sfz` FIFO prio=0 (RT policies
  need prio in 1..99), `sfx` FIFO prio=100 (above the
  RT bound), `sfo` OTHER prio=7 (non-RT demands
  prio=0), `sip` IDLE prio=1 (same), `sp4` policy=4
  (SCHED_ISO), `sp7` policy=7, `spn`
  policy=0xffffffff -- every malformed set refuses
  -EINVAL arg-validation BEFORE the cap check;
- the DEADLINE family: `dlf` the detector arm (rc fork
  on CAP_SYS_NICE + CONFIG_DEADLINE), `dlr` pol=6
  read-back with the rt/deadline/period triple, `dlz`
  runtime=0 -EINVAL, `dli` runtime>deadline -EINVAL,
  `dlp` period=0 -EINVAL, `dpo` policy=DEADLINE with
  zero triple -EINVAL, `drn` restore to OTHER;
- the fork legs: `rof` RESET_ON_FORK arm (the persona
  carries nice=-5 -- the PRIVILEGED value; probe
  correction #11: ROF reverts only privileged params,
  positive nice legitimately inherits), `inh` the
  child's own read-back reported over the ack pipe
  (cpol=0 cnic=0 cfl=0);
- the cross-pid family: `xpg` get on a parked child,
  `xps` set policy=IDLE on it, `xpr` pol=5 read-back;
- the reaped-pid pair `esr` (-ESRCH both doors);
- the flag/edge taxonomy: `spd` pid=-1 -EINVAL, `efl`
  reserved flag bit 16 -EINVAL, `ekp` KEEP_POLICY arm,
  `ekm` KEEP_PARAMS arm (probe correction #10:
  KEEP_PARAMS skips __setscheduler_params wholesale --
  the POLICY is kept too, pol stays 0), `ekb`
  KEEP_POLICY|KEEP_PARAMS both-set legality, `erc`
  RECLAIM no-op, `edo` DL_OVERRUN no-op;
- the util-clamp family: `ucf` the detector (uc=1 iff
  the kernel admits the flags; the guest answers
  -EOPNOTSUPP -- no CONFIG_UCLAMP_TASK), `ucr` the
  apply/read-back, `uc0` restore, `uci` the
  min>max -EINVAL edge;
- the set door's own size taxonomy: `esz` size=0
  resets to all-defaults (rc=0 -- NOT a refusal),
  `es1`/`esb` size-in-(0,48) -E2BIG (probe correction:
  the set door's undersized answer is E2BIG where the
  get door's is EINVAL -- asymmetric taxonomy), `ebt`
  the 64-byte zero-tail ok, `ebz` the nonzero-tail
  -E2BIG, `eft` the EFAULT pair (src=-14 grc=-14),
  `sfa` the flags!=0 pair (src=-22 grc=-22);
- `cls` the teardown pipe-close counter (u=4 -- the
  go/ack fds all close rc=0), `cnt` the
  per-door call ledger (sa/ga/fx/ch), `all` + `all+`
  the aggregate presence-list pair.

Every counted `w25at <stage>` mark emits only after its
own rc check (rc carried verbatim, `ok=` flags the
verdict); aborts `w25at fail <stage>` keep `fail`
between prefix and stage so it can never alias a stage
name; `w25xz` hush preamble lines are uncounted; single
COM1 writer (the `inh` child writes its read-back to a
pipe + exits; the `xpg` fixture parks on a go-pipe and
never touches the UART).

## The `all`/`all+` split

The 66-name presence list overflows the `w25_ln` 240-byte
line bound the shared header arms. The wire ships it as
two marks: `w25at all <first 38 names> ok=<v>` is the
counted aggregate (the census's name+space terminator
rule counts it exactly once), and `w25at all+ <remaining
27 names> ok=<v>` is the continuation -- the `+` byte at
the name boundary can never satisfy any stage's
`starts_with(name) && next == ' '` arm, so the tail is
unguarded text the census skips by construction.

## The verdict fork

The host probe on the real 6.8.0-1061-aws kernel
measured both envelopes before the guest ran
(kernel/logs/w25-sched-attr/host-probe.log): PROBE1
(`sudo -n unshare -Urn`, no CAP_SYS_NICE) mapped the
cap-gated refusals (RT and DEADLINE policies, the nice
raise, the ROF arm on a privileged param all answer
-EPERM; the IDLE set is nice-blind and lands rc=0
uncapped); PROBE2 (root `unshare --fork --pid
--mount-proc`) mapped the live family end to end --
every stage ok=1, the ledger 45/35/12/1, the strace
record showing the set door's E2BIG taxonomy against
the get door's EINVAL. Eleven probe-forced corrections
are recorded verbatim (nice clamps never EINVALs;
KEEP_PARAMS keeps the policy too; ROF reverts only
privileged params; uclamp pins on RT/DL at 1024/1024).

The guest carries it all live: the 6.6.14-0-virt bzImage
implements both doors (kallsyms `__x64_sys_sched_setattr`
/`sched_getattr` present, `SCHED_DEADLINE` +
`sched_attr_copy` + `init_dl_bw` + `sched_dl_entity`
strings all present). The conditional stages fork on the
probes the persona runs first: `dlf` arms `w25at_dl` on
the first DEADLINE set's rc; `ucf` arms `w25at_uc` on
the uclamp-flag set's rc -- the guest answers
-EOPNOTSUPP (no CONFIG_UCLAMP_TASK) so `ucr`'s read-back
binds the not-armed family (umn=0 umx=0). The carrier
wire records the guest's answer: all 66 stages ok=1,
`cnt` sa=45 ga=35 fx=12 ch=1 -- the strace-verified
host ledger door-for-door.

## The census machinery (compact form)

The leg-side census is the compact variant the radix-12
fence demands: a packed stage-name blob
(`W25AT_STAGES`, 66 three-char names in wire order) +
one `static W25AT_CTRS: [AtomicU64; 70]` fn-scope
counter array (the corr-w25-bpf convention -- never
`let mut` locals on the pop_avail faulting chain; 66
stage counters + the cnt ledger's four door tallies at
indices 66..69) + a shared prefix-scan arm in BOTH the
THR-line site and the tail-flush mirror
(`line.find("w25at ")` then `rest.starts_with(name)
&& next == ' '`) + the generic `w25qc_dec_field` reused
for the cnt ledger's four fields (sa/ga/fx/ch) + a
loop-driven `w25at done` print emitting the same
` name=count` field shape every prior lane's print
produced, strictly after `w25mp done`. The uncounted/
alias discipline is preserved by construction: `w25at
fail <s>` carries `fail ` between the prefix and the
stage name so no stage arm can match it; `w25xz` lines
carry no `w25at ` prefix; the `all+` continuation's
`+` terminator blocks the `all` stage arm.

Why compact: the armed tail band is 3888..4096 --
exactly the radix-12 store fence, zero headroom (the
integrator's 18-stack/4096-limit re-aim settling the
ambient F-W25MP-1 overshoot). A per-stage literal-arm
census this size cannot fit; the blob+array form
measures 189 PT_LOAD pages (161+17+11) on the
reviewed merge 0cc1cbb1d (corr-w25-sched-attr
re-derived it byte-exact, sha256 542c4393..), demand
208 -- delta +1 vs the merge parent's 188/207 --
fence-exact then (zero headroom). AMBIENT DRIFT:
the pkeys union grew the third LOAD one page, so the
merge-base measure is now 190 PT_LOAD pages, demand
209 (sha256 cba80d2e..) -- the armed span is over
by 1 page, the integrator's fence call. The loader.rs mega-line
graft records both measures verbatim.

## Evidence

- `kernel/logs/w25-sched-attr/host-probe.log` -- the
  pre-run verdict record on 6.8.0-1061-aws (both
  envelopes, all eleven corrections, the persona
  dry-run transcript appended).
- `kernel/logs/w25-sched-attr/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry run
  exercising the live family end to end (66/66 ok=1)
  under `sudo -n unshare --fork --pid --mount-proc`
  (PROBE2 shape), strace-verified ledger
  sa=45 ga=35 fx=12 ch=1.
- `kernel/logs/w25-sched-attr/carrier-release.host-smp1-m768.log`
  -- the guest wire: 67 persona marks (`w25at ini`
  through `w25at all+`), census echo `w25at done:`
  strictly after `w25mp done:`. The first carrier
  invocation's 900s timeout landed mid-teardown
  (witness `carrier-release.host-smp1-m768.timeout1.log`);
  the re-run at 2400s carried the full wire + census.
- Host pins `kernel/tests/r01a-host/src/r_w25_sched_attr.rs`
  -- machinery (blob + array + shared arm x2 + generic
  dec_field + done-print order), persona wiring (nrs +
  66 stages + the all/all+ split + emit discipline +
  ledger + pack), probe verdicts, carrier mark/census
  recount, stage_span held-band proof, bookkeeping,
  US-ASCII.
- Sidecar `kernel/logs/solo-integration/w25-sched-attr.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row `| w25-sched-attr |`.

Scope: persona + uart header + pack script + leg census
arms + loader clause + pins + lib.rs x4 + gitignore +
doc + sidecar + evidence. ZERO kernel/src/shared/
libveridian/pm committed bytes; the only init/src byte
line touched is the loader.rs stage_span mega-line graft.
