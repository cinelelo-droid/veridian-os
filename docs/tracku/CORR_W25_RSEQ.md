# CORR-W25-RSEQ -- corrective leg of `review/w25-rseq`

Branch `corr/w25-rseq` off `origin/wave1/integration` tip
`39d200e79` -- the tip carrying this review's own merge (`cc060b11e`)
plus the integrator census heal, so no fuse was needed; the review
verdict is REVISE -- 0C/0M/0m/4nn (`docs/tracku/reviews/w25-rseq.md`).
All four findings are record-surface mechanism mislabels; nothing in
the measured contract was falsified (the wire verdicts -- the child's
len-64 register `g64=0`, the `reg rc=0` door, `usg rc=-1`, the `cpu`
readback -- stand verbatim on the committed carrier
`kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log`). The defect
pins (`defect_n_w25rq_rev*` in
`kernel/tests/r01a-host/src/r_rev_w25_rseq.rs`) stand VERBATIM and flip
green by the real fixes below; the review doc's findings stand verbatim
and close via the append-only `## Corrective addendum (corr-w25-rseq)`
section.

## Findings closed

### F-W25RQ-REV-1 (nn) -- CLOSED: `__alignof__(*rseq)`=8 named as the len!=32 floor

`w25-rseq-init.c` (:97-98), `w25-rseq-uart.h` (:40-41), and
`kernel/logs/w25-rseq/host-probe.log` (:9-11) all recorded the register
gate as "len!=32 needs 32-align AND len >= offsetof(end)=28". Upstream
v6.6 `kernel/rseq.c` :417-419 requires only `__alignof__(*rseq)`=8
alignment for len!=32 (plus len>=offsetof(end)=28); the 32-alignment
necessity exists only for len==32. The review's independent host probe
disclosed the wrinkle for accuracy: the 6.8.0-1061-aws Ubuntu host DOES
return -EINVAL for len64 at +8/+16/+24 -- that tree requires 32-align
for len!=32 too, a third kernel-tree divergence the record did not
note; the measured guest (Alpine 6.6.14-0-virt carrying upstream
rseq.c -- its deferred-EFAULT `nul rc=0` wire-proves upstream
semantics) needs only 8-align. The wire verdicts were always honest:
the child's len-64 register `g64=0` rode a 32-aligned slot and would
have passed either gate.

Fix: init.c + uart.h + the probe log header now record
`__alignof__(*rseq)`=8 as the len!=32 alignment floor (+ len>=28) and
attribute the stricter 32-align-for-!=32 gate to the Ubuntu host tree.
Both falsified literals are gone from all three defect-scanned
surfaces; the honest len==32 32-align gate stands untouched.

### F-W25RQ-REV-2 (nn) -- CLOSED: `config RSEQ bool ... if EXPERT; default y` + COND_SYSCALL

`w25-rseq-init.c` (:100-102) recorded "CONFIG_RSEQ is def_bool under
x86's HAVE_RSEQ -- there is no config byte that can absent the door".
Upstream v6.6 `init/Kconfig` :1761-1764 is `config RSEQ bool "Enable
rseq() system call" if EXPERT; default y; depends on HAVE_RSEQ` -- a
real bool config option (visible under CONFIG_EXPERT, defaulting y) --
and `kernel/sys_ni.c` :375 `COND_SYSCALL(rseq)` provides the -ENOSYS
fallback when n. The door CAN be compiled out; the wire's `reg rc=0`
proves it was enabled in THIS build (which is what the evidence needs),
but the def_bool mechanism claim was falsified twice over.

Fix: the init.c comment now names the real config form (`config RSEQ
bool ... if EXPERT; default y` under HAVE_RSEQ) and the
COND_SYSCALL(rseq) -ENOSYS fallback, and scopes the wire's proof to
this build. Both falsified literals are gone.

### F-W25RQ-REV-3 (nn) -- CLOSED: the man page's verbatim EPERM entry cited

`docs/tracku/W25_RSEQ.md` (:125), `w25-rseq-init.c` (:54-55 stage gloss
+ :386-387 door comment), and the impl pin's `//` comment (:532-533)
all claimed the rseq(2) man page understates the unregister sig check's
errno or groups it under EINVAL. The man page's ERRORS section
documents `EPERM -- The sig argument does not match the sig received
on registration` verbatim for the unregister door -- it neither
understates usg's errno nor groups it under EINVAL. The review
disclosed the nuance for accuracy: EPERM does fire on a door the man
page genuinely omits (the already-registered wrong-sig re-register,
rseq.c :379, host-probe epr=-1) -- but the record attached the claim to
usg, the door the man page covers exactly. The wire verdict `usg rc=-1`
is honest throughout.

Fix: the lane doc + the init.c stage gloss + the impl pin comment now
cite the man page's documented EPERM entry for this door, and init.c's
door comment re-scopes the undocumented-EPERM nuance to the
already-registered wrong-sig re-register door where it is true. All
four falsified literals are gone from all three defect-scanned
surfaces.

### F-W25RQ-REV-4 (nn) -- CLOSED: getcpu's third arg named `unused`

`w25-rseq-uart.h` (:124-125) and `w25-rseq-init.c` (:334-335) recorded
"tcache must be NULL on the kernels this lane measures" / "(getcpu's
tcache arg must be NULL)". Upstream v6.6 `kernel/sys.c` :2730 declares
the third argument `struct getcpu_cache __user *unused` -- the kernel
ignores it outright; the review's host probe `tc` leg passes 0xdeadbeef
and returns 0. No measured verdict changes (the persona passes NULL
anyway; the `cpu` readback stands verbatim).

Fix: both comments now name arg3 `unused` and record that the kernel
ignores it outright (uart.h carries the probe detail). Both falsified
literals are gone.

## Scope

Declared fix surfaces only:

- `tools/linux-guest/src/w25-rseq-init.c` -- the dispatch comment's
  len!=32 clause + CONFIG_RSEQ clause (F-1/F-2), the usg stage gloss +
  door comment (F-3), the getcpu parenthesis (F-4) -- all `/* */`
  comment text, zero code delta.
- `tools/linux-guest/src/w25-rseq-uart.h` -- the register-path comment's
  len!=32 clause (F-1) + the getcpu door comment (F-4) -- `/* */`
  comment text only.
- `kernel/logs/w25-rseq/host-probe.log` -- the `#` dispatch header
  (F-1) only; every verdict line byte-identical.
- `docs/tracku/W25_RSEQ.md` -- the unregister-contract bullet (F-3).
- `kernel/tests/r01a-host/src/r_w25_rseq.rs` -- the `//` usg comment
  only (comment lines; zero assert/code delta).
- `docs/tracku/reviews/w25-rseq.md` -- append-only
  `## Corrective addendum (corr-w25-rseq)` section (all four findings
  CLOSED + the defect-pins paragraph).
- `TRACK-U-NATIVE-USERLAND.md` -- `| corr-w25-rseq |` END row appended
  (no impl/rev row edits: no defect pin scans the ledger for these
  literals, so the rev row's verbatim finding quotes stand).
- This doc, the corr sidecar, and `kernel/logs/corr-w25-rseq/*` gate
  logs (new files).
- `kernel/tests/r01a-host/src/lib.rs` x3 admits -- sorted MODS
  (`r_corr_w25_rseq` between `r_corr_w25_rlimit_rusage` and
  `r_corr_w25_rtc_wallclock`), pair-adjacent ROWS (`| corr-w25-rseq |`
  after `| w25-rseq-rev |`), END decl + lane comment.
- `kernel/tests/r01a-host/src/r_corr_w25_rseq.rs` -- the corr pin
  module (7 tests).
- `.gitignore` +2 negations `!kernel/logs/corr-w25-rseq/**/*.{log,txt}`.

Zero `kernel/src`, `shared`, `libveridian`, `vmm_smoke`, `pm`, `init`
bytes. The frozen review pin, the carrier pair
(`carrier-release.host-smp1-m768.{log,cmd.txt}`), the impl + rev
sidecars, `kernel/logs/rev-w25-rseq/`, and every other
`kernel/logs/w25-rseq/` file are byte-identical; the review doc delta
is append-only; the tools delta is `/* */` comment lines only; the
impl-pin delta is `//` comment lines only; the host-probe.log delta is
`#` header lines only.

## Discipline kept

- The frozen `defect_n_w25rq_rev*` pins are VERBATIM -- they flip green
  on the record-surface fixes alone, zero pin-file edits.
- The review doc's findings stand verbatim; closure is the append-only
  addendum + this doc + the sidecar.
- Every falsified literal is gone from every surface the defect pins
  scan; the corrected mechanisms are named on every cited surface.
- No falsified literal was re-quoted on the corr TRACK-U row or this
  doc's healed-state phrasing (findings referenced by id + paraphrase).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired base-vs-head
  run; FAILED comm diff shows the four `defect_n_w25rq_rev*` pins
  flipping green and the corr module's seven tests green; the
  pre-existing expected-red classes stand verbatim.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the corr pin file only (the workspace
  fmt is never run).
- US-ASCII on every authored/appended surface.

Verbatim tails: `kernel/logs/corr-w25-rseq/base-suite.log`,
`head-suite.log`, `base-failed.txt`, `head-failed.txt`,
`suite-failed-diff.txt`, `defect-flip-scoped.txt`; this lane's evidence
tail `kernel/logs/solo-integration/corr-w25-rseq.cmd.txt`.

[Written by Devin](https://app.devin.ai/sessions/674c35f8e7a646a2a1f21953de7f8007)
