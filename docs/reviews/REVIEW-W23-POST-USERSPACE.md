# REVIEW W23 POST-USERSPACE -- hostile independent review

Lane under review: `feat/w23-post-userspace`, impl commit
`a9c96dcd3`, merged into `wave1/integration` at `d7f7f2432`.
Subject surfaces: `docs/tracku/W23_POST_USERSPACE.md`, the
committed tip carrier
`kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log`
(105258 lines, sha256
`da5c285b5a74166387e394cb8514ab42c7b4ae3e7355c54f5f6a476e66dc95e8` --
matches the committed `.cmd.txt` `iter1_log_sha256`), the
sidecar `kernel/logs/solo-integration/w23-post-userspace.cmd.txt`,
the host pins `kernel/tests/r01a-host/src/r_w23_post_userspace.rs`
(5 tests), and the merged diff `a9c96dcd3`. Upstream evidence
re-read from the committed w23-second-pass carrier
`kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log`
(163433 lines, sha256
`c28b17456ba25291dc6d241c4e7273f71e3356370433a48c96ee13636e2d911b`)
and the merged `vmm_smoke/src/linux_leg.rs` at tip.

**VERDICT: REVISE -- 0 critical / 0 major / 3 minor / 3 notes.**

Every charged mechanism claim re-derives SOUND end to end from
the committed artifacts, including the adjudicated corollary:
boot-2 NEVER reached userspace on the committed second-pass
carrier, so the w23-second-pass lane doc's "real userspace"
claim -- and its own review's C-3 endorsement of it -- is
falsified by the same log bytes. The defects are
documentation-class: three committed surfaces assert a re-run
outcome the committed AFTER log contradicts; the "945"
decomposition anchor is mislabeled and the sidecar's
`945+7266=8211` arithmetic is mechanically impossible; and
three smaller evidence-phrasing notes. Zero production-byte
edits, US-ASCII authored surfaces -- all verified.

Method note: the streak census counts only kernel-mode RIP
exits (rip >= 0xffff800000000000) while `w15_kernel_hi` is
set, and `w15_kernel_hi` is cleared ONLY by the w17r commit
reset (linux_leg.rs:8049) -- never by the low-rip else-arm
(8397-8413). So post-commit decompressor low-rip exits are
skipped entirely: they neither count nor reset the streak.
The bound therefore measures kernel-rip exits between the
LAST pre-commit CPL3 exit and the bound print -- all leg
exit numbers below are log-line based, calibrated at +32
(`w17r reset commit @exits=20611` is the 20579th `[HYP]
VM-exit` line; `w4 run done: exits=28431` corresponds to the
28399th).

## C-1 The 8192-exit decomposition -- SOUND (figure off-by-window; see F-2)

Measured directly on the committed BEFORE carrier:

- streak window = kernel-rip exits in (log line 120560, log
  line 163253]: **926** tail + **7266** boot-2 = **8192
  EXACT**. Line 120560 is the last pre-commit CPL3 exit
  (boot-1's final userspace exit; the commit prints at
  :122532); the 18 post-commit decompressor low-rip exits
  (:122543-:122646) are skipped by the kernel_hi gate and are
  counted in neither figure.
- boot-2 reason buckets, byte-exact: I/O 0x1e = **4242**
  (earlycon 0x3f8/3fd/3f9/3fc = 1147+1155+42+9 = **2353**; PCI
  mech-1 0xcf8/cfc/cfe/cfd/cff = 837+643+130+31+29 = **1670**;
  RTC 0x70/71 = 36+36 = **72**; virtio 0x1814/1014/1816/1016 =
  12+11+7+7 = **37**), WRMSR 0x20 = **1393** (1388 `w8 msr
  w0x6e0` prints, rip `0xffffffff813d17a0` -- LAPIC
  TSC-deadline writes), HLT 0x0c = **1266** (all at
  `0xffffffff822b56ce`, the committed W16_NOHZ decode's
  `pv_native_safe_halt`), EPT 0x30 = **236**, CPUID 0xa =
  **103**, RDMSR 0x1f = 24, exc 0x0 = 2.
- Time-bucketed the stream is healthy bring-up: pure I/O
  (decompressor/banner flush) -> I/O+EPT -> PCI-config I/O ->
  I/O falling with deadline/HLT arriving -> ~1:1 WRMSR-0x6e0 +
  HLT pairs = idle churn. **No wedge class** -- every exit is
  faithfully served work.

The decomposition's substance is exactly right; only the
"945" tail figure's stated anchor and the sidecar's
arithmetic are wrong (F-2).

## C-2 Root cause: the frontier census survives the commit -- SOUND

At the pre-fix base the w17r commit-reset block cleared only
`w15_kernel_seen`, `w15_prev_kernel`, `w15_kernel_hi`,
`loop_*`, `timer_*`, `halt_streak`, `extint_*`,
`w16_tick_credit`, `w17_warn_exits`, `w17r_starve_*`,
`w17r_script_off`, `w20_script_off` -- NOT `w15_first_user_rip`
/ `w15_first_user_exit` / `w15_last_user_rip` /
`w15_post_streak` / `w15_exc_dumped` / `w15_exc_lines`, and
not the w18 frame table. With `w15_first_user_rip` still
holding boot-1's crossing (0x40216f), the streak arm at
8379-8395 counted boot-2's bring-up kernel exits as
"post-userspace" churn: a stale-latch false positive.
Verified in the diff and at tip.

The merged fix `a9c96dcd3` (+34 lines in
vmm_smoke/src/linux_leg.rs) re-arms all six w15 frontier
fields and the seven w18 table members
(`samples/slot_n/slot_ovf/nr_seen[512]/nr_done[512]/
nr_err[512]/first_ret[4]`) inside the same commit arm, between
`w17r_starve_n = 0;` and `w17r_script_off = 0;` -- verified in
the merged source. Post-fix the bound measures the fresh
boot's own post-userspace churn and the `w15 userspace`
crossing print re-fires per boot. Completeness checked: every
per-boot bound-detector latch named by the claim is re-armed;
`w19sb_saw_hi` is not, but harmlessly -- the USERSPACE latch
it guards additionally requires a post-commit `cs&3==3` CPL3
exit, which is itself genuine userspace evidence.

## C-3 THE COROLLARY: boot-2 never reached userspace -- SOUND; the second-pass claim is FALSIFIED

Adjudicated against the committed BEFORE carrier, all five
corollary points re-derive verbatim:

1. Exactly ONE `[vmm_smoke] w15 userspace:` print in the whole
   log -- `rip=0x40216f @exit=6073` (:44391), boot-1's
   crossing. No second crossing print.
2. All 9 `w18 new nr=` sightings land @exit 6194..20222 --
   every one BEFORE the commit (@exits=20611, print :122532).
   Zero post-commit syscall-frame sightings.
3. `w19sb done: resets=1 stage=console exits=28431`
   (:163412): the USERSPACE stage needs a post-commit
   `cs_sel & 3 == 3` exit (linux_leg.rs:8306); none ever
   sampled.
4. The parked `nr=169` frame printed at the bound walk --
   `w18 live nr=169 ip=0x4837a0 di=0xfffffffffee1dead
   si=0x28121969 dx=0x1234567 ax=0xffffffffffffffda
   hits=384` (:163384, reprinted :163432) -- is boot-1's
   init in-flight inside sys_reboot: the fee1dead/28121969/
   0x1234567 registers are LINUX_REBOOT_MAGIC1/2/CMD verbatim,
   `ax=0xffffffffffffffda` is the -ENOSYS entry_SYSCALL_64
   in-flight stamp (the kernel parks -ENOSYS in pt_regs->ax
   until dispatch; the slot was first sighted @exit=20222,
   pre-commit, and its hits=384 is consistent with the ~389
   kernel-rip exits 20223..20611 all sampling the same parked
   frame). The stale slot table (keyed on boot-1 stack-top
   VAs, never re-armed) printed it as "live" 8100 exits after
   boot-1 ended. Census tail confirms: `w18 nr=169 seen=1
   done=0 err=0` (:163422) -- entered, never retired.
5. `w15 done: ... user_exits=5054 init_exits=5054` (:163403):
   every CPL3 exit in the run sits in boot-1's init band;
   boot-2 contributed ZERO user exits (zero post-banner
   low-rip exits at all). The bound census finds pid1's own
   frame dead (`w16 pid1 ptregs cs=0x1f0f ip=0x0 usp=0x0`)
   and a kernel-thread-only task list headed by `comm=
   swapper/0` (:163257; but see F-5 on the "running" label).

So the second-pass lane's "boot-2 reached real userspace and
re-executed `reboot -f`" (W23_SECOND_PASS.md :115-125) is
falsified by its own committed carrier, and the second-pass
review's C-3 endorsed the same reading -- worse, its quoted
chain cites `w18 new nr=169` at log line :120567 as a
post-reset-boot-2 event when the commit prints at :122529;
the print predates the reset it was claimed to follow. F-3
carries the ledger correction.

## C-4 Secondary: the tip carrier never reaches the second boot -- SOUND

On the committed AFTER log (this lane's own carrier at tip):
`w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0
refused=0 gen=0 pending=0 script=0/90` and `w19sb done:
resets=0 stage=none exits=17250` -- no commit, no boot-2. The
stall signature is verbatim: `w20 done: scq=28 script=28/52`
(serial feed frozen mid `cat /proc/version`), `w14 done: ...
chains=2 ... wsec=0` (vs BEFORE's `chains=8`), only two
`w11 svc type=0` svc'd reads (kernel probe :39770; the script
`dd` read `bytes=16384` lands :104896, ~360 lines before
teardown :105216), `w16 task pid=55 comm=0x6464` ("dd")
`st=0x102` (io_schedule wait shape). Teardown is the guest's
own poweroff: `w4 run done: exits=17250`.

Pre-existing at tip, not this lane's diff: the impl's 34-line
delta sits inside the w17r commit arm -- unreachable code on a
run that never commits (commit=0). The stall parks on the
serial-feed/virtblk pacing path upstream of the door. Note it
is not universal at tip (the w23-tcp-handshake carrier shows
`script=52/52`), but it is demonstrably not authored here.
Bound honesty also verified: the irq-storm fix is live in the
AFTER log (`w23 done: vec30=0 ... mdrop=53`; `w16intx done:
... vec30=0`) and the BEFORE log predates it (`w23 done:`
absent entirely; `vec30=43`; `No irq handler for 0.48` x22 --
the doc says "x10", an undercount that does not change the
claim).

## C-5 Close-by-decomposition honesty -- SOUND in the doc, contradicted elsewhere (see F-1)

The lane doc and sidecar state it correctly and repeatedly:
"the close is verified by the decomposition + the mechanism
pins, not by a live second boot" (doc :113-114), "the close
is verified by the committed-log decomposition and the
mechanism pins" (sidecar). But three OTHER committed surfaces
claim the re-run produced the live outcome anyway -- F-1.

## C-6 Scope and authored-byte hygiene -- SOUND

`git diff a9c96dcd3^ a9c96dcd3 -- kernel/src shared init
tools` = zero files. The impl authored: linux_leg.rs +34 (the
re-arm block only), the lane doc, the sidecar, the AFTER
carrier + its `.cmd.txt`, the pin file (5 tests), lib.rs x3
(sorted MODS `"r_w23_post_userspace"` after `r_w23_irq_storm`;
sorted ROWS `"| w23-post-userspace |"` after
`| w23-irq-storm-rev |`; END decl at :19981 with the
successor_admits hatch comment), TRACK-U END row (:1125),
.gitignore negation (:517). All authored surfaces are
US-ASCII. Host pins: 5/5 green on this tip (verified in the
paired run).

## Findings

### F-W23PU-REV-1 (m): three committed surfaces describe a re-run outcome the committed AFTER log contradicts

The lane's doc and sidecar are honest that the close is by
decomposition, not a live second boot -- but three other
surfaces committed in the same lane assert the re-run
produced the live outcome:

- TRACK-U row (:1125): "the re-run shows boot-2's own `w15
  userspace` crossing and the cap-honest terminal bound".
- lib.rs END-decl comment (:19973-19976): "boot-2 then
  reaches its own userspace crossing and the run ends at the
  w17r cap's honest shutdown".
- .gitignore comment (:514-516): "the committed carrier log
  records the re-armed run: boot-2's own userspace crossing,
  the gen=2 commit, and the shutdown-at-cap terminal census".

The committed AFTER log has `resets=0`, `gen=0`, ONE crossing
print total (boot-1's @exit=5394), ZERO bound prints, and a
guest poweroff at `exits=17250` -- no gen=2 commit, no boot-2
crossing, no cap shutdown exists to be recorded. These are
stale expected-outcome texts left un-corrected after the
pre-commit stall made that outcome unreachable. The same row
also miscounts "4 tests" (the pin file has 5, and the
sidecar's own GATES lists 5/5).

FIXED: all three surfaces name the committed outcome (the
pre-commit stall; verification by decomposition + mechanism
pins) and the row's test count is corrected.

### F-W23PU-REV-2 (m): the "945" tail anchor is mislabeled and the sidecar's `8211` arithmetic is impossible

The doc claims "945 exits (the log lines between the `reboot:
Restarting system` flush and the second banner)". The
Restarting-system flush is at :121062; between :121062 and
the banner :125376 there are **846** exits, not 945. The 945
figure is real only for a different window: ALL exits in
[120560,125376] = 945 = 926 kernel-rip + 18 post-commit
decompressor low-rip exits (skipped by the streak's
kernel_hi gate, so they can never count toward the bound) +
1 boundary CPL3 exit. The streak's own currency is
kernel-rip exits only: **926 + 7266 = 8192 exactly**.

The sidecar goes further and writes "the bound fired at
945+7266=8211 >= 8192" -- mechanically impossible on two
counts: 8211 counts 19 exits the streak cannot count, and
the bound prints `w15_post_streak` verbatim (exactly 8192 at
the trip -- it is a threshold counter, not a window sum).
The doc's own line "The bound's 8192 = 945 boot-1 restart
tail + 7266 boot-2 bring-up (+ boundary rounding)" papers
over the same 19-exit mismatch as "rounding".

FIXED: the decomposition names the streak's kernel-rip-only
currency (926 tail + 7266 boot-2 = 8192), the "945" figure is
either re-anchored to the all-exit window [last CPL3 exit,
banner] or dropped, and the sidecar's `945+7266=8211` claim
is corrected.

### F-W23PU-REV-3 (m): the falsified "real userspace" claim stands uncorrected in the second-pass ledger

`docs/tracku/W23_SECOND_PASS.md` :115-125 still asserts
boot-2 "reached real userspace and re-executed `reboot -f` (a
live task sits parked at sys_reboot(169)...)". Per C-3 that
claim is falsified by its own committed carrier: the nr=169
frame is boot-1's init in-flight syscall residue printed from
a stale slot table, and boot-2 never produced a single CPL3
exit. The second-pass review's C-3 endorsed the claim (and
even ordered the nr=169 print :120567 after the commit
:122529 -- the print precedes the reset in the log). The
ledger must record the correction so future lanes do not
re-derive against a phantom userspace claim.

FIXED: W23_SECOND_PASS.md names the nr=169 frame boot-1
in-flight residue and withdraws the "real userspace" /
"re-executed reboot -f" reading (append-note acceptable per
lane-doc convention).

### F-W23PU-REV-4 (n): "two runs" -- only one AFTER run is committed

Doc Evidence and sidecar claim "two runs -- identical shape
... exits=17252 / 17250" and the sidecar's AFTER census cites
both figures. Only the 17250 run is committed (its sha256
matches the `.cmd.txt` iteration record); no artifact exists
for a 17252 run. FIXED: the claim names the committed run
alone (or the second run's artifact is committed alongside).

### F-W23PU-REV-5 (n): "running task comm=swapper" overstates the census print

The doc's corollary point 4/5 claims "running task
comm=swapper at the bound". The committed census has no
running-task marker: it prints the task-list head `w16 task
pid=1 comm=swapper/0 st=0x102 oncpu=0` (:163257), a
kernel-thread-only table (kworker/kthreadd/kcompactd0/
khwrng/kswapd0/...), `w15 pid1: not found in task list` and
dead pid1 ptregs (`cs=0x1f0f ip=0x0 usp=0x0`); every task
shows `oncpu=0`. The evidence supports "task table is all
kernel threads; no userspace task present" -- "running" is an
inference label, not a printed fact. FIXED: the doc names the
printed fields (task-list head comm=swapper/0, all oncpu=0)
instead of asserting a running task.

### F-W23PU-REV-6 (n): "(1266 deliveries, mostly lapic due)" mismatches the census

The doc's idle-churn line reads "each HLT exit = one park
delivery cycle (1266 deliveries, mostly lapic due)". The
BEFORE census prints `w15 done: halt_entries=1995
wake_deliveries=4 resumed_exits=1995 park_polls=2030` -- the
1266 are boot-2 HLT exits / park-poll cycles, not deliveries;
actual wake deliveries are 4 for the whole run. The
substantive claim (deadline+HLT idle pairs) is sound; the
parenthetical's number and label are not. FIXED: the line
names park-poll cycles (and/or cites `wake_deliveries=4`).

## What was NOT charged

- The w18 `w18_frame_walk` task-table walk uses Alpine anchors
  (INIT_TASK 0xffffffff8240a900) that do not match this
  buildroot payload, so its `tasks=0 user_frames=0` output is
  vacuous -- the review did not rely on it (and neither did
  the lane's corollary, which rests on the low-rip/streak/
  stage evidence).
- The leg `exits` counter's +32 offset vs VM-exit log lines is
  a print-order artifact, not a defect.
- "w15 pid1: not found in task list" reflects the
  Alpine-anchor walk's breakage on buildroot, not a missing
  init -- corroborated by the buildroot-anchor w16 walk.

## Evidence

`kernel/logs/rev-w23-post-userspace/evidence-slices.log`
(verbatim needle slices + the re-derived decomposition
census), `source-audit.log` (commit-block / streak-arm /
stage-arm / w18-admission excerpts + impl diff scope),
`suite-failed-diff.txt` (paired base-vs-HEAD FAILED-name comm
diff). Host pins:
`kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs`.
Sidecar:
`kernel/logs/solo-integration/rev-w23-post-userspace.cmd.txt`.

## Corrective addendum (corr-w23-post-userspace)

All six findings are addressed on `corr/w23-post-userspace`
(branched off the `wave1/integration` tip carrying this
review's merge, `355c4607d`). Finding text above is
unchanged; each row names where the correction landed. Every
fix is doc/record-side -- the impl lane doc, the impl
sidecar, the impl TRACK-U row, the lib.rs END-decl comment,
the .gitignore comment, and the second-pass lane's doc +
pin comment + TRACK-U row -- with zero
`kernel/src`/`shared`/`init`/`tools`/`vmm_smoke` bytes. No
corrective carrier re-run is owed: every finding is a
documentation/record defect against already-committed
artifacts, and the committed canonical logs stay the runtime
evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W23PU-REV-1 | CLOSED | The TRACK-U `| w23-post-userspace |` row, the lib.rs `r_w23_post_userspace` END-decl comment, and the `.gitignore` lane comment now name the committed outcome: the AFTER log records `resets=0`, `gen=0`, one `w15 userspace` print (boot-1's @exit=5394), zero bound prints, and the guest poweroff at `exits=17250` -- a pre-commit serial-feed/blk-pacing stall, with the close verified by the committed-log decomposition + the mechanism pins, not a live second boot. The row's "4 tests" miscount is corrected to 5. Re-derived in `corr_rev1_committed_outcome_named`. |
| F-W23PU-REV-2 | CLOSED | The doc's decomposition now names the streak's kernel-rip-only currency: 926 boot-1 kernel-rip tail (:120560, :125376] + 7266 boot-2 bring-up kernel-rip exits = 8192 exact. The "945" is re-anchored to the all-exit window [last CPL3 exit, banner] (= 926 + 18 post-commit decompressor low-rip exits the `w15_kernel_hi` gate skips + 1 boundary CPL3); the flush->banner window's real 846 is named, and the "+ boundary rounding" gloss is gone. The sidecar's `945+7266=8211 >= 8192` is corrected to the verbatim counter print 926+7266=8192. The TRACK-U row, lib.rs comment, and impl pin header carry the same arithmetic. Re-derived in `corr_rev2_streak_currency_rederived`. |
| F-W23PU-REV-3 | CLOSED | `docs/tracku/W23_SECOND_PASS.md` carries an appended "Correction (corr-w23-post-userspace, F-W23PU-REV-3)" note (findings history kept): the parked nr=169 frame is boot-1's init in-flight inside sys_reboot (LINUX_REBOOT_MAGIC1/2/CMD verbatim, `ax=0xffffffffffffffda` the -ENOSYS entry stamp, first sighted @exit=20222 pre-commit), and boot-2 produced zero CPL3 exits. The two falsified sentences (Evidence chain + successor-bound section) are corrected in place, and the `| w23-second-pass |` TRACK-U row + `r_w23_second_pass.rs` comment name the residue. Re-derived in `corr_rev3_second_pass_ledger_corrected`. |
| F-W23PU-REV-4 | CLOSED | The doc's Evidence bullet + residual paragraph and the sidecar now name the one committed run; the "two runs" / "exits=17252" claims are gone. The committed run's sha256 pairs the `.cmd.txt` `iter1_log_sha256` record (recomputed live) in `corr_rev4_one_run_committed`. |
| F-W23PU-REV-5 | CLOSED | The doc's corollary point names the printed census fields: task-list head `w16 task pid=1 comm=swapper/0 st=0x102 oncpu=0` over a kernel-thread-only table, every task `oncpu=0`, `w15 pid1: not found in task list`, dead pid1 ptregs `cs=0x1f0f ip=0x0 usp=0x0`. Every `w16 task` row re-read to prove no running-task marker exists, in `corr_rev5_census_prints_named`. |
| F-W23PU-REV-6 | CLOSED | The idle-churn line names park-poll cycles: the 1266 boot-2 HLT exits sit inside the census's `park_polls=2030` and the real `wake_deliveries=4` is cited (`w15 done: halt_entries=1995 wake_deliveries=4 resumed_exits=1995 park_polls=2030`). Re-derived in `corr_rev6_park_poll_cycles_named`. |

Defect pins: `defect_m_w23pu_rev1_rerun_outcome_claims`,
`defect_m_w23pu_rev2_streak_arithmetic`,
`defect_m_w23pu_rev3_second_pass_ledger`,
`defect_n_w23pu_rev4_second_run_uncommitted`,
`defect_n_w23pu_rev5_running_task_label`, and
`defect_n_w23pu_rev6_delivery_count` assert the corrected
states and flip green on this branch with zero edits to this
file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs`.
