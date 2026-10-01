# REVIEW: W14-USERFAULT-THREAD7 -- hostile independent review

Lane reviewed: `feat/w14-userfault-thread7` (PR #173) -- the
USERFAULT thread-7 park root-cause + stack-underrun fix.
Reviewed at head `132c2f1c6` (the lane tip already contains the
`origin/wave1/integration` tip `13364103c` -- the fusion merge is
already inside the head, no review-side merge needed). Read-only
on production + sibling lane files; this lane adds review files
only.

## Verdict: REVISE -- 0c / 0M / 1m / 3n

The mechanism is sound end to end: thread-7 identity, the
underrun class, the fault site inside `w9_halt_census`'s entry,
the designed park owner, the fix wiring, the demand arithmetic,
the new tail, the exclusions, and evidence honesty all re-derive
against committed artifacts. The findings are a missing
regression bound on the stack provision (m), a measured-depth
figure that does not re-derive (n), a "first completion" claim
that overstates against committed logs (n), and two
evidence-precision slips (n).

## Re-derivations (zero trust, against committed artifacts)

### Thread-7 identity -- SOUND

`kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log`
(164,434 lines, live `lines().count()` re-count):
`[loader] Spawning driver domain 'vmm_smoke.elf'` at L216, then
`[SCHED] Created managed user thread "tcb-child" idx=7` at L218
-- the vmm_smoke domain's bound user thread, exactly as the lane
claims. CS=0x23 on the fault frame is a user (ring-3) selector.

### Underrun class + arithmetic -- SOUND (figure caveat: F-2)

err = 0x6 = user | write | !present. Stack top 0x7FFF_FFFF_0000,
4-page floor 0x7FFF_FFFE_C000. cr2 = 0x7ffffffeb430 sits
0xBD0 = 3,024 B (2.95 KiB ~ "~3.0 KiB") below the floor; rsp =
0x7ffffffeb408 is already below it -- a `sub rsp` crossed the
mapped boundary and the first spill faulted, exactly as claimed.

Re-derived live depth at the fault: STACK_TOP - rsp = 0x4BF8 =
19,448 B ~= 19.0 KiB. The documented "~19.5 KiB" does not
re-derive (F-2). The sizing conclusion is unaffected (32 KiB is
~1.7x the honest figure).

### Fault site -- SOUND (to instruction level)

The claim "inside `w9_halt_census` entry" was re-derived against
the fault-time ELF: the w13 canonical run predates the oom-fix
commit `885c07049`, so the fault-time tree is `00a3772a8`.
Rebuilt `vmm_smoke` with the carrier's own recipe
(`tools/run-w3-linux-guest-r2.sh` RUSTFLAGS: agent.ld,
code-model=small, max-page-size=4096, static): `w9_halt_census`
= 0x410072, so fault RIP 0x410092 = fn+0x20 -- `mov %rdi,0x28(%rsp)`,
the first spill after the prologue's `sub $0x1000` + `sub $0xca8`
frame allocation. The write target rsp+0x28 = 0x7ffffffeb430 =
cr2 verbatim. The census's first print `w9 halt: rip=` never
landed in the prior log (0 hits in 164,434 lines); `print` is an
unbuffered per-call syscall (`libveridian/src/syscalls.rs:581`),
so the entry-chain attribution is honest, not a buffering
artifact. NOTE: at the review head the function symbolizes
elsewhere (post-merge code motion) -- the fault-time rebuild is
the only honest attribution; the lane's claim is correct for the
committed log.

### Park owner -- SOUND (designed, not a defect)

`kernel/src/arch/x86_64/interrupts.rs`: `handle_user_fault`
gates `frame.cs & 3 != 3` (L627), finds no per-TCB
`fault_handler`, and calls `park_faulted` (L665) which prints
`[USERFAULT] ring-3 fault, ... -- parking thread {} as Faulted`
(L603). F-ARCH-1-4 designed teardown. The lane's claim that the
park is correct behavior -- defect in the provision, not the
park -- holds.

### Fix wiring -- SOUND

`init/src/loader.rs:2095-2111`: `DOMAIN_STACK_PAGES = 4`,
`domain_stack_pages(spec)` returns `8` for
`spec.elf_name == "vmm_smoke.elf"`, `DOMAIN_STACK_PAGES`
otherwise. Wired at exactly the two sites that must agree --
`stage_demand` preflight (L3707) and the stack staging loop
(L3796); no other driver-domain stack path exists to miss (the
L420/L1633 paths are different classes). `stage_span`
3888..3971 -> 3888..3975. Demand re-derived on a rebuilt union
ELF: 78 PT_LOAD pages + 8 stack + 1 DDENV = 87 = 3975 - 3888,
inside the 3975..4096 fence. Sizing is per-spec scoped, not a
global over-provision. The regression bound is absent (F-1).

### New tail -- SOUND

`kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log`
(160,249 lines, live re-count; sha256
`ff245e4c79e21bf39fd25d1029d5e7e1d7c2429189507ced64fa3ac05b2ecdde`
pairs byte-for-byte with `iter1_log_sha256` in the run record).
Zero `[USERFAULT]`, `[#PF-EMERG]`, `[#PF DEBUG]`, `parking thread`
lines. The terminal order re-derives: `w9 halt loop bound: 48
consecutive halt-class exits` (the `halt_streak >= 48` bound at
linux_leg.rs:3781 -- 48 consecutive reason=0x0c exits verified
live) -> `w4 run done: exits=30899` -> `SYS_CNODE_REVOKE` ->
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` as the last
line. `iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`.

### Exclusions -- SOUND (one census gap: F-4)

- EPT extent miss: zero `ept violation` exits in the new log;
  the exit census sits at reason=0x1e I/O and terminal 0x0c --
  documented with census in the ADR, re-derived live.
- Guest-PF mis-delivery: the fault frame is CS=0x23 (host
  userland) and the VA is in the domain's own stack band, not a
  GPA -- documented + re-derived.
- Door-write: asserted ("lands on the stack page boundary, not
  a door page") without the VA census -- DDENV_MAP_VADDR =
  0x7FFF_FD00_0000 (`shared/src/ddenv.rs:59`) sits 0x2FE_B430
  (~47.9 MiB) below cr2; verifiably true, but the doc does not
  carry it (F-4).

### Evidence honesty -- SOUND (one overclaim: F-3)

Log sha pairs the record verbatim; run-record
`timestamp_start` == `timestamp_end` is runner-shaped (the
record block writes both post-run in
`tools/run-w3-linux-guest-r2.sh` L444-464 -- same-second stamps
are honest for this runner, not fabricated); marker grading is
real (`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`).

The sidecar's "the first clean carrier completion on this
track" overclaims as written: w3/w7/w10 carrier logs all reach
`exiting; teardown via SYS_PROCESS_EXIT` verbatim (w10-guest-tick
at :154562, with the w9-census machinery present -- the "w9
timer" arm). The claim is true only scoped to the post-w10
frontier track (w11/w12/w13 runs all parked/died short of
teardown) (F-3).

### Merge surface -- SOUND

`git diff` of the lane head vs merge-base is name-only for
`kernel/src`, `shared`, `vmm_smoke` -- zero bytes outside
`init/src/loader.rs` + lane files, as claimed.

## Findings

### F-W14UT-REV-1 (m): the stack-depth bound is unguarded

`domain_stack_pages` returns a bare `8`; the tie to the measured
depth lives only in its doc comment ("8 pages ... is the named
bound over the measured depth"). The census call chain has
already grown through this failure mode once (the 16 KiB
provision underran at ~19 KiB live). Nothing fails loud when the
chain next grows past 32 KiB -- the next underrun re-parks
thread 7 as the same USERFAULT class, undiagnosed upstream of
the same root-cause work this lane just did. Correct state: a
bound that fails mechanically -- a canary/watermark word at the
vmm stack floor checked at run end, or a named measured-depth
constant with an assert in the census arm -- or the unguarded
growth bound named verbatim in the ADR + lane doc.
Defect pin: `defect_m_w14ut_rev1_stack_depth_unguarded`.

### F-W14UT-REV-2 (n): "~19.5 KiB measured" does not re-derive

Every depth surface (ADR x2, lane doc, sidecar, the
`domain_stack_pages` doc comment, the TRACK-U row, the lib.rs
decl comment) states "~19.5 KiB measured". The committed fault
frame gives STACK_TOP - rsp = 0x4BF8 = 19,448 B ~= 19.0 KiB live
(write target cr2 at 0x4BD0 = 19,408 B ~= 18.95 KiB below the
top). ~19.5 overstates the honest figure by ~0.5 KiB -- the
sizing conclusion is unaffected but the "measured" label is
wrong. Correct state: the surfaces carry the re-derived figure
(19,448 B / 0x4BF8 / ~= 19.0 KiB).
Defect pin: `defect_n_w14ut_rev2_measured_depth_figure`.

### F-W14UT-REV-3 (n): "first clean carrier completion" overclaims

`carrier-release.host-smp1-m768.cmd.txt` (and the ADR tail)
present this run as "the first clean carrier completion on this
track". The committed w3/w7/w10 carrier logs all end at
`exiting; teardown via SYS_PROCESS_EXIT`; w10-guest-tick's did
so carrying the w9-census machinery (the "w9 timer" arm). True
only if "this track" reads as the post-w10 frontier track --
w11/w12/w13 all ended short of teardown. Correct state: the
claim is scoped to the frontier track verbatim, or the earlier
completions are named.
Defect pin: `defect_n_w14ut_rev3_first_completion_overclaim`.

### F-W14UT-REV-4 (n): evidence-precision slips

(a) The ADR's "named frontier" text block transcribes the log's
em-dash (U+2014) as `--`: the committed line is
`[USERFAULT] ring-3 fault, no fault_handler <em-dash> parking
thread 7 as Faulted (vector=14 rip=0x410092)` -- the block shows
`--`, so the quoted tail is not byte-verbatim. (b) The
door-write exclusion is asserted without the DDENV census:
`DDENV_MAP_VADDR` = 0x7FFF_FD00_0000 sits ~47.9 MiB below cr2.
Correct state: the quoted tail is byte-verbatim (or the
normalization is named) and the door exclusion carries the VA
census.
Defect pin: `defect_n_w14ut_rev4_evidence_verbatim_precision`.

## Pins

`kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs`:
9 green re-derivation pins (prior-tail census + order, underrun
arithmetic, instruction-level fault-site attribution via the
fault-time ELF constants documented above, park-owner kernel
semantics, fix wiring + demand 87, new-tail census incl. live
sha pairing and the 48-streak recount, exclusions + evidence
honesty, census literals, review bookkeeping incl. US-ASCII) +
4 expected-red `defect_*_w14ut_rev*` pins asserting the correct
state; they flip green only on a corr lane's fixes.

## Corrective addendum (corr-w14-userfault-thread7)

Appended by the corrective lane `corr/w14-userfault-thread7`
(branched off the review head `1537fe7cd`; the rev head already
fused `wave1/integration` -- the fusion merge needed no
resolution). The findings above stand byte-verbatim; each is
closed by a production or documentation fix and re-derived by
the corr pin file
(`kernel/tests/r01a-host/src/r_corr_w14_userfault_thread7.rs`).
Lane doc: `docs/tracku/W14_USERFAULT_THREAD7_CORR.md`.

| id | status | closure |
| --- | --- | --- |
| F-W14UT-REV-1 | CLOSED | `vmm_smoke/src/linux_leg.rs` `w9_halt_census` gains the review's own named shape -- a named measured-depth constant with an assert in the census arm: `DOMAIN_STACK_TOP`/`DOMAIN_STACK_BUDGET` (mirroring the loader's `stack_top` literal and `domain_stack_pages(vmm_smoke.elf)` = 8 pages = 32 KiB) bound a `black_box`'d stack-local probe, so the live census-entry depth is measured and asserted on every census call; the next census-chain growth trips `[vmm_smoke] PANIC` + `process_exit` instead of silently re-underrunning into the same USERFAULT park. The ADR's Decision and the lane doc's Fix section both name the bound verbatim. |
| F-W14UT-REV-2 | CLOSED | Every "~19.5 KiB" surface now carries the re-derived figure 19,448 B / 0x4BF8 ~= 19.0 KiB verbatim: the ADR (x3), the lane doc, the lane sidecar, the `domain_stack_pages` doc comment, and the TRACK-U lane row (the 32 KiB headroom claim re-computed ~1.6x -> ~1.7x). |
| F-W14UT-REV-3 | CLOSED | `kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt`: the claim is re-scoped verbatim -- "the first clean carrier completion on this frontier track" and the earlier completions are named (the w3/w7/w10-guest-tick carrier logs all reach `exiting; teardown via SYS_PROCESS_EXIT`, w10 carrying the w9-census machinery). |
| F-W14UT-REV-4 | CLOSED | `docs/adr/W14_USERFAULT_THREAD7.md`: (a) the quoted tail's `--` is named as the normalized form of the log's em-dash (U+2014) beside the quote; (b) the door-write exclusion now carries the VA census -- `DDENV_MAP_VADDR` = 0x7FFF_FD00_0000 sits 0x2FE_B430 ~= 47.9 MiB below cr2. |

Defect pins: all four `defect_*_w14ut_rev*` flip green with zero
edits to `kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs`
and zero edits to the findings above. Sibling drift newly
expected-red at this head, classified in the corr sidecar and not
chased: `r_rev_w14_userfault_thread7::census_literals_rederived`
(the `rows == 584` literal predates this lane's END row) -- the
last-row/last-mod asserts are covered by the `successor_admits`
hatches.
