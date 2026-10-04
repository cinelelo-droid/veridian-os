# CORR-W24 HTTP-COMPLETE -- corrective leg

Lane `corr-w24-http-complete` (corr/w24-http-complete off
origin/wave1/integration @8f0f68d42, the tip carrying the
review's merge) closing the lone finding of the hostile review
`rev-w24-http-complete`
(`docs/reviews/REVIEW-W24-HTTP-COMPLETE.md`, verdict SOUND --
0c/0M/0m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pin flips green via a real
fix. F-W24HC-REV-1 is a record correction on the impl lane
doc's own verdict (`docs/tracku/W24_HTTP_COMPLETE.md`). Zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/`vmm_smoke`
bytes.

No corrective carrier re-run is owed: the finding cites bound
prints already on the committed carrier -- the review itself
re-derived `w15 post-userspace bound: 8192 kernel exits` at
:334282 and `w18 err bound:` at :334411 off
`kernel/logs/w24-http-complete/carrier-release.
host-smp1-m768.log` -- so the committed carrier stays the
runtime evidence under the frozen pins. The fix's obligation
is re-derived host-side by `r_corr_w24_http_complete.rs`: the
bound lines re-parsed off the carrier in print order (the
post-userspace bound before `w18 err bound:` before the
terminal `exiting; teardown via SYS_PROCESS_EXIT` marker),
the lane sidecar's own bound naming re-read, and the
corrected verdict section re-read for the bound's verbatim
name and the dropped denial.

## Finding -> fix map

**F-W24HC-REV-1 (n) -- the verdict names the bound that
fired.** `docs/tracku/W24_HTTP_COMPLETE.md`'s verdict ended
the run "at its terminal marker `[vmm_smoke] exiting;
teardown via SYS_PROCESS_EXIT` (no bound tripped)" -- but the
committed carrier carries `[vmm_smoke] w15 post-userspace
bound: 8192 kernel exits, last user rip=0x403bb2` at :334282
(the designed end-state bound: pid1 parked in `pause()`, the
park-churn kernel-exit count reaching 8192 is what gates the
teardown) and `[vmm_smoke] w18 err bound: band excl -ENOSYS
entry stamp; ...` at :334411, before the terminal marker at
:334414. The lane's own sidecar already named the truth
verbatim -- "the `w15 post-userspace bound: 8192 kernel
exits` tripped while pid1 sat parked in `pause()` -- the
designed end-state bound". The verdict now reads "the run
ends on the designed `w15 post-userspace bound: 8192 kernel
exits` end-state teardown bound (the `w18 err bound:`
teardown print follows) before its terminal marker
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`" -- the
bound that fired named verbatim, the no-bound denial gone
from the whole doc. Re-derived live in
`corr_rev1_verdict_names_fired_bound` (the carrier's bound
lines re-asserted in print order, the parked-rip field
re-checked, the sidecar's naming re-read, and the verdict
section asserted to carry the verbatim bound name with
`no bound tripped` absent doc-wide).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_http_complete.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The defect pin asserts the corrected state and flips green
  by a real fix, not by re-aiming the assertion.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only touch outside
  lane bookkeeping is the lane doc's verdict text.
- The mechanism was never in doubt -- the review is SOUND;
  this lane corrects the record, not the machinery.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24hc_rev1_bound_denial_fired` flips green
  on the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The defect pin was red at base by design and flips green on
  this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
