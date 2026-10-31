# CORR-W25 EXIT-FREEZE -- corrective leg

Lane `corr-w25-exit-freeze` (corr/w25-exit-freeze off
origin/wave1/integration @4743cfa20, the tip carrying the
review's merge) closing the six findings of the hostile review
`rev-w25-exit-freeze`
(`docs/reviews/REVIEW-W25-EXIT-FREEZE.md`, verdict REVISE --
0c/1M/1m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs`) and zero
edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes. Zero
`kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`/`tools`
bytes: every finding is a claim-surface defect.

No corrective carrier re-run is owed: all six findings are
wording, census, or mechanism-naming defects on the lane doc,
the impl sidecar, and the TRACK-U impl row -- the committed
carriers (`kernel/logs/w25-exit-freeze/carrier-release.
{prefix,postfix}.host-smp1-m768.log`, the w24 source carrier)
and the merged `kernel/src/sched/scheduler.rs` stay the
evidence, and each fix is re-derived host-side by
`r_corr_w25_exit_freeze.rs` (the bail re-arm re-anchored in the
merged source, the :24495 silence bound re-counted, the prefix
exit census and the 42x FIRE census recomputed live off the
committed log bytes, the w24 frozen triple re-read at its real
line numbers).

## Finding -> fix map

**F-W25EF-REV-1 (M) -- the named timer-death mechanism
contradicts the merged code.** Doc (:127-136), sidecar, and
TRACK-U row all claimed `timer_tick`'s contended
`CORE_QUEUES[cpu].try_lock()` bail leaves "the next tick ...
never armed -- the sched clock and the timer IRQ die together".
As merged (scheduler.rs:2315-2336) the bail branch DOES re-arm:
`TimerImpl::set_oneshot(10)` under "otherwise the scheduler on
this core will permanently halt!". CLOSED on all three
surfaces: a single contended tick now correctly costs only the
`local_ticks` advance + the deadline-driven
`schedule_next_timer` (the tick chain stays alive on a 10 us
retry), and the freeze is scoped to a SUSTAINED contention
streak -- every retry still contending, e.g. `CORE_QUEUES` held
long-term by a wedged in-flight syscall (the 10 us IRQ-bail
storm is itself the ~100% host + zero-exits signature).
Re-derived in `corr_rev1_bail_rearm_named` (the merged re-arm
re-anchored; all three surfaces re-read for `set_oneshot` +
`SUSTAINED` and free of the single-bail claims).

**F-W25EF-REV-2 (m) -- the postfix carrier does not
demonstrate a surviving sentinel.** Every watchdog-side line in
the postfix log ends at :24495 (last `IPC_TIMEOUT_LAPSED`,
sched `now=8.984s`); the single `w25 alive` (:12635) is
byte-interleaved and never lands the exits count; the
rewritten watchdog still strands on the blocking
`CORE_QUEUES[cpu].lock()` in `yield_now` (:2588) and
`arm_ipc_timeout` (:2806) under a queue-held wedge, and under
dead ticks a yielded watchdog is never re-picked. CLOSED: the
lane doc's run section now names the :24495 bound, the
interleaved `w25 alive`, and reads zero-stall past :24495 as
dual-read (a healthy silent bound vs an absent sentinel are
byte-identical); the flat claims ("the bound stayed silent
because nothing wedged", "the detector cannot die with its
patient again", the unqualified "a yield can never strand",
the TRACK-U row's "can no longer be killed") are replaced by
the bounded guarantee -- the fix removes the deadline-lapse
death class only. The impl sidecar carries the same honest
scope under its POSTFIX section. Re-derived in
`corr_rev2_sentinel_silence_scoped` (53 LAPSED ending :24495
and the single `w25 alive` re-anchored; both blocking-lock
sites re-read; all surfaces re-read for the honest scope).

**F-W25EF-REV-3 (n) -- "This lane reproduces it on the
verbatim release carrier".** The prefix carrier ran 1,202,637
lines to a clean `exiting; teardown`; the only live-caught
freeze is the monitor-equipped run on the lane-local mislink
trigger. CLOSED: the verdict paragraph now reads "instruments
the verbatim release carrier" with the nondeterministic scope
inline. Re-derived in `corr_rev3_instruments_not_reproduces`
(the clean completion re-anchored; the claim absent).

**F-W25EF-REV-4 (n) -- "~200,030 VM exits" prefix census.**
The committed prefix log carries 218,429 `VM-exit reason`
lines and its last `w25 enter` marker reads 218,368; 200,030
matches no countable subset. CLOSED: doc (:277) and sidecar
(:74) cite the true count. Re-derived in
`corr_rev4_true_prefix_census` (the census recomputed live off
the committed bytes; the true count present on both surfaces).

**F-W25EF-REV-5 (n) -- "43 fires".** `IPC_TIMEOUT_FIRED idx=8`
is 42x in the w24 carrier and 42x in the prefix carrier.
CLOSED: the doc's three sites (:121 "43 fires", :229 "43
`IPC_TIMEOUT_FIRED`", :290 "42-43x") and the sidecar's "fires
43 times :22752-:24619" now read 42 verbatim, and the prefix
window is corrected to :12751-:24619. Re-derived in
`corr_rev5_forty_two_fires` (42x on both carriers recomputed
live; the window edges land on FIRE lines).

**F-W25EF-REV-6 (n) -- w24 tail numbering off by 2.** The doc
numbered the frozen tail :607133-:607135; the real triple is
:607131 `VM-exit reason=0x1e qual=0x3f80000 rip=0x401667 ->
stop` -> :607132 `VM-entry returned status=0x0` -> :607133
`CPUID VMX` (the file's last line). CLOSED: the doc's numbered
tail cites the real line numbers. Re-derived in
`corr_rev6_real_tail_numbering` (the triple re-anchored at its
real numbers; the off-by-two citations absent).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_exit_freeze.rs` and zero edits to the review doc's
  findings -- the corrective addendum is append-only.
- The six defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`/
  `tools` production bytes -- the declared [DECISAO]-grade
  STOP is kept; every fix is on claim surfaces (docs, sidecar
  text, TRACK-U row text).
- No corrective carrier re-run owed -- no runtime bytes moved;
  the committed carriers stay the evidence.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable: `!kernel/logs/corr-w25-exit-freeze/
  **/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25ef_rev{1..6}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-exit-freeze/`.
- `bash tools/check-abi-freeze.sh` -- FAIL `lost marker:
  ee1cbf3a`, PRE-EXISTING and base-identical (audit-30's
  deaf14cb5 healed the stray `||||||| ee1cbf3a` row out of
  ABI-FREEZE-1.0.md section-13 but the manifest was never
  re-baked; the gated regen refuses absent a naming section-13
  amendment). Integrator-owned, listed not chased -- the
  same classification every lane since audit-30 records.
- `vmm_smoke` build not owed -- `vmm_smoke/src` untouched
  (linux_leg carries zero lane bytes).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The six defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`
  and `r_w24_http_complete`-class hard last-decl asserts)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/tracku/TRACK-U/lib.rs/kernel-tests/logs edits
  as a touch inside their frozen scopes
  (`zero_(unowned)_production_bytes` /
  `review_bookkeeping` / `lane_scope_is_evidence_only`
  classes) -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
