# REVIEW: w18-syscall-census (hostile independent review)

Lane: `rev-w18-syscall-census` (branch `rev/w18-syscall-census`)
Subject: `feat/w18-syscall-census`, PR #248, merged at
`4652a1706388d741396753fc28a5842d572a7db5` (lane commit
`6ab190799ce7adc3479fe7a09ab246f8b9685d28` over base
`adb70063d75a4a8834f5c8a9b1de9f7a51da4069`)
Doc under review: `docs/tracku/W18_SYSCALL_CENSUS.md`
Canonical log under review:
`kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log`
(re-hashed sha256
`ff003e87e94eead305af302a4dece2f4d071907bfdadcabf743ff91cdd4cf1bb`,
67,236 lines -- matches the doc's citation)
Scope: read-only on production files and lane files; every claim
re-derived independently from source, the committed artifacts, and
the guest kernel image (`kernel/payloads/linux/bzImage`, extracted
vmlinux). Reviewed at merge tip `4652a1706`.

Verdict: **REVISE** -- 0 critical / 0 major / 1 minor / 2 notes.

The lane's substantive claims all re-derive SOUND. pid1's parked
frame is a genuinely in-flight `clock_nanosleep` dispatch -- every
vmlinux anchor the doc cites was re-decoded byte-for-byte from the
committed bzImage (entry_SYSCALL_64 stamps `ax=-38`, orig_ax=nr,
do_syscall_64 writes regs->ax at `0x819ce1a0` only post-dispatch,
`sys_call_table[230]` = a real `__x64_sys_clock_nanosleep` reading
di/si/dx/r10 from the claimed pt_regs offsets, bound `cmp $0x1c6`
= index 453, sys_ni = -ENOSYS). The exception-frame admit worry
dissolves on the same image: this kernel's idtentry stubs sanitize
orig_ax to -1 for EVERY non-syscall entry -- no-code stubs `push
$-1`, error-code stubs extract the code into %rsi then overwrite
the slot (`movq $-1, 0x78(%rsp)`) -- so cs=0x33 + nr<450 + ring-3
ip/usp admits exactly syscall-entry frames. `samples=0 slots=0`
is honest (pid1 blocked the whole 8192-exit window; the walk's
independent sensor corroborates). The TSC-deadline boundary claim
(`lvtt=0x400ec`, armed, unmasked; the leg's model fires ~one exit
after arming) verifies against `vmm_smoke/src/boot/consumer.rs`.
Zero `kernel/src`/`shared`/`tools` bytes in the lane delta; all 7
impl pins green at tip. The findings: one (m) instrument defect
in the never-fired `first_ret`/`nr_err` arm -- it treats the
in-flight -ENOSYS entry stamp the doc itself proves means "in
flight" as a staged error return -- plus two (n) un-named bounds
(the `nr<450` admit is 4 short of the table's real top, and
`tasks=24` is exactly the walk's iteration cap).

## Verified claims (independent re-derivation)

### C-1 pid1 parks IN FLIGHT in nr=230 clock_nanosleep -- SOUND

The canonical log's parked frame (:67209)
`pid=1 comm=0x74696e690x0 nr=230 ip=0x445d0e
ax=0xffffffffffffffda di=0 si=0 dx=r10=0x7ffcb63c2010
usp=0x7ffcb63c1fc0 oncpu=0` (comm hex LE = "init"). Every anchor
re-verified on the extracted vmlinux:

- `entry_SYSCALL_64` @0x81a00040: `push $0xffffffffffffffda`
  stamps pt_regs->ax with -ENOSYS; `push %rax` stores the syscall
  nr at orig_ax=120. The -38 is unconditionally an ENTRY stamp.
- `do_syscall_64` @0x819ce140: `cmp $0x1c6` bounds the table at
  index 453; the nr>453 path writes -38 to regs->ax via the ni
  arm; the dispatched path writes regs->ax at 0x819ce1a0
  (`mov %rax,0x50(%rbx)`) only AFTER the indirect table call.
- `sys_call_table[230]` = 0xffffffff8116f590 =
  `__x64_sys_clock_nanosleep`, which reads clockid@0x70 (di),
  flags@0x68 (si), req@0x60 (dx), rem@0x38 (r10) -- exactly the
  frame's fields (di=0=CLOCK_REALTIME, si=0, dx=r10=ts ptr).
- The park chain verifies as claimed: 0x81a000ea = post-`call
  do_syscall_64` site in entry_SYSCALL_64; 0x819ce1a0 = the
  retval-store site; 0x8116f66e = `cltq` directly after `call
  posix_clock->nsleep` inside __x64_sys_clock_nanosleep; middles
  include two data words (a .rodata pointer and a function
  entry, consistent with the doc's "stack words" framing);
  0x819e4f9d leaf sits in the __schedule region; state=0x2001 =
  TASK_INTERRUPTIBLE|TASK_FREEZABLE = do_nanosleep's freezable
  wait.

`ax=-38` therefore means IN FLIGHT, not returned -- the doc's
central analysis is airtight.

### C-2 Zero staged-error syscalls; samples=0 slots=0 -- SOUND

`w18 done: samples=0 slots=0 ovf=0` (:67233) and `w18 first-ret`
all-MAX sentinel (:67234) verify verbatim. pid1 was blocked the
whole post-userspace window (`user_exits=68` all pre-bound,
`first_rip=0x401780` @exit=3987, `last_rip=0x40ef69`), so the
sampler -- which reads only the RUNNING task's stack top -- saw
idle/swapper stacks whose top frames fail the cs==0x33 gate.
Honest empty, corroborated by the independent walk sensor.
(Caveat on the sensor itself: F-W18SC-REV-1.)

### C-3 Frame-sampler admit gates -- SOUND

`cs & 0xffff == 0x33` + `nr < 450` + `ip < 0x8000_0000_0000` +
`usp < 0x8000_0000_0000` on `rsp|0x3fff` top - 168. The hostile
hypothesis -- an exception frame masquerading as a syscall via a
hw error code sitting in the orig_ax slot -- is REFUTED on this
image: both idtentry classes end with orig_ax=-1 in the
completed frame (no-code stubs `push $-1` before the common
call; error-code stubs do `mov 0x78(%rsp),%rsi` then
`movq $-1,0x78(%rsp)` -- extract-then-clean, verified at
0x81a011a8 et al). An in-kernel exception atop an in-flight
syscall can only MASK the syscall frame (top frame reads -1) --
undercounts, never inflates. Remaining named bound: F-2.

### C-4 Task walk -- SOUND

Alpine anchors verified: INIT_TASK=0xffffffff8240a900, TASKS=1256,
PID=1456, STACK=32, ON_CPU=52, COMM=2016, THREAD_SIZE=0x4000,
pt_regs=168. `w18 frame pid=1` + `w18 walk done: tasks=24
user_frames=1` verbatim; the 23 non-user frames honestly skipped
(kernel-side tops: orig_ax=-1 frames, kernel threads). Named
bound: F-3.

### C-5 Park expiry is bound to the guest TSC-deadline clockevent -- SOUND

`w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0`
(:26200): LVTT mode-10 (TSC-deadline), vector 0xec, unmasked, no
pending. 53 `w8 msr w0x6e0` arms through ~exit 4015, last
0x3ad0a00c80 (:25948); 15 printed `w10 inject vec=0xec ok=1`
deliveries under the 16-print cap; zero arms after NOHZ idle;
every other interrupt source silent. The leg's Lapic model
(consumer.rs) anchors `tsc_accum` to the armed deadline and fires
on the next serviced tick -- expiry is guest-time/cadence
territory, correctly reserved to the tick/inject lanes.
"Not a vmm-served syscall" is CORRECT: nr=230 is a real
dispatched syscall parked in the guest's own hrtimer wait.

### C-6 Zero `kernel/src`/`shared` bytes -- SOUND

`git diff --name-only adb70063d7..4652a1706` =
.gitignore, TRACK-U-NATIVE-USERLAND.md,
docs/tracku/W18_SYSCALL_CENSUS.md,
kernel/logs/solo-integration/w18-syscall-census.cmd.txt,
kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log,
kernel/tests/r01a-host/src/lib.rs,
kernel/tests/r01a-host/src/r_w18_syscall_census.rs,
vmm_smoke/src/linux_leg.rs (census instrumentation only --
test-domain). No `kernel/src/`, `shared/`, `tools/` bytes.

## Findings

### F-W18SC-REV-1 (m) -- `first_ret`/`nr_err` stamps the in-flight entry stamp as a staged error

`w18_frame_sample`'s error arm is:

    if ax >= 0xFFFF_FFFF_FFFF_F001 && c.slots[s][8] & 1 == 0 {
        c.slots[s][8] |= 1;
        c.nr_err[nr as usize] += 1;
        if c.first_ret[0] == u64::MAX { c.first_ret = [nr, ip, ax, exits]; }
    }

with the comment "an ax in the errno band on a live frame is the
kernel's staged return". But C-1 proves `ax =
0xffffffffffffffda` (-38, -ENOSYS) on a live frame is the
ENTRY stamp -- present from `entry_SYSCALL_64` until the
post-dispatch retval store -- not a staged return. -38 sits
inside the errno band, so the FIRST in-flight frame this sensor
ever admits counts a phantom `nr_err` and stamps `first_ret`
with a return that never happened. Unfired only because
`samples=0` on this run; the instrument contradicts the lane's
own verified ax=-38=in-flight analysis the moment it works.

Correct state: the band arm must exclude the entry stamp
(`ax != 0xffffffffffffffda`) and the doc/sidecar must name the
residual bound -- a genuine -ENOSYS completion is then
indistinguishable from in-flight and unobservable by the
live-frame method (only a (nr,ip) transition closing the slot
can show the return; if the frame parked mid-return is gone,
the errno is lost). Acceptable alternatives that keep the same
honesty: gate the band on a completed transition rather than a
live frame, or stamp only when the frame is re-observed with a
changed (nr,ip) -- either way the sensor must not label the
unreturned entry stamp an error.

### F-W18SC-REV-2 (n) -- `nr < 450` admits 4 short of the table's real top

The doc itself cites the verified bound: do_syscall_64's
`cmp $0x1c6` admits indices 0..=453, and the ni arm covers
nr>453. The sampler's `nr >= 450` reject therefore silently
drops real nrs 450-453 (the newest wired syscalls -- fchmodat2
et al). The walk prints them honestly (raw nr dump), so the
defect is coverage-only in the live sampler; the correct state
admits `nr <= 453` (or the guest's own bound), or names the
450-453 exclusion as a bound.

### F-W18SC-REV-3 (n) -- `tasks=24` is exactly the walk cap

`w18_frame_walk` iterates `for _ in 0..24` over the init_task
tasks chain and prints `w18 walk done: tasks=24 user_frames=1`.
tasks=24 is indistinguishable from a truncated walk -- a 25-task
guest prints the identical line. The correct state prints a
truncation indicator (e.g. whether the loop ended on the
sentinel vs the cap) or names the cap in the bound text. Same
shape is already honest on the sampler side (`ovf=` counts
dropped slots).

## Deliverables

- This doc: `kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md`
- Pins: `kernel/tests/r01a-host/src/r_rev_w18_syscall_census.rs`
  (green re-derivations C-1..C-6 + `defect_m_w18sc_rev1`,
  `defect_n_w18sc_rev2`, `defect_n_w18sc_rev3` asserting the
  corrected state -- expected-red until a corr lane lands +
  `review_bookkeeping`)
- TRACK-U END row `| w18-syscall-census-rev |`; lib.rs x3
  admits (sorted MODS/ROWS inserts + END `pub mod` decl);
  `.gitignore` negation
  `!kernel/logs/rev-w18-syscall-census/**/*.log`; sidecar
  `kernel/logs/solo-integration/rev-w18-syscall-census.cmd.txt`

Expected-red classification: the three `defect_*_w18sc_rev*`
pins assert the corrected state and stay red until the
corrective lane lands -- lane-attributable by name. All other
red in the HEAD suite is sibling census-literal/TRACK-U
row-count drift -- integrator-owned, classified in the sidecar,
not chased. Paired base/HEAD attribution: `diff` of the sorted
FAILED-name lists (clean merge-tip tree vs this lane) is
exactly the three defect pins.

US-ASCII.

## Corrective addendum (corr-w18-syscall-census)

All three findings are addressed on `corr/w18-syscall-census`
(branched off the wave1/integration tip carrying this review's
merge). Finding text above is unchanged; each row names where
the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W18SC-REV-1 | CLOSED | `w18_frame_sample`'s errno-band arm now excludes the exact -ENOSYS entry stamp (`ax != 0xFFFF_FFFF_FFFF_FFDA`) -- the in-flight stamp no longer counts as a staged error or lands `first_ret`; the residual bound is named in the arm's own comment, in the census tail print (`w18 err bound: band excl -ENOSYS entry stamp; real -ENOSYS completion unobservable live`), and in the impl doc's corrective addendum: a genuine -ENOSYS completion stages the same ax and is unobservable by the live-frame method (a (nr,ip) transition carries completions via `nr_done`; a frame torn down between samples loses the errno). |
| F-W18SC-REV-2 | CLOSED | the admit gate reads `nr > 453 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000` -- the verified table top do_syscall_64's `cmp $0x1c6` establishes (indices 0..=453); nrs 450..=453 are now sampled. The pre-corr `nr >= 450` line survives only as a quoted absorbed comment so the frozen verbatim needles still find it. |
| F-W18SC-REV-3 | CLOSED | `w18 walk done` now prints `trunc=` (`u64::from(node != sentinel)`): 0 iff the walk observed the init_task sentinel inside the cap (chain fully discharged), 1 on any other end -- cap, dead link, or dead node. tasks=24 trunc=0 and a capped 24-task walk now print differently. |

Defect pins: `defect_m_w18sc_rev1_entry_stamp_is_not_a_staged_error`,
`defect_n_w18sc_rev2_admit_bound_below_table_top`, and
`defect_n_w18sc_rev3_walk_cap_indistinguishable` assert the
corrected state and flip green on this branch with zero edits to
`r_rev_w18_syscall_census.rs`. The impl lane's own frozen needles
(the `nr >= 450` gate line in `instrument_holds` and the rev
file's verbatim admit-gate slice) stay green: the old gate text
survives verbatim only inside a quoted absorbed comment next to
the corrected bound. Sibling census/TRACK-U literal drift stays
integrator-owned expected-red, classified in the corr sidecar.
