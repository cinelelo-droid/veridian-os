# REVIEW: w25-fd-notify (hostile re-derivation)

Lane under review: `w25-fd-notify` (`feat/w25-fd-notify`),
merged into `wave1/integration` at `3cd7bd761` (PR #418; merge
parents `f1f5cf8ad` main-side + `7f3ddec1e` lane-side). The
integrator heals folded into the merge commit itself:
`init/src/loader.rs` stage_span `limit: 4029 -> 4030` (FEATURED
union re-measure 125 PT_LOAD pages, demand 142), the loader arm
`5_231 -> 5_238`, and pin-literal re-aims in `defect_m_am32_1`,
`r_w25_unix_socket`, and `r_w25_fd_notify`. Review base is the
merge tip `3cd7bd761`; this lane is `rev/w25-fd-notify`.

Review doc convention: every substantive claim in the impl
doc (`docs/tracku/W25_FD_NOTIFY.md`), the TRACK-U `|
w25-fd-notify |` row (:1223), the impl sidecar
(`kernel/logs/solo-integration/w25-fd-notify.cmd.txt`), and the
impl pin (`kernel/tests/r01a-host/src/r_w25_fd_notify.rs`) was
re-derived against the committed carrier
`kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log`
(95,599 lines, sha256
`34eabcab0651804b23df447d341f5c616521a3f29d5f427e525718f80ee54725`)
and the merged sources. Evidence extractions:
`kernel/logs/rev-w25-fd-notify/`.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

The lane's evidence is genuine: every stage mark is on the
carrier verbatim, in order, exactly once; the mechanism each
mark claims is the real one in the merged persona code; the
leg's census recounts the raw marks exactly; and the production
scope is exactly the declared five files. No fabrication, no
impossible evidence, no asserted-false mechanism.

One material record defect: the doc, the TRACK-U row, and the
impl pin docstring all narrate the poll stage as `30ms
one-shot -> poll(5000)`, omitting the SECOND `timerfd_settime`
-- a fresh 500ms one-shot the persona re-arms adjacent to the
call (init.c, `it_value.tv_nsec = 500000000`), because the 30ms
arm expired inside the emit gap between marks. The carrier's
`pol rc=1 ev=1 ela=2287` measured that 500ms arm (~4.6x
wall-clock dilation against the timer wheel), not the 30ms arm
a reader of the docs would infer (~76x). The persona's own
comment and the impl sidecar disclose the re-arm; the three
record surfaces do not.

Three n-class imprecisions: the impl sidecar glosses `sbk` as
"the semaphore fd's storeback check" (it is the
rt_sigprocmask SIG_BLOCK stage's mark); the w25-fd-uart.h nr
comment calls `timerfd_settime` nr 284 (the define is the
correct 286; 284 is eventfd's nr); and the impl pin's
stage_span assertion cites the live `limit: 4030` beside the
predecessor heal's `124 PT_LOAD`/`demand 141` (the 4030 heal's
own numbers are 125/142).

A. Carrier identity + teardown -- SOUND
---------------------------------------

`.cmd.txt` record: `iter1_terminal_marker=observed`,
`iter1_log_sha256=34eabcab...a54725`, `marker_misses=0`,
`exit_status=0`. The log itself closes
`[vmm_smoke] w25fd done: tcr=1 tst=1 pol=1 twt=1 tpr=1 efd=1
acc=1 sem=1 sct=1 sbk=1 ins=1 sfd=1 kil=1 srd=1 sdr=1 dlv=0`
:95591, then `exiting; teardown via SYS_PROCESS_EXIT` :95599.
95,599 lines, all persona emits on `[guest] veridian-ldd
guest:`.

B. Mark chain verbatim + wire order -- SOUND
--------------------------------------------

All sixteen stage marks + the `all` aggregate print exactly
once, byte-identical, in this order (line numbers are the
carrier's own):

    init pid=1 ppid=0 :32971 -> tcr fd=3 rc=1 :33853 ->
    tst rc=1 :34624 -> pol rc=1 ev=1 ela=2287 ok=1 :36100 ->
    twt n=8 exp=1 ok=1 :37092 -> tpr exp=3 ok=1 :38017 ->
    efd fd=4 rc=1 :38899 -> acc v=12 dr=-11 ok=1 :39935 ->
    sem fd=5 rc=1 :40816 -> sct r1=1 r2=1 r3=1 dr=-11 ok=1
    :42072 -> sbk rc=1 :42844 -> ins rc=1 :43615 ->
    sfd fd=6 rc=1 :44497 -> kil rc=1 :45268 ->
    srd n=128 sig=10 pid=1 code=0 ok=1 :46612 ->
    sdr rc=-11 ok=1 :47538 -> all ... dlv=0 ok=1 :50423 ->
    w25fd done census :95591.

Zero `w25fd dlv` emits anywhere in the 95,599 lines (the
handler never ran); zero ` fail` marks on the eight
abort-capable stages.

C. Timerfd claims -- SOUND mechanism, m-class narration gap
-----------------------------------------------------------

Re-derived from `tools/linux-guest/src/w25-fd-init.c`:

- `timerfd_create(CLOCK_MONOTONIC, NONBLOCK|CLOEXEC)` -> `tcr
  fd=3`. Correct nr on the door (`W25_SYS_timerfd_create 283`).
- 30ms one-shot arm (`it_value.tv_nsec = 30000000`) -> `tst`.
- **The carrier's `pol` measured a SECOND settime, not the 30ms
  arm**: init.c re-arms `it_value.tv_nsec = 500000000`
  adjacent to `w25_poll(&pfd, 1, 5000)`, bracketed by
  `clock_gettime(CLOCK_MONOTONIC)`. The code's own comment
  states why: "The 30ms arm above expires inside the emit gap
  between the marks ... so the leg re-arms a fresh 500ms
  one-shot adjacent to the call". `pol_ok` demands `rc==1 &&
  revents & POLLIN && ela >= 1` -- a real timed wait, not an
  asserted one. `ela=2287` is consistent with the 500ms arm at
  ~4.6x dilation; it is NOT consistent with a live 30ms arm
  (that would need ~76x dilation to reach 2287ms, and
  `twt n=8 exp=1` confirms the earlier arm had long expired --
  eight bytes, exactly one expiry).
- 20ms periodic (`it_interval = it_value = 20000000`) +
  `nanosleep(0, 55000000)` -> `exp=3 >= 2` on the first read.
  `n=8` bytes of the u64 counter each read. SOUND.

Finding F-W25FD-REV-1 (m) is this section's record gap: the
mechanism is sound and honestly commented; the doc/row/pin
narration omits the arm the headline wait actually measured.

D. Eventfd claims -- SOUND
--------------------------

- Accumulate: `eventfd2(0, NONBLOCK|CLOEXEC)` -> `efd fd=4`;
  writes `u64v = 5` then `u64v = 7`; one read returns 12
  (`acc v=12`); second read on the emptied NONBLOCK fd is
  `-EAGAIN` (`dr=-11`). Matches the kernel's counter semantics
  verbatim.
- Semaphore: `eventfd2(0, EFD_SEMAPHORE|NONBLOCK|CLOEXEC)` ->
  `sem fd=5`; write 3; three reads return 1 each
  (`r1=1 r2=1 r3=1`) -- one unit per read, never the whole --
  then `dr=-11`. SOUND.

E. Signalfd claims -- SOUND
---------------------------

- `rt_sigprocmask(SIG_BLOCK, {USR1})` -> `sbk rc=1`. The signal
  is blocked before arming, so signalfd (not a handler) can
  own the delivery.
- `rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER)` -> `ins
  rc=1`: a real handler IS installed -- required because pid 1
  is SIGNAL_UNKILLABLE and the kernel drops SIG_DFL signals
  for init; an un-handled blocked SIGUSR1 would never be
  queueable. The restorer trampoline is a real `movq $15;
  syscall` (rt_sigreturn). The handler's emit is `w25fd dlv
  sig=`; it never prints -- `dlv=0` on both `all` and the
  census.
- `signalfd4(-1, mask, sizemask=8, NONBLOCK|CLOEXEC)` -> `sfd
  fd=6`: the wrapper passes `(fd, mask, 8, flags)` in the
  kernel's sizemask-before-flags arg order (nr 289).
- `kill(getpid(), USR1)` -> `kil rc=1`; `srd n=128 sig=10
  pid=1 code=0` -- one 128-byte signalfd_siginfo, decoded at
  the doc'd offsets (ssi_signo@si32[0]=10,
  ssi_code@si32[2]=SI_USER 0, ssi_pid@si32[3]=self=1); `sdr
  rc=-11` drains the emptied fd. SOUND.

F. Census machinery -- SOUND
----------------------------

`vmm_smoke/src/linux_leg.rs`: 16 `w25fd_*` counters, the
THR-line arm scanning each stage's mark with `fail`-mark
exclusions on the eight abort-capable stages, and the
tail-flush mirror scanning `uart.line(uart.pending())` (the
unterminated tail only -- no double count of completed lines).
One `w25fd done:` print site (:19061), outside cfg gates.
Recount: each raw stage mark occurs exactly once, matching the
census's 1-valued fields; `dlv=0` matches the zero `w25fd dlv`
emits. The `all` aggregate's fields match the stage marks'
fields one-for-one.

G. Impl scope + heals -- SOUND
------------------------------

First-parent production delta `f1f5cf8ad -> 3cd7bd761`:
exactly `init/src/loader.rs` (the healed stage_span, now
`limit: 4030` with the `125 PT_LOAD`/`demand 142` provenance
comment), `tools/linux-guest/src/w25-fd-init.c`,
`tools/linux-guest/src/w25-fd-uart.h`,
`tools/linux-guest/pack-w25-fd-initramfs.sh`, and
`vmm_smoke/src/linux_leg.rs`. Zero `kernel/src`, `shared`, or
`libveridian` bytes. The loader arm reads `5_238`. This rev
lane authored zero production bytes.

Findings
--------

- **F-W25FD-REV-1 (m) -- the record omits the arm the
  headline wait measured.** `docs/tracku/W25_FD_NOTIFY.md`
  (:39-48), the TRACK-U `| w25-fd-notify |` row, and the
  r_w25_fd_notify pin docstring (:20-30) all narrate
  `timerfd_settime` 30ms one-shot -> `poll(5000)`. The poll
  actually consumed the second `timerfd_settime` -- the 500ms
  re-arm at init.c :226-230 (`it_value.tv_nsec = 500000000`),
  disclosed in the persona's own comment (:216-225) and in the
  impl sidecar (:59-62) but on none of the three record
  surfaces. A reader reproduces the wrong dilation arithmetic
  (~76x) and the wrong causal chain for the lane's headline
  claim. FIXED: every carrying surface names the 500ms
  re-arm. Pin `defect_m_w25fd_rev1_poll_rearm_undisclosed`.
- **F-W25FD-REV-2 (n) -- `sbk` gloss mislabels the stage.**
  Impl sidecar :77: "sbk = the semaphore fd's storeback check
  rc=1." The mark is emitted by `w25_rt_sigprocmask(
  W25_SIG_BLOCK, &mask, ...)` (init.c :372-374) -- the
  signal-mask block stage. The semaphore fd's own marks are
  `sem` (fd=5 create) and `sct` (the counting reads). FIXED:
  the gloss names the mask-block stage. Pin
  `defect_n_w25fd_rev2_sbk_gloss`.
- **F-W25FD-REV-3 (n) -- wrong nr in the uart.h comment.**
  `tools/linux-guest/src/w25-fd-uart.h` :16 lists
  `sys_timerfd_settime(fd, flags, new, old) nr 284`; on
  x86_64 timerfd_settime is 286 (284 is eventfd's nr). The
  define at :64 is correct (`W25_SYS_timerfd_settime 286`), so
  only the comment misleads. FIXED: `nr 286`. Pin
  `defect_n_w25fd_rev3_uart_settime_nr`.
- **F-W25FD-REV-4 (n) -- the impl pin mixes heals.** The
  r_w25_fd_notify stage_span assertion (:474-484) asserts the
  live `limit: 4030` beside the predecessor heal's literals
  `124 PT_LOAD` and `demand 141` (the unix-socket heal's
  numbers); the 4030 heal's own literals in the loader comment
  chain are `125 PT_LOAD`/`demand 142`. The pin stays green
  only because the comment chain preserves stale literals.
  FIXED: cite the live heal's own numbers. Pin
  `defect_n_w25fd_rev4_stage_span_pin_literals`.

Checked-and-waived (hunted, not charged)
----------------------------------------

- `twt n=8 exp=1` -- the first timerfd read returns 8 bytes /
  one expiry: consistent with the 30ms arm having expired once
  during the emit gap and the count never accumulating (the
  500ms re-arm resets `ctx->ticks`-equivalent state; the
  periodic arm supersedes it). Not a stale-read concern.
- `pol ela=2287` vs `poll(5000)` bound -- ~4.6x dilation on
  the 500ms arm, well inside the bound. Honest timing.
- `srd code=0` -- SI_USER=0 for a `kill()` origin: correct,
  not a sign of a synthetic record.
- `ins` installing a handler that never runs -- required by
  pid 1 SIGNAL_UNKILLABLE semantics for queueability; verified
  in code comments and dlv=0.
- The `w25fd dlv` census arm counting a mark that never
  emits -- legitimate zero-valued census field, matches
  `dlv=0`.
- The TRACK-U impl row's `5_218 -> 5_231` and `4028 -> 4029`
  record the lane's own on-branch re-aims; the post-merge
  5_238/4030 are the integrator heals inside the merge commit
  -- the row is accurate as a record of the lane commit.
- All `.cmd.txt` records match their committed logs byte-for-
  byte on sha256 (fd-notify: `34eabcab...a54725`).
- `timerfd_gettime` (nr 287) is defined but carries no wrapper
  and is never called -- disclosed as an unused define; the
  doc's syscall list mentions it only in the nr table.

Expected-red defect pins
------------------------

`kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs` lands:

- `defect_m_w25fd_rev1_poll_rearm_undisclosed`
- `defect_n_w25fd_rev2_sbk_gloss`
- `defect_n_w25fd_rev3_uart_settime_nr`
- `defect_n_w25fd_rev4_stage_span_pin_literals`

Each re-anchors the buggy shape first (so the pin cannot go
green by drift) and then asserts the FIXED state; all stay red
until a `corr/w25-fd-notify` lane heals the impl surfaces.

Gates: paired base-vs-head `--lib` suite (FAILED-name comm
diff: the only additions are the four defect_* pins) +
`bash tools/check-abi-freeze.sh` + `cargo check --lib` +
rustfmt + US-ASCII -- verbatim tails in
`kernel/logs/solo-integration/rev-w25-fd-notify.cmd.txt`.


## Corrective addendum (corr-w25-fd-notify)

All four findings are addressed on `corr/w25-fd-notify`
(branched off `1ca319e96`, the `wave1/integration` tip that
is this review's own merge). Finding text above is
unchanged; the rows name where each correction landed.
F-REV-1 is a claim-text correction across the three record
surfaces (lane doc + TRACK-U impl row + impl pin docstring);
F-REV-2 is claim-text on the impl sidecar; F-REV-3 is a
comment correction on the lane-local door
(`tools/linux-guest/src/w25-fd-uart.h`); F-REV-4 is the
sanctioned impl-pin literal fix
(`kernel/tests/r01a-host/src/r_w25_fd_notify.rs` cites the
live 4030 heal's own numbers). No corrective carrier re-run
is owed: every fix is record-text or a pin-literal citation,
so the emitted wire bytes on every exercised path are
unchanged and the committed carrier stays the runtime
evidence under the frozen pins. Zero `kernel/src`/`shared`/
`init`/`libveridian` bytes and zero `vmm_smoke` bytes.

| id | status | closure |
| --- | --- | --- |
| F-W25FD-REV-1 | CLOSED | `docs/tracku/W25_FD_NOTIFY.md`, the TRACK-U `| w25-fd-notify |` row, and the r_w25_fd_notify docstring all now name the second `timerfd_settime` -- the fresh 500ms one-shot re-armed adjacent to `poll(5000)` (`it_value.tv_nsec = 500000000`) that `pol`'s `ela=2287` actually measured (the 30ms `tst` arm expired inside the emit gap between the marks). Re-derived in `corr_rev1_record_names_500ms_rearm` (init.c re-arm precedes the poll call bracketed by `clock_gettime`, the carrier mark re-read verbatim, and all three record surfaces re-read naming the arm; the impl sidecar's own disclosure verified intact). |
| F-W25FD-REV-2 | CLOSED | The impl sidecar's `sbk =` gloss now names the `rt_sigprocmask(SIG_BLOCK, {USR1})` mask-block stage (the semaphore fd's own stages remain `sem`/`sct`). Re-derived in `corr_rev2_sbk_gloss_names_mask_block` (init.c emit adjacency to the SIG_BLOCK call + the earlier semaphore section + the carrier `w25fd sbk rc=1` mark re-read + the corrected gloss). |
| F-W25FD-REV-3 | CLOSED | The `w25-fd-uart.h` nr comment now carries `nr 286`, matching the `W25_SYS_timerfd_settime 286` define below it (284 is eventfd's nr). Re-derived in `corr_rev3_uart_settime_nr_consistent` (the comment's `nr <N>` and the define's value parsed and asserted equal at 286). |
| F-W25FD-REV-4 | CLOSED | The impl pin's `stage_span_reaimed` now cites the live 4030 heal's own literals -- `125 PT_LOAD pages (101+13+11)` / `demand 142` -- instead of the predecessor unix-socket heal's 124/141 (which survives only as honest provenance in the earlier loader comment blocks). Re-derived in `corr_rev4_pin_cites_live_heal_literals` (the live heal's literals re-read from `init/src/loader.rs`, the impl pin's citation asserted). |

Defect pins: `defect_m_w25fd_rev1_poll_rearm_undisclosed`,
`defect_n_w25fd_rev2_sbk_gloss`,
`defect_n_w25fd_rev3_uart_settime_nr`, and
`defect_n_w25fd_rev4_stage_span_pin_literals` assert the
corrected states; all four flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs`.
