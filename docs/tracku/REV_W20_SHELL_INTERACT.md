# rev-w20-shell-interact -- lane doc

Hostile independent review of `feat/w20-shell-interact` (impl
PR #277, merged `94ccdf77c` into `wave1/integration` over first
parent `a8da8c34c`). Every load-bearing claim was re-derived
from the committed artifacts -- the canonical carrier log, the
w19 rng-bind log, the `vmm_smoke`/`init`/`tools` diff, and the
merge pair -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c/0M/2m/3n.**

The milestone is SOUND: pid1 decodes "sh" from a real guest
task-list walk and sits parked interruptible; the modeled 16550
passed autoconfig and carried every guest byte through `pfprobe
continued`; then the open path never engaged -- `armed=0`
(IER.RDAI never latched, a measured model register), `scq=0
script=0/52`, zero `[guest]` output after the marker, zero IRQ
owed or delivered. Console-open gap is the right bound and it
is placed correctly (earlycon alive through 9.42s). The charges
are narration defects: one tracer-coverage overclaim, one
evidence-strength inversion, one uncommitted-run citation
cluster, one branch-head/tip mislabel, one line-precision
cluster.

Report: `kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w20_shell_interact.rs`
Sidecar: `kernel/logs/solo-integration/rev-w20-shell-interact.cmd.txt`

## What re-derives SOUND

- `comm=0x6873` = "sh" is a genuine guest-memory decode, not
  init-script inference: the w16 census walks `task+COMM`
  (0x7c8) from `init_task` (`w16 tasks head=0xffff888003dcb2e8`,
  :101372); pid=1 decodes 0x6873="sh", `st=0x1` interruptible,
  `oncpu=0` (:101373). Siblings decode independently: pid=2
  `0x646461657268746b`="kthreadd", pid=3 "pool_wo...", pid=4..7
  "kworker/R2-*" -- a real walk, not a constant.
- The open gap is airtight and measured, not traced: last
  `w20 uwr` is `off=1 v=0x0 @exit=5568` (:41417, the IER=0
  close of the `IER=0xf` selftest at :5548; SCR `0xa5`/`0x5a`/
  `0` round-trip at :4997-5001). `w13 done ... armed=0` (:101469)
  is the latched `ier & IER_RDAI` bit in `uart16550.rs` -- any
  uart_startup open arms it; it never armed. `w20 done: scq=0
  script=0/52` (:101471) = the 52-byte staged script never
  accepted a byte (feed gate's first conjunct `rdai_armed()`
  false). `urd=4,13,498,2,2,1725,3,3` decodes RBR x4, IER x13,
  IIR x498, LCR x2, MCR x2, LSR x1725, MSR x3, SCR x3 --
  autoconfig polling only, no DR-driven drain.
- All three sinks silent: `pfprobe continued` (:56187) is the
  last `[guest]` line of 101,499 -- zero post-continued output;
  the init banner's /dev/console + /dev/ttyS0 + /dev/kmsg echos
  never emitted, and `exec /bin/sh < /dev/console` produced
  nothing.
- Interrupt/wait/register-file classes honestly ruled out:
  `irq_edges=0 inj4=0 ioapic_delivered=0` (:101466/:101469 --
  armed=0 means no IRQ was owed); `rtc_seconds=203` live churn +
  `w17r reqs=0 cf9=0 triple=0` kill the wait/fallback class;
  SCR/IER round-trips answered kill the register-file class.
- Bound NOT earlier: `earlycon: uart0 at I/O port 0x3f8`
  (:22026), `bootconsole [uart0] enabled` (:22619), emerg-level
  printk through t=9.424s (:28991) -- the boot console was
  alive; later silence is `loglevel=3` suppression, not a gap.
- stage_span 4001->4002 re-aims honestly: demand 114 = 97
  PT_LOAD (carrier-flagged build) + 16 `domain_stack_pages` +
  1 DDENV, matching `SlotSpan{base:3888, limit:4002}` and the
  91->114 ledger chain in `init/src/loader.rs`.
- rngprobe drop mechanism verified: `rng-probe.c` emits raw
  COM1 via `ioperm(0x3f8,8,1)+outb`; the w19 committed log shows
  the ~2k carrier lines per guest line amplification (`rngprobe
  begin` :47428 -> `rngprobe end` :246696).
- Pins/scope: `r_w20_shell_interact` 5/5 green; merge diff
  `94ccdf77c^1..94ccdf77c` = docs + pins + log + linux_leg +
  loader + sidecar + TRACK-U + .gitignore + lib.rs -- zero
  `kernel/src`/`shared` bytes; the w18 census in the pin
  (`nr=59 seen=2 done=0`, `nr=1 seen=1 done=1`) matches the
  committed log (:46245, :46672, :101492).

## Findings

- **F-W20SI-REV-1 (m)**: the uwr tracer's coverage is bounded;
  the doc claims it isn't. `linux_leg.rs` emits `w20 uwr` only
  when `off != 0 && w20_ier_log < 48` -- DLAB-steered DLL writes
  at off=0 are invisible (zero `off=0` lines exist in the
  committed trace) and the 48-entry cap is saturated (`ier=48`),
  so "prints every non-THR register write" is false and "zero
  UART register activity of any kind"/"zero port writes" after
  5568 are literally false (pfprobe markers are post-5568 THR
  bytes). The bound survives on `armed=0`, a measured latch,
  not the trace. Pin `defect_m_w20si_rev1_uwr_tracer_is_bounded`.
- **F-W20SI-REV-2 (m)**: "/dev/kmsg silence is the sharpest
  single datum" inverts the evidence strength -- under
  `loglevel=3` a plain-text kmsg write lands at
  default_message_loglevel 4 and is filtered even on a healthy
  binding. Weakest sink, not sharpest. Pin
  `defect_m_w20si_rev2_kmsg_is_loglevel_filtered`.
- **F-W20SI-REV-3 (n)**: uncommitted-run citations -- "run 3"
  exits 6397/6480 vs committed 6398 (:46245) / 6482 (:46672);
  rngprobe "run 2" "never reached pfprobe" contradicted by the
  committed w19 log (pfprobe begin :247798, ~82% of the same
  300s window). Pin `defect_n_w20si_rev3_uncommitted_run_citations`.
- **F-W20SI-REV-4 (n)**: sidecar "+7 gained" on "merged HEAD"
  carries two head-relative self-purity pins
  (`r_rev_w16_nohz_broadcast::zero_production_bytes`,
  `r_rev_w16_unsafe_docs::bookkeeping`) that are green at
  merged-tip state (verified at this base); the literal tip
  gained set is +5. Pin `defect_n_w20si_rev4_gained_set_is_branch_head`.
- **F-W20SI-REV-5 (n)**: citation cluster -- `v=0xe ... cpl=3`
  cited at :45498 (that line is `vec=0xe` sans cpl; `v=0xe`
  starts :45518); sidecar "zero post-boot THR emission"
  (pfprobe markers are post-boot THR); "all 1713 printk bytes"
  (~200 are raw-ioperm pfprobe bytes); "203 rtc-seconds of live
  churn afterward" (run total). Pin
  `defect_n_w20si_rev5_citation_cluster`.

## Bounds

Console-open gap stands as named; no finding moves it. Read-only
scope: zero `kernel/src`/`shared`/`tools`/`vmm_smoke`/`init`
bytes; five `defect_*` pins expected-red until `corr-` heals
the lane docs; the lane's own suite adds only those reds.
