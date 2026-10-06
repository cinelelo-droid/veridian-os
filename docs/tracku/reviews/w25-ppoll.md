# REVIEW w25-ppoll (hostile review lane)

Scope: the merged `w25-ppoll` chain (userland lane 49 -- the
first `ppoll(2)`/`pselect6(2)` e2e leg: SA_SIGINFO|SA_RESTORER
SIGALRM install over the w25-itimer memory-only handler ->
AF_UNIX SOCK_DGRAM socketpair + empty pipe + CLOCK_MONOTONIC
timerfd readiness sources -> the 60ms timerfd wait answering
rc=1/rv=POLLIN/exp=1 -> NULL-fd pure sleeps on non-jiffy-aligned
ns asks (60.5ms / 65.25ms) -> ready-fd immediate return ->
empty-pipe expiry -> the masked-window legs: ppoll with
{ALRM} mask keeps the 60ms arm pending and delivers it on the
mask-restore (`h0=0 h1=1 sig=14 sno=14 code=128`), the
unmasked 50ms arm cuts a 400ms wait with `-EINTR` (hit=2),
pselect6 replays all three shapes through the two-word
`{sigmask, 8}` pack -> two `-EINVAL` bad-timespec doors + two
`-EFAULT` unmapped-pointer doors -> five-close teardown;
census `w25pp` + `pp`/`ps`/`tm`/`st`/`dl` call ledger). Merge
point: `bc69d2079` on `wave1/integration` (parents
`54880b850` integration side -- the ext-cap-rights merge PR
#554 -- and `0440c6373` lane tip; lane base `ccd09a80b`);
review tree: `bc69d2079` itself (the tip at review time IS
the reviewed merge). Review-only: no `kernel/src`, `shared`,
`libveridian`, `vmm_smoke`, `init/src`, or `tools` edits were
made by this lane.

VERDICT: **REVISE -- 1C/0M/0m/2nn**

One critical: the stage_span clause's "merged-tip" record is
the LANE HEAD's measure -- the recorded sha256 `0cc0094f..`
reproduces byte-exact from `0440c6373` on this box while the
true merged-tip build is `a99584b3..` (139+16+11 = 166
PT_LOAD pages = demand 183), so the armed band `3888..4069`
under-covers the merged union by 2 pages and the loader's
own `stage_demand_fits` preflight REFUSES the vmm_smoke
spawn: any linux-guest-carrier run on `bc69d2079` is dead on
arrival until the band re-arms to 4071. Everything else
re-derives byte-exact -- all 21 `w25pp` stage marks verbatim
at their own line numbers in wire order, every field decode
honest (masked-pending + restore-delivery proven both by the
guest wire and by an independent host strace of the repacked
init), the census machinery counts each stage once at both
scan sites plus the five-field ledger, the persona and pack
artifacts rebuild byte-identical to the recorded shas, the
paired-suite comm files recompute exactly (12 head-only =
the two integrator-owned displacement classes, 0 healed),
and the merge scope is exactly the declared 19 files with
zero kernel/src/shared/libveridian bytes. Two nits: the
ns-precision claim over-states a floor-ms bound, and the
si_code latch is emitted but verdict-unbound.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `bc69d2079` = merge of
   `54880b850` (integration side: the ext-cap-rights merge)
   + `0440c6373` (lane tip). `git diff --name-only 54880b850
   bc69d2079` = exactly the declared 19 files: .gitignore,
   TRACK-U row, docs/tracku/W25_PPOLL.md,
   init/src/loader.rs (the armed-cell mega-line clause --
   literal unchanged, see F-1), the solo-integration +
   carrier .cmd.txt records, the carrier log, both suite
   failed lists + both comm files, lib.rs, r_w25_ppoll.rs,
   the two foreign-pin integrator heals (r_ext_cap_rights.rs
   positional re-anchor + r_rev_w25_mremap.rs arm-site
   re-bases 18647->18769/24607->24869, both `heal
   (integrator)`-tagged), pack script, w25-ppoll-init.c,
   w25-ppoll-uart.h, vmm_smoke/src/linux_leg.rs. Zero
   kernel/src/, shared/, libveridian/ bytes.
2. **Carrier identity.** `kernel/logs/w25-ppoll/carrier-
   release.host-smp1-m768.log`: 102,953 lines, sha256
   `d66fb9ffcfe3f13de7952199c80247e63264a9797dcd4f8455687ee7b833c3a1`
   == its `.cmd.txt` `iter1_log_sha256`;
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, `mode=linux-guest-carrier`, QEMU
   `-accel kvm -cpu host -m 768M -smp 1 -serial stdio`
   + OVMF pflash, host `6.8.0-1061-aws`. Teardown :102953
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`.
   Zero `w25pp fail`, zero panic/Oops/BUG: lines. The run
   was taken on the lane head (the merged union's `w25mad
   done:` print is absent from the census tail --
   chronological consistent; the carrier is the lane's own
   leg evidence, not a merged-tree claim).
3. **All twenty-one stage marks, byte-exact at their own
   line numbers, in wire order**: :33069 ini -> :33951 ins
   -> :34986 sp -> :36044 pip -> :37036 tfc -> :38624 tfd
   -> :39946 slp -> :41047 rdy -> :42105 tmo -> :43934 msk
   -> :45145 ein -> :46269 psr -> :47327 pst -> :48561 psm
   -> :49486 eiv -> :50412 eis -> :51357 efa -> :52301 efb
   -> :53161 cls -> :54483 cnt -> :57742 all -> :102943
   `w25pp done:` census (all-1s + `pp=8 ps=5 tm=2 st=3
   dl=3`) -> :102953 teardown. Every mark a singleton.
4. **Field decodes.** ini `pid=1 ppid=0`; ins rc=0
   (SA_SIGINFO|SA_RESTORER install); sp `a=3 b=4` socketpair;
   pip `r=5 w=6`; tfc `rc=7 fd=7` (timerfd_create); tfd
   `rc=1 rv=1 exp=1 el=3606` (the 60ms one-shot fired once,
   POLLIN; the el is verbatim guest-tick latency -- the
   lane's own two-pass record discloses why the upper bound
   was dropped); slp `rc=0 ns=60500000 el=123`; rdy `rc=1
   rv=1 el=0` (ready fd answers immediately); tmo `rc=0
   el=125` (empty pipe expires); msk `rc=0 h0=0 h1=1 sig=14
   sno=14 code=128 el=362` (mask installed, the 60ms arm
   pended inside the 300ms window, delivery latched
   SI_KERNEL on restore); ein `rc=-4 hit=2 el=119` (the
   50ms arm cuts the unmasked 400ms wait, -EINTR); psr `rc=1
   bit=1 el=0`; pst `rc=0 el=120`; psm `rc=0 hit=3 el=358`
   (two-word pack accepted); eiv/eis `rc=-22` x2 (tv_nsec
   1e9 refused); efa/efb `rc=-14` x2 (0xdeadbee0 pollfd /
   fd_set refused); cls `u=5`; cnt `pp=8 ps=5 tm=2 st=3
   dl=3`.
5. **Host reproduction of every door.** Re-running the
   repacked init under `strace -f unshare -Umpf
   --mount-proc` on this box (6.8.0-1061-aws, the carrier's
   own host kernel class) decodes the full chain verbatim:
   `getpid()=1 getppid()=0`, the SA_RESTORER|SA_SIGINFO
   rt_sigaction rc=0, socketpair [3,4], pipe [5,6],
   timerfd_create=7 + timerfd_settime 60ms, `ppoll
   ([{fd=7}],{300ms}) = 1 revents=POLLIN` (the tfd leg),
   `ppoll(NULL,0,{60.5ms}) = 0 Timeout`, ready-fd
   `= 1 left {299.998ms}`, empty-pipe `{55ms} = 0 Timeout`,
   the masked leg `ppoll(NULL,0,{300ms},[ALRM],8) = 0
   Timeout` then `--- SIGALRM SI_KERNEL ---` +
   `rt_sigreturn({mask=[]})` (pending-in-window, delivered
   on restore -- the guest's claim verbatim), the unmasked
   leg `ppoll(NULL,0,{400ms}) = ? ERESTARTNOHAND` ->
   `SIGALRM` -> `rt_sigreturn = -1 EINTR`, pselect6 ready
   `= 1 in [4]`, `pselect6(..,{65.25ms}) = 0 Timeout`, the
   two-word pack `pselect6(..,{sigmask=[ALRM],sigsetsize=8})
   = 0 Timeout` + delivery on restore, `-EINVAL` x2 on
   tv_nsec=1e9, `-EFAULT` x2 at 0xdeadbee0, five `close()=0`,
   park in `pause()`. Door counts independent of the
   persona's self-report: ppoll=8, pselect6=5, setitimer=3,
   timerfd create+settime=2 -- the cnt ledger reproduces
   from the wire. COM1 marks cannot emit on the host
   (ioperm EPERM under the user ns); the strace is the
   verdict-bearing surface. kernel/logs/rev-w25-ppoll/
   host-verify.txt.
6. **Census machinery.** 26 `let mut w25pp_*` decls
   (:13922.. -- 21 stage counters + pp/ps/tm/st/dl ledgers);
   42 unguarded `contains("w25pp <stage> ")` arms = 21
   needles at BOTH the completed-line scan (:18911..) and
   the pending tail-flush mirror (:25007..); `fn
   w25pp_dec_field` :11147 fed by `uart.line(n)` /
   `uart.line(uart.pending())` on the cnt mark at both
   sites with space-prefixed field needles (" pp=" etc. --
   the prefix dodges the `w25pp` self-suffix); `w25pp done:
   ini=` print :27901 sits after `w25mad done:` :27843
   (chronological append order on the merged tree).
7. **Persona source honest.** Call ledger from source: 8
   `w25pp_ppoll(` (tfd slp rdy tmo msk ein eiv efa) + 5
   `w25pp_pselect6(` (psr pst psm eis efb) + 2 timerfd doors
   (create+settime) + 3 setitimer arms -- matching the cnt
   mark exactly; `dl=` is emitted from `w25pp_hit` and
   `v_cnt` binds `w25pp_hit == 3`. Emit-after-check per
   stage: each mark flushes after its `v_*` verdict is
   computed, `fail()` prints `w25pp fail <stage>` (a
   prefix-embedded needle that cannot alias the counted
   marks) then parks, so no LATER stage emits; a
   primitive-failure bail before the verdict emits no mark
   at all -- both honest. The w25rz hush marks ride outside
   the census by prefix. No forks; `park()` loops pause().
8. **Persona rebuild byte-exact.** Re-running
   `tools/linux-guest/pack-w25-ppoll-initramfs.sh` (mode
   100755, gcc `-static -nostdlib -ffreestanding
   -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra`,
   python newc 13-field entries) on this worktree yields
   init ELF sha256
   `dd9bed57dde3350e92240c728f55c8390b8844f6a0f719ddf1809bb1affa3e95`
   + cpio sha256
   `7ced1abd860e4b6e01e7546e0e220cfe5c549ef4f54d14ef27d5603d07da4395`
   -- identical to the sidecar's recorded pair.
   kernel/logs/rev-w25-ppoll/pack-rerun.txt.
9. **stage_span armed cell.** Armed literals re-derived at
   all recorded points: lane base `ccd09a80b` `limit: 4068`,
   lane head `0440c6373` `limit: 4069` (the lane armed on
   its own branch), merge parent `54880b850` `limit: 4069`
   (the w25-madvise union's own 4068->4069 clause had
   already landed), merge tip `bc69d2079` `limit: 4069` --
   UNCHANGED; the merge moved the clause's comment tail
   only. The record contents are verbatim-present (F-1
   falsifies what they MEAN, not that they exist): the
   clause text `Re-aim (w25-ppoll union, FEATURED
   re-measure)` + `164 PT_LOAD pages (137+16+11) = demand
   181` + `limit 4068 -> 4069` + `merged-tip ELF sha256
   0cc0094f..` all sit in the mega-line as written.
10. **Novelty.** Zero `w25pp`/`w25-ppoll`/`w25pp_dec_field`
    machinery bytes at parent `54880b850` (git grep over
    tools/linux-guest, vmm_smoke, kernel/tests, init/src).
11. **Lane records honest where checkable.** The sidecar's
    carrier identity claims (102,953 lines, sha d66fb9ff..,
    marker_misses=0) all match the committed log; the
    recorded suite tails (base 870 / head 882 failed) match
    the committed failed lists' line counts; the comm files
    recompute exactly: `comm -13` of the committed
    base/head failed lists == the 12-line committed
    `comm-head-only.txt` (8 x foreign `review_bookkeeping`
    pins displaced by the lane's +1 TRACK-U END row + 4 x
    foreign `stage_span`-family pins displaced by the armed
    literal having moved -- the two sanctioned
    integrator-owned classes; `comm -23` == empty ==
    committed `comm-healed.txt`). Arithmetic consistent:
    head = base + 8 new passing tests (this module) - 4
    passing + 12 newly-red displaced = 11384 vs 11388
    passed, 882 vs 870 failed. The doc's stage-tag order is
    the wire order; the TRACK-U row text matches the merge
    diff.

## Findings

### F-W25PP-REV-1 (C): the stage_span record is the LANE HEAD's measure labeled "merged-tip" -- the armed band under-covers the real merged union by 2 pages and the carrier cannot run on the merged tip

The clause on the merged tip (init/src/loader.rs:2804)
records: "FEATURED union ELF re-measured on this merged tree
... 164 PT_LOAD pages (137+16+11) = demand 181, band
3888..4069 ...; limit 4068 -> 4069; merged-tip ELF sha256
0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1".
The sidecar repeats the sha + "the union ELF staged clean
(demand 181 <= 181 armed)"; the lane doc and the impl pin
(r_w25_ppoll.rs:699 asserts the literal) repeat the same
sha.

Byte-exact re-derivation on this box (verbatim RUSTFLAGS,
`--features w22-virtio-console`, fresh CARGO_TARGET_DIR,
twice for the tip -- identical sha both times):

- lane head `0440c6373`: sha256 **0cc0094f**..9cd1 --
  BIT-IDENTICAL to the recorded "merged-tip" sha; spans
  137+16+11 = 164 = demand 181.
- merge parent `54880b850`: sha256 `dc199461`..; spans
  137+16+11 = 164 = demand 181.
- merge tip `bc69d2079`: sha256 **a99584b3**..f82b4; spans
  **139+16+11 = 166** = demand **183**.

So the recorded ELF is the lane-head build, not the merged
tip's -- the clause's provenance is fabricated in the
literal sense (the sha identifies WHICH tree was measured).
Between the two measured states the merge unioned the
w25-madvise census arms (+ w25mad done print + helper),
r_ext_cap_rights's vmm_smoke bytes (+61) and main.rs (+2) --
2 pages of first-LOAD .text growth the clause never saw.

Three stacked falsities:

1. `"merged-tip"`: the measured artifact is
   `0440c6373`'s build. (Compare the w25-pthread clause's
   honest form -- "lane measure recorded verbatim,
   supersession not a defect" -- which ppoll did not use.)
2. `"limit 4068 -> 4069"`: that transition is the lane
   BRANCH's arming (ccd09a80b armed 4068 -> lane head
   4069). On the merged tree the literal was already 4069
   at BOTH parents and did not move -- `git diff
   54880b850 bc69d2079 -- init/src/loader.rs` shows
   `-limit: 4069`/`+limit: 4069` (comment tail only).
   The clause records a re-aim that never happened on the
   tree it describes.
3. The functional consequence: the armed band is stale.
   `claim_span::stage_demand_fits` (init/src/loader/
   claim_span.rs:186) computes `base + demand <= limit`
   at spawn preflight (loader.rs:4074) -- `3888 + 183 =
   4071 > 4069` -- so on the merged tip the loader prints
   `staging demand 183 exceeds declared span 3888..4069;
   denied` and refuses to mint the vmm_smoke domain. Every
   linux-guest-carrier run on `bc69d2079` dies at
   preflight; the band needs `limit: 4071` (3888..4071
   inside the unchanged fence headroom 4071..4096). This
   is the F-W25FP-REV-1 / rev-w25-seccomp held-band class:
   a recorded measure that does not cover the tree it
   claims.

Defect pin `defect_C_w25pp_rev1_stage_span_under_armed`
asserts the fixed state: the clause records the true merged
-tip measure (166 PT_LOAD pages (139+16+11) = demand 183 +
sha a99584b3..) with the falsified record marked as the
lane-head measure, and the armed literal covers demand 183
(`limit: 4071`; a later union's own re-aim may move it
further -- integrator heal applies).

### F-W25PP-REV-2 (nn): the slp/pst bounds cannot prove "ns-precision field is honored" -- a ms-truncating door still passes

w25-ppoll-init.c:358-360: "60.5ms is not a jiffy multiple,
so the bound proves the ns-precision field is honored (a
ms-truncating door would answer early)." The wire emits
`el` at floor-ms resolution (`w25pp_el_ms`), and the
verdicts are `v_slp = (r == 0 && el >= 60)` / `v_pst = (r ==
0 && el >= 65)`. A door that truncated the ask to its ms
floor (60.0ms / 65.0ms) still yields `el = 60`/`65` --
inside the bound -- so the claimed discrimination does not
exist; only a door answering under ~60/~65ms is caught.
The asks' sub-ms tails (.5, .25) are exactly what the
floor bounds cannot see. Same over-claim in the lane doc's
"non-jiffy-aligned" framing. Evidence is honest (ask and
el emitted verbatim); the claim it is said to prove is
over-stated.

Fixed state the defect pin asserts: the pure-sleep legs
emit a sub-ms-resolution elapsed field (`elus=`) and bind
the asked value's microsecond form (`elus >= 60500` /
`>= 65250`) so a floor-truncating door is actually caught
(or the claim is withdrawn and the bound honestly
described as a ms-floor witness).

### F-W25PP-REV-3 (nn): the si_code latch is emitted but verdict-unbound

The masked legs' strongest kernel-side witness is the
siginfo `si_code` (SI_KERNEL=128 for the timer arm -- the
wire shows `code=128` on the msk mark), but `v_msk`
(:449) never checks `w25pp_f_code`, and `psm` emits
neither `sig=`/`sno=`/`code=` nor binds one. A kernel
answering a wrong si_code (e.g. SI_USER from a stray
kill) still passes every latched verdict. The latch
exists; it is simply unconsulted.

Fixed state the defect pin asserts: `v_msk` binds
`w25pp_f_code == 128` and the psm mark emits its own
`code=` field (a second `" code="` emit site).

## Residuals (checked, not findings)

- `field()`/`sfield()` in the pin file share the family
  convention `find(name).unwrap_or(0)` -- a missing field
  parses the line's tail rather than failing; every
  asserted field exists on the wire, so it is inert. Same
  shape as every sibling pin file (deliberate -- the
  helpers stay lane-local so machinery pins stay
  independent).
- The w18 ambient sampler's `nr=270 seen=1 done=0` is the
  sampler's documented frame-boundary bound (it observed
  one live pselect6 entry frame at the efb door), not a
  ppoll-leg claim.
- `w25rz mounts=4` on the guest wire = the initramfs has
  no /sys entry, so the sysfs mount earns -ENOENT by
  construction; an uncounted hush mark.
- The carrier ran on the lane head (no `w25mad done:` in
  the census tail) -- the sanctioned convention that
  carrier evidence is a lane-tip run. It is also why F-1
  was never observed in vivo: nobody ran the carrier on
  the merged tree.

## Gate state

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` paired
  base-vs-head: see kernel/logs/rev-w25-ppoll/suite-comm.txt
  + {base,head}-failed.txt (this review's three defect_*
  pins red-by-design; zero impl-module reds; every green
  re-derivation pin passes).
- `bash tools/check-abi-freeze.sh`: PASS ("frozen surface
  identical to committed manifest").
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none`: clean (the ambient three-warning
  tail).
- Persona rebuild + stage_span measure + host verify +
  comm recompute:
  kernel/logs/rev-w25-ppoll/{pack-rerun.txt,
  stage-span-measure.txt, host-verify.txt,
  comm-recompute.txt}.
- US-ASCII: all authored files scan zero non-ASCII bytes.

Expected-red pins this lane adds:
`defect_C_w25pp_rev1_stage_span_under_armed`,
`defect_n_w25pp_rev2_ns_precision_bound`,
`defect_n_w25pp_rev3_sicode_latch_unbound` -- all asserting
the FIXED states above, red until the corrective lane lands
them.

## Corrective addendum (corr-w25-ppoll)

Closed lane-side by `corr/w25-ppoll` (PR
`corr-w25-ppoll: x3` base `wave1/integration`); the
stage_span provenance heal lands in the loader's own
re-aim chain on `init/src/loader.rs` and the persona
verdict binds land on the declared fix sites in
`tools/linux-guest/src/w25-ppoll-init.c` -- the defect
pins assert the FIXED states verbatim and flip green on
that branch. Zero kernel/src, shared, libveridian,
vmm_smoke, or pm bytes were touched; the `init` delta is
exactly the stage_span mega-line (+0 lines, the census
arm holds) and the `tools` delta is confined to the
slp/pst/msk/psm verdict+emit sites; this review doc's
findings stand verbatim (this section is append-only).
The lane's own re-derivations reproduce and extend this
review's measurements: `bc69d2079` rebuilds
bit-identical to this review's recorded `a99584b3`
(139+16+11 = demand 183) on the corr box, and the
healed persona re-run under the same host strace
harness decodes every door -- ppoll=8, pselect6=5,
setitimer=3, three SIGALRM deliveries all
si_code=SI_KERNEL, the 60.5/65.25ms Timeout asks
verbatim, ERESTARTNOHAND -> -1 EINTR -- and parks in
pause(), proving the new binds hold on a real kernel.
One extension beyond this review's window: the
w25-fadvise union clause ahead of the heal carried the
same stale-measure class one wave later -- its recorded
139/183 was the pre-ppoll-union measure while the
fadvise merge's own census lines grew merged LOAD1
0x8b000 -> 0x8c000 -- so the true `5ce472e30` union ELF
re-measure is 167 PT_LOAD pages (140+16+11) = demand
184, sha `fa505229..a1`, and the armed literal re-aims
`limit: 4071` -> 4072 inside the heal clause
(`3888 + 184 = 4072 <= 4072` holds exactly).

| id | status | closure |
|----|--------|---------|
| F-W25PP-REV-1 | CLOSED | the clause records the true merged-tip measure verbatim (166 PT_LOAD pages (139+16+11) = demand 183, sha `a99584b3..f82b4`), the falsified contiguous `merged-tip ELF sha256 0cc0094f..` literal is broken with the sha retained verbatim relabeled LANE-HEAD, and the armed literal covers the real union demand at the corr tip (`limit: 4071` -> 4072 for demand 184) |
| F-W25PP-REV-2 | CLOSED | the slp/pst legs emit ` elus=` (us-resolution elapsed) and bind `elus >= 60500`/`elus >= 65250` against the asked value's us form; the over-claiming `would answer early` gloss is withdrawn |
| F-W25PP-REV-3 | CLOSED | `v_msk` binds `w25pp_f_code == W25PP_SI_KERNEL` and `v_psm` binds the same latch on its own emitted ` code=` field (a second ` code=` emit site) |

Defect pins: `defect_C_w25pp_rev1_stage_span_under_armed`,
`defect_n_w25pp_rev2_ns_precision_bound`,
`defect_n_w25pp_rev3_sicode_latch_unbound` in
`kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs` -- all
three green on the corr branch (paired base-vs-head
suite comm, verbatim under `kernel/logs/corr-w25-ppoll/`).
