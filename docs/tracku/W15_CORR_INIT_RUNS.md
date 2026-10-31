# W15-INIT-RUNS CORR -- corrective closure of
# rev-w15-init-runs

Lane `corr/w15-init-runs`. Closes all five findings of the
hostile review `rev-w15-init-runs`
(`docs/reviews/REVIEW_W15_INIT_RUNS.md` -- REVISE 0c/0M/2m/3n;
review PR #193 of impl lane PR #189 @`06cabe88e`, reviewed at
the rev head `a12049c01`). Branched off the review head and
fused with the `wave1/integration` tip `6d89fdd6f`
(OURS-additive union -- the audit-merge-13-w1 row + decls land
first, this lane's own admits append after). The milestone the
review re-derived stays SOUND: pid 1 exec'd `/init`, ring-3
`user_exits=43` honest census. Every `defect_*_w15ir_rev*` pin
flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w15_init_runs.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W15IR-REV-1 (m) -- crash literals now quote the committed
  dump.** The committed log's #DF block carries
  `RSP: 0010:00007ffdcebf8000` and `CR2: 00007ffdcebf7ff8`; the
  pre-rebase `0x7ffe..` draw (`7ffe65d*`) had zero hits in the
  log and is now gone from every doc the finding swept: the
  ADR's three sites, the lane doc's four, the impl sidecar's
  two, and the TRACK-U impl row all carry the committed values.
  The TRACK-U rev row keeps its finding text but is scoped --
  it names the `0x7ffe..` family as "a pre-rebase ASLR draw"
  instead of re-quoting stale literals it would then fail to
  contain (the row already quotes the committed values for the
  verdict). `corr_rev1_crash_literals_match_committed_log`
  re-parses RSP/CR2 from the committed log and asserts both the
  ban and the presence on each file.
- **F-W15IR-REV-2 (m) -- the band covers the whole PT_LOAD
  extent.** Re-parsing the committed cpio's `init` ELF (phdrs:
  last PT_LOAD `0x4ac108` + `0xb160`) gives extent end
  `0x4b7268` -- `0x1268` bytes past the old `0x4B_6000` bound.
  The leg literal, its comment, the impl pin's census arm
  (tagged `Re-aim (corr-w15-init-runs)`), the ADR, lane doc,
  impl sidecar and TRACK-U row all carry the widened
  `[0x40_0000, 0x4B_8000)` -- the extent rounded up to a page.
  `corr_rev2_band_covers_ptload_extent_rederived` re-parses the
  archive and asserts `hi == 0x4b7268` plus band containment.
- **F-W15IR-REV-3 (n) -- the probe-run park is scoped, not
  asserted verbatim.** No probe log is committed (the log dir
  re-lists one `.log` -- the canonical pair only) and a rerun
  cannot re-derive ASLR-drawn addresses, so dropping the
  precision is the honest closure: the ADR's parked bullet
  drops `sp=0xffffc9000000bd48` and the hex callsite literals,
  flags the stack "asserted, not re-derivable", and keeps the
  semantic claim (`state=0x2`, `on_cpu=0`, `ptregs cs=0x0`, the
  named frame chain `schedule -> ... -> rcu_barrier ->
  kernel_init`); the lane doc gains a provenance note on the
  same section. `corr_rev3_probe_claim_scoped_unrederivable`
  pins the drop + the flags + the surviving semantics.
- **F-W15IR-REV-4 (n) -- a failed RIP read classifies
  nothing.** `vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)` moved
  from `.unwrap_or(0)` into `if let Ok(rip15) = ...` wrapping
  the three census arms: the exit stays counted (`exits += 1`
  is upstream) but a failed read skips kernel-hi latch, user
  bucket, init band and post-streak alike -- rip=0 is never
  synthesized. `corr_rev4_rip_read_never_fabricates` pins the
  ban, the new shape, and every green census needle (ordering
  decl < latch < arm preserved).
- **F-W15IR-REV-5 (n) -- the frame walk is gated and the
  staleness is named.** `w15_pid1_census` now walks
  `[thread.sp, stack_top)` only `while on_cpu == 0` -- on a
  running task `thread.sp` is the last switch-out frame, stale
  by construction, and the comment says so at the loop head.
  The `unwrap_or(u64::MAX)` read of `on_cpu` also lands under
  the gate (MAX != 0 skips the walk).
  `corr_rev5_frame_walk_gated_on_blocked` pins the gate and
  the naming.

## Discipline kept

- The defect pins assert the correct state and flipped green
  with zero edits to `r_rev_w15_init_runs.rs`; the review
  doc's findings are byte-stable under the append-only
  corrective addendum (five CLOSED rows).
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/`
  bytes. The leg's change is census-internal (gate + honest
  error arm + band literal + comments) -- no behavior the
  guest observes.
- Re-aims on the sibling impl pin are tagged
  (`Re-aim (corr-w15-init-runs)`) and limited to literals this
  lane provably moved: the band bound `0x4B_6000 ->
  0x4B_8000` (F-2) and the TRACK-U row census `602 -> 605`
  (audit-merge-13-w1 + rev row + this corr row fused).
- The rev pin's own `literals_rederived` census assert
  (`rows == 603`) is FROZEN and goes expected-red at this
  lane's tip (605) -- classified, not chased.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` clean on the new pin
  file (the leg is hand-styled -- hunks match its ~64-col
  convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not apply):
  this lane's pins + all `defect_*_w15ir_rev*` green; the
  rev lane's other pins green except its frozen row-census
  literal (expected-red, named above) and the usual
  census-drift class.
- `tools/check-abi-freeze.sh`: PASS.
- `cargo test --lib --no-run` (r01a-host): clean compile.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean.
- rustfmt on `r_corr_w15_init_runs.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
