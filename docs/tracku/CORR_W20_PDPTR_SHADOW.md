# CORR-W20 PDPTR Shadow -- corrective leg

Lane `corr-w20-pdptr-shadow` (corr/w20-pdptr-shadow off
origin/wave1/integration @d4e33ac60, the tip carrying the
review's merge `0cec8e385` and the corr-w20-shell-interact
merge) closing all three findings of the hostile review
`rev-w20-pdptr-shadow`
(`kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md`,
verdict REVISE 0c/0M/1m/2n, merged via PR #281). Zero edits
to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w20_pdptr_shadow.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
narration corrections on the pdptr-shadow lane's own
surfaces: `docs/tracku/W20_PDPTR_SHADOW.md` and the rl
legend comment in `kernel/src/arch/x86_64/vmxrun.rs` (the
lone production-surface touch; comment text only, zero
behavioral change -- F-W20PS-REV-2's corrected state names
"code comment + doc").

No corrective carrier re-run is owed: all three findings are
narration defects. The reviewed canonical logs at
`kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log`
(sha256 `9b98f686db1cf3ff`, 133,270 lines) and
`kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log`
(sha256 `e528939f70a44c0f`, 48,243 lines) stay
byte-identical -- the frozen review pins verify them
verbatim.

## Finding -> fix map

**F-W20PS-REV-1 (m) -- the per-boot PAE-entry count was
wrong.** The committed probe census is re-counted live:
exactly three `w20 pdptr n=` events over the run's three
boots -- the initial boot plus the two `w17r reset commit`
generations (`w17r done` is an end-of-run tally, not
per-boot; `gen=2` counts committed reset generations, so
per-boot events = 3 / (1 + 2) = 1). The third triple hits
`w19 bound: triple past reset door` and ends the run. The
doc now counts one PAE-active entry per boot (one per wedge
cycle) and names the three-boot scope; the self-contradicting
count is gone.

**F-W20PS-REV-2 (n) -- rl=2 was named read-miss-only.** The
rl assignment is re-parsed out of `vmxrun.rs`: the
`else { rl = 2; }` arm records the PDPT read miss, and
`rl = if wr.is_ok() { 1 } else { 2 };` records rl=2 on a
failed chained vmwrite -- where an earlier field may already
have been refreshed, leaving a partial (mixed) write that
self-heals on the next entry because `sh != frv`
re-triggers the refresh. The code comment and the doc now
name both causes; "keep the prior fields" is scoped to the
read-miss arm. (The review's "pin text" phrase resolves to
these two surfaces -- the impl pin file never named rl=2;
it pins the rl=0/rl=1 log lines only.)

**F-W20PS-REV-3 (n) -- the reqs=0 consequence was
unstated.** Re-derived from the committed logs: the probe
run's `w17r done` reads `reqs=2 ... commit=2 ... gen=2`,
the fixed run's reads `reqs=0 ... commit=0`. The door's
triple stimulus was the defect's own symptom (stale-legal
shadow -> wrong-physical walk -> #PF -> cascade -> triple),
so with the entry check honest no reset request ever
arrives -- the w19 reset-door evidence chain retires by
design on this path. The doc now states it: door machinery
unchanged, still fires for any legal-path reset; the drop
is the intended outcome, not a regression.

## Discipline kept

- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum (marked
  `corr (w20-pdptr-shadow):`).
- The only production-surface edit is the rl legend comment
  in `kernel/src/arch/x86_64/vmxrun.rs` -- comment text
  only, zero behavioral change. Consequence: the review
  file's own head-relative self-purity pin
  (`r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`,
  which asserts `origin/wave1/integration..HEAD` carries
  zero kernel/src bytes for the rev lane's head) flips red
  on this lane -- integrator-owned class, classified in the
  sidecar, not chased; kernel_loc census-literal drift is
  the same sanctioned class.
- The frozen canonical logs are untouched; the frozen review
  pins keep verifying them verbatim.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` -- serial
  suite; this lane's 5 pins green, all three
  `defect_*_w20ps_rev*` flipped green; paired FAILED-name
  diff vs the base worktree verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched; comment-only kernel/src edit).
- `rustfmt --check` on the pin file (own file only;
  lib.rs/mod-declaring files never formatted).
- US-ASCII on authored bytes.
