# REVIEW -- w25-restart-syscall (rev-w25-restart-syscall)

Hostile independent review of the merged `feat/w25-restart-syscall`
lane: merge `da2d1b9f7` ("Merge w25-restart-syscall into
wave1/integration", Merge: `7ac2d94b4` + `94d4b7731`; lane tip
`94d4b7731` "w25-restart-syscall: first restart_syscall surface
(nr 219)"). Reviewed tree: `rev/w25-restart-syscall` cut at the
wave1/integration tip (the merge tip itself). Every claim below
was re-derived from committed bytes and fresh builds/runs --
none of the lane's recorded numbers were trusted.

Dispatch-note (recorded verbatim, not a lane defect): the
dispatch's stated second parent `72067a7d2` is a merge on
feat/w25-process-mrelease; this lane's true merged head is
`94d4b7731`. The dispatch's "+ 16 stack" ledger is stale --
`domain_stack_pages(vmm_smoke.elf)` is 18.

**VERDICT: REVISE -- 1C/2M/2m/1nn.** The wire itself is honest
(18/18 singleton marks all `ok=1`, the `cnt` ledger
`rs=8 ns=4 cn=1 sg=4 ch=2` matches this review's independent
strace door tally door-for-door, every counted mark emits after
its own rc check, `w25rs fail` can never alias a stage), the
lane-tip ELF numbers reproduce byte-exact (BASELINE sha
`74e18fe2..` and GRAFTED sha `1fdc8956..` both re-built
identically), pack determinism holds (cpio `beb820f6..` / init
`7c5bfa9d..` byte-exact on rerun), kallsyms carries the live
restart family exactly as narrated (`sys_restart_syscall` +
`__do_sys_restart_syscall` + `do_no_restart_syscall` +
`hrtimer_nanosleep_restart` + `restart_block` present;
`__x64_sys_restart_syscall` absent), and firstness holds (single
`-S` commit `94d4b7731`, zero prior call-sites). What fails:
(a) the merged tip's FEATURED union measures 191 PT_LOAD =
demand 210 -- two pages past the armed 3888..4096 band, the
vmm_smoke spawn refused at boot on the committed merge;
(b) the headline "armed block never user-replayable / every
user-invoked nr-219 answers -EINTR on every reachable surface"
is false in the delivered-handler window;
(c) the "ax=219 rewind ONLY freezer/ptrace/jobctl-internal"
attribution is incomplete -- a blocked signal stages the same
kernel-internal replay from ordinary userspace;
(d) two stale narrations (u16 counters x3 surfaces; the impl
pin's 60ms/~220ms staging numbers).

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `da2d1b9f7` is a two-parent
  merge of `7ac2d94b4` (P1, the integration tip carrying the
  w25mre graft) and `94d4b7731` (lane tip). Lane side lands
  persona + pack + leg census graft + evidence + pins + docs +
  bookkeeping + the loader clause -- zero
  kernel/src/shared/libveridian/pm bytes.
- **Carrier wire, recomputed.** Committed
  `carrier-release.host-smp1-m768.log`, 97,303 lines: every one
  of the 18 `w25rs` stage marks appears exactly once with
  `ok=1`; `w25rs done:` at :97293 sits strictly after `w25ms
  done:` :97292 (lane vintage -- the mre census exists only on
  the merged tree; the committed carrier ran the lane tip);
  `cnt` ledger `rs=8 ns=4 cn=1 sg=4 ch=2`; `w22
  virtio-console present` FEATURED gate at :4499; terminal
  marker `exiting; teardown via SYS_PROCESS_EXIT` at :97303;
  zero `w25rs fail` lines. Slice file:
  `kernel/logs/rev-w25-restart-syscall/evidence-slices.log`.
- **Ledger vs strace envelope, independent tally.** The
  committed dry-run.strace recounts to the same ledger the
  `cnt` mark prints: 8 parent nr-219 direct calls (pid 10698;
  children calls ride pids 10703/10704 = ch=2), 4 parent
  nanosleep invocations, 1 clock_nanosleep TIMER_ABSTIME
  (ERESTARTNOHAND at :219), 4 SIGALRM deliveries to the parent
  (si_pid 2..5). Field names rs/ns/cn/sg/ch map door-for-door;
  zero discrepancy. `strace-skeleton-diff.txt`.
- **Pack determinism.** `pack-w25-restart-syscall-initramfs.sh`
  rerun produces cpio sha256
  `beb820f6ec189ac4bf49e0de70a670c34c6ba0a88eb1dbc4d1ee303da6d0bc80`
  and init sha256
  `7c5bfa9dc0f2a8ec92202edadab9f8f49b8f9992770b31a139a52dcf92dde857`
  -- byte-exact vs the sidecar record.
- **kallsyms.** bzImage (Alpine 6.6.14-0-virt, gzip @16057,
  33,856,000B decompressed) kallsyms carries
  `sys_restart_syscall`, `__do_sys_restart_syscall`,
  `do_no_restart_syscall`, `hrtimer_nanosleep_restart`,
  `restart_block`, plus the `sys_enter/exit_restart_syscall`
  tracepoints; `__x64_sys_restart_syscall` absent -- the
  lane's narrated-variant claim verified.
- **Firstness.** `git log --all -S restart_syscall` returns
  exactly one commit (`94d4b7731`); zero prior call-sites in
  tools/linux-guest/src, vmm_smoke/src, kernel/tests,
  kernel/src, shared, init/src outside this lane's files.
- **Refusal-family verdicts re-probed.** Fresh host probes on
  6.8.0-1061-aws (rs-probe.c / rs-probe2.c / rs-probe3.c, no
  lane code reused): raw nr-219 = -EINTR; six-junk-register
  call identical; handled-signal nanosleep interrupt = -EINTR
  + rmtp (rm=1919ms on ~80ms-into-2000ms kill); SA_RESTART
  does NOT auto-resume; TIMER_ABSTIME = ERESTARTNOHAND, arms
  no block; completed nanosleep resets the block; fork child
  of an armed parent = -EINTR; post-handler direct nr-219 =
  -EINTR. `host-reprobe.out` + `host-reprobe.strace`.
- **Persona honesty at staging level.** Every counted mark
  emits strictly after its own rc check with verbatim rc/el/
  rm/sg fields; children report via exit-status + wait4
  (single COM1 writer); no staged leg fakes a verdict. The
  dishonesty is in the claims, not the staging (F-2/F-3).

## Findings

### F-W25RS-REV-1 (C): merged-tip fence breach -- vmm_smoke spawn refused on the committed merge

Four-way FEATURED union ELF rebuild (verbatim RUSTFLAGS recipe
from `tools/run-w3-linux-guest-r2.sh`, featured
`w22-virtio-console`, per-tree isolated CARGO_TARGET_DIR,
readelf per-segment `ceil((vaddr%4096+filesz)/4096)` + 18 stack
+ 1 DDENV):

| tree | PT_LOAD | demand | sha256 |
|---|---|---|---|
| lane base `28d0d7dda` | 189 (161+17+11) | 208 | `74e18fe2..` = recorded BASELINE, byte-exact |
| lane tip `94d4b7731` | 189 (161+17+11) | 208 | `1fdc8956..` = recorded GRAFTED, byte-exact |
| merge parent `7ac2d94b4` | 189 (161+17+11) | 208 | `6482e280..` |
| **merged tip `da2d1b9f7`** | **191 (162+18+11)** | **210** | `9391fc60..` |

The merge unioned the w25mre graft (P1 side: +131B .data blob +
`[AtomicU16;36]`) with the w25rs graft (+71B .data +
`[AtomicU64;23]` .bss + arm code) and grew LOAD1 161->162,
LOAD2 17->18. The armed `stage_span { base: 3888, limit: 4096 }`
= 208 slots cannot stage demand 210: `staging demand 210
exceeds declared span 3888..4096; denied` -- the vmm_smoke
domain spawn is refused at boot on the committed merge, taking
every guest-carrying lane with it.

The lane's own numbers are honest -- they are lane-tree
numbers, and the clause says so ("re-measured on this lane's
tip", GRAFTED sha reproduces the lane tip byte-exact). The
falsification is the clause's closing claim "PT_LOAD delta 0,
inside the integrator-frozen 3888..4096 band": delta-0 is the
lane-tip-vs-lane-base measure and says nothing about the union
the merge produces. Nobody re-measured the union at merge time.
Same class as F-W25PK-REV-1 / F-W25MS-REV-1.

**FIX (corr/integrator)**: vmm_smoke-side union diet to bring
the merged demand back under 208 (precedent: the three earlier
GpaMap/census diets), then re-measure and record the healed
numbers on the clause. Do NOT widen the armed literal -- the
3888..4096 band is integrator-frozen.

### F-W25RS-REV-2 (M): "the armed block is NOT replayable from the user door" -- falsified in the delivered-handler window

The claim appears on three surfaces: W25_RESTART_SYSCALL.md
("The armed block is not user-replayable", "every user-invoked
nr-219 call answers -EINTR on every reachable surface"),
w25-restart-syscall-uart.h ("kernel-internal resume state,
never a user door"), and the impl pin header ("the armed block
is never a user door").

This review's probe2 (fresh source, inline-asm nr 219): inside
a DELIVERED SIGALRM handler -- the window where the kernel has
already armed `hrtimer_nanosleep_restart` and userspace is
executing before rt_sigreturn -- a direct `syscall(219)`
REPLAYED the armed block: measured `elapsed=1920ms` sleeping
the full remainder, return value 0; a second in-handler call
returned 0 again (`rst1=0 elapsed=1920ms rst2=0`).

The lane's ars/ar2/ar3 legs probe only the POST-handler window
(after rt_sigreturn + the -EINTR conversion, the block is
genuinely disarmed for the user door there -- verified). The
persona's own handler only increments a counter and never
invokes nr 219, so the wire cannot carry the falsifying leg:
an unmeasured leg defended by a universal claim.

**FIX (corr)**: correct the three claim surfaces to name the
handler-window exception AND land a committed measurement of
the in-handler replay (persona stage or host-side record using
the "in-handler" evidence token).

### F-W25RS-REV-3 (M): the kernel-internal ax=219 replay IS user-stageable -- "ONLY freezer/ptrace/jobctl-internal" attribution is incomplete

uart.h states the rewind "exists ONLY in
arch_do_signal_or_restart's no-signal-to-deliver branch (the
freezer/ptrace/jobctl-internal resume path)"; the doc repeats
"the freezer/ptrace/jobctl-internal path". The condition is
"no deliverable signal" -- and a merely-BLOCKED signal
satisfies it from ordinary userspace, no freezer/ptrace needed.

This review's probe3: `SIG_BLOCK SIGALRM` during a 2000ms
nanosleep, a forked child fires kill mid-sleep. strace records:

```
restart_syscall(<... resuming interrupted clone ...>) = 0
```

-- a real nr-219 dispatch invoked by nobody by name -- and the
nanosleep completes `rc=0` over the full duration; the pending
SIGALRM delivers on unblock (post-expiry). The "real replay
never invokes nr 219 by name" framing understates the surface:
any user can arm the block and trigger the internal dispatch on
demand.

Corollary checked and dropped: on 6.8 the no-deliverable
replay leaves rmtp untouched (probe3 measured rm=0 after a
completed replay), so `rm` does NOT distinguish replay from
post-expiry on this wire -- the doc's "indistinguishable"
hedge is correct. What is falsified is the ONLY-attribution
and the absence of a staged leg.

**FIX (corr)**: correct the ONLY/freezer-ptrace attribution on
both surfaces AND stage the blocked-signal replay in committed
evidence (a strace line `restart_syscall(...) = 0`, or a
persona leg binding the blocked-signal shape).

### F-W25RS-REV-4 (m): stale "u16 counters" narration on three surfaces

The committed code is `static W25RS_CTRS: [AtomicU64; 23]`
(184B .bss; u64 is FORCED by the healed `w25_scan_str`/
`w25_echo_str` `&[AtomicU64]` signature -- the width choice is
correct). The narration misstates it three times: the
linux_leg graft comment ("rs/ns/cn/sg/ch door-call tallies --
u16 counters"), the impl pin docstring ("[AtomicU16; 23]"),
and the TRACK-U impl row ("[AtomicU16;23]"). Fence-neutral
(delta 0 measured either way) but a three-surface doc defect.

**FIX (corr)**: narrate u64 on all three surfaces.

### F-W25RS-REV-5 (m): impl pin docstring staging numbers misstate the measured envelope

The pin header narrates "at 60ms by a handled signal (-EINTR +
rmtp~220ms". The persona's actual staging fires the kill at
~80ms into a 2000ms nanosleep -> rmtp ~=1915-1920ms (host
reprobe rm=1919, committed dry-run rm=1915, guest ns0 leg
el=2477).

**FIX (corr)**: record the measured ~80ms/~1920ms envelope.

### F-W25RS-REV-6 (nn): evidence-vintage wording + line cites

- The doc's "`w25rs done:` strictly after w25ms's" is
  lane-vintage-true (the committed carrier ran the lane tip)
  but understates the merged tree, where a w25mre census now
  also runs between them.
- The sidecar's mark cites (:32904/:38194) drifted from the
  committed log's actual :32920/:38232 (:97293 correct).
- Dispatch-note (not a lane defect): second-parent tag
  `72067a7d2` is a w25-process-mrelease merge, not this lane's
  head (`94d4b7731`).

## Bookkeeping

Review pin `kernel/tests/r01a-host/src/r_rev_w25_restart_syscall.rs`
(8 machinery tests re-pinning the verified evidence + 5
expected-red `defect_*` pins asserting the FIXED state of
F-1..F-5). Evidence `kernel/logs/rev-w25-restart-syscall/`
(elf-remeasure.txt, host-reprobe.{txt,out,strace},
source-audit.log, kernel-semantics.txt, evidence-slices.log,
strace-skeleton-diff.txt). Sidecar
`kernel/logs/solo-integration/rev-w25-restart-syscall.cmd.txt`.
TRACK-U +1 END row `| w25-restart-syscall-rev |`; lib.rs x3
(sorted MODS + pair-adjacent ROWS + END decl); .gitignore +2
negations. Zero production bytes touched.

## Corrective addendum (corr-w25-restart-syscall)

The corr lane closed the findings; pin
`kernel/tests/r01a-host/src/r_corr_w25_restart_syscall.rs`
asserts the FIXED states live, corr doc
`docs/tracku/CORR_W25_RESTART_SYSCALL.md`, evidence
`kernel/logs/corr-w25-restart-syscall/`.

- F-W25RS-REV-1 (C): ALREADY CLOSED integrator-side --
  `b1b2f4102` re-based `stage_span` 3888..4096 -> 3840..4096
  (256 slots) with the loader clause carrying the merged-tip
  truth (191 PT_LOAD = 162+18+11, demand 210, sha256
  `9391fc60..`); the defect pin was green at the corr lane's
  base. The corr lane's own FEATURED re-measure on the healed
  merged tree reproduces 191 PT_LOAD = demand 210 sha256
  `9391fc60..` -- zero growth (corr heals are comments/docs/
  evidence only).
- F-W25RS-REV-2 (M): CLOSED -- the falsified universals are
  off every surface (lane doc, uart.h, impl pin docstring)
  and the in-handler replay is committed host-side (the
  /dev/kvm-absent substitute per the brief): the SIGALRM
  handler's raw nr-219 replays the armed block
  (`rst1=0 elapsed=1919ms rst2=0`), recorded in
  `kernel/logs/corr-w25-restart-syscall/
  corr-probe-inhandler.{c,out}` + `corr-reprobe.txt`; the
  host-probe.log CORR ADDENDUM carries the `in-handler`
  token.
- F-W25RS-REV-3 (M): CLOSED -- the internal-only
  attribution is off uart.h + the lane doc, and
  `corr-probe-blocked.{c,out,strace}` records the
  SIG_BLOCK-staged kernel-internal replay
  (`restart_syscall(<... resuming interrupted
  clock_nanosleep ...>) = 0`, sleep completes rc=0, pending
  SIGALRM delivers post-expiry).
- F-W25RS-REV-4 (m): CLOSED -- `[AtomicU64; 23]` narrated
  on all three surfaces (linux_leg comment, impl pin
  docstring, TRACK-U impl row). The defect literal is
  file-flat, so the w25kp/w25ms sibling comments (genuinely
  u16 counters) were re-worded "in u16 counters".
- F-W25RS-REV-5 (m): CLOSED -- the impl pin docstring
  records the measured ~80ms-into-2000ms kill -> rmtp
  ~=1915-1920ms; "60ms"/"rmtp~220ms" removed.
- F-W25RS-REV-6 (nn): record corrections only -- (a) the
  doc's "strictly after w25ms's" ordering claim is
  lane-vintage: on the merged tree the w25mre census prints
  between w25ms's done and w25rs's; (b) the rev sidecar's
  mark cites :32904/:38194 vs the committed carrier's
  :32920/:38232 (the :97293 `w25rs done:` cite is correct);
  (c) the dispatch's second-parent tag `72067a7d2` names a
  w25-process-mrelease merge -- the real second parent of
  `da2d1b9f7` is lane tip `94d4b7731` (parents `7ac2d94b4`
  + `94d4b7731`, as the rev pin docstring records).
