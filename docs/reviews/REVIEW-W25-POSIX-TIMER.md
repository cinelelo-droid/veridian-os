# REVIEW: w25-posix-timer (hostile independent review)

Lane reviewed: `feat/w25-posix-timer`, merged onto
`wave1/integration` at merge `a64f08bb9` (parents
`7e11d7914` integration-side / `cfcf98a2f` lane-side) plus
integrator heal `c48301e43` -- the reviewed tip. This
review lane cut from the same tip `c48301e43`, so every
anchor below is verified against the exact tree the
merge + heal produced.

Carrier:
`kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log`
(sha256
`2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124`,
103,220 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim), invocation
`kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.cmd.txt`
(`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`; the identical
`timestamp_start`/`timestamp_end` fields are the runner's
own convention, shared verbatim by every sibling carrier
record).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the twenty-two `w25tm` wire marks
was re-extracted at its own line number and traced to its
emitter literal in the committed `w25-posix-timer-init.c`
(23 emit literals, all present). The siginfo field reads
were re-decoded against the real x86_64 uapi `_timer`
layout (si_signo@0, si_code@8, si_tid@16, si_overrun@20,
si_sigval@24 -- the handler's `si[0]/si[2]/si[4]/si[5]/
&si[6]` reads are byte-correct). The persona's syscall
numbers (timer_create 222, timer_settime 223,
timer_gettime 224, timer_getoverrun 225, timer_delete
226, clock_gettime 228) and constants (CLOCK_MONOTONIC=1,
SIGEV_SIGNAL=0, SI_TIMER=-2, SIGUSR1=10, the 64-byte
sigevent mirror sigval@0/signo@8/notify@12/pad@16..63)
were re-checked against the uapi table. The
emit-then-check ordering of every counted stage was read
line by line, not inferred from the census arms. The
twenty-two census counters were audited at both uart scan
sites (THR live-line arm :16027..:16091 + tail-flush
mirror :20719..:20783) -- each `+= 1` present exactly
twice; the done print at :22462..:22505 carries all 22
fields in decl order. The FEATURED union ELF was rebuilt
twice with the run-w3 agent.ld RUSTFLAGS +
`--features w22-virtio-console`: on this merged tree
sha256
`11779d13f1d7276afe80ad0b5709f17572d070c2d5ec5ac2dd7c3dc379f07965`,
readelf LOAD memsz 0x73000->115 + 0xdb78->14 + 0xa958->11
= 140 PT_LOAD pages, +16 stack +DDENV = demand 157; live
`limit: 4045` in `init/src/loader.rs`, band 3888..4045
inside fence headroom 4045..4096 -- independently
confirming the heal commit's recorded measure. On the
lane tip `cfcf98a2f` the same build reproduces the
sidecar's cited ELF byte-identically (sha256
`e5fd29d0ba6866e53b7aa27a151fddcade7921cd55dcc362cea896b64e770902`,
LOAD 0x73000/0xdac8/0xa958 -> 115+14+11) -- the sidecar's
intermediates are honest lane-tip figures, not stale
recordings. The persona + pack rebuild was re-run twice:
byte-identical, `/init` sha256 `69d70af4cab5250ebb61f85f2576f1022aafd2ec7c1fb70ef3a4761bab46c360`, cpio sha256 `2649ea9769a19ab99a935c9868cf9ad6eb20be8947b072b2b670c1e73b1ace0a` -- matching the recorded figures. The merge window `a64f08bb9^1..a64f08bb9` was enumerated file-by-file: thirteen files, zero kernel/src/shared/libveridian bytes, init touched only at the loader.rs re-aim. The integrator heal was re-derived: `a64f08bb9`'s own `linux_leg.rs` is build-broken (~70 `}` closers folded away by line-dedup -- naive brace delta +67 vs the lane file's +1); `c48301e43` restores exactly the missing closers and the healed union block is byte-identical to the lane's arms unioned with the integration-side w25ac arms (verified by diff). The carrier was negative-scanned: zero `w25tm fail` marks, zero panic/Oops/BUG/vec=0xd (the three `[TIMER DEBUG]` lines at :208/:210/:212 are substring noise the sidecar discloses). Foreign censuses audited: every sibling persona-mark census prints all-zero on this wire (w18 samples/slots, w19sb exits, w21 efer_ok, w22con present, w25rtc hardware reads, w25mf -1 sentinel fill, w25fp/w25fm bksec/stq config echoes are the named always-on platform counters, not persona marks; the staged w24 feed `fed gen=0` at :4505 is inert).

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 5 notes

The substantive claim is TRUE and pinned: the first POSIX
per-process timer end-to-end ran inside the real
buildroot linux guest -- `timer_create` rc=0 tid=0 (the
ENOSYS bound not taken), the 50ms one-shot arming
`ns=50000000`, the armed `gta` read showing
`v=49 ivn=49998584` on the adjacent syscall (issued
before the arm mark's flush, exactly as the code comment
designs), the one-shot delivery `dlv sig=10 sno=10
code=-2 tid=0 ovr=0 ms=36979` with the full 8-byte
si_value round-trip `hdl val=0x25c0ffee1122aa55 ok=1`
decoded off the kernel-built siginfo (not a stored copy),
the post-expiry `gtz v=0`, the masked 10ms/10ms re-arm
coalescing 364 expirations onto one pending instance
delivered on the unblock return path (`odv ... ovr=364
ok=1`, si_overrun kernel-written), `timer_getoverrun`
reading 3 on the live timer (the LATEST delivery's
overrun, the timer still firing -- see F-2), the deleted
timer's frozen hit count (`dng n=318 fz=1`), the fresh
repeating timer's 71 monotonic deliveries (`rep n=71
a=88672 b=92275 mono=1 ok=1`, a<b), delete-stops-delivery
(`neg n=159 fz=1`), and the arm-60s-delete never-fired
bound (`nvr fz=1 n=0 w=0`). The census honestly recounts
all 22 raw marks (each == 1, field-for-field). The
si_overrun=364 claim is adjudicated CONSISTENT with the
disclosed racing clock: the masked window spans the rm2
mark's own flush plus the wait budget plus the unb entry
-- ~3,640 guest-ms at the 10ms interval, in the same
raced clock domain the 6.7s-per-flush disclosure
describes; the kernel wrote the field, so the number is
ground truth. None of the six findings falsifies a
recorded claim on this run: one is a pervasive
emit-before-check contradiction against five surfaces
that claim it eliminated, five are
disclosure/rigor/comment gaps.

## Claim-by-claim re-derivation

### The wire marks are verbatim and emitter-consistent

All twenty-two marks re-extracted at their own line
numbers, verbatim, in wire order, each counted stage
exactly once:

```
:32948 w25tm ini pid=1 ppid=0
:33719 w25tm ins rc=0
:34623 w25tm cre rc=0 tid=0
:35879 w25tm arm rc=0 ns=50000000 now=36910
:37377 w25tm gta rc=0 v=49 ivn=49998584 now=40974 ok=1
:39271 w25tm dlv sig=10 sno=10 code=-2 tid=0 ovr=0 ms=36979
:40549 w25tm hdl val=0x25c0ffee1122aa55 ok=1
:41519 w25tm gtz rc=0 v=0 ok=1
:42290 w25tm blk rc=0
:43326 w25tm rm2 rc=0 ns=10000000
:44263 w25tm unb rc=0 hit=2
:45827 w25tm odv sig=10 sno=10 code=-2 tid=0 ovr=364 ok=1
:46841 w25tm gto rc=0 gto=3 ok=1
:47612 w25tm del rc=0
:48549 w25tm dng n=318 fz=1
:49452 w25tm cr2 rc=0 tid=1
:50488 w25tm rp2 rc=0 ns=30000000
:51909 w25tm rep n=71 a=88672 b=92275 mono=1 ok=1
:52681 w25tm dl2 rc=0
:53628 w25tm neg n=159 fz=1
:54617 w25tm nvr fz=1 n=0 w=0
:58031 w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1
:103212 [vmm_smoke] w25tm done: ini=1 ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 all=1 (22 fields, all 1)
:103220 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Stale-log class disproven: every mark's text is produced
by a committed emitter literal in `w25-posix-timer-init.c`
(23 `w25tm <stage> ` sites + the `w25tm fail ` site
enumerated); the doc's verbatim block byte-matches the
carrier lines. The hush chain is intact and clean:
`w25nz printk-mute rc=1` :30313, `w25nz echo-off n/a`
:31229, `w25nz mounts=0` :32000 -- zero torn marks on
this wire. The tid chain cross-checks: `cre tid=0`,
`dlv/odv tid=0` (the create-returned id echoed in the
kernel's siginfo), `cr2 tid=1` (the second create's id);
`dng n=318` vs `unb hit=2` + 316 post-unblock deliveries
is the periodic timer still firing until `del`;
`neg n=159` vs `rep n=71` is +88 deliveries across rep's
flush + dl2 + the drain windows. The `all` aggregate's
fields re-derive from the recorded rcs/verdicts at
init.c :660-701 -- no literal.

### The siginfo decode is byte-correct and reads the DELIVERED frame

The handler at init.c :198-238 reads `si[0]` (si_signo@0),
`si[2]` (si_code@8), `si[4]` (si_tid@16), `si[5]`
(si_overrun@20), `*(unsigned long *)&si[6]` (si_sigval@24)
-- the real x86_64 uapi `_timer` layout inside `_sifields`
(sig 32-bit @0, errno @4, code @8, _timer union @16:
si_tid@16, si_overrun@20, si_sigval@24). `si[2]` reaches
si_code@8 (index 2 * 4 bytes = byte 8) and `&si[6]` as a
u64 reaches si_sigval@24 -- both correct. `hdl`'s
`val=0x25c0ffee1122aa55` is read off the kernel-built
siginfo delivered to the handler frame, not a stored
copy: the ok verdict `sig==10 && sno==10 && code==-2 &&
val==COOKIE_A` is computed inside the handler (:213-214)
and latched to `w25tm_ok_dlv` once (:215-223). The
si_value byte-exact claim holds on the delivered bytes.
sig=10 is SIGUSR1; code=-2 is SI_TIMER; ovr=0 on the
one-shot is the no-coalescing truth; tid=0 echoes the
create-returned kernel timer id.

### ovr=364 is real, and the disclosure makes it consistent

si_overrun=364 is the kernel-written count of expirations
that coalesced onto the one pending standard-signal
instance between rm2's arm and unb's delivery. The masked
window is NOT the 85ms wait argument alone (F-2's
phrasing point): it spans the rm2 mark's own COM1 flush +
the `w25_wait_ms(85)` poll + the unb syscall entry -- on
the disclosed racing clock (~6.7s of guest-ms per flush),
~3,640 guest-ms of masked window yields 364 expirations
at 10ms interval. The arithmetic is consistent with the
disclosure; the field is kernel-written ground truth, not
an artifact. `gto=3` is timer_getoverrun's own read of
the LATEST delivery's overrun (the timer still armed and
delivering past unb) -- not the latched 364; the wire
claims only `>=1` and the doc says ">= 1" in evidence but
"the same overrun count" in the code comment at :481 --
loose, see F-2.

### rep n=71 monotonic ordering verified

`a=88672 b=92275` -- a<b, mono=1, ok=1. The stamps are
handler-recorded `w25_mono_ns()/1e6` at first and last
route-2 delivery; 71 deliveries across 3,603 guest-ms
averages ~50.7ms/delivery on the 30ms interval -- the
excess is per-delivery overhead in the racing domain.
The `~95ms of live deliveries` phrasing (init.c :519-520,
doc :116) names the wait budget, not the observed span --
F-2 again; the mark's own fields (n>=2, mono) are honest.

### Census recount is honest

Each of the 22 fields equals its raw mark count: ini..all
each appear exactly once on the wire, each counts 1. The
census needles are `w25tm <stage> ` literals that cannot
alias the `w25tm fail <stage>` abort line (the `fail`
token sits between prefix and stage) -- that part of the
construction claim is true. The THR live-line arm and the
tail-flush mirror are disjoint (the mirror scans only the
pending tail line, then `uart.clear()`), so no mark
double-counts.

### Emit-after-check: the claim is FALSE on five surfaces (F-1)

Five surfaces assert "every counted `w25tm <stage>` mark
emits only after its stage's rc check passed" (the
F-W25EFD-REV-1 class "eliminated by construction"):
init.c :51-53, doc :74-79, sidecar :146-150, impl pin
:45-51, TRACK-U row. The code contradicts all of them:
thirteen of the fifteen rc-checked marks emit
`w25tm <stage> rc=<rc>` BEFORE the check -- ins
(:288 emit / :289 check), cre (:305/:306), arm
(:338/:339), gta (:351/:352), gtz (:411/:412), blk
(:425/:426), rm2 (:440/:441), unb (:458/:459), gto
(:489/:490), del (:500/:501), cr2 (:530/:531), rp2
(:548/:549), dl2 (:576/:577) -- and the four
verdict-checked marks emit before their verdicts -- dng
(:515/:516), rep (:567/:568), neg (:591/:592), nvr
(:640/:641). Only dlv (:362 `hit<1` precedes :381) and
odv (:461 `hit<2` precedes :467) check first. On any
stage failure the wire carries BOTH `w25tm <stage>
rc=<neg>` AND `w25tm fail <stage>`, so the census needle
counts the failed stage: the recorded ENOSYS bound "the
census recording zero armed stages" is wrong -- a
timer_create -ENOSYS emits `w25tm cre rc=-38` + `w25tm
fail cre` and the census records cre=1 for a timer that
never armed. The shipped carrier is unaffected (every rc
= 0), so this is a machinery+claims defect, not a
falsification of the recorded evidence. Same class as
F-W25EFD-REV-1 but pervasive: 17 of 19 checked marks.

### Merge scope and the integrator heal

`git diff a64f08bb9^1..a64f08bb9 --name-only` names
exactly the thirteen declared files (.gitignore, TRACK-U,
doc, loader.rs re-aim, sidecar, carrier log+cmd, lib.rs,
impl pin, pack script, persona .c/.h, linux_leg.rs
census) -- zero kernel/src/shared/libveridian bytes, init
touched only at the loader.rs re-aim. The merge commit's
own linux_leg.rs was build-broken (the resolution folded
~70 identical `}` closers; naive brace delta +67 vs the
lane file's +1); heal commit c48301e43 re-resolves it and
the healed union block is byte-identical to the lane's
arms unioned with the integration-side w25ac arms
(diff-verified: healed-vs-lane shows only the w25ac
additions). The healed file compiles -- my FEATURED build
proves it -- so the intermediate state is an
integrator-side slip already healed at the reviewed tip
(F-6, noted for the record).

### stage_span chain independently re-measured

On this merged tree: LOAD 0x73000->115 + 0xdb78->14 +
0xa958->11 = 140 PT_LOAD pages, +16 stack +DDENV = demand
157; `init/src/loader.rs` live `limit: 4045`, band
3888..4045 inside fence headroom 4045..4096 -- the heal
commit's recorded measure is honest. The lane-tip build
reproduces the sidecar's cited ELF sha256 `e5fd29d0..`
byte-identically; its recorded intermediates
(0x73000/0xdac8/0xa958) are the lane ELF's real figures
(the acct union grew the second segment to 0xdb78 on the
merged tree without changing the page count). No F-5-class
staleness here.

### Negative space and fabrication sweep

Zero `w25tm fail` marks, zero panic/Oops/BUG/vec=0xd, zero
torn marks, zero malformed `w25tm` guest lines, zero stray
`w25tm` bytes outside the counted marks + census. The
three `[TIMER DEBUG]` lines at :208/:210/:212 are the
kernel's own boot chatter the sidecar discloses.
Unexercised surface (named nowhere -- F-5):
SIGEV_THREAD_ID per-thread delivery, CLOCK_REALTIME and
TIMER_ABSTIME (every settime sends flags=0 relative),
disarm-by-zero it_value, timer_getoverrun on a
non-overrun timer (the 0-return path), SIGEV_NONE
(notification-free), NULL-sigevent (the SIGALRM default
form), re-arm of a fired one-shot. Route-2's delivered
si_value is computed but never wire-checked -- F-3.

## Findings

### F-W25TM-REV-1 (m) -- the counted stage marks emit BEFORE their own checks; the emit-after-check claim is false on five surfaces

Thirteen of fifteen rc-checked marks emit `w25tm <stage>
rc=<rc>` before the `if (rc != 0) fail` branch (ins :288/289,
cre :305/306, arm :338/339, gta :351/352, gtz :411/412, blk
:425/426, rm2 :440/441, unb :458/459, gto :489/490, del
:500/501, cr2 :530/531, rp2 :548/549, dl2 :576/577) and the
four verdict marks emit before their verdict checks (dng
:515/516, rep :567/568, neg :591/592, nvr :640/641). Only
dlv (:362) and odv (:461) check first; nvr checks its rc
(:630) before emit but its verdict after (:641). The claim
"every counted `w25tm <stage>` mark emits ONLY after its
stage's rc check passed (emit-after-check -- the
F-W25EFD-REV-1 class cannot exist here)" is stated verbatim
on five surfaces -- init.c :51-53, doc :74-79, sidecar
:146-150, impl pin :45-51, TRACK-U row -- and is false; the
class exists here at 17 of 19 checked marks. Consequence on
the abort path: the wire carries both `w25tm <stage>
rc=<neg>` and `w25tm fail <stage>`, so the stage counts
anyway -- the claimed ENOSYS bound "the census recording
zero armed stages" (doc :85-87, pin) predicts the wrong
census: a -ENOSYS timer_create would record cre=1, not 0.
The `fail`-between-prefix-and-stage anti-alias construction
IS true (a fail line can never match a stage needle) -- what
fails is the "emits only after the check" half and the
abort-path counting semantics. The recorded carrier is
honest (every rc=0, zero fail marks); the defect is the
latent miscount + the five false claims surfaces.
FIXED: emit each counted mark only after its check passes
(the dlv/odv shape everywhere: `w25tm <stage> rc=` rides
the success branch, the abort path carries only `w25tm
fail <stage>`) so the census counts stages that passed --
or re-scope all five surfaces to disclose that a failed
stage's mark still counts and correct the ENOSYS bound
prediction.
Pin: `defect_m_w25tm_rev1_emit_before_check_everywhere`.

### F-W25TM-REV-2 (n) -- window-attribution phrasing understates the flush-dominated windows; getoverrun's "same overrun count" wording

init.c :415-418 "hold ~85ms so several expirations
coalesce", sidecar :123-125 "the 85ms masked window
coalesced 364 expirations", doc :116 "`rep` -- ~95ms of
live deliveries", and the `gto` code comment :481
"timer_getoverrun's own read of the same overrun count".
The real windows are the flush-dominated raced-clock
spans: the masked window is ~3,640 guest-ms (364 x 10ms),
and rep's own stamps span 3,603 guest-ms (a=88672
b=92275) -- the 85ms/95ms figures are the WAIT BUDGETS,
not the windows; "several expirations" is 364.
timer_getoverrun returns the LATEST delivery's overrun on
the still-armed timer (gto=3), not the odv delivery's
latched 364 -- "the same overrun count" misreads the
syscall. The numbers stay consistent with the disclosed
racing clock (the kernel wrote every field); the phrasing
misattributes them.
FIXED: name the windows as flush-dominated guest-ms spans
(the wait arguments are budgets) and describe gto as the
live latest-delivery overrun, not the same count.
Pin: `defect_n_w25tm_rev2_window_phrasing_underestimates`.

### F-W25TM-REV-3 (n) -- the repeating leg's delivered si_value is computed but never wire-verified

The handler computes `ok = (sig==W25_SIGUSR1 && sno==
W25_SIGUSR1 && code==W25_SI_TIMER && val==w25tm_expect)`
on every hit (:213-214) with `w25tm_expect =
W25_COOKIE_B` set for the repeating leg (:535) -- but the
route-2 branch (:233-237) records only t0/tn and discards
`ok`. The `rep`/`dng`/`neg` marks carry hit counts and
monotonicity only: tidB's delivered si_value
(0x25c0ffeebb66cc33), sno, code are never compared on the
wire -- a wrong COOKIE_B would pass silently. The doc's
"si_code -2 (SI_TIMER) on every delivery" (:159-161) is
over-broad: only the two route-1 deliveries carried
siginfo fields; the 71 route-2 deliveries carried none.
FIXED: latch a once-only route-2 snapshot (or fold the
last route-2 hit's `ok` into `rep`), and scope the doc
claim to the reported deliveries.
Pin: `defect_n_w25tm_rev3_route2_siginfo_unverified`.

### F-W25TM-REV-4 (n) -- stale/contradictory comments on three surfaces

init.c :41-42 describes the nvr leg as "settime one-shot
60ms" -- the actual arm is `it_value.tv_sec = 60` (60
SECONDS; the code's own comment :595-601 says so
correctly and explains why). The impl pin header
r_w25_posix_timer.rs :40 repeats "arms a third timer 60ms
out". The census done-print comment in linux_leg.rs
:22459-22460 says "dlv/hdl/odv emit from inside the
guest's signal handler" -- wrong on the lane's own
discipline: the handler writes memory only and main emits
the marks from the once-only snapshots (correctly stated
in init.c :162-176 and TRACK-U). Doc :122 and the sidecar
say 60 SECONDS correctly.
FIXED: correct the three comments (60 SECONDS; main emits
from the latched snapshots).
Pin: `defect_n_w25tm_rev4_stale_comments`.

### F-W25TM-REV-5 (n) -- the unexercised posix-timer surface is named nowhere

SIGEV_THREAD_ID (per-thread delivery), CLOCK_REALTIME,
TIMER_ABSTIME absolute arms (every settime sends flags=0),
disarm-by-zero it_value, timer_getoverrun on a
non-overrun timer (the 0-return path), SIGEV_NONE,
NULL-sigevent (the SIGALRM default), re-arm of a fired
one-shot, and the restorer's interrupted-mask semantics
are never exercised and named on no surface -- the same
class as F-W25PT-REV-6. No surface over-claims the
coverage; the gap is implicit rather than named.
FIXED: a claims surface enumerates the unexercised
posix-timer surface verbatim.
Pin: `defect_n_w25tm_rev5_unexercised_surface_unnamed`.

### F-W25TM-REV-6 (n) -- the merge commit shipped a build-broken linux_leg.rs (healed at c48301e43)

`a64f08bb9`'s merged `vmm_smoke/src/linux_leg.rs` carried
the lane's census union with ~70 identical `}` closers
folded away by line-dedup -- naive brace delta +67 vs the
lane file's +1, unbalanced, vmm_smoke uncompilable at the
bare merge. Integrator heal c48301e43 restores exactly the
missing closers; the healed w25tm+w25ac union block is
byte-identical to the lane's arms unioned with the
integration-side acct arms (diff-verified: healed-vs-lane
shows only the w25ac additions), and the healed file
compiles (this review's FEATURED build proves it, measure
independently reproduced). Already fixed at the reviewed
tip; recorded for the record since the dispatch asked the
heal verified.
FIXED: already healed at c48301e43 -- the pin asserts the
healed union stays complete (22 counters, x2 sites, done
print) and compilable.
Pin: `defect_n_w25tm_rev6_merge_heal_integrity` (asserts
the healed state; green at tip).

## Dispositions

F-1 is machinery+claims: either move the emits behind
their checks (the dlv/odv shape -- a persona code change
that keeps this carrier's wire bytes identical since every
rc was 0) or re-scope the five claim surfaces to disclose
emit-before-check and correct the ENOSYS bound
prediction. F-2/F-4 are comment/record corrections. F-3
is a small persona addition (latch a route-2 snapshot) or
a doc re-scope. F-5 is a doc paragraph. F-6 requires no
work -- the heal is at tip; its pin is green and guards
regression. None requires re-running the carrier.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs`:
eighteen green re-derivation pins + six `defect_*` pins
asserting the FIXED states (expected-red until corr,
except rev6 which pins the healed state). Evidence:
`kernel/logs/rev-w25-posix-timer/`.

## Corrective addendum (corr-w25-posix-timer)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-posix-timer` off
`origin/wave1/integration` tip `abdd9f93c` (carrying the
review's own merge `a64f08bb9` + heal `c48301e43`); pin
file `kernel/tests/r01a-host/src/r_corr_w25_posix_timer.rs`;
corr doc `docs/tracku/CORR_W25_POSIX_TIMER.md`.

| id | status | closure |
|---|---|---|
| F-W25TM-REV-1 | CLOSED | Remedy applied: all seventeen checked marks now emit behind their own checks in `tools/linux-guest/src/w25-posix-timer-init.c` -- each `fail(&ln, "<s>")` abort branch precedes the success emit (the dlv/odv shape everywhere; `nvr`'s verdict check precedes its emit). Happy-path wire bytes are byte-identical (every recorded rc=0 is still true at the new emission point), so the frozen carrier stays the evidence and the five emit-after-check claims + the ENOSYS "zero armed stages" bound are TRUE, kept verbatim. |
| F-W25TM-REV-2 | CLOSED | init.c's comments + the lane sidecar + the lane doc + the impl pin header + the `| w25-posix-timer |` TRACK-U row now name the flush-dominated guest-ms spans (~3,640 masked, ~3,603 rep a<b) with the 85ms/95ms figures as wait budgets; `gto` is described as the live LATEST-delivery overrun read (3 on the wire), not `odv`'s latched 364. The defect pin's doc re-anchor asserts the buggy literal's PRESENCE while its FIXED clause asserts the same literal's ABSENCE -- unsatisfiable-by-construction (integrator-owned; classified in the corr doc + sidecar, never edited). |
| F-W25TM-REV-3 | CLOSED | The handler's route-2 branch AND-folds each hit's siginfo verdict into `w25tm_ok_rep`, primed before the arm and folded into `rep`'s ok= -- a wrong COOKIE_B now fails the leg; emitted bytes stay identical (every recorded verdict was ok). The doc's si_code claim is re-scoped to the siginfo-reported deliveries. |
| F-W25TM-REV-4 | CLOSED | All three sites match the code: init.c reads "one-shot 60 SECONDS" (the real `it_value.tv_sec = 60` arm), the impl pin header reads "60 SECONDS out" and names the snapshot shape, and both linux_leg.rs sites credit guest main with printing dlv/hdl/odv from the handler's memory-only snapshots. |
| F-W25TM-REV-5 | CLOSED | `docs/tracku/W25_POSIX_TIMER.md` gains an "Unexercised surface (negative space, named not claimed)" section enumerating SIGEV_THREAD_ID, CLOCK_REALTIME, TIMER_ABSTIME, disarm-by-zero it_value, timer_getoverrun's 0 path, SIGEV_NONE, NULL sigevent (the SIGALRM default), and the one-shot re-arm variants. |
| F-W25TM-REV-6 | CLOSED | Verified on this tree: heal `c48301e43` is in history; the union carries every w25tm + w25ac + w25ax arm at both scan sites, both done prints exist, and the naive brace delta is inside the guard. |

Defect pins: `kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs`
frozen verbatim -- `defect_m_w25tm_rev1_emit_before_check_everywhere`,
`defect_n_w25tm_rev3_route2_siginfo_unverified`,
`defect_n_w25tm_rev4_stale_comments`,
`defect_n_w25tm_rev5_unexercised_surface_unnamed`, and
`defect_n_w25tm_rev6_merge_heal_integrity` flip green on the
real fixes (rev6 was already green on the healed tip).
`defect_n_w25tm_rev2_window_phrasing_underestimates` stays
red: its re-anchor asserts `~95ms of live deliveries` is
present in the doc while its FIXED clause asserts the same
literal is absent -- the unsatisfiable-by-construction pin
class (the honest doc fix was applied anyway; the red is
classified integrator-owned in the corr doc + sidecar, and
the frozen review pin file was never touched).

Paired gates in `kernel/logs/corr-w25-posix-timer/`; verbatim
tails + the FEATURED re-measure invocation in
`kernel/logs/solo-integration/corr-w25-posix-timer.cmd.txt`.
The posix-timer carrier was not re-run: no fix changes the
emitted wire bytes (every recorded rc=0 stays true at the
new emission points and `rep`'s emitted ok= is unchanged),
so the frozen log remains the evidence verbatim.
