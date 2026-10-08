# CORR-W25-MEMFD-SECRET -- corrective leg closing the remaining rev-w25-memfd-secret findings

Lane: `corr/w25-memfd-secret` off `origin/wave1/integration`
tip `6ea32d958` (the review merged at `66cf1cbcd` and the
integrator healed F-1/F-2 before the tip, so no fuse was
needed). Review: `docs/tracku/reviews/w25-memfd-secret.md`
(verdict REVISE -- 1C/3m/2nn). The four
`defect_F_w25ms_rev{1..4}_*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_memfd_secret.rs`
assert the corrected states; the closures land with zero
edits to the review pin file, zero edits to the review
doc's findings (an append-only `## Corrective addendum
(corr-w25-memfd-secret)` section closes the report), and
zero kernel/src/shared/libveridian/pm/vmm_smoke/init/src
bytes.

## F-W25MS-REV-1 [C] + F-2 [m] -- already closed integrator-side

F-1 (the loader clause's lane-tip transposition) and F-2
(the ROWS trio mis-seat) were healed by the integrator
before this lane branched: the ms clause records the
merged-tip truth (192 PT_LOAD (162+18+12) = demand 211,
sha256 `0f0f9445..`, breach inherited from the fv union +
third-diet heal), the pin's demand literal re-anchors to
208, and the `| w25-memfd-secret |` / `| w25-memfd-secret-
rev |` pair sits after the complete seal trio. Verified
green at `6ea32d958` -- not re-done here.

## F-W25MS-REV-3 [m] -- MAP_PRIVATE -EINVAL claimed, never measured in the committed set

The claim was TRUE (the review's own probe measured it on
the same kernel) but no committed evidence recorded the
measurement. CLOSED by measuring: the corr evidence probe
`kernel/logs/corr-w25-memfd-secret/mmap-private-probe.c`
calls `memfd_secret(0)` (lands fd 3), then
`mmap(NULL, 4096, PROT_READ|PROT_WRITE, MAP_PRIVATE, 3, 0)`
-- strace-verbatim `= -1 EINVAL` -- then the MAP_SHARED
sibling, which lands. Probe stdout + strace committed
beside it; the `host-probe.log` corr addendum records the
verdict + strace line verbatim. The four claim surfaces
(lane doc intro, TRACK-U impl row, uart.h:36, init.c:469)
stay verbatim -- they are now backed by committed evidence.

## F-W25MS-REV-4 [m] -- "held to 22B" vs measured +32B

The `.rodata` section delta between the diet tip
`c224467a2` (sha `65bf9c78..`) and the lane tip
`ef6a6314b` (sha `ca59466b..`) measures +32B (`0x10fe0 ->
0x11000`), with ~19B identifiable new string literals
(` ms=` / ` ft=` / `done`+`:` over the shared `w25ms `
arm/banner and the pooled `[vmm_smoke] `/`cnt `/` mm=`/
` ch=` forms). CLOSED: every surface that recorded the
misstated figure now records the measured delta -- the
lane doc fence disclosure, the impl pin `//!` header, the
impl sidecar, and the TRACK-U impl row.

## F-W25MS-REV-5 [nn] -- committed strace filtered; fstat nr 5 never traced

The committed `dry-run.strace` was captured under a
`-e trace=` list that named `newfstatat` (nr 262) but not
`fstat` (nr 5), so the persona's fst/szn/cl2/dbl verdicts
stood on dry-run.out alone. CLOSED by regeneration: the
persona was rebuilt with the documented dry patch
(`w25_com1_raw` -> `dup2(1,300)` once + `w25_write(300,...)`)
and re-run on the same 6.8.0-1061-aws kernel under the raw
envelope `sudo -n strace -f -o dry-run.strace timeout 15
unshare --fork --pid --mount-proc ./init` -- strace outside
the unshare. The 431-line unfiltered capture replaces the
committed file in place: all four `fstat(3, ...)` calls are
in the trace (size 0 / size 4660 / -EBADF on the closed fd
/ fresh-inode size 0), plus 7 `memfd_secret(` calls, the
`+++ killed by SIGBUS +++` child death, and 37 `write(300,)`
mark emits matching dry-run.out's 37 lines. Receipt:
`kernel/logs/corr-w25-memfd-secret/strace-regen.txt`;
re-run stdout: `dry-run-rerun.out`.

## F-W25MS-REV-6 [nn] -- envelope shorthand, carrier vintage, negation convention

Three record nits, all healed:

- The `unshare -Urn` shorthand glossed the envelope the
  evidence actually ran under: `sudo -n unshare --fork
  --pid --mount-proc` (bare -Urn leaves the persona on host
  pids -- `ini` would answer ok=0, so the recorded runs
  cannot have used it; the shorthand was a record defect).
  The real envelope is now recorded on every lane-owned
  surface: host-probe.log (header + probe-run line + the
  corr addendum), the lane doc, the impl pin header, the
  impl sidecar, the init.c header comment, and the TRACK-U
  impl row.
- The carrier log vintage: `carrier-release.host-smp1-
  m768.log` predates the fv union graft -- it is the
  lane-tip carrier wire (34/34 marks + the done ordering),
  not a merged-tree re-run; this is now stated plainly in
  the review addendum.
- The `.strace` extension sat outside the negation
  convention: `.gitignore` now carries
  `!kernel/logs/w25-memfd-secret/**/*.strace` plus the full
  corr-dir family (`*.log`/`*.txt`/`*.strace`/`*.out`/`*.c`).

## Verdict of the corrective pass

All four remaining findings closed on the merged tree;
F-1/F-2 verified already-green at base. Paired suite
(baseline `6ea32d958` vs head) + the r_rev_w25_memfd_secret
defect flips + abi-freeze recorded in
`kernel/logs/solo-integration/corr-w25-memfd-secret.cmd.txt`
with verbatim tails under `kernel/logs/corr-w25-memfd-secret/`.
