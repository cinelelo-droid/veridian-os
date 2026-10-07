# CORR-W25-MEMBARRIER -- corrective leg of `review/w25-membarrier`

Branch `corr/w25-membarrier` off `origin/wave1/integration` tip
`324ae98b2` -- the tip carrying this review's own merge (`77dd5c285`)
plus the integrator heal, so no fuse was needed; the review verdict is
REVISE -- 0C/0M/0m/2nn (`docs/tracku/reviews/w25-membarrier.md`).
Both findings are record-surface nn; nothing in the measured contract
was falsified. The defect pins (`defect_n_w25mb_rev*` in
`kernel/tests/r01a-host/src/r_rev_w25_membarrier.rs`) stand VERBATIM
and flip green by the real fixes below; the review doc's findings
stand verbatim and close via the append-only
`## Corrective addendum (corr-w25-membarrier)` section.

## Findings closed

### F-W25MB-REV-1 (nn) -- CLOSED: the record qualifies the mechanism

The lane doc (:96-97), the `| w25-membarrier |` TRACK-U row, and the
uart.h door comment recorded the `rqc` bc=0 as the named
`cpu_id >= nr_cpu_ids || !cpu_online -> out` no-op -- but both
FLAG_CPU calls sit at init.c pre-clone sites, so mm_users==1 at call
time and the 6.6 dispatch's
`flags != MEMBARRIER_FLAG_SYNC_CORE && (mm_users==1 ||
num_online_cpus()==1)` early return answers 0 BEFORE cpu_id is
consulted; the single-threaded host probe rides the same shadow. The
wire's bc=0 confirms only the silent-0-vs--EINVAL contrast -- the
cpu_id gate is unexercised by either wire.

Fix (the FIXED clause's first arm -- qualify the record): every
record surface now attributes the observed bc=0 to the single-mm
early return and names the cpu_id gate real-but-unexercised:

- `docs/tracku/W25_MEMBARRIER.md` -- the "real-kernel-vs-docs
  corrections" intro, the FLAG_CPU mechanism bullet, and the `rqc`
  stage record all carry the qualification.
- `TRACK-U-NATIVE-USERLAND.md` -- both rqc glosses in the impl row.
- `kernel/logs/solo-integration/w25-membarrier.cmd.txt` -- the LANE
  enumeration, the VERDICT enumeration, the `rqc` stage gloss, and
  takeaway (2).
- `tools/linux-guest/src/w25-membarrier-uart.h` -- the FLAG_CPU
  taxonomy bullet carries the shadow note.
- `tools/linux-guest/src/w25-membarrier-init.c` -- the `rqc` stage
  comment carries the shadow note.
- `kernel/tests/r01a-host/src/r_w25_membarrier.rs` -- the `//!`
  header's FLAG_CPU correction clause (comment lines only).

The fixed-state pin's `restaged` arm (a FLAG_CPU call inside the
clone-live window) is untouched -- the record-qualification arm is
the sanctioned close, and zero persona call sites moved.

### F-W25MB-REV-2 (nn) -- CLOSED: the provenance comment reads 6.3

`tools/linux-guest/src/w25-membarrier-uart.h` claimed
"GET_REGISTRATIONS (bit 9) joined the uapi at 6.4". The uapi commit
`544a4f2ecd45` ("sched/membarrier: Introduce
MEMBARRIER_CMD_GET_REGISTRATIONS") merged into tip/sched/core
2023-01-07 and shipped in v6.3; v6.4 carried no membarrier uapi
change. Zero wire impact (the guest's 6.6.14 advertises bit 9 either
way) -- single-site provenance mislabel.

Fix: the comment now reads "joined the uapi at 6.3" and names the
uapi commit verbatim.

## Scope

Declared fix surfaces only:

- `docs/tracku/W25_MEMBARRIER.md` -- the corrections intro, the
  FLAG_CPU bullet, the `rqc` stage gloss (bounded fix sites).
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-membarrier |` impl row
  prose qualified in place + `| corr-w25-membarrier |` END row
  appended.
- `kernel/logs/solo-integration/w25-membarrier.cmd.txt` -- four
  bounded rqc glosses.
- `tools/linux-guest/src/w25-membarrier-uart.h` -- comment lines
  only (the 6.3 provenance + the FLAG_CPU shadow note).
- `tools/linux-guest/src/w25-membarrier-init.c` -- the `rqc` stage
  comment only (comment lines; zero code delta).
- `kernel/tests/r01a-host/src/r_w25_membarrier.rs` -- the `//!`
  header comment only (zero assert/code delta).
- `docs/tracku/reviews/w25-membarrier.md` -- append-only
  `## Corrective addendum (corr-w25-membarrier)` (both findings
  CLOSED + the defect-pins paragraph).
- This doc, the corr sidecar, and
  `kernel/logs/corr-w25-membarrier/*` gate logs (new files).
- `kernel/tests/r01a-host/src/lib.rs` x3 admits -- sorted MODS
  (`r_corr_w25_membarrier` between `r_corr_w25_madvise` and
  `r_corr_w25_memfd_seal`), pair-adjacent ROWS
  (`| corr-w25-membarrier |` after `| w25-membarrier-rev |`),
  END decl + lane comment.
- `kernel/tests/r01a-host/src/r_corr_w25_membarrier.rs` -- the corr
  pin module (5 tests).
- `.gitignore` +2 negations
  `!kernel/logs/corr-w25-membarrier/**/*.{log,txt}`.

Zero `kernel/src`, `shared`, `libveridian`, `vmm_smoke`, `pm`,
`init` bytes; the tools/ delta is comment-only on the two named
files (the door comments ARE the named record surfaces). The frozen
review pin, the carrier pair
(`carrier-release.host-smp2-m768.{log,cmd.txt}`), the host probe,
the rev sidecar, and both `kernel/logs/{w25,rev-w25}-membarrier/`
dirs are byte-identical; the review doc delta is append-only.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run; FAILED comm diff shows the two
  `defect_n_w25mb_rev*` pins flipping green and the corr module's
  five tests green; the pre-existing expected-red classes stand
  verbatim.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`.
- `bash tools/check-abi-freeze.sh` -- PASS expected (comment-only
  tools delta + record surfaces carry no ABI bytes).
- `rustfmt --edition 2021` on the corr pin file only (the workspace
  fmt is never run).
- US-ASCII on every authored/appended surface.

Verbatim tails: `kernel/logs/corr-w25-membarrier/base-suite.log`,
`head-suite.log`, `base-failed.txt`, `head-failed.txt`,
`suite-failed-diff.txt`, `defect-flip-scoped.txt`; this lane's
evidence tail `kernel/logs/solo-integration/
corr-w25-membarrier.cmd.txt`.

[Written by Devin](https://app.devin.ai/sessions/5026bb57993f4287ad3c4d1aa73a55d3)
