# W16-UNSAFE-DOCS CORR -- corrective closure of rev-w16-unsafe-docs

Lane `corr/w16-unsafe-docs`. Closes all four findings of the
hostile review `rev-w16-unsafe-docs`
(`docs/reviews/REVIEW_W16_UNSAFE_DOCS.md` -- REVISE 0c/0M/2m/2n;
review PR #224 of impl lane PR #222; this branch bases on
`wave1/integration` tip `f31191a52`, which carries the merged
rev lane). Every `defect_*_unsafedoc_*` pin flips green with
zero edits to `kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs`
and zero edits to the review doc's findings (append-only
corrective addendum).

Discipline: comment-text and doc corrections only -- every
`kernel/src` edit is a same-line `// SAFETY:` substitution
(zero added/deleted lines, zero `unsafe`-needle bytes added),
so the frozen census pins (`586` markers, `567`/`21`/`15`
coverage, `71`/`578`/`1` needle counts) are undisturbed.

## Per-finding closure

- **F-W16UD-REV-1 (m) -- the two pmm.rs comments now name real
  guards.** `mm/pmm.rs:254` no longer claims a "max-leaf probe
  on this path" (the file's only cpuid call is the site
  itself): the marker now names the real bound verbatim from
  the code -- the literal `0..10` sub-leaf cap plus the
  `cache_type == 0` early break. `pmm.rs:360` no longer claims
  `__kernel_end` is "written once during init" (a
  linker-defined `unsafe extern` symbol is never written): the
  marker now names it a linker-provided symbol referenced by
  address only.
- **F-W16UD-REV-2 (m) -- all six template-fill subjects
  rewritten.** `smp.rs:2493` (`value` subject) and
  `smp.rs:2503` (`4)` subject) now name the direct-mapped LAPIC
  window at physical 0xFEE00000 plus the contract-bounded `reg`
  offset (`reg / 4` inside the 4KiB page). `svm.rs:1759` names
  the nonzero page-aligned LAPIC `base` probed just above
  (xAPIC MMIO enabled, reached through the direct map) plus the
  constant `0x100..0x270` ISR/IRR register offsets.
  `tlb.rs:170` and `tlb.rs:288` name the constant-`LAPIC_BASE`
  window plus the constant `0x20 / 4` (APIC ID) and
  `0x300 / 4`/`0x310 / 4` (ICR) register offsets. `tlb.rs:742`
  names `frame_a`/`frame_b` as the PMM-owned frames allocated
  just above (written through the direct map).
- **F-W16UD-REV-3 (n) -- the row and cells are honest.** The
  `main.rs:342` inventory row is reclassified `uncovered` (the
  :340 marker covers :341; a code line intervenes) rather than
  covered by a new marker -- adding one would drift the frozen
  586-marker census and the :341/:342 pre-coverage split. The
  derived cells correct to 66 pre-existing (36 marker-adjacent
  + 27 enclosing-fn contracts + 3 inside-block-span), 568
  lane-covered (567 marker-adjacent + `amd_vi.rs:279` via the
  lane-written contract on `unsafe fn page_table_leaf` at
  :263), 634 strict total, 1 uncovered. The impl pin file's
  three stale doc-cell literals carry
  `/* Re-aim (corr-w16-unsafe-docs): ... */` tags (precedent:
  corr-w15 `22a670005` / `9e2001ad2`).
- **F-W16UD-REV-4 (n) -- the drift split is named correctly.**
  Doc section 3 now reads +5 `unsafe {` blocks -- vmxrun +4,
  cap/space +1 (the `latched.iter().any(..)` closure block) --
  with zero new `unsafe fn`; the per-file needle recount at the
  sweep head `0bb1b879` is re-derived in
  `corr_rev4_drift_is_five_unsafe_blocks`.

## Closure evidence

- `kernel/tests/r01a-host/src/r_corr_w16_unsafe_docs.rs`
  (new, 9 tests): per-finding re-derivations above -- the
  cpuid bound re-read on the loop text, the kernel_end decl
  region, the six real-subject marker asserts, the three
  sole-coverage marker-adjacency + safe-enclosing-fn checks,
  the `(*pm_ptr).as_ref()` transparent-walk re-run (still
  uncovered) + the corrected cells + the amd_vi contract leg,
  the per-file `unsafe {`/`unsafe fn` recount at the sweep
  head, and the unchanged census proof (71/578/1 + 586) --
  plus `corr_defect_pins_verbatim` (all four pin names in the
  frozen review file, all four finding ids in the review doc,
  four CLOSED rows in the addendum) + `corr_bookkeeping`
  (TRACK-U END row, lib.rs END decl + sorted MODS/ROWS admits,
  corr doc + sidecar presence, US-ASCII on authored files).
- `docs/reviews/REVIEW_W16_UNSAFE_DOCS.md` -- append-only
  `## Corrective addendum (corr-w16-unsafe-docs)`; findings
  byte-stable.
- `kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs` -- three
  Re-aim-tagged literal re-aims on the stale doc cells
  (66/568/634).
- Sidecar
  `kernel/logs/solo-integration/corr-w16-unsafe-docs.cmd.txt`
  carries the gate verbatim tails and the EXPECTED-RED
  classification.

## Discipline kept

- The defect pins assert the correct state and flip green with
  zero edits to `r_rev_w16_unsafe_docs.rs`; the review doc's
  findings are byte-stable under the append-only corrective
  addendum (four CLOSED rows).
- Every frozen pin the leg carries stays satisfied: the
  corr delta adds zero lines to `kernel/src` (eight same-line
  `// SAFETY:` substitutions), so the 586-marker census, the
  567-site lane coverage (added-lines provenance), the
  248-file / 680-site keyword census, the 45 DEFERRED rows,
  and the 71/578/1 byte-needle sweep counts are all
  byte-identical.
- The new comment text carries zero `unsafe`/`asm!` needle
  bytes and no lane-identifying tag inside production
  sources (`unsafe_docs_bookkeeping` clean).
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` on the new pin file.

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not
  apply): all four `defect_*_unsafedoc_*` green, plus this
  lane's 9 pins; lane-family sweeps
  (`r_w16_unsafe_docs`, `r_rev_w16_unsafe_docs`,
  `r_corr_w16_intx_isr`, `r_corr_w16_nohz_broadcast`) green
  except the classified expected-red.
- `cargo check -p veridian-kernel --target
  x86_64-unknown-none`: clean (comment-only delta).
- `tools/check-abi-freeze.sh`: PASS (zero mechanism bytes).
- `cargo test --lib --no-run` (r01a-host): clean compile.
- rustfmt on `r_corr_w16_unsafe_docs.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
