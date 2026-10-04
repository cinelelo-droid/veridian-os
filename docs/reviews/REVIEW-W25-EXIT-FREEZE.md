# REVIEW: w25-exit-freeze -- hostile independent re-derivation

Lane `rev-w25-exit-freeze` (branch `rev/w25-exit-freeze`, cut from
`origin/wave1/integration` tip `79976ee71` -- this review's
worktree HEAD before lane deliverables).
Subject: `w25-exit-freeze` merged on `wave1/integration` at
`273848669` (merge parents `5ed91b5c8`/`f61cfc954`; lane doc
`docs/tracku/W25_EXIT_FREEZE.md`, 322 lines; impl pin
`kernel/tests/r01a-host/src/r_w25_exit_freeze.rs`, 202 lines, 7
tests; sidecar `kernel/logs/solo-integration/w25-exit-freeze.cmd.txt`).

Evidence under `kernel/logs/w25-exit-freeze/`:
`carrier-release.prefix.host-smp1-m768.log` (1,202,637 lines),
`carrier-release.postfix.host-smp1-m768.log` (1,202,562 lines),
`wedge-init-s234.log` (235 lines) + `wedge-init-s234-diag.txt`,
`freeze-diag{,2,3}.txt`, and the residual's source carrier
`kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log`
(607,133 lines -- the harvested freeze itself).

Merge first-parent diff `273848669^1..273848669`: `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, the lane doc, the impl sidecar,
the two carriers + cmd sidecars + three freeze diags + wedge
files, `kernel/tests/r01a-host/src/lib.rs`, the impl pin, and
`vmm_smoke/src/linux_leg.rs` (+224/-3) -- zero `kernel/src`,
`shared`, `init`, `libveridian`, `tools` bytes, matching the
declared [DECISAO]-grade STOP.

Basis: independent re-derivation from the committed log bytes
(`grep -n`/`sed -n`/`awk` on the carriers verbatim), the merged
`vmm_smoke/src/linux_leg.rs`, `kernel/src/sched/scheduler.rs`,
`kernel/src/syscall/mod.rs`, `kernel/src/arch/x86_64/vmxrun.rs`,
`libveridian/src/syscalls.rs`, and the w24 source carrier --
never the lane doc's own narration. Every line quoted below was
extracted from the committed artifacts; every census figure was
re-counted.

## VERDICT: REVISE -- 0 critical / 1 major / 1 minor / 4 notes

The carriers, the instruments, and the fix all verify. The
lane's evidence is genuine: the w24 freeze tail is verbatim, the
prefix/postfix carriers are real runs with the claimed line and
exit counts (one census figure aside), the instrumentation is
wired on all eight declared sites, the fused-clock + yield-nap +
non-blocking-recv rewrite is in the merged `linux_leg.rs`, and
the watchdog-death signature (`IPC_TIMEOUT_FIRED` idx=8 stream
dying ~:24.6k while exits ran on) reproduces on both pre-fix
logs. The live-wedge dissection in `wedge-init-s234-diag.txt`
matches the doc's account and honestly scopes its lane-local
trigger.

Two defects matter. The named root-cause mechanism contradicts
the merged code (F-1), and the postfix carrier does not
demonstrate the surviving sentinel the verdict leans on (F-2).
Neither invalidates the in-domain fix -- the deadline-strand
death mode is really removed -- but the doc's "proven mechanism"
must be rewritten to the mechanism the code actually has, and
the postfix run's watchdog silence must be scoped honestly.

## What re-derived clean (checked and waived)

- **The w24 residual is named faithfully.** W24_POST_EXEC_IO.md's
  "Residual bound" section names the gen-2 mid-conprobe freeze:
  `w21 d |` dump stopping after `serial_8250`, ZERO VM-exits,
  host ~100% for 30+ min, harvested at 607,133 lines. The
  committed w24 carrier is exactly 607,133 lines and ends on
  the `CPUID VMX` probe line mid-`SYS_VCPU_RUN` arm window --
  the doc's kernel-tail print order (`VM-exit reason` ->
  `VM-entry returned` -> `CPUID VMX` -> [no `VMCS controls ok`])
  is the log's real order.
- **The freeze site is passed post-fix.** Postfix carrier
  `[guest] w21 d | serial_8250` gen-2 at :607728 (w24 died 56
  lines past its own :607077 instance), `w21 conprobe done` at
  :637083, four conprobe generations total (:340050, :637083,
  :916183, :1199560), `exiting; teardown` at :1202558.
- **Census figures that check out:** postfix 218,423 `VM-exit
  reason` lines (exact); 854 `w25 enter` markers each carrier
  (stride 256, last = 218,368); zero `w25 stall` both carriers;
  zero `w25 spin` hits (armed, untriggered -- consistent);
  prefix `exiting; teardown` at :1202637.
- **Watchdog death, verbatim.** `IPC_TIMEOUT_FIRED idx=8`:
  42 occurrences in the w24 carrier (last :24610) and 42 in the
  prefix carrier (last :24619) -- fires then permanent silence
  while ~1.18M more lines of exits stream. The declared
  "~:24610-:24619" window is exact.
- **The courtesy poll lapses.** Postfix carries 53
  `IPC_TIMEOUT_LAPSED idx=8 deadline=1 door=SYS_RECV ep=237`
  lines (:12628-:24495, `now=` 6,317,001 -> 8,984,001, ~51 ms
  mean cadence ~= the "~60 ms" claim) and never a FIRE --
  `arm_ipc_timeout`'s already-lapsed branch (scheduler.rs:2808-
  2832) prints LAPSED per call, so each line is one watchdog
  wake observed.
- **The fix is wired as claimed.** `W25FusedClock` (monotonic
  `max(sched, rdtsc/last_honest_rate)` advance), yield-loop nap
  bounded `W25_YIELD_NAP_CAP = 1<<22`, exactly one
  `w15_timed_recv(W15_WATCHDOG_EP_SLOT, &mut out, 1)` callsite
  (deadline 1 = born-lapsed = non-blocking), `W25_EXITS_SNAPSHOT`
  relaxed store per counted exit, `w25 enter` immediately before
  the `vcpu_run` match, all eight `w25_spinbeat` sites present.
- **The arm window carries no unbounded loop.** vmxrun.rs
  :214-846 holds zero `loop {}`/`while` and one scoped
  `VMX_RUN_GATE.lock()`; the three `BSP_HOST.lock()` sites live
  in vmx.rs and are scope-bounded, as claimed.
- **The live wedge anatomy is verbatim.** diag: RIP histogram
  11x `schedule_next_timer+0x105`, 9x `+0xe8` (LAPIC LVT-Timer
  write), 8x `+0xee`; stack `dispatch+0x2194` (SYS_YIELD) ->
  `yield_now+0x86` -> `execute_switch+0x264`; QEMU vCPU thread
  R-state, syscall empty 60/60; NMI lands
  (`[EXCEPTION] NMI at RIP=0xffffffff8008b85e` in
  `wedge-init-s234.log`); honest trigger scope (mislinked
  `vmm_smoke.elf`, `SYS_TCB_CONFIGURE` refusal at log :221).
  The exit-qual decode is right: `0x3f80000` = port 0x3f8 OUT
  (TX byte), `0x3fd0008` = port 0x3fd IN (LSR poll).
- **freeze-diag{,2,3}** exist and say what the doc says:
  diag3's committed postfix log tail is the carrier's own tail
  (`rip=0x43c86c` USERFAULT + `NMI at 0xffffffff8008b875`);
  diag2's post-teardown RIP resolves `schedule_next_timer+0x105`
  (a completion false positive the doc logs honestly).

## Findings

- **F-W25EF-REV-1 (M) -- the named mechanism contradicts the
  merged code.** The doc (:127-136), sidecar, and TRACK-U row
  all state: "`timer_tick`'s `CORE_QUEUES[cpu].try_lock()` bail
  skips `local_ticks` advance AND the `schedule_next_timer`
  LAPIC-oneshot re-arm -- one contended tick ... the next tick
  is never armed -- the sched clock and the timer IRQ die
  together." As merged (scheduler.rs:2315-2336), the bail branch
  DOES arm the timer: `TimerImpl::set_oneshot(10)` under the
  comment "If we couldn't acquire the lock, we MUST re-arm the
  oneshot timer, otherwise the scheduler on this core will
  permanently halt!" -- i.e., the merged code carries an
  explicit fix for the exact death mode the doc asserts. What a
  contended tick really costs: `local_ticks` is not advanced and
  the deadline-driven `schedule_next_timer` is skipped, but the
  tick chain stays alive on a 10 us retry. A frozen clock
  requires a SUSTAINED contention streak (every retry also
  contended -- e.g. `CORE_QUEUES` held long-term by a wedged
  in-flight syscall), not "one contended tick". The sustained
  form fits the observed signature even better (a 10 us IRQ-bail
  storm IS ~100% host CPU + zero exits + a dead `local_ticks`),
  but as written the mechanism is wrong about the merged code.
  FIXED: doc/sidecar/TRACK-U name the re-arm and scope the
  freeze to sustained contention (or another named freeze
  source), not a single bail.
- **F-W25EF-REV-2 (m) -- the postfix carrier does not
  demonstrate a surviving sentinel.** All watchdog-side evidence
  in the postfix log stops at :24495 (sched `now=8.984s`): the
  53 LAPSEDs end there, and the single `w25 alive` (:12635,
  byte-interleaved `[vmm_smoke] w25 alive exits=[vmm_smoke] w9
  timer rip=3` -- the exits value never lands) is the only
  liveness line in 1.2M lines. The watchdog emits nothing for
  ~98% of the run, in the same ~:24.5k window where the FIRE
  stream dies on both pre-fix logs. `w25 stall`'s absence is
  therefore dual-read -- a healthy silent bound and an absent
  sentinel are byte-identical here -- yet the doc reads it
  flatly ("the bound stayed silent because nothing wedged";
  "the detector cannot die with its patient again"). The
  residual stranding surface also survives the fix verbatim:
  `yield_now` (scheduler.rs:2588) and `arm_ipc_timeout` (:2806)
  both take the BLOCKING `CORE_QUEUES[cpu].lock()`, so under a
  queue-held wedge the new sentinel strands identically, and
  under dead ticks a yielded watchdog is never re-picked --
  "a yield can never strand" is schedulability, not scheduling.
  FIXED: the doc scopes the postfix silence honestly (LAPSED/
  alive stop ~:24495, zero-stall is dual-read, survival past
  the early window unproven) and bounds the guarantee to the
  deadline-lapse class it removes.
- **F-W25EF-REV-3 (n) -- "This lane reproduces it on the
  verbatim release carrier"** (:7-9): the verbatim prefix
  carrier never froze -- it ran 1,202,637 lines to clean
  `exiting; teardown`. The only live-caught freeze is the
  monitor-equipped run whose trigger was the lane-local mislink.
  The doc's own later text ("The residual is nondeterministic;
  the instrumented pass is the verbatim instrument floor") is
  the accurate version. FIXED: drop "reproduces it" for
  "instruments the verbatim carrier" or equivalent.
- **F-W25EF-REV-4 (n) -- prefix census "~200,030 VM exits"**
  (:277): the committed prefix log carries 218,429 `VM-exit
  reason` lines and its last `w25 enter` reads 218,368; 200,030
  matches no countable subset (w24's own count is 109,125; the
  postfix's is 218,423). FIXED: the true count.
- **F-W25EF-REV-5 (n) -- "43 fires".** `IPC_TIMEOUT_FIRED` is
  42x in the w24 carrier and 42x in the prefix carrier; the doc
  says "43 fires in <4 s" (:122) and "43 `IPC_TIMEOUT_FIRED`
  then silence" (:230), and the sidecar repeats "fires 43
  times". The window (:24610/:24619) and the doc's own "42-43x"
  hedge (:292) are right. FIXED: 42 verbatim on all surfaces.
- **F-W25EF-REV-6 (n) -- w24 tail numbering off by 2.** The doc
  numbers the frozen tail `607133:` VM-exit / `607134:` entry
  returned / `607135:` CPUID. The committed w24 carrier is
  607,133 lines; the real triple is :607131 (VM-exit
  `reason=0x1e qual=0x3f80000 rip=0x401667 -> stop`), :607132
  (`VM-entry returned status=0x0`), :607133 (`CPUID VMX` --
  the file's last line). :607134/:607135 do not exist. FIXED:
  the real line numbers (or unnumbered verbatim).

## Defect pins (`defect_*`, assert FIXED state, red until corr)

`kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs`:
`defect_M_w25ef_rev1_tick_bail_rearms`, `defect_m_w25ef_rev2_
sentinel_silence`, `defect_n_w25ef_rev3_reproduce_wording`,
`defect_n_w25ef_rev4_prefix_exit_census`,
`defect_n_w25ef_rev5_fire_count`,
`defect_n_w25ef_rev6_w24_tail_numbering` -- six expected-red
pins, each re-anchoring the evidence verbatim before asserting
the corrected surface.

## Corrective addendum (corr-w25-exit-freeze)

| id | status | closure |
| --- | --- | --- |
| F-W25EF-REV-1 | CLOSED | doc (:127-140 + :229-238), impl sidecar (MECHANISM), and the TRACK-U impl row now name the merged bail branch's `TimerImpl::set_oneshot(10)` re-arm (scheduler.rs:2315-2336) and scope the frozen clock to a SUSTAINED contention streak (every 10us retry still contending), not one contended tick |
| F-W25EF-REV-2 | CLOSED | lane doc names the :24495 silence bound (last `IPC_TIMEOUT_LAPSED`, sched `now=8.984s`), the byte-interleaved single `w25 alive` (:12635), the dual-read of zero-stall past :24495, and the blocking `CORE_QUEUES[cpu].lock()` stranding in `yield_now` (:2588) / `arm_ipc_timeout` (:2806) bounding the guarantee to the deadline-lapse class; impl sidecar + TRACK-U row carry the same scope |
| F-W25EF-REV-3 | CLOSED | "This lane reproduces it on the verbatim release carrier" -> "instruments the verbatim release carrier" with the nondeterministic scope inline (the only live-caught freeze was the monitor-equipped lane-local mislink run) |
| F-W25EF-REV-4 | CLOSED | prefix census corrected to 218,429 `VM-exit reason` lines (last `w25 enter` marker reads 218,368) on doc (:277) + sidecar (:74) |
| F-W25EF-REV-5 | CLOSED | 42 `IPC_TIMEOUT_FIRED` verbatim on doc (:121, :229, :290) + sidecar (:37); the prefix window corrected to :12751-:24619 |
| F-W25EF-REV-6 | CLOSED | the frozen w24 tail renumbered to the real triple :607131 VM-exit -> :607132 `VM-entry returned` -> :607133 `CPUID VMX` (EOF) |

Defect pins: `defect_M_w25ef_rev1_tick_bail_rearms`,
`defect_m_w25ef_rev2_sentinel_silence`,
`defect_n_w25ef_rev3_reproduce_wording`,
`defect_n_w25ef_rev4_prefix_exit_census`,
`defect_n_w25ef_rev5_fire_count`,
`defect_n_w25ef_rev6_w24_tail_numbering` -- all six assert the
FIXED states above and flip green on `corr/w25-exit-freeze` with
zero edits to the review pin file or to this doc's findings.
Close evidence: `docs/tracku/CORR_W25_EXIT_FREEZE.md`; gate
logs `kernel/logs/corr-w25-exit-freeze/`; sidecar
`kernel/logs/solo-integration/corr-w25-exit-freeze.cmd.txt`.
