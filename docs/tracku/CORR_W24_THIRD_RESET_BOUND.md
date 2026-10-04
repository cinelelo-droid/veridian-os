# CORR-W24 THIRD-RESET-BOUND -- corrective leg

Lane `corr-w24-third-reset-bound` (corr/w24-third-reset-bound
off `origin/wave1/integration` @`8d8fa8db1`, the tip carrying
both review merges) closing all five findings of the hostile
review `rev-w24-third-reset-bound`
(`docs/reviews/REVIEW-W24-THIRD-RESET-BOUND.md`, verdict SOUND
-- 0c/0M/2m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_third_reset_bound.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum) -- the five defect pins flip green via
real fixes. Two machinery fixes live in the declared test
domain (`vmm_smoke/src/linux_leg.rs`); three are record
corrections (the carrier cmd.txt regeneration +
`docs/tracku/W24_THIRD_RESET_BOUND.md` attribution and
census marking). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`tools` bytes.

No corrective carrier re-run is owed: F-2 hardens an arm of
the stale-delivery belt the canonical run never exercised
(zero `w24 dlvry`/`w24 dexc` prints on the committed
carrier -- the defect is latent, and its closure is a
host-side re-derivation on the exit-kind enumeration), F-3
relables a marker's generation field, and F-1/F-4/F-5 are
record corrections; the committed carrier stays the runtime
evidence under the frozen pins.

## Finding -> fix map

**F-W24TR-REV-1 (m) -- the committed carrier cmd.txt attested
a DIFFERENT run.** The committed record was a `/tmp/w24-run2`
leftover (recorded sha `eb1983c3...` + run2 esp/ovmf
fingerprints) sitting beside run5's log
(`b81135bb...`); run5's own record was never committed, so
the canonical log carried no invocation record. The review's
FIXED clause: "the committed cmd.txt's recorded sha equals
the committed log's live sha AND its command fingerprints
the run-root the sidecar names (or the sidecar is corrected
to name the attested root)." The lane adopts the
corr-w13-guest-oom precedent: the record is regenerated
honestly -- `iter1_log_sha256=` now pairs the committed
log's live sha `b81135bb...`, `command=` fingerprints
`/tmp/w24-run5/esp` + `/tmp/w24-run5/ovmf/OVMF_VARS-w3lgr2.fd`
(the run-root the lane sidecar's RUNNER names verbatim),
`iter1_terminal_marker=observed` matches the committed log's
completed `w4 run done:`/`w17r done:` tail
(`marker_misses=0`, `exit_status=0`), and every field the
live session never recorded (wall-clock start/end, load_avg)
is declared `-- bound:` -- not fabricated. A leading `#`
comment block names the regeneration and what it replaces.
Re-derived live in `corr_rev1_cmd_attests_committed_log`
(fields re-parsed, sha recomputed, fingerprint and
consistency cross-checked).

**F-W24TR-REV-2 (m) -- the streak's progress-reset exit set
was incomplete.** The arm cleared `w24_dlv_streak` only on
`VCPU_RUN_EXIT_IO | MSR | UNKNOWN` -- three kinds -- while
CPUID, EPT_VIOLATION, NPF, NESTED_PAGING_FAILURE,
INVALID_INSTRUCTION and DEBUG are equally guest
instruction-boundary progress that left the streak alive: a
delivered-then-refault loop whose only progress exits were
unmonitored kinds (e.g. an MMIO touch surfacing as
EPT_VIOLATION -- the comment's "pio/mmio/msr" even cited an
MMIO kind the ABI does not carry) could promote wrongly.
Latent -- post-commit + CPL0 + rip<1MiB guards bounded it
and the belt never fired in evidence -- but a real gap in
lane-new machinery. The review's FIXED clause: "the reset
arm enumerates every instruction-boundary exit kind (or a
named census proves the gap cannot promote)." The arm now
enumerates all nine progress kinds, the pinned three-kind
prefix preserved verbatim; the comment is rewritten to name
the real set and explains MMIO arrives as EPT/NPF. The
non-progress set is unchanged by design: EXCEPTION refaults
(the streak's own coin), SHUTDOWN teardowns, HALT/PAUSE
parks, EXTERNAL_INTERRUPT deliveries, and the leg's own
KICK/TIMER wakeups. Two missing ABI imports
(`VCPU_RUN_EXIT_NESTED_PAGING_FAILURE`, `VCPU_RUN_EXIT_DEBUG`)
join the leg's use list. Re-derived live in
`corr_rev2_reset_enumerates_every_progress_exit` (the arm
window re-parsed kind-by-kind, the ABI's own const table
re-read, the non-progress kinds asserted absent).

**F-W24TR-REV-3 (n) -- `w24 door fed gen=` printed the
clamped `w21_phase`, not the boot generation.** The phase-2
door script is `b""` by design, so generation 3's (vacuous)
feed labeled itself `gen=2` -- disagreeing with the sibling
`w24 s17 fed` marker on the same boot and leaving the doc's
per-gen census naming three of the log's four prints. The
review's FIXED clause: "print the true generation
(`w17r_commit`, as the sibling `w24 s17 fed` marker already
does) or document all four." The marker now prints
`w17r_commit` -- gens 0-2 still read `gen=0/1/2` and the
vacuous gen-3 feed now honestly reads `gen=3`, agreeing
with its `w24 s17 fed gen=3` sibling. Re-derived live in
`corr_rev3_door_fed_prints_generation` (the marker window
re-read, sibling parity asserted, the clamp shape intact).

**F-W24TR-REV-4 (n) -- the lane doc's paired attribution was
stale.** It read "562 failures; head: 572" -- the dirty-tree
figure -- while the committed sidecar's own committed-state
pairing is 562->570 and the doc named 8 of +10. The review's
FIXED clause: "the stale head count corrected or removed."
The doc now reads `head: 570` with the dirty-tree figure's
provenance named; the newly-red set names all +8. Re-derived
live in `corr_rev4_attribution_committed_state`.

**F-W24TR-REV-5 (n) -- the starvation census was unverifiable
from committed bytes.** Section 3's numbers (rx_in=583
drained, pid58 `dd` in `st=0x102` bio-wait, exits
53480/53477 across two identical runs) came from pre-fix
re-runs never committed -- honest "surfaced while
re-running" framing, but nothing under `kernel/logs/`
evidenced them. The review's FIXED clause: "a committed
artifact evidencing the starved runs, or the doc explicitly
marks the census as not-committed observation." The doc's
section-3 opening now marks the census explicitly as
observation from those pre-fix re-runs, not committed
evidence (the lane log dir holds the canonical post-fix
pair only). Re-derived live in
`corr_rev5_starvation_marked_not_committed`.

## Discipline kept

- Zero edits to the review pin file
  (`r_rev_w24_third_reset_bound.rs`) and zero edits to the
  review doc's findings -- the `## Corrective addendum
  (corr-w24-third-reset-bound)` section is append-only at
  file END; `corr_scope_zero_production_bytes` re-derives
  both on the live tree (`git show` byte-prefix +
  zero-diff).
- The pinned three-kind prefix
  `VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN`
  survives verbatim inside the extended arm, the `w24 door
  fed gen=` print prefix is byte-identical, and no sibling
  needle was stolen -- every frozen pin the review cut green
  stays green on its own text.
- US-ASCII on every authored file.
- stage_span discipline: the vmm_smoke ELF's PT_LOAD page
  count is identical pre/post fix (83 -> 83 on the same
  toolchain/target), so the loader's `stage_span` needs no
  re-aim this lane (zero init bytes anyway).
- Expected-red classes stay integrator-owned and are
  classified in the sidecar, not chased.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/
  Cargo.toml --lib` -- paired base-vs-HEAD FAILED diff (comm
  on sorted FAILED names, never totals): own 8 pins green +
  the five `defect_*_w24tr_rev*` pins flip green; the
  expected-red classes are named in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  PASS (release build too; PT_LOAD demand unchanged 83 -> 83).
- `rustfmt` on the authored pin file only (production files
  are hand-wrapped and carry pre-existing rustfmt drift --
  own hunks kept conform via diff-against-formatted-copy).
- US-ASCII on `r_corr_w24_third_reset_bound.rs`, this doc,
  the review doc, the lane doc/sidecar, the regenerated
  carrier record, and the lane sidecar.
