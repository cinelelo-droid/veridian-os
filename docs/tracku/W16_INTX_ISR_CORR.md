# W16-INTX-ISR CORR -- corrective closure of rev-w16-intx-isr

Lane `corr/w16-intx-isr`. Closes all six findings of the
hostile review `rev-w16-intx-isr`
(`docs/reviews/REVIEW_W16_INTX_ISR.md` -- REVISE 0c/2M/1m/3n;
review PR #219 of impl lane PR #216; this branch bases on
`wave1/integration` tip `e020e3c61`, which already carries the
merged corr-w16-nohz-broadcast refusing door). Every
`defect_*_intxrev_*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w16_intx_isr.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W16XI-REV-1 (M) -- every commit is door-occupancy
  aware.** The review's gate objection dissolved when
  corr-w16-nohz-broadcast merged: `vm_inject_interrupt` now
  runs a pure occupancy pre-pass (`irq_injection.pending_vector`
  plus per-vCPU `inject_occupied` -- `staged_inject` on
  VMX/ModelOnly, armed `V_IRQ` on SVM) and refuses
  `Err(VmmError::InjectOccupied)` -> `SYS_ERR_VM_INVALID`
  before any write. The door's own refusal IS the
  kernel-reported occupancy state the review asked for, so the
  fix is audit + uniform Err semantics rather than a leg-side
  shadow gate: each of the six commit sites now names the
  occupancy contract in its guard span (`staged_inject` /
  `pending_vector` / `InjectOccupied` tokens in the immediate
  contract comment), and every refusal path is `w16_deferred
  += 1` with no latch consumed -- want_vector (`else`), both
  serviced-drain `is_err` arms, the masked-RTE vec30 arm
  (compound split into flag gate -> commit -> `else`), the
  refused park pick, and the fault reflect. Nothing is taken on
  a refusal, so every source re-offers its vector on the next
  pass (the fault re-presents on re-entry; the masked edge
  keeps `take_irq0` unrun).
- **F-W16XI-REV-2 (M) -- verified healed at tip, closed by
  evidence.** The corr-nohz merge's semantic union
  (`a3c05eddd`) already carried the drain conversion: both
  serviced loops run `peek_pending` -> `vm_inject_interrupt`
  -> `take_pending` behind the commit, `is_err` `break`s
  before the take. This lane re-derives the order on the leg
  text (`corr_rev2_serviced_drains_peek_commit_take`) and
  restores the frozen `between` anchors the pre-union headers
  left stale -- the pre-union loop headers
  (`while let ... take_pending()` over `ioapic`/`pic`) are
  carried verbatim in the fix comments beside the healed
  takes, so `mechanisms_verbatim`, `starvation_free_by_shape`,
  `single_door_drain_verbatim`, and the w11 review's wiring
  anchors re-resolve on real ordering evidence.
- **F-W16XI-REV-3 (m) -- the `0.32` print's provenance is
  named.** The chain read now states it plainly: the sole
  `No irq handler for 0.32` print (:77337, guest t=172.33)
  precedes the only vec-`0x20` commit (:182392, guest t>244)
  by ~105k lines and ~72s guest time; the `0x20` class's
  landing is unattributed (unproven as a receipt), while the
  `0x30` class's receipt stands (every `0.48` print post-dates
  a vec30 commit).
- **F-W16XI-REV-4 (n) -- the pairing is era-scoped.** The
  chain read no longer pairs every commit with a window exit:
  the 1:1 claim holds for the parked era only (4,098 wake
  commits riding 4,099 window exits); the ~13 serviced-era
  commits are named as landing directly, with per-commit
  defers unobservable to the leg.
- **F-W16XI-REV-5 (n) -- names match what is counted.** The
  census bullets now scope `asserts()` (per `assert_line`
  call, pre-mask), `w16_injects` (commit attempts),
  `w15_wake_deliveries` (bumps at the commit) and
  `w16_deferred` (leg-visible door collisions) to commit-side
  measures; the chain read commits -- not "delivers" --
  through the wakes.
- **F-W16XI-REV-6 (n) -- `defer=0` is scoped.** The named
  bound now says what the counter covers: flag-keyed peek
  passes plus refused commit attempts under the refusing door
  -- and what it cannot: the kernel's own defer channel
  (`[HYP] w16 inject defer`, 8x `vec=0x40` pre-boot), which is
  a kernel-side defer invisible to the leg's ledger.

## Closure evidence

- `kernel/tests/r01a-host/src/r_corr_w16_intx_isr.rs`
  (new, 10 tests): per-finding re-derivations above -- the
  refusing door still present in `cap/space.rs`, the
  six-site guard-span sweep re-run green, the refusal ledger
  (>=6 `w16_deferred` bump sites, no `take_*` on any refusal
  path), the drain's real peek/commit/take ordering plus a
  live latch model of the rule, and the four doc-scope pins --
  plus `corr_defect_pins_verbatim` (all six pin names in the
  frozen review file, all six finding ids in the review doc,
  six CLOSED rows in the addendum) + `corr_bookkeeping`
  (TRACK-U END row, lib.rs END decl + sorted MODS/ROWS
  admits, corr doc + sidecar presence, US-ASCII on authored
  files).
- `docs/reviews/REVIEW_W16_INTX_ISR.md` -- append-only
  `## Corrective addendum (corr-w16-intx-isr)`; findings
  byte-stable.
- Sidecar `kernel/logs/solo-integration/corr-w16-intx-isr.cmd.txt`
  carries the gate verbatim tails and the EXPECTED-RED
  classification.

## Discipline kept

- The defect pins assert the correct state and flip green with
  zero edits to `r_rev_w16_intx_isr.rs`; the review doc's
  findings are byte-stable under the append-only corrective
  addendum (six CLOSED rows).
- Every frozen pin the leg carries stays satisfied: the six
  `vm_inject_interrupt(vm_cptr` call shapes are verbatim
  (`vector`/`vec`.is_ok/`vec`.is_err x2/`W9_IRQ_VECTOR as
  u8`/`vec8`.is_ok), the six `w15_inj_in_flight = true;`
  debits unchanged, the drain's two `if !w15_inj_in_flight`
  gates unchanged, the park pick's is_ok arm + takes + the
  4700-byte commit window undisturbed (the `w16_deferred`
  bump lands after the last window needle), and the
  `let pit0_fired` fire arm keeps every needle.
- `vmm_smoke`-only lane: zero `kernel/src`/`shared/` bytes.
  The refusing door itself lives in the already-merged
  corr-nohz lane and is untouched here.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` on the new pin file
  (the leg is hand-styled -- hunks match their local
  comment convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not apply):
  this lane's 10 pins + all six `defect_*_intxrev_*` green;
  r_w16_intx_isr (7), r_corr_w16_nohz_broadcast (12),
  r_corr_w15_syscall_delivery (7), r_rev_w15_syscall_delivery
  (17), r_w15_halt_wake (18) green; r_rev_w15_halt_wake's
  `zero_production_bytes` and r_rev_w11_hpet_ioapic's
  `rev_tracker_census_and_bookkeeping` red on integrator-owned
  drift (post-review `kernel/src` merges; frozen TRACK-U row
  count 635 vs the merged 625) -- classified, not chased.
- `tools/check-abi-freeze.sh`: PASS (zero `kernel/src` and
  `shared/` bytes on this lane).
- `cargo test --lib --no-run` (r01a-host): clean compile.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean.
- rustfmt on `r_corr_w16_intx_isr.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
