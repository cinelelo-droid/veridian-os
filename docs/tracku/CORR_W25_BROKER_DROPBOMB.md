# CORR: w25-broker-dropbomb (corr-w25-broker-dropbomb)

Corrective lane healing the single open finding of the hostile
review `rev-w25-broker-dropbomb` (verdict REVISE --
0C/0M/0m/1n; report `docs/tracku/reviews/w25-broker-dropbomb.md`,
merged PR #719 as `74fc9e458`). This lane branched off
`origin/wave1-integration` (dash) tip `a31977f03` -- the review
had already merged into the dash line, so no fuse was needed.
The remote also carries `wave1/integration` (slash) at
`1f5e79d42` without the merge window; the PR base stays the
slash branch per lane convention.

**Scope:** pin-file-only heal -- ZERO kernel/src (and zero
production-side) bytes. The defect pin
`defect_n_w25bdb_rev1_bind_window_overclaim` asserts the healed
shape; the closure is recorded as the append-only
`## Corrective addendum (corr-w25-broker-dropbomb)` section at
the END of the review doc (the findings themselves stand
verbatim -- zero edits to the review pin file, zero edits to
the findings).

## F-BDB-REV-1 (n) -- CLOSED

**Finding:** fix pin `fix_pu5_sibling_consumers_clean`
(`kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs`)
needled `bomb:session.bomb,` inside a window `pub fn
bind_driver<` .. `/// F-11: revocation applies` that spans
bind_driver + activate_device + activate_factory_device. The
literal lands ONLY at the activate pair's rebuild sites
(broker.rs:506, :545); bind_driver's own body carries
`Ok(session.transition(driver))` and the bomb rides inside
`transition()` (session.rs:102 `bomb: self.bomb`). The assert
claimed to pin "bind_driver moves the armed bomb forward" but
measured the activate family's field-carry instead -- vacuous
for the stated claim in both directions (bind_driver could drop
the bomb while green; the activate fns could switch to
`session.transition(..)` while red). The review also noted
bind_driver's second Err arm
(`Err((BrokerError::InvalidStateTransition,session))`) was never
asserted -- same window-boundary sloppiness.

**Closure (the dispatched re-needle):** the over-wide window is
split at `pub fn activate_device<`.

- bind_driver's own window `pub fn bind_driver<` .. `pub fn
  activate_device<` now needles the true carry
  `Ok(session.transition(driver))` -- with disarm-on-error
  still applied (every error path returns the armed session
  live in the tuple; `session.bomb.defuse()` count in the
  window is pinned at 0) -- plus BOTH Err-arm tuple returns,
  closing the unasserted-arm gap the review named.
- The activate pair's own window `pub fn activate_device<` ..
  `/// F-11: revocation applies` owns the `bomb:session.bomb,`
  count assert (exactly 2 -- :506 and :545).
- The stale `bindc.contains("bomb:session.bomb,")` needle is
  gone; the literal is asserted only where it lands, and a
  `count() == 0` premise guard nails the finding's premise in
  the bind window.

`bomb: self.bomb` inside `transition()` (session.rs:102) remains
the move -- the production code was verified sound by the
review; only the assertion's attribution was wrong, so the heal
touches the pin file alone.

## Dispatch divergence disclosure

The dispatch names the pin's home as
`kernel/tests/r01a-host/src/r_fix_w25_sys2_atomicity.rs`; the pin
`fix_pu5_sibling_consumers_clean` actually lives in
`kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs` (the
defect pin's own `FIX_RS` constant agrees). Heal applied to the
real file.

## Discipline kept

- Pin-file-only heal: zero `kernel/src`, `shared/`,
  `libveridian/`, `vmm_smoke/`, `init/`, `pm/`, `tools/` bytes.
- Zero edits to the review pin file
  `r_rev_w25_broker_dropbomb.rs` and zero edits to the review
  doc's findings -- closure is the append-only corrective
  addendum.
- Fix-pin fn name preserved (`fix_pu5_sibling_consumers_clean`)
  so the defect pin's window read stands; the heal satisfies its
  disjunction on code needles (`session.transition`,
  `activate_device`), not comment prose.
- Re-aim disclosed in the healed fn's doc comment (`Re-aim
  (corr-w25-broker-dropbomb, F-BDB-REV-1)`).

## Pins

`kernel/tests/r01a-host/src/r_corr_w25_broker_dropbomb.rs` -- 6
tests: `corr_rev1_bind_carry_true` (production-side
re-derivation of the finding's premises), `corr_rev1_healed_pin_shape`
(the healed fn asserts the true carry -- the defect pin's FIXED
state), `corr_defect_pins_verbatim` (pin name + finding id +
addendum CLOSED count), `corr_window_identity` (BASE +
LANE_HEAD window), `corr_scope_records_only` (literal-window
scope guard: records surfaces only, review doc append-only),
`corr_bookkeeping` (TRACK-U END row + lib.rs x3 + docs +
.gitignore + ASCII + gate evidence).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_broker_dropbomb` -- 6/6.
- Same, `r_rev_w25_broker_dropbomb` -- the defect pin flips
  green (10/10).
- Same, `r_fix_w25_broker_dropbomb` -- the healed pin stays
  green.
- Paired base/head suite comm -- head 13071p/825f, base
  13083p/807f. `base-only.txt` = exactly 1: the healed defect
  pin `defect_n_w25bdb_rev1_bind_window_overclaim`.
  `head-only.txt` = 19 reds, all the ambient census class --
  sibling-lane `corr_scope_*`/`bookkeeping`/
  `scope_declared_surfaces` pins reading shared delta surfaces
  flag this lane's new doc as foreign to THEIR declared sets
  (integrator-owned; same class as corr-w25-xattr's 30-name
  head-only list at base).
- `bash tools/check-abi-freeze.sh` -- PASS (all 79
  manifest-touching transitions amendment-covered; frozen
  surface identical to committed manifest).
- `rustfmt --edition 2021` on the authored pin files -- clean
  (one reflow landed post-records; pin-file-only above
  LANE_HEAD per the corr-w25-statfs doc-delta precedent).
- US-ASCII on every authored surface -- 0 non-ascii bytes.

Verbatim gate tails land in the sidecar
`kernel/logs/solo-integration/corr-w25-broker-dropbomb.cmd.txt`;
evidence files under `kernel/logs/corr-w25-broker-dropbomb/`.
