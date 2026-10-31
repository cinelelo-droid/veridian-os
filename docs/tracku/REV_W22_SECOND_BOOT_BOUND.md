# rev-w22-second-boot-bound -- lane doc

Hostile independent review of `feat/w22-second-boot-bound` (impl tip
`b36072ba1`, landed on `wave1/integration` first-parent before
`5a0f1f77f`), verified at `origin/wave1/integration` `5a0f1f77f`.
Every load-bearing claim was re-derived from the committed carrier
log (143,082 lines, sha256 `86019bb1b228c882...caff465f`) and the
source diff -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c/0M/2m/2n.**

The mechanism is SOUND. The upstream bound's pre-fix bounce is
verbatim in both attempt logs (4,096-exit same-rip loop at
rip=0x9a039, `qual=0x1b7d98` the dead push fault, `reqs=0 commit=0`
-- no door), and the clean log carries the fix's full escalation:
`wrmsr #GP -> dlvry v=0xd -> triple -> reset req -> commit n=1`. The
page-0 cptr hole fix is committed code-side at every mirror site
(base 1 in payload.rs, loader slot/first + 4096-BASE bound, consumer
PAYLOAD_WINDOW_DATA_BASE), the pages-1.. carve-out is really gone,
`ripb@0x100264=0x480xcb` proves real bytes now resolve, and
`w22 page0 dirty=0b` honestly falsifies the hole as the bound's
cause. The residual bound is genuinely guest-side: the census
freezes a mid-instruction retfq #GP on a guest-authored
[0x102066, cs=0x1] frame inside the rambo-wiped span under an
all-zero runtime GDT + empty IDT; the lea arithmetic (rbx=0x2c37000
-> 0x36c4340 != observed 0x3a0eff0) proves a divergent second pass.
All 7 impl pins re-run green; abi-freeze PASS; merge carries zero
marker leaks and zero dup decls.

Report: `kernel/logs/rev-w22-second-boot-bound/REVIEW-W22-SECOND-BOOT-BOUND.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w22_second_boot_bound.rs`
Sidecar: `kernel/logs/solo-integration/rev-w22-second-boot-bound.cmd.txt`

## What re-derives SOUND

- Pre-fix bounce verbatim: `w21 efer wrmsr #GP val=0x0 rip=0x9a039`,
  4,097 `reason=0x0 qual=0x1b7d98` exits, bound `4096 exits`,
  halt `rsp=0x1b7da8 cr3=0x9c000 efer=0xd01`, `w17r done: reqs=0`.
- Post-fix chain :122374-122387: efer #GP -> dlvry -> triple ->
  `reset req triple @exits=20581` -> `commit n=1 gen=1`.
- CPL0 gate truly refuses ring-3: `(ar>>5)&3==0` -> skip probe ->
  Inject (ring-3 pushes on TSS.rsp0, correctly unprobed).
- Page-0 fix committed at all mirrors; snap spans page 0;
  `dirty=0b` at every observed commit; member `restored=2560p`.
- Residual census verbatim: `gdt@0x1da6010` all-zero,
  `stk@0x3a0eff0` -> [0x102066,cs=0x1], `idtr=0x0`, halt
  `cr0=0x80050033 cr3=0x3a2a000 efer=0x500 cs_ar=0xa09b`.

## Findings

- F-W22SBB-REV-1 (m): committed `.cmd.txt` is a stale record --
  `iter1_log_sha256=63cd77ab...` vs committed log `86019bb1...`,
  zero-duration timestamps, `/tmp/w22-run2` vs sidecar's
  `/tmp/w22-run`, `terminal_marker=observed,exit_status=0` while the
  log ends mid `w9 g[7]` with no `w17r done` (class:
  F-W21AR-REV-1).
- F-W22SBB-REV-2 (m): `w22_push_dead` binds current rsp only --
  IST'd gates (vec 8 takes the LMA branch first; Linux's DF is
  IST'd) push on the TSS stack: dead current rsp + live IST wrongly
  Triples; `.unwrap_or(true)` arms the probe on a failed CS_AR
  read; the 5-qword window misses the error-code slot at rsp-0x30
  for code-carrying vectors.
- F-W22SBB-REV-3 (n): "4,106 same-rip exits" is the string-count
  (all lines naming the rip); real reason-0 exits = 4,097 and the
  bound machinery censused `4096 exits`. Committed in doc, TRACK-U
  row, commit message.
- F-W22SBB-REV-4 (n): TRACK-U row self-contradicts -- `x7` title vs
  "6 tests" tail; the pin file carries 7 tests, all green.

## defect_* pins (expected-red until corr)

`r_rev_w22_second_boot_bound.rs` x9: 5 green re-derivation pins +
4 defect pins asserting the fixed states + review bookkeeping.
No `kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes touched;
review-lane files only.
