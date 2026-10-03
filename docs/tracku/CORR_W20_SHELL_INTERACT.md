# CORR-W20 Shell Interact -- corrective leg

Lane `corr-w20-shell-interact` (corr/w20-shell-interact off
origin/wave1/integration @7e345cc36, the tip carrying the
review's merge) closing all five findings of the hostile
review `rev-w20-shell-interact`
(`kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md`,
verdict REVISE 0c/0M/2m/3n, merged via PR #280). Zero edits to
the review pin file
(`kernel/tests/r01a-host/src/r_rev_w20_shell_interact.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
narration corrections on the impl lane's own report
machinery: `docs/tracku/W20_SHELL_INTERACT.md` and the impl
sidecar `kernel/logs/solo-integration/w20-shell-interact.cmd.txt`.
Zero `kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes --
F1 asks only that the doc stop attributing to the tracer
coverage it does not have; the gate itself is untouched.

No corrective carrier re-run is owed: all five findings are
narration defects. The reviewed canonical log at
`kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log`
stays byte-identical -- the frozen review pins verify it
verbatim (sha256 `b13921ed6b47bc66...`, 101,499 lines).

## Finding -> fix map

**F-W20SI-REV-1 (m) -- the uwr tracer's coverage is bounded;
the doc claimed it wasn't.** The gate is re-parsed out of
`vmm_smoke/src/linux_leg.rs`: `off != 0 && w20_ier_log < 48`.
The committed log is re-counted -- zero `w20 uwr off=0` lines
(the DLAB-steered DLL divisor class is invisible; the visible
trace brackets the divisor pair with the `LCR 0x83` set and
`LCR 0x13` clear and nothing between), exactly 48 traced
writes, `ier=48` saturated. The pfprobe markers at
47950/49321/53131/54205/55163/56187 are re-derived as
post-5568 port writes. The doc now names both bounds, names
the continued post-5568 port traffic, and anchors the
zero-engagement claim on the measured fields `armed=0`
(the latched `IER.RDAI` model bit), `scq=0 script=0/52`, and
the `urd` read census -- the "prints every"/"zero UART
register activity of any kind"/"zero port writes" phrases are
gone.

**F-W20SI-REV-2 (m) -- /dev/kmsg "sharpest single datum"
inverted.** The mechanism is re-derived from source: the
run's CMDLINE carries `loglevel=3` and the init script's
banner is a plain-text `echo ... > /dev/kmsg` with no
printk-level prefix, so it lands at
`default_message_loglevel` (4) and is console-filtered even
on a healthy binding -- the silence is mechanically expected
and discriminates nothing. The doc now names /dev/console +
/dev/ttyS0 silence taken with `armed=0` the discriminating
datum and marks the kmsg leg no-signal under this CMDLINE;
the "sharpest" claim is gone.

**F-W20SI-REV-3 (n) -- uncommitted-run evidence cited
verbatim.** The committed exits are re-parsed off the
canonical log: `w18 new nr=59` reads `@exit=6398` at line
46245 and `w18 new nr=1` reads `dx=0x3c` (60 bytes) at
`@exit=6482`, line 46672 -- the doc cites those values. The
rngprobe claim is marked this lane's uncommitted run 2 in the
doc and the impl sidecar, and both surfaces name the
committed w19 run's `pfprobe begin` at line 247798 (re-derived
after `rngprobe end` at 246696, ~82% through the same 300s
window).

**F-W20SI-REV-4 (n) -- sidecar "+7 gained" was
branch-head-accurate.** The two named pins
(`r_rev_w16_nohz_broadcast::zero_production_bytes`,
`r_rev_w16_unsafe_docs::bookkeeping`) are re-derived as
head-relative off their own sources -- each computes
`git merge-base HEAD origin/wave1/integration`, so they are
red on a lane branch head and green on the merged tip. The
sidecar now labels the +7 gained set branch-head-accurate in
both places it appears and names the merged-tip literal set
+5.

**F-W20SI-REV-5 (n) -- citation-precision cluster.** Each
cite is re-read off the committed log and tightened: line
45498 carries the `vec=0xe` format without `cpl` (the first
`v=0xe ... cpl=3` line is 45518) -- the doc now cites both
correctly; the sidecar's "zero post-boot THR emission" is
gone -- the pfprobe markers are post-boot port writes, and
the silence is scoped post-`pfprobe continued`; "all 1713
printk bytes" now reads "1713 guest bytes" with the ~200
raw-ioperm pfprobe bytes named; "203 rtc-seconds of live
churn afterward" is scoped to `rtc_seconds=203` as the
whole-run census total.

## Discipline kept

- Zero `kernel/src`, `shared/`, `vmm_smoke/`, `init/`,
  `tools/` bytes; the tracer gate is untouched.
- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum (marked
  `corr (w20-shell-interact):`).
- The frozen canonical logs are untouched; the frozen review
  pins keep verifying them verbatim.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` -- serial
  suite; this lane's 7 pins green, all five
  `defect_*_w20si_rev*` flipped green; paired FAILED-name
  diff vs the base worktree verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched).
- `rustfmt --check` on the pin file (own file only;
  lib.rs/mod-declaring files never formatted).
- US-ASCII on authored bytes.
