# CORR-W25 MMAP-FAULT -- corrective leg

Lane `corr-w25-mmap-fault` (corr/w25-mmap-fault off
origin/wave1/integration @b102a3349 -- the tip IS the
review's merge) closing the two note findings of the
hostile review `rev-w25-mmap-fault`
(`docs/reviews/REVIEW-W25-MMAP-FAULT.md`, verdict SOUND --
0c/0M/0m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes and zero `vmm_smoke` bytes; the `tools`
delta is exactly the w25mm persona in
`tools/linux-guest/src/w25-mmap-init.c`.

No corrective carrier re-run is owed: F-REV-1 is claim-text
on doc/tracker surfaces, and F-REV-2's new `w25mm unm fail`
emit rides a failure path the committed run never took --
munmap succeeded (`w25mm unm rc=0` stands in the frozen
carrier, `w25mm unm fail` count 0) -- so the emitted wire
bytes on every exercised path are byte-identical. The
committed carrier
(`kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log`,
sha256 `724d561e..fa3c`) stays the runtime evidence under
the frozen pins, and each fix's obligation is re-derived
host-side by `r_corr_w25_mmap_fault.rs`.

## Finding -> fix map

**F-W25MM-REV-1 (n) -- the "aborted leg can never count"
overclaim.** `docs/tracku/W25_MMAP_FAULT.md` (:92) and the
TRACK-U `| w25-mmap-fault |` impl row claimed the
`<stage> fail` exclusions make it impossible for an aborted
leg to count as its stage. The mechanism does not do that:
each rc stage's mark emits unconditionally BEFORE the fail
check (the rc prints with the `rc < 0 ? 0` clamp, THEN the
fail mark + park), so an aborted stage's own emit still
counts -- the exclusion only dedups the separate
`<stage> fail` line that would otherwise double-count under
the `w25mm <stage> ` prefix. What actually keeps an abort
honest is the park-kill plus `all`'s derived verdict
fields. CLOSED in both surfaces: the lane doc's census
paragraph now reads "a `<stage> fail` mark can never count
as its stage -- the exclusion dedups the fail mark while
the aborted stage's own `rc`/`ptr` emit still counts its
emit", and the impl row reads "each exclusion dedups the
fail mark while the aborted stage's own rc emit still
counts". Re-derived in `corr_rev1_dedup_semantics_named`
(the emit-before-fail-check order re-verified for all five
rc-carrying stages in the persona source, both exclusion
sites re-anchored in the leg, both surfaces re-read for
the dedup wording, the overclaim literal verified absent
from each).

**F-W25MM-REV-2 (n) -- the `unm fail` census exclusion was
dead code.** Both counting sites in
`vmm_smoke/src/linux_leg.rs` excluded `unm fail`, but the
persona never emitted the mark -- `munmap` was the only
rc-carrying stage with no fail emit (the w25sg siblings
carry per-stage fails). A failed munmap printed `unm rc=0`
verbatim indistinguishable from success at mark level (the
`rc_unm < 0 ? 0` clamp); only `all`'s derived `unm=` field
caught it. CLOSED in `tools/linux-guest/src/w25-mmap-init.c`
by family parity: the unm stage now emits
`w25mm unm fail` and parks on `rc_unm != 0`, ordered after
the `unm rc=` emit and before the `all` aggregate exactly
as its siblings do. The exclusion is live -- it names a
mark the persona can emit -- and a failed unmap's wire
record is never silent. Re-derived in
`corr_rev2_unm_fail_abort_mark` (the mark + `rc_unm != 0`
guard + park re-read, the rc < fail < `all` emit order
re-checked, both leg exclusion sites re-anchored, `all`'s
`unm=` still bound to `rc_unm == 0`, and the frozen carrier
re-read -- `w25mm unm rc=0` stands, no `unm fail` fired on
the clean run).

## Discipline kept

- Zero edits to
  `kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs` and
  zero edits to the review doc's findings -- the corrective
  addendum is append-only at file END.
- Both defect pins flip green by real fixes on the declared
  surfaces, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; zero `vmm_smoke` bytes (the census
  machinery was already correct -- the findings were
  record-semantics); `tools` delta is exactly
  `tools/linux-guest/src/w25-mmap-init.c`.
- No corrective carrier re-run owed -- the new emit fires
  only on `rc_unm != 0`, a path the committed run never
  took; the exercised wire bytes are byte-identical.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable:
  `!kernel/logs/corr-w25-mmap-fault/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w25mm_rev{1,2}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-mmap-fault/`.
- Persona compile gate: `gcc -fsyntax-only -static
  -nostdlib` + `gcc -static -nostdlib` build on
  `tools/linux-guest/src/w25-mmap-init.c` -- clean
  (pre-existing unused-function warnings in the shared
  w25-proc-uart.h door, not this lane's bytes).
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the tree
  compiles clean (the leg is untouched; gate run for
  parity).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized
  (the crate tree is not rustfmt-clean at tip; authored
  hunks follow file house style).
- US-ASCII verified on all authored + corrected files.
