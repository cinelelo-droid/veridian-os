# CORR-W24 GUEST-TICK -- corrective leg

Lane `corr-w24-guest-tick` (corr/w24-guest-tick off
origin/wave1/integration @6e2183013, the tip carrying the
review's merge) closing all four findings of the hostile
review `rev-w24-guest-tick`
(`docs/reviews/REVIEW-W24-GUEST-TICK.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes.

Three closures are corrected claims in the impl lane doc
(`docs/tracku/W24_GUEST_TICK.md`); F-W24GT-REV-4 replaces
the two authored em-dash bytes with `--` in
`kernel/tests/r01a-host/src/r_w10_guest_tick.rs` and in
`vmm_smoke/src/boot/consumer.rs` -- the declared test
domain, and the review put the consumer.rs span explicitly
in scope ("FIXED: `--` in both spans"). Zero
`kernel/src`/`shared`/`init`/`tools` bytes.

No corrective carrier re-run is owed: every finding is a
committed-evidence narration slip or an authored-byte
slip -- the committed canonical carrier
(`kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log`)
stays the runtime evidence under the frozen pins. Each
fix's obligation is re-derived host-side by
`r_corr_w24_guest_tick.rs`: the print-budget distribution
is recomputed on BOTH committed carriers, the two-door arm
census is re-counted off the log, the armed-park census
trio and the leg's armed branch are re-read, and the
corrected spans are asserted byte-exact.

## Finding -> fix map

**F-W24GT-REV-1 (m) -- the delivery-distance claim now
names the measured shape.** The old bullet claimed the
deliveries land "6-to-7000+ log lines (hundreds-to-
thousands of VM exits) after their arm, versus ~1 exit
under the removed anchor" -- falsified twice over by the
committed bytes. Re-derived: `w23_inj_trace` emits under a
shared `*logged < 64` budget (linux_leg.rs:1567, "a cap,
not per class"), and this run spends it on the first 59
due commits + 4 refl + 1 interleave-truncated line = 64
total; the arm-to-printed-inj distance is min=6 /
median=6 / p90=184 / max=7398 log lines -- byte-identical
on the PRE-FIX w24-virtio-rng carrier -- and ~1-2 exits in
exit space on both models. The bullet now names the
budget artifact, drops the exit-distance contrast, and
names the real discriminator: real-time ordering via
tickprobe plus the suite's semantic pin (a far-future arm
never firing inside 16 ticks). Re-derived in
`corr_rev1_print_budget_artifact_named`.

**F-W24GT-REV-2 (n) -- the second WRMSR door is named.**
Re-derived off the carrier: 25,310 `VM-exit reason=0x20
qual=0x0` arms at `rip=0xffffffff813d17a0` plus exactly
five at `rip=0xffffffff812d391d` (:26711/:26726/:26740/
:34147/:34162) -- the run's first five arms, the earliest
clockevent programs before 0x813d17a0 takes over at
:34182. The bullet now states the split honestly:
25310/25315 at the dominant door plus the five early
second-door arms; "all at the same rip" is gone.
Re-derived in `corr_rev2_second_door_named` (both rip
censuses re-counted and the five alt-door arms asserted to
precede the first main-door arm).

**F-W24GT-REV-3 (n) -- the `apolls=0` gloss names the
unexercised path.** Re-derived: `w24_apolls += 1` lives
inside the park loop's `deadline_armed()` branch
(linux_leg.rs:12841-12842) and the committed censuses read
`apolls=0` + `wake=0` (w23 done) + `wake_deliveries=0`
(w15 done) -- the park loop never observed an armed
deadline at all this run; the guest's armed waits resolved
through the serviced-exit `due` door. The bullet now says
exactly that -- the ~1 s grace bound is wired but
unexercised -- instead of attributing a delivery-vs-grace
timing property the counter does not measure. Re-derived
in `corr_rev3_armed_park_unexercised_named`.

**F-W24GT-REV-4 (n) -- the authored em-dash bytes are
`--`.** "root-cause -- see docs/tracku/W24_GUEST_TICK."
in `r_w10_guest_tick.rs` and "// TSC-deadline -- one-shot
comparator on the" in `consumer.rs`. Both diffs are
single-line (the pre-existing em-dashes elsewhere in those
files are untouched, captured-era authored bytes outside
this finding). Re-derived in
`corr_rev4_authored_bytes_ascii` (corrected spans present,
em-dash forms absent, the merge-base..HEAD file diffs
asserted to be exactly one removed + one added line each).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_guest_tick.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- The defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`tools` production
  bytes; the only code touch is the mandated comment byte
  in `vmm_smoke/src/boot/consumer.rs` (the review put the
  span in scope).
- US-ASCII on every authored/corrected surface (the
  em-dash finding itself is the byte-class repair).
- No `.gitignore` change -- this lane authors no log
  files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the four `defect_*_w24gt_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero
  kernel/src, zero shared/ touch).
- `cargo check -p vmm_smoke --target
  x86_64-unknown-none` -- clean (a comment byte cannot
  change the build, but the gate runs anyway).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; consumer.rs is NOT rustfmt-normalized
  (the file carries pre-existing drift; the lane's only
  hunk is one comment line inside existing style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The four defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- `r_rev_w24_guest_tick::impl_scope_and_zero_rev_production_bytes`
  -- the frozen review pin asserting zero vmm_smoke bytes
  in `f0dd1563e..HEAD` goes red by design: this lane's
  mandated F-4 fix touches `vmm_smoke/src/boot/
  consumer.rs`. Classified, not chased (the review itself
  named the span).
- Head-relative self-purity pins on prior lanes reading
  this lane's vmm_smoke/docs/tracku edits as a production
  touch of their own frozen scope (`zero_production_bytes`
  / `zero_unowned_production_bytes` / `bookkeeping`
  classes) -- classify per the frozen predicates, never
  chase.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses,
  `successor_admits`-class last-row/last-mod pins on other
  lanes) -- integrator-owned, re-aimed at the next fuse.
