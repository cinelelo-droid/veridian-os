# CORR-W25 FD-NOTIFY -- corrective leg

Lane `corr-w25-fd-notify` (corr/w25-fd-notify off
origin/wave1/integration @1ca319e96 -- the tip IS the
review's merge) closing the four record findings of the
hostile review `rev-w25-fd-notify`
(`docs/reviews/REVIEW-W25-FD-NOTIFY.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes and zero `vmm_smoke` bytes; the `tools`
delta is exactly the w25-fd-uart.h nr-comment fix.

No corrective carrier re-run is owed: every fix is a
record-text correction (doc + TRACK-U row + pin docstring
naming the disclosed re-arm, the sidecar's `sbk` gloss, the
door's nr comment) or a pin-literal citation (the impl pin's
stage_span literals), so the emitted wire bytes on every
exercised path are unchanged and the committed carrier
(`kernel/logs/w25-fd-notify/carrier-release.host-smp1-m768.log`,
sha256 `34eabcab0651804b23df447d341f5c616521a3f29d5f427e525718f80ee54725`,
95,599 lines) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w25_fd_notify.rs`.

## Finding -> fix map

**F-W25FD-REV-1 (m) -- the record omitted the arm the
headline wait measured.** `docs/tracku/W25_FD_NOTIFY.md`,
the TRACK-U `| w25-fd-notify |` row, and the
r_w25_fd_notify pin docstring all narrated
`timerfd_settime` 30ms one-shot -> `poll(5000)`, omitting
the SECOND `timerfd_settime` -- the fresh 500ms one-shot
the persona re-arms adjacent to the call
(`its.it_value.tv_nsec = 500000000`, w25-fd-init.c :228)
because the 30ms arm expires inside the emit gap between
the marks (the persona's own comment and the impl sidecar
disclose it). The carrier's `pol rc=1 ev=1 ela=2287`
measured the 500ms arm (~4.6x wall-clock dilation against
the timer wheel), not the 30ms arm a reader of the docs
would infer (~76x). CLOSED: all three record surfaces now
name the 500ms re-arm -- the doc's poll bullet, the
TRACK-U impl row's chain narration, and the pin docstring
each state the re-arm and what `ela` measured.
Re-derived in `corr_rev1_record_names_500ms_rearm` (init.c
re-arm order + clock_gettime bracket + carrier mark
re-read verbatim; all three surfaces asserted to name the
arm; the impl sidecar's own disclosure verified intact).

**F-W25FD-REV-2 (n) -- the `sbk` gloss mislabeled the
stage.** The impl sidecar glossed `sbk` as a check of the
semaphore fd's storeback; the mark is emitted by the
`rt_sigprocmask(SIG_BLOCK, {USR1})` stage
(w25-fd-init.c :372-374 -- the mask-block that keeps
SIGUSR1 pending so the signalfd read owns delivery). The
semaphore fd's own marks are `sem` (the fd=5 create) and
`sct` (the counting reads). CLOSED: the sidecar's `sbk =`
gloss now names the mask-block stage. Re-derived in
`corr_rev2_sbk_gloss_names_mask_block` (the emit's
adjacency to the SIG_BLOCK call and the semaphore
section's earlier position re-read from init.c, the
carrier `w25fd sbk rc=1` mark recounted once, the
corrected gloss asserted).

**F-W25FD-REV-3 (n) -- wrong nr in the uart.h comment.**
`tools/linux-guest/src/w25-fd-uart.h` listed
`sys_timerfd_settime(fd, flags, new, old)` under nr 284;
on x86_64 timerfd_settime is nr 286 (284 is eventfd's
nr). The `W25_SYS_timerfd_settime 286` define below the
comment was always correct, so only the comment misled.
CLOSED: the comment now carries `nr 286`. Re-derived in
`corr_rev3_uart_settime_nr_consistent` (the comment's
`nr <N>` and the define's value parsed off the committed
header and asserted equal at 286 -- the comment now
agrees with the door it documents).

**F-W25FD-REV-4 (n) -- the impl pin mixed heals.** The
r_w25_fd_notify `stage_span_reaimed` assertion cited the
live `limit: 4030` beside the PREDEcessor heal's literals
`124 PT_LOAD` / `demand 141` (the unix-socket heal's
numbers); the 4030 heal's own literals in the loader
comment chain are `125 PT_LOAD pages (101+13+11)` /
`demand 142`. The pin stayed green only because the chain
preserves the stale literals. CLOSED: the pin's needles
now cite the live heal's own numbers, and the test's
docstring narrates both measures honestly (the lane's
own on-branch heal recorded 124/141/4029; the
integrator's union re-measure at merge recorded
125/142/4030). Re-derived in
`corr_rev4_pin_cites_live_heal_literals` (the 4030 heal's
literals re-read from `init/src/loader.rs`, the impl
pin's new citation asserted).

## Discipline kept

- Zero edits to
  `kernel/tests/r01a-host/src/r_rev_w25_fd_notify.rs` and
  zero edits to the review doc's findings -- the
  corrective addendum is append-only at file END.
- All four defect pins flip green by real fixes on the
  declared surfaces, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; zero `vmm_smoke` bytes (the census
  machinery was already correct -- every finding was
  record class); `tools` delta is exactly
  `tools/linux-guest/src/w25-fd-uart.h` (comment text
  only).
- No corrective carrier re-run owed -- the fixes are
  record-text + pin literals, so the exercised wire bytes
  are byte-identical.
- Impl-pin edits are exactly the sanctioned ones: the
  F-REV-1 docstring narration and the F-REV-4 stage_span
  literal citation.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-fd-notify/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_*_w25fd_rev{1..4}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-fd-notify/`.
- Persona compile gate: `gcc -fsyntax-only -static
  -nostdlib -ffreestanding -fno-stack-protector -fno-pie
  -no-pie -Os -Wall -Wextra` on
  `tools/linux-guest/src/w25-fd-init.c` (the door header is
  comment-edited only; gate run for parity).
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the tree
  compiles clean (the leg is untouched; gate run for
  parity).
- `bash tools/check-abi-freeze.sh` -- run fresh at head;
  result recorded in the sidecar.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.
