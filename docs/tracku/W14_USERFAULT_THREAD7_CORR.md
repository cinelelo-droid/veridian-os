# W14-USERFAULT-THREAD7 CORR -- corrective closure of
# rev-w14-userfault-thread7

Lane `corr/w14-userfault-thread7`. Closes all four findings of
the hostile review `rev-w14-userfault-thread7`
(`docs/reviews/REVIEW_W14_USERFAULT_THREAD7.md` -- REVISE
0c/0M/1m/3n; review PR #175 of impl lane PR #173 @`132c2f1c6`,
reviewed at the rev head `1537fe7cd`). Branched off the review
head; the rev head already carried the `wave1/integration` tip
`13364103c` so the fusion was ancestor-clean. Every
`defect_*_w14ut_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs` and
zero edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W14UT-REV-1 (m) -- the 8-page stack bound was prose-only.**
  `vmm_smoke/src/linux_leg.rs` `w9_halt_census` gains the
  review's own named shape: a named measured-depth constant with
  an assert in the census arm. `DOMAIN_STACK_TOP` =
  0x7FFF_FFFF_0000 and `DOMAIN_STACK_BUDGET` = 8 * 4096 mirror
  init's loader literals (`stack_top` = 0x7FFF_FFFF_0000;
  `domain_stack_pages(vmm_smoke.elf)` = 8 pages = 32 KiB). A
  `core::hint::black_box`'d stack-local probe measures the live
  census-entry depth (`STACK_TOP - addr_of(probe)`) and asserts
  it inside the provision on every census call -- the next
  census-chain growth trips the vmm_smoke PANIC handler +
  `process_exit` instead of silently re-underrunning into the
  same USERFAULT park. The assert adds zero `vcpu_reg_read`
  occurrences inside the rev pin's census window. Re-derived by
  `corr_rev1_depth_bound_mechanical` (the defect pin's own
  +-2000-byte window predicate flips green on the artifact) and
  `corr_rev1_depth_bound_arithmetic` (on the committed frame:
  0x4BF8 = 19,448 B < 32,768 B at 8 pages, > 16,384 B at the old
  4-page provision -- the bound discriminates). The ADR's
  Decision and the lane doc's Fix section both name the bound
  verbatim.
- **F-W14UT-REV-2 (n) -- "~19.5 KiB measured" vs the re-derived
  19,448 B.** STACK_TOP - rsp = 0x7FFF_FFFF_0000 - 0x7ffffffeb408
  = 0x4BF8 = 19,448 B = 18.99... KiB ~= 19.0 KiB. Every surface
  carrying the old figure is healed verbatim: the ADR (three
  places), the lane doc, the lane sidecar, the
  `domain_stack_pages` doc comment, and the TRACK-U lane row
  (headroom re-computed ~1.6x -> ~1.7x). Re-derived by
  `corr_rev2_measured_figure_healed` (arithmetic + presence +
  absence sweep).
- **F-W14UT-REV-3 (n) -- "first clean carrier completion"
  overclaim.** The contradiction re-derives live: the
  w3/w7/w10-guest-tick carrier logs all reach `exiting; teardown
  via SYS_PROCESS_EXIT` (w10 carrying the w9-census machinery).
  `kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt`
  re-scopes the claim verbatim -- "the first clean carrier
  completion on this frontier track -- post-w10" -- naming the
  earlier completions. Re-derived by
  `corr_rev3_completion_claim_scoped` (live log check + the
  defect pin's accepted claim forms).
- **F-W14UT-REV-4 (n) -- evidence-verbatim precision.** (a) The
  committed w13 log's USERFAULT line carries a real em-dash
  (U+2014) between `no fault_handler` and `parking`; the ADR's
  quoted tail normalized it to `--` without saying so -- the
  normalization is now named beside the quote. (b) The
  door-write exclusion now carries the VA census:
  `DDENV_MAP_VADDR` = 0x7FFF_FD00_0000 sits 0x2FE_B430 ~= 47.9
  MiB below cr2. Re-derived by
  `corr_rev4_evidence_precision_healed` (live em-dash check on
  the committed log + census presence + the distance
  arithmetic).

## Discipline kept

- The guard binds the LIVE measured depth at census entry to the
  provisioned budget -- the finding's own suggested shape -- not
  a second stack-size knob; loader's `domain_stack_pages` keeps
  the single source of provision truth the constants mirror.
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/`
  bytes; `init/src/loader.rs` stays at its 4,893-line census
  (the doc-comment heal is line-neutral).
- US-ASCII on every authored line; the review doc's findings are
  byte-stable under the append-only corrective addendum.
- Sibling drift expected-red at this head, classified in the
  sidecar, not chased:
  `r_rev_w14_userfault_thread7::census_literals_rederived`
  (`rows == 584` predates this lane's END row) -- the
  last-row/last-mod asserts are covered by the
  `successor_admits` hatches.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- all 4 `defect_*_w14ut_rev*` green; own 7 pins green;
  sibling drift listed above.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on
  touched files -- clean.
