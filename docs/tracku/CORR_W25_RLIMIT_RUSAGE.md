# CORR-W25 RLIMIT-RUSAGE -- corrective leg

Lane `corr-w25-rlimit-rusage` (corr/w25-rlimit-rusage off
origin/wave1/integration tip `10ef2adec` -- the
rev-w25-rlimit-rusage review's own merge, carrying the
integrator heal `9efdc3137`) closing the five findings of
the hostile review `rev-w25-rlimit-rusage`
(`docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md`, verdict
REVISE -- 1c/0M/1m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_rlimit_rusage.rs`)
and zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-rlimit-rusage)`). The
lane delta is record surfaces plus exactly one code file:
the F-2 spn emit-after-check fix in
`tools/linux-guest/src/w25-rlimit-init.c`.

No corrective carrier re-run is owed: the F-2 fix gates
the counted mark on the mmap verdict inside the same emit
block, so the happy-path wire bytes are byte-identical --
`w25rl spn map=ok pg=1024 n=250000000 ok=1` recomposes
verbatim. The committed carrier
(`kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log`,
sha256
`bebdad75c645da2dc8e6a9779545e6df3fa2c3871f19e8a85519df9db968f667`,
104,225 lines) stays the runtime evidence under the frozen
pins, and each fix's obligation is re-derived host-side by
`r_corr_w25_rlimit_rusage.rs`.

## Finding -> fix map

**F-W25RL-REV-1 (C, integrator-owned) -- the union
stage_span band under-provisioned the shipped member by
one slot.** The merged FEATURED union ELF is 142 PT_LOAD
(117+14+11) = demand 159, which the lane's own
`limit: 4046` (band 3888..4046 = 158 slots) could not
hold; the rlimit prov entry also recorded the lane-tip
141/158 measure as union fact with a `115 -> 116` delta
duplicated from the adjacent memfd-seal entry and no
supersession caveat. Healed at `9efdc3137` before this
lane branched: `limit: 4047` is live and the prov records
the real 117/142/159 arithmetic with the caveat. CLOSED --
verified green at base, untouched (re-derived in
`corr_rev1_stage_span_integrator_healed`; the defect pin's
FIXED conditions all hold).

**F-W25RL-REV-2 (m) -- the spn counted mark emitted
unconditionally.** The spn leg printed
`w25rl spn map=<verdict> pg=<n> n=250000000 ok=1` with the
`ok=1` a format-string literal -- a failed mmap would still
post census=1; it was the only counted stage with no
`w25rl fail spn` path; the `all` aggregate hardcoded
` spn=1` while every sibling field derives from its ok
bit; and the `ok` AND-chain had no spn term at all.
CLOSED by real fix in
`tools/linux-guest/src/w25-rlimit-init.c`:
`spn_ok = mb >= 0` is recorded before the emit; the counted
mark prints only inside the success branch with `ok=`
derived from `spn_ok`; the refusal path emits
`w25rl fail spn` carrying the verbatim `map=` rc and `pg=`
and parks (no pressed pages means rus would read mx=0
anyway -- recorded, not claimed); `all` derives ` spn=`
like its siblings; the AND-chain carries `spn_ok`.
Re-derived in `corr_rev2_spn_emit_after_check` (verdict /
emit / fail / park ordering positions, the derived ok
field, the `all` derivation, the AND-chain term) and
`corr_rev2_wire_bytes_identical` (the happy-path literal
composition + the committed carrier's :44598 mark
byte-identical -- the frozen log stays the evidence).

**F-W25RL-REV-3 (n, integrator-owned) -- a stray rlimit
prov tail survived on the foreign pm_delegation arm row.**
The healed loader arm row correctly carried the rlimit
prov first (newest-first) but the `init/src/
pm_delegation.rs` row duplicated the `Re-aim
(w25-rlimit-rusage): arm holds 5_260 ...` tail. Healed in
the same `9efdc3137`. CLOSED -- verified green at base,
untouched (re-derived in
`corr_rev3_prov_tail_integrator_healed`: the pm row
carries zero rlimit prov; the loader row keeps its own).

**F-W25RL-REV-4 (n) -- the unexercised surface was named
nowhere.** CLOSED: `docs/tracku/W25_RLIMIT_RUSAGE.md`
gains "Not exercised (the rlimit/rusage surface's
negative space)" enumerating prlimit64 (nr 302, the
actual glibc door on modern systems), RUSAGE_THREAD /
RUSAGE_BOTH, the other RLIMIT_* resources, the
`cur > max is -EINVAL` bound-order clause the uart.h
contract names but no leg sends, soft < hard asymmetry
({8,8} cannot isolate it), RLIM_INFINITY, EMFILE
inheritance across fork, and wait4's own rusage
out-param (the shared door's w25_wait4 hardwires it to
NULL). Re-derived in `corr_rev4_negative_space_named`.

**F-W25RL-REV-5 (n) -- the sidecar recorded
`lines: 104,227` vs the carrier's true 104,225.** The
same record's own tail cites :104225 as the final line;
the count was falsified by two on a claims surface.
CLOSED on both surfaces:
`kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt`
now records `lines: 104,225` (wc -l re-derived on the
committed log) and the runner record
`kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt`
-- the surface `defect_n_w25rl_rev5_sidecar_line_count`
anchors on -- carries the same true `lines: 104,225`
appended verbatim. Re-derived in
`corr_rev5_line_count_recorded` (the committed carrier
recounted to 104,225 lines inside the pin; both records
hold the true count and neither carries `104,227`).

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
The three lane-side defect pins flip green by real fix:
`defect_m_w25rl_rev2_spn_mark_unconditional` (the emit is
gated, the fail path exists, `all` derives the field),
`defect_n_w25rl_rev4_unexercised_surface` (the negative
space is named verbatim), and
`defect_n_w25rl_rev5_sidecar_line_count` (the true count
is recorded where the pin anchors). The two
integrator-owned defect pins
(`defect_C_w25rl_rev1_stage_span_band`,
`defect_n_w25rl_rev3_stray_prov_tail`) were already green
at this lane's base under the `9efdc3137` heal -- the
paired suite records them green at both ends. All five
pin assertions are byte-identical to the merged review.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_rlimit_rusage.rs` and zero edits to the
  review doc's findings -- the corrective addendum is
  append-only.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes; the `tools` delta is exactly
  `tools/linux-guest/src/w25-rlimit-init.c` (the F-2
  fix). Every other touched path is a declared record
  surface: `docs/tracku/W25_RLIMIT_RUSAGE.md`,
  `kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt`,
  `kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt`,
  the review doc's addendum, `TRACK-U-NATIVE-USERLAND.md`,
  `lib.rs`, `.gitignore`, and this lane's own files.
- No corrective carrier re-run owed -- happy-path wire
  bytes are byte-identical under the gated emit; the
  `n=250000000` field stays honest (the spin really runs
  before the emit either way) while `ok=` is now derived.
- The persona's -Os build keeps its pre-existing
  three-warning set (w25_nanosleep + w25_execve +
  w25_dup2, all in the byte-identical shared
  w25-proc-uart.h) -- verified identical before/after
  the F-2 hunk.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-rlimit-rusage/**/*.{log,txt}`.

## Pre-existing drift (listed, not fixed)

- `r_w25_rlimit_rusage::stage_span_reaimed` (the impl
  pin) is base-carried red: it asserts the superseded
  `limit: 4046` / `demand 158` literals that the
  integrator's `9efdc3137` heal replaced. Heal
  supersession -- not this lane's surface.
- `r_rev_w25_rlimit_rusage::review_bookkeeping` is
  base-carried red at both ends ("rev row not
  singleton", 0 found): the review lane's own TRACK-U
  `| w25-rlimit-rusage-rev |` row is committed at the
  rev lane tip `10ef2adec^2` but ABSENT at the
  integrator's merge result `10ef2adec` -- the
  union-loss class (a merge resolution dropped the
  lane's END row). Integrator-owned drift.
- The rev lane's END decl comment block in lib.rs writes
  "1c/0M/1m/2n" while the review's own verdict is
  1c/0M/1m/3n -- a base-carried miscount in the frozen
  block, listed not fixed.
- `r_rev_w25_rtc_wallclock::stage_span_reaim_and_denial`
  ("loader.rs lost limit: 4021") and the sibling
  `corr_scope_declared_surfaces` pins of corr lanes
  already merged (corr-w25-sysv-sem, corr-w25-posix-timer
  -- their frozen deltas read `[]` over a merge-base that
  resolves to their own landed tip) are red at both
  ends -- the same base-carried classes, not this lane's
  attribution.
- `tcg-boot-smoke` CI is red at the base: the check
  failed on PR #483 (the review lane, merged at this
  lane's base `10ef2adec`), on impl PR #479, and on the
  sibling corr PR #484 -- a repo-wide/infrastructure
  class. This lane's one code byte is a `linux-guest`
  persona outside the boot-smoke build set
  (manifest members only), so it cannot be a cause.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (the
  three lane-side defect flips land green; head-only
  reds are sibling self-purity/scope pins tripping on
  this lane's one real production byte -- all
  integrator-owned, classified). Verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-rlimit-rusage/`.
- `bash tools/check-abi-freeze.sh`.
- gcc persona gate (the pack script's real -Os compile):
  `gcc -static -nostdlib -ffreestanding
  -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra
  -o /tmp/w25rl-init-test
  tools/linux-guest/src/w25-rlimit-init.c` -- exit 0, the
  same three -Wunused-function warnings the committed
  build emits.
- rustfmt --edition 2021 on the authored pin file only
  (lib.rs is not rustfmt-normalized at tip; the authored
  hunks follow file house style).
